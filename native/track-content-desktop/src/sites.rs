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
        jobs: should_refresh_jobs.then(|| list_jobs(&database, &project_id)),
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

fn list_jobs(database: &Database, project_id: &str) -> Result<Vec<SiteJob>, String> {
    let mut statement = database.connection.prepare(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE project_id=?1 ORDER BY created_at_ms DESC,job_id DESC LIMIT 30",
    ).map_err(|error| format!("Impossible de préparer l’historique Sites : {error}"))?;
    let rows = statement
        .query_map([project_id], row_to_site_job)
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

fn capitalize_first(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn format_tags_title(raw: &str) -> Option<String> {
    let parts = raw
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    (!parts.is_empty()).then(|| capitalize_first(&parts.join(", ")))
}

fn humanize_url_slug(raw_url: &str, id: &str) -> Option<String> {
    let parsed = url::Url::parse(raw_url).ok()?;
    let slug = parsed
        .path_segments()?
        .filter(|segment| !segment.is_empty())
        .last()?;
    let without_id = slug
        .strip_suffix(&format!("-{id}"))
        .unwrap_or(slug)
        .trim_matches('-');
    if without_id.is_empty()
        || without_id.eq_ignore_ascii_case(&format!("id-{id}"))
        || without_id.chars().all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let words = without_id
        .split(['-', '_'])
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    (!words.is_empty()).then(|| capitalize_first(&words.join(" ")))
}

fn pick_media_title(
    primary_text: Option<&str>,
    source_url: &str,
    id: &str,
    fallback: String,
) -> String {
    primary_text
        .and_then(format_tags_title)
        .or_else(|| humanize_url_slug(source_url, id))
        .unwrap_or(fallback)
}

fn pixabay_video_thumbnail(entry: &Value, variants: &Value) -> Option<String> {
    if let Some(thumbnail) = ["small", "tiny", "medium", "large"]
        .iter()
        .find_map(|quality| {
            variants
                .get(*quality)
                .and_then(|variant| variant.get("thumbnail"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|url| url.starts_with("https://"))
        })
    {
        return Some(thumbnail.to_owned());
    }
    entry
        .get("picture_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|picture_id| {
            !picture_id.is_empty()
                && picture_id
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        })
        .map(|picture_id| format!("https://i.vimeocdn.com/video/{picture_id}_640x360.jpg"))
}

fn normalize_pexels(payload: &Value, media_type: &str) -> Vec<Value> {
    payload.get(if media_type == "photos" {"photos"} else {"videos"}).and_then(Value::as_array).into_iter().flatten().filter_map(|entry| {
        let id = entry.get("id")?.as_i64()?.to_string();
        let source_url = entry.get("url")?.as_str()?;
        if media_type == "photos" {
            let src = entry.get("src")?;
            let original = src.get("original")?.as_str()?;
            let preview = src.get("medium").and_then(Value::as_str).unwrap_or(original);
            let thumbnail = src.get("small").or_else(|| src.get("medium")).or_else(|| src.get("tiny")).and_then(Value::as_str).unwrap_or(preview);
            let alt = entry.get("alt").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty());
            let title = alt.map(capitalize_first).or_else(|| humanize_url_slug(source_url, &id)).unwrap_or_else(|| format!("Photo Pexels {id}"));
            Some(json!({
                "id": id,
                "media_type": "photos",
                "title": title,
                "tags": alt,
                "source_url": source_url,
                "download_url": original,
                "download_quality": "original",
                "thumbnail_url": thumbnail,
                "preview_url": preview,
                "mime_type": "image/jpeg",
                "width": entry.get("width").and_then(Value::as_u64),
                "height": entry.get("height").and_then(Value::as_u64),
                "creator": entry.get("photographer").and_then(Value::as_str),
            }))
        } else {
            let files = entry.get("video_files")?.as_array()?;
            let selected = files.iter().filter(|file| file.get("file_type").and_then(Value::as_str).is_some_and(|kind| kind.starts_with("video/")))
                .max_by_key(|file| (quality_rank(file.get("quality").and_then(Value::as_str).unwrap_or("")), file.get("width").and_then(Value::as_u64).unwrap_or_default()))?;
            let url = selected.get("link")?.as_str()?;
            let mime = selected.get("file_type").and_then(Value::as_str).unwrap_or("video/mp4");
            let thumbnail = entry.get("image").and_then(Value::as_str);
            let title = pick_media_title(None, source_url, &id, format!("Vidéo Pexels {id}"));
            Some(json!({
                "id": id,
                "media_type": "videos",
                "title": title,
                "source_url": source_url,
                "download_url": url,
                "download_quality": "best_available",
                "thumbnail_url": thumbnail,
                "preview_url": thumbnail,
                "mime_type": mime,
                "duration_seconds": entry.get("duration").and_then(Value::as_u64),
                "width": selected.get("width").or_else(|| entry.get("width")).and_then(Value::as_u64),
                "height": selected.get("height").or_else(|| entry.get("height")).and_then(Value::as_u64),
                "creator": entry.get("user").and_then(|user| user.get("name")).and_then(Value::as_str),
            }))
        }
    }).collect()
}

fn normalize_pixabay(payload: &Value, media_type: &str) -> Vec<Value> {
    payload.get("hits").and_then(Value::as_array).into_iter().flatten().filter_map(|entry| {
        let id = entry.get("id")?.as_u64()?.to_string();
        let source_url = entry.get("pageURL")?.as_str()?;
        let tags = entry.get("tags").and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty());
        if media_type == "photos" {
            let original = entry.get("largeImageURL")?.as_str()?;
            let preview = entry.get("webformatURL").and_then(Value::as_str).unwrap_or(original);
            let thumbnail = entry.get("previewURL").or_else(|| entry.get("webformatURL")).and_then(Value::as_str).unwrap_or(preview);
            let title = pick_media_title(tags, source_url, &id, format!("Image Pixabay {id}"));
            Some(json!({
                "id": id,
                "media_type": "photos",
                "title": title,
                "tags": tags,
                "source_url": source_url,
                "download_url": original,
                "download_quality": "best_available",
                "thumbnail_url": thumbnail,
                "preview_url": preview,
                "mime_type": "image/jpeg",
                "width": entry.get("imageWidth").and_then(Value::as_u64),
                "height": entry.get("imageHeight").and_then(Value::as_u64),
                "creator": entry.get("user").and_then(Value::as_str),
            }))
        } else {
            let variants = entry.get("videos")?;
            let selected_variant = ["large", "medium", "small", "tiny"].iter().find_map(|quality| {
                let variant = variants.get(*quality)?;
                variant.get("url").and_then(Value::as_str)?;
                Some(variant)
            })?;
            let best = selected_variant.get("url")?.as_str()?;
            let preview = variants.get("small").and_then(|value| value.get("url")).and_then(Value::as_str).unwrap_or(best);
            let thumbnail = pixabay_video_thumbnail(entry, variants);
            let title = pick_media_title(tags, source_url, &id, format!("Vidéo Pixabay {id}"));
            Some(json!({
                "id": id,
                "media_type": "videos",
                "title": title,
                "tags": tags,
                "source_url": source_url,
                "download_url": best,
                "download_quality": "best_available",
                "thumbnail_url": thumbnail,
                "preview_url": preview,
                "mime_type": "video/mp4",
                "duration_seconds": entry.get("duration").and_then(Value::as_u64),
                "width": selected_variant.get("width").and_then(Value::as_u64),
                "height": selected_variant.get("height").and_then(Value::as_u64),
                "creator": entry.get("user").and_then(Value::as_str),
            }))
        }
    }).collect()
}

fn quality_rank(quality: &str) -> u8 {
    match quality.to_ascii_lowercase().as_str() {
        "uhd" => 5,
        "4k" => 4,
        "hd" => 3,
        "sd" => 2,
        "medium" => 1,
        _ => 0,
    }
}

fn host_allowed(provider_id: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    match provider_id {
        "pexels" => ["images.pexels.com", "videos.pexels.com"].contains(&host.as_str()),
        "pixabay" => host == "pixabay.com" || host.ends_with(".pixabay.com"),
        _ => false,
    }
}

fn safe_media_url(provider_id: &str, raw: &str) -> Result<url::Url, String> {
    let parsed =
        url::Url::parse(raw).map_err(|_| "URL média retournée par l’API invalide.".to_owned())?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() != "https"
        || parsed.port().is_some_and(|port| port != 443)
        || parsed.username() != ""
        || parsed.password().is_some()
        || !host_allowed(provider_id, host)
    {
        return Err("URL de média refusée : l’hôte ne fait pas partie des domaines officiels de téléchargement.".to_owned());
    }
    Ok(parsed)
}

fn safe_url_label(raw: &str) -> String {
    url::Url::parse(raw)
        .ok()
        .filter(|url| url.scheme() == "https")
        .and_then(|url| url.host_str().map(|host| format!("https://{host}/…")))
        .unwrap_or_else(|| "source HTTPS".to_owned())
}

fn read_search_result(
    database: &Database,
    project_id: &str,
    provider_id: &str,
    source_request_id: &str,
    media_id: &str,
) -> Result<Value, String> {
    let (source_project, source_provider, source_action, outputs): (
        String,
        String,
        String,
        Option<String>,
    ) = database
        .connection
        .query_row(
            "SELECT project_id,provider,action,outputs_json FROM site_jobs WHERE request_id=?1",
            [source_request_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .map_err(|error| {
            format!("Résultat de recherche {source_request_id} introuvable : {error}")
        })?;
    if source_project != project_id
        || source_provider != provider_id
        || source_action != "media.search"
    {
        return Err("Le résultat source doit provenir d’une recherche du même fournisseur et du même project_id.".to_owned());
    }
    let outputs: Value = serde_json::from_str(
        &outputs.ok_or_else(|| "La recherche source n’a pas encore de résultats.".to_owned())?,
    )
    .map_err(|error| format!("Résultat de recherche enregistré invalide : {error}"))?;
    outputs
        .get("items")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(media_id))
        })
        .cloned()
        .ok_or_else(|| {
            format!("media_id {media_id} n’appartient pas aux résultats de cette recherche.")
        })
}

fn safe_filename(raw: &str, extension: &str) -> String {
    let safe = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                '-'
            }
        })
        .take(100)
        .collect::<String>()
        .trim_matches(['.', '-'])
        .to_owned();
    let stem = if safe.is_empty() { "media" } else { &safe };
    format!("{stem}.{extension}")
}

fn media_category_for_mime(mime: &str) -> Result<ProjectMediaCategory, String> {
    let normalized = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if normalized.starts_with("video/") {
        Ok(ProjectMediaCategory::Broll)
    } else if normalized.starts_with("image/") {
        Ok(ProjectMediaCategory::Images)
    } else {
        Err(format!("Type média Sites non pris en charge pour le hub : {mime}"))
    }
}

fn safe_media_id(value: &str) -> String {
    let mut changed = false;
    let mut safe = value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                character
            } else {
                changed = true;
                '-'
            }
        })
        .collect::<String>();
    if safe.len() > 64 {
        safe.truncate(64);
        changed = true;
    }
    let trimmed = safe.trim_matches(['.', '-']).to_owned();
    changed |= trimmed != safe;
    safe = trimmed;
    if safe.is_empty() {
        safe = "media".to_owned();
        changed |= !value.is_empty();
    }
    if changed {
        let digest = format!("{:x}", Sha256::digest(value.as_bytes()));
        safe.push('-');
        safe.push_str(&digest[..12]);
    }
    safe
}

fn site_media_filename(
    provider: &str,
    media_id: &str,
    category: ProjectMediaCategory,
    extension: &str,
) -> String {
    let prefix = if category == ProjectMediaCategory::Broll {
        "GLOBAL_BROLL"
    } else {
        "GLOBAL_IMG"
    };
    format!(
        "{prefix}_{provider}-{}_raw.{extension}",
        safe_media_id(media_id)
    )
}

fn extension_for(mime: &str) -> Result<&'static str, String> {
    match mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "image/jpeg" => Ok("jpg"),
        "image/png" => Ok("png"),
        "image/webp" => Ok("webp"),
        "image/avif" => Ok("avif"),
        "video/mp4" => Ok("mp4"),
        "video/webm" => Ok("webm"),
        "video/quicktime" => Ok("mov"),
        _ => Err(format!(
            "download_failed: type MIME média refusé : {}.",
            mime.split(';').next().unwrap_or("inconnu")
        )),
    }
}

fn response_for_media(
    client: &reqwest::blocking::Client,
    provider_id: &str,
    url: url::Url,
) -> Result<reqwest::blocking::Response, String> {
    let mut current = url;
    for redirect_count in 0..=5 {
        let response = client.get(current.clone()).send().map_err(|error| {
            format!(
                "download_interrupted: le téléchargement réseau du média a échoué : {}",
                error.without_url()
            )
        })?;
        if response.status().is_redirection() {
            if redirect_count == 5 {
                return Err("Trop de redirections pendant le téléchargement média.".to_owned());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "Redirection média sans destination HTTP valide.".to_owned())?;
            current = safe_media_url(
                provider_id,
                current
                    .join(location)
                    .map_err(|_| "Destination de redirection média invalide.".to_owned())?
                    .as_str(),
            )?;
            continue;
        }
        return check_media_response(response);
    }
    Err("Téléchargement média interrompu après les redirections.".to_owned())
}

fn download_to_staging(
    provider_id: &str,
    url: &str,
    staging: &Path,
    check_control: impl FnMut(u64, u64) -> Result<(), String>,
) -> Result<(u64, String, String), String> {
    let validated_url = safe_media_url(provider_id, url)?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(180))
        .connect_timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("TrackContentDesktop/0.1 SitesMedia/1")
        .build()
        .map_err(|error| {
            format!("Client de téléchargement média impossible à initialiser : {error}")
        })?;
    let response = response_for_media(&client, provider_id, validated_url)?;
    let declared_size = response.content_length().unwrap_or_default();
    if declared_size > MAX_DOWNLOAD_BYTES {
        return Err("Le média dépasse la limite de téléchargement de 1 Gio.".to_owned());
    }
    let mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned();
    extension_for(&mime)?;
    let (count, sha256) = write_stream_to_staging(response, declared_size, staging, check_control)?;
    Ok((count, sha256, mime))
}

fn write_stream_to_staging<R: Read>(
    mut reader: R,
    declared_size: u64,
    staging: &Path,
    mut check_control: impl FnMut(u64, u64) -> Result<(), String>,
) -> Result<(u64, String), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging)
        .map_err(|error| format!("Impossible de créer le fichier temporaire du média : {error}"))?;
    let mut sha = Sha256::new();
    let mut count = 0_u64;
    let mut buffer = vec![0_u8; 1024 * 1024];
    let result = (|| -> Result<(), String> {
        loop {
            check_control(count, declared_size)?;
            let read = reader.read(&mut buffer).map_err(|error| {
                format!(
                    "download_interrupted: le téléchargement du média a été interrompu pendant la lecture : {error}"
                )
            })?;
            if read == 0 {
                break;
            }
            count = count.saturating_add(read as u64);
            if count > MAX_DOWNLOAD_BYTES {
                return Err(
                    "download_failed: le média dépasse la limite de téléchargement de 1 Gio."
                        .to_owned(),
                );
            }
            file.write_all(&buffer[..read]).map_err(|error| {
                format!(
                    "download_interrupted: écriture du téléchargement média interrompue : {error}"
                )
            })?;
            sha.update(&buffer[..read]);
            check_control(count, declared_size)?;
        }
        file.sync_all().map_err(|error| {
            format!(
                "download_interrupted: synchronisation du fichier temporaire média impossible : {error}"
            )
        })?;
        if count == 0 || (declared_size > 0 && count != declared_size) {
            return Err(
                "download_interrupted: la taille reçue ne correspond pas à l’en-tête HTTP."
                    .to_owned(),
            );
        }
        Ok(())
    })();
    if let Err(error) = result {
        drop(file);
        return Err(cleanup_after_failure(
            error,
            "Nettoyage du fichier temporaire impossible.",
            fs::remove_file(staging),
        ));
    }
    Ok((count, format!("{:x}", sha.finalize())))
}

fn cleanup_partial_downloads(root: &Path) -> Result<usize, String> {
    let mut removed = 0;
    let entries = fs::read_dir(root).map_err(|error| {
        format!("Impossible de parcourir les téléchargements temporaires Sites : {error}")
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!("Entrée de téléchargement temporaire Sites illisible : {error}")
        })?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(".download-") || !name.ends_with(".part") {
            continue;
        }
        if entry
            .file_type()
            .map_err(|error| format!("Type de fichier temporaire Sites illisible : {error}"))?
            .is_file()
        {
            fs::remove_file(entry.path()).map_err(|error| {
                format!("Nettoyage du téléchargement partiel Sites impossible : {error}")
            })?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn hash_existing_download(path: &Path) -> Result<(u64, String), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Fichier média précédemment finalisé introuvable : {error}"))?;
    if !metadata.file_type().is_file() || metadata.len() == 0 || metadata.len() > MAX_DOWNLOAD_BYTES
    {
        return Err("download_failed: le fichier finalisé existant n’est pas un fichier média régulier de taille acceptable.".to_owned());
    }
    let mut file = fs::File::open(path)
        .map_err(|error| format!("Lecture du média finalisé existant impossible : {error}"))?;
    let mut sha = Sha256::new();
    let mut count = 0_u64;
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            format!("download_failed: relecture du média finalisé interrompue : {error}")
        })?;
        if read == 0 {
            break;
        }
        count = count.saturating_add(read as u64);
        if count > MAX_DOWNLOAD_BYTES {
            return Err(
                "download_failed: le média finalisé dépasse la limite de 1 Gio.".to_owned(),
            );
        }
        sha.update(&buffer[..read]);
    }
    if count != metadata.len() {
        return Err(
            "download_failed: le média finalisé a changé pendant sa vérification.".to_owned(),
        );
    }
    Ok((count, format!("{:x}", sha.finalize())))
}

fn check_download_destination(
    project_id: &str,
    category: ProjectMediaCategory,
) -> Result<(), String> {
    let paths = ProjectMediaPaths::for_project_id(project_id)?;
    paths.ensure_standard_tree()?;
    let destination = paths.ensure_category_directory(category)?;
    let probe = destination.join(format!(".preflight-{}.tmp", uuid::Uuid::new_v4().simple()));
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .and_then(|file| {
            drop(file);
            fs::remove_file(&probe)
        })
        .map_err(|error| format!("La destination du média dans medias/ n’est pas inscriptible : {error}"))
}

fn operation_for_job(
    job: &SiteJob,
    request: &SiteRequest,
    outputs: &Value,
    status: &str,
    error: Option<String>,
    completed_at: i64,
) -> OperationRecord {
    OperationRecord {
        operation_id: format!("sites-{}", job.job_id.replace('-', "")),
        project_id: job.project_id.clone(),
        draft_id: None,
        tool_id: TOOL_ID.to_owned(),
        status: status.to_owned(),
        settings: json!({"provider":job.provider,"action":job.action}),
        inputs: request.params.clone(),
        outputs: outputs.clone(),
        error,
        created_at_ms: job.created_at_ms,
        started_at_ms: job.started_at_ms,
        completed_at_ms: Some(completed_at),
        duration_ms: job
            .started_at_ms
            .map(|started| completed_at.saturating_sub(started)),
    }
}

fn execute_search(
    database: &mut Database,
    job: &SiteJob,
    request: &SiteRequest,
    params: SearchParams,
) -> Result<(), String> {
    let outputs = search_media(&request.provider, &params)?;
    let (pause, cancel) = request_flags(database, &job.job_id)?;
    if cancel {
        return Err("control_cancelled: annulation demandée.".to_owned());
    }
    if pause {
        return Err("control_paused: pause demandée.".to_owned());
    }
    let job_now = now_ms();
    let mut operation = operation_for_job(job, request, &outputs, "completed", None, job_now);
    operation.outputs = json!({"requestId":job.request_id,"provider":job.provider,"action":job.action,"count":outputs["count"],"sourceRequestId":job.request_id});
    database.finish_site_job(
        &job.job_id,
        &operation,
        &[],
        &outputs,
        "completed",
        "Recherche terminée; les originaux peuvent être téléchargés par media_id.",
        None,
    )
}

fn execute_download(
    database: &mut Database,
    job: &SiteJob,
    request: &SiteRequest,
    params: DownloadParams,
) -> Result<(), String> {
    let item = read_search_result(
        database,
        &request.project_id,
        &request.provider,
        &params.source_request_id,
        &params.media_id,
    )?;
    let download_url = item
        .get("download_url")
        .and_then(Value::as_str)
        .ok_or_else(|| "URL du média absente des résultats officiels.".to_owned())?;
    let mime_hint = item.get("mime_type").and_then(Value::as_str).unwrap_or("");
    let ext_hint = extension_for(mime_hint)?;
    let category = media_category_for_mime(mime_hint)?;
    let paths = ProjectMediaPaths::for_project_id(&request.project_id)?;
    paths.ensure_standard_tree()?;
    let root = paths.ensure_category_directory(category)?;
    let staging_root = paths.ensure_staging_directory(category, &job.job_id)?;
    let file_name = site_media_filename(&request.provider, &params.media_id, category, ext_hint);
    let destination = root.join(&file_name);
    cleanup_partial_downloads(&staging_root)?;
    let mut resumed_verified_file = destination.exists();
    let (size, sha256, mime) = if resumed_verified_file {
        let (size, sha256) = hash_existing_download(&destination)?;
        (size, sha256, mime_hint.to_owned())
    } else {
        let staging = staging_root.join(format!(".download-{}.part", uuid::Uuid::new_v4().simple()));
        let mut last_progress_bytes = 0_u64;
        let mut last_progress_at = std::time::Instant::now();
        let (size, sha256, mime) = download_to_staging(
            &request.provider,
            download_url,
            &staging,
            |received, total| {
                let (pause, cancel) = request_flags(database, &job.job_id)?;
                if cancel {
                    return Err("control_cancelled: annulation demandée.".to_owned());
                }
                if pause {
                    return Err("control_paused: pause demandée.".to_owned());
                }
                if received > 0
                    && (received.saturating_sub(last_progress_bytes) >= 8 * 1024 * 1024
                        || last_progress_at.elapsed() >= Duration::from_secs(1))
                {
                    let message = if total > 0 {
                        format!(
                            "Téléchargement média : {:.1} Mio sur {:.1} Mio reçus.",
                            received as f64 / (1024.0 * 1024.0),
                            total as f64 / (1024.0 * 1024.0)
                        )
                    } else {
                        format!(
                            "Téléchargement média : {:.1} Mio reçus.",
                            received as f64 / (1024.0 * 1024.0)
                        )
                    };
                    database.connection.execute(
                        "UPDATE site_jobs SET status_message=?2,updated_at_ms=?3 WHERE job_id=?1 AND status IN ('running','pause_requested')",
                        params![job.job_id, message, now_ms()],
                    ).map_err(|error| format!("Impossible d’actualiser la progression Sites : {error}"))?;
                    last_progress_bytes = received;
                    last_progress_at = std::time::Instant::now();
                }
                Ok(())
            },
        )?;
        let extension = extension_for(&mime)?;
        if extension != ext_hint || media_category_for_mime(&mime)? != category {
            return Err(cleanup_after_failure(
                "download_failed: type MIME reçu différent du type annoncé dans le résultat de recherche.".to_owned(),
                "Nettoyage du téléchargement temporaire impossible.",
                fs::remove_file(&staging),
            ));
        }
        if let Err(error) = fs::rename(&staging, &destination) {
            let matching_existing = destination.exists()
                && hash_existing_download(&destination).is_ok_and(
                    |(existing_size, existing_sha)| existing_size == size && existing_sha == sha256,
                );
            if matching_existing {
                resumed_verified_file = true;
                fs::remove_file(&staging).map_err(|cleanup| {
                    format!("Le média partagé est valide, mais le fichier temporaire ne peut être nettoyé : {cleanup}")
                })?;
            } else {
                return Err(cleanup_after_failure(
                    format!("Finalisation du téléchargement média impossible : {error}"),
                    "Nettoyage du téléchargement temporaire impossible.",
                    fs::remove_file(&staging),
                ));
            }
        }
        (size, sha256, mime)
    };
    let completed_at = now_ms();
    let download_quality = item
        .get("download_quality")
        .and_then(Value::as_str)
        .unwrap_or("best_available");
    let outputs = json!({"schema_version":1,"request_id":job.request_id,"project_id":job.project_id,"provider":job.provider,"source_request_id":params.source_request_id,"media_id":params.media_id,"download_quality":download_quality,"resumed_verified_file":resumed_verified_file,"file_name":file_name,"path":destination.display().to_string(),"size_bytes":size,"sha256":sha256,"source_url":item["source_url"],"mime_type":mime});
    let operation = operation_for_job(job, request, &outputs, "completed", None, completed_at);
    let artifact = ArtifactRecord {
        artifact_id: format!("sites-{}-media", job.job_id.replace('-', "")),
        project_id: job.project_id.clone(),
        tool_id: TOOL_ID.to_owned(),
        kind: if mime.starts_with("video/") {
            "video"
        } else {
            "image"
        }
        .to_owned(),
        name: file_name,
        mime_type: mime,
        storage_ref: destination.display().to_string(),
        sha256: sha256.clone(),
        prompt: None,
        metadata: json!({"operationId":operation.operation_id,"provider":job.provider,"sourceRequestId":params.source_request_id,"mediaId":params.media_id,"sourceUrl":item["source_url"],"sizeBytes":size,"downloadQuality":download_quality,"original":download_quality == "original","storage":"media-hub"}),
        created_at_ms: completed_at,
        updated_at_ms: completed_at,
    };
    if let Err(error) = database.finish_site_job(
        &job.job_id,
        &operation,
        std::slice::from_ref(&artifact),
        &outputs,
        "completed",
        "Fichier original vérifié et inscrit aux artefacts du projet.",
        None,
    ) {
        return Err(cleanup_after_failure(
            error,
            "Retrait du fichier média non inscrit impossible.",
            fs::remove_file(&destination),
        ));
    }
    Ok(())
}

pub fn run_job(job_id: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    let job = database.connection.query_row(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE job_id=?1", [job_id], row_to_site_job,
    ).map_err(|error| format!("Tâche Sites à exécuter introuvable : {error}"))?;
    if job.status != "running" {
        return Err(format!(
            "La tâche Sites {} n’est pas au statut running.",
            job.request_id
        ));
    }
    let request = load_job_request(&database, job_id)?;
    let action = validate_action(&request)?;
    let execution = match action {
        ValidatedAction::Search(params) => execute_search(&mut database, &job, &request, params),
        ValidatedAction::Download(params) => {
            execute_download(&mut database, &job, &request, params)
        }
        ValidatedAction::Unsupported => {
            Err("unavailable_adapter_not_verified: ce parcours n’est pas activé.".to_owned())
        }
    };
    match execution {
        Ok(()) => Ok(()),
        Err(error) => {
            let (pause, cancel) = request_flags(&database, job_id).map_err(|secondary| {
                combine_secondary_error(
                    &error,
                    "Lecture des indicateurs pause/annulation impossible.",
                    &secondary,
                )
            })?;
            if cancel {
                stop_job(
                    &mut database,
                    job_id,
                    "cancelled",
                    "Tâche annulée après la fin du bloc réseau courant.",
                )
                .map_err(|secondary| {
                    combine_secondary_error(
                        &error,
                        "Enregistrement de l’annulation impossible.",
                        &secondary,
                    )
                })?;
                return Ok(());
            }
            if pause {
                stop_job(
                    &mut database,
                    job_id,
                    "paused",
                    "Tâche mise en pause après la fin du bloc réseau courant; elle peut reprendre sans double soumission.",
                )
                .map_err(|secondary| {
                    combine_secondary_error(
                        &error,
                        "Enregistrement de la pause impossible.",
                        &secondary,
                    )
                })?;
                return Ok(());
            }
            let code = SiteJobFailureCode::from_error_message(&error);
            let completed = now_ms();
            let outputs = json!({"schema_version":1,"failure_code":code.as_str(),"message":error});
            let operation = operation_for_job(
                &job,
                &request,
                &outputs,
                "failed",
                Some(error.clone()),
                completed,
            );
            let save = database.finish_site_job(
                job_id,
                &operation,
                &[],
                &outputs,
                "failed",
                &error,
                Some(code.as_str()),
            );
            save.map_err(|save_error| {
                format!("{error} Enregistrement du statut en échec impossible : {save_error}")
            })
        }
    }
}

pub fn run_job_under_shared_scheduler(job_id: &str) -> Result<(), String> {
    validate_id(job_id, "job_id", 80)?;
    let executable = std::env::current_exe()
        .map_err(|error| format!("Binaire Desktop introuvable pour le worker Sites : {error}"))?;
    let root = executable
        .ancestors()
        .find(|candidate| {
            candidate.join("tools/resource-scheduler.mjs").is_file()
                && candidate
                    .join("native/track-content-desktop/sites-resource-supervisor.mjs")
                    .is_file()
        })
        .ok_or_else(|| {
            format!(
                "Le scheduler partagé ou son superviseur Sites manque près de {}.",
                executable.display()
            )
        })?;
    let node = root.join("runtime/node.exe");
    let mut command = if node.is_file() {
        crate::system_command::background_command(node)
    } else if cfg!(debug_assertions) {
        crate::system_command::background_command("node")
    } else {
        return Err(format!(
            "Runtime Desktop incomplet : Node.js embarqué absent de {}.",
            node.display()
        ));
    };
    let output = command
        .arg(root.join("native/track-content-desktop/sites-resource-supervisor.mjs"))
        .arg("--binary")
        .arg(executable.as_os_str())
        .arg("--job-id")
        .arg(job_id)
        .current_dir(root)
        .output()
        .map_err(|error| format!("Impossible de démarrer le scheduler partagé Sites : {error}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if message.is_empty() {
            format!(
                "Le worker Sites supervisé a échoué avec le code {}.",
                output.status
            )
        } else {
            message
        });
    }
    Ok(())
}

pub struct Workspace {
    pub selected_provider: String,
    bookmarks_sync: bookmarks::SyncController,
    legacy_bookmarks_migration: bookmarks::LegacyMigrationController,
    migration_import_pending: Option<String>,
    migration_request_to_submit: Option<bookmarks::ImportRequest>,
    migration_next_import_requested: bool,
    migration_next_import_retry_at: std::time::Instant,
    migration_pending_accept: VecDeque<(String, Option<String>, Option<String>)>,
    migration_accept_in_flight: Option<u64>,
    migration_accept_retry_at: std::time::Instant,
    migration_pending_verify: Option<(i64, Value)>,
    migration_last_verified_success_ms: Option<i64>,
    migration_verify_retry_at: std::time::Instant,
    favorite_add_form: favorites_panel::AddFormState,
    favorite_add_to_submit: Option<bookmarks::ImportRequest>,
    favorite_add_in_flight: Option<bookmarks::ImportRequest>,
    favorite_folder_ensure_pending: Option<String>,
    favorite_folder_ensure_in_flight: Option<String>,
    address: String,
    address_edited: bool,
    address_focus_requested: bool,
    search_query: String,
    search_media_type: String,
    api_key_input: String,
    open_requested: bool,
    browser_screen_requested: bool,
    sites_screen_requested: bool,
    pending_navigation: Option<String>,
    jobs: Vec<SiteJob>,
    jobs_project_id: String,
    jobs_generation: u64,
    jobs_refresh_pending: bool,
    worker: Option<(String, jobs_poll::Task<SitesJobRunResult>)>,
    job_failure_pending: Option<(String, String)>,
    job_failure_worker: Option<(String, jobs_poll::Task<SupervisorFailurePersist>)>,
    job_failure_retry_at: std::time::Instant,
    database_poll: Option<jobs_poll::Task<SitesPollResult>>,
    last_poll: std::time::Instant,
    last_job_refresh: std::time::Instant,
    last_database_error: Option<(String, String, std::time::Instant)>,
    last_notice: Option<String>,
    last_error: Option<String>,
    integrated_browser_errors: Vec<BrowserErrorMessage>,
    dismissed_browser_errors: Vec<BrowserErrorMessage>,
    database_error_message: Option<String>,
    browser_workspace_rail_collapsed: bool,
    #[cfg(windows)]
    browser: EmbeddedBrowser,
    #[cfg(windows)]
    flow_browser: flow_browser::FlowBrowser,
    #[cfg(windows)]
    browser_tab_rail: browser_tab_rail::BrowserTabRail,
    #[cfg(windows)]
    flow_mode: bool,
    #[cfg(windows)]
    browser_was_visible: bool,
    #[cfg(windows)]
    restore_snapshot_requested: bool,
    #[cfg(windows)]
    address_page_id: Option<i32>,
    #[cfg(windows)]
    pending_address_navigation: Option<(i32, String)>,
    #[cfg(windows)]
    pending_address_page_selection: Option<i32>,
    #[cfg(windows)]
    pending_address_new_page: bool,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            selected_provider: "meta-ai".to_owned(),
            bookmarks_sync: bookmarks::SyncController::default(),
            legacy_bookmarks_migration: bookmarks::LegacyMigrationController::default(),
            migration_import_pending: None,
            migration_request_to_submit: None,
            migration_next_import_requested: false,
            migration_next_import_retry_at: std::time::Instant::now(),
            migration_pending_accept: VecDeque::new(),
            migration_accept_in_flight: None,
            migration_accept_retry_at: std::time::Instant::now(),
            migration_pending_verify: None,
            migration_last_verified_success_ms: None,
            migration_verify_retry_at: std::time::Instant::now(),
            favorite_add_form: favorites_panel::AddFormState::default(),
            favorite_add_to_submit: None,
            favorite_add_in_flight: None,
            favorite_folder_ensure_pending: None,
            favorite_folder_ensure_in_flight: None,
            address: String::new(),
            address_edited: false,
            address_focus_requested: false,
            search_query: String::new(),
            search_media_type: "videos".to_owned(),
            api_key_input: String::new(),
            open_requested: false,
            browser_screen_requested: false,
            sites_screen_requested: false,
            pending_navigation: None,
            jobs: Vec::new(),
            jobs_project_id: String::new(),
            jobs_generation: 0,
            jobs_refresh_pending: true,
            worker: None,
            job_failure_pending: None,
            job_failure_worker: None,
            job_failure_retry_at: std::time::Instant::now(),
            database_poll: None,
            last_poll: std::time::Instant::now(),
            last_job_refresh: std::time::Instant::now(),
            last_database_error: None,
            last_notice: None,
            last_error: None,
            integrated_browser_errors: Vec::new(),
            dismissed_browser_errors: Vec::new(),
            database_error_message: None,
            browser_workspace_rail_collapsed: false,
            #[cfg(windows)]
            browser: EmbeddedBrowser::default(),
            #[cfg(windows)]
            flow_browser: flow_browser::FlowBrowser::default(),
            #[cfg(windows)]
            browser_tab_rail: browser_tab_rail::BrowserTabRail::default(),
            #[cfg(windows)]
            flow_mode: false,
            #[cfg(windows)]
            browser_was_visible: false,
            #[cfg(windows)]
            restore_snapshot_requested: false,
            #[cfg(windows)]
            address_page_id: None,
            #[cfg(windows)]
            pending_address_navigation: None,
            #[cfg(windows)]
            pending_address_page_selection: None,
            #[cfg(windows)]
            pending_address_new_page: false,
        }
    }
}

impl Workspace {
    pub(crate) fn browser_workspace_rail_collapsed(&self) -> bool {
        self.browser_workspace_rail_collapsed
    }

    pub(crate) fn toggle_browser_workspace_rail(&mut self) {
        self.browser_workspace_rail_collapsed = !self.browser_workspace_rail_collapsed;
        #[cfg(windows)]
        self.browser_tab_rail.close_workspace_popovers();
    }

    #[cfg(feature = "gui-diagnostics")]
    pub(crate) fn set_browser_workspace_rail_collapsed_for_diagnostic(&mut self) {
        self.browser_workspace_rail_collapsed = true;
    }

    pub fn push_integrated_browser_error_event(
        &mut self,
        source: IntegratedBrowserErrorSource,
        message: impl Into<String>,
    ) -> bool {
        let message = message.into();
        let source = BrowserErrorSource::from(source);
        if self.integrated_browser_errors.iter().any(|existing| {
            existing.source == source
                && existing.message == message
                && existing.persistence == BrowserErrorPersistence::Active
        }) {
            return false;
        }
        let before = self.integrated_browser_errors.len();
        append_browser_error(
            &mut self.integrated_browser_errors,
            source,
            message.clone(),
            &message,
            BrowserErrorPersistence::Event,
        );
        if self.integrated_browser_errors.len() == before {
            return false;
        }
        if self.integrated_browser_errors.len() > 24 {
            while self.integrated_browser_errors.len() > 24 {
                let Some(index) = self
                    .integrated_browser_errors
                    .iter()
                    .position(|entry| entry.persistence == BrowserErrorPersistence::Event)
                else {
                    break;
                };
                self.integrated_browser_errors.remove(index);
            }
        }
        true
    }

    pub fn replace_integrated_browser_error_state(
        &mut self,
        source: IntegratedBrowserErrorSource,
        messages: impl IntoIterator<Item = String>,
    ) -> bool {
        let source = BrowserErrorSource::from(source);
        let previous = self
            .integrated_browser_errors
            .iter()
            .filter(|entry| {
                entry.source == source && entry.persistence == BrowserErrorPersistence::Active
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut current = Vec::new();
        for message in messages {
            append_browser_error(
                &mut current,
                source,
                message.clone(),
                &message,
                BrowserErrorPersistence::Active,
            );
        }
        self.integrated_browser_errors.retain(|entry| {
            entry.source != source || entry.persistence != BrowserErrorPersistence::Active
        });
        for active in &current {
            self.integrated_browser_errors.retain(|entry| {
                !(entry.source == source
                    && entry.persistence == BrowserErrorPersistence::Event
                    && entry.message == active.message)
            });
        }
        self.integrated_browser_errors
            .extend(current.iter().cloned());
        self.prune_dismissed_browser_errors();
        previous != current
    }

    fn dismiss_browser_errors(&mut self, messages: &[BrowserErrorMessage]) {
        for message in messages {
            match message.persistence {
                BrowserErrorPersistence::Event => self
                    .integrated_browser_errors
                    .retain(|entry| entry != message),
                BrowserErrorPersistence::Active => {
                    if !self.dismissed_browser_errors.contains(message) {
                        self.dismissed_browser_errors.push(message.clone());
                    }
                }
            }
        }
        self.prune_dismissed_browser_errors();
    }

    fn browser_error_messages(&self) -> Vec<BrowserErrorMessage> {
        let mut messages = Vec::new();
        if let Some(error) = self.last_error.as_deref() {
            #[cfg(windows)]
            let flow_owned = self
                .flow_browser
                .error_feedback_messages()
                .iter()
                .any(|flow_error| flow_error == error);
            #[cfg(not(windows))]
            let flow_owned = false;
            if !flow_owned {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Navigator,
                    format!("navigator:last-error:{error}"),
                    error,
                    BrowserErrorPersistence::Active,
                );
            }
        }
        for error in &self.integrated_browser_errors {
            append_browser_error(
                &mut messages,
                error.source,
                error.key.clone(),
                &error.message,
                error.persistence,
            );
        }
        let bookmarks = self.bookmarks_sync.snapshot();
        if let Some(error) = bookmarks.last_error.as_deref() {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmarks".to_owned(),
                error,
                BrowserErrorPersistence::Active,
            );
        } else if matches!(bookmarks.state, "stale" | "unavailable") {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmarks".to_owned(),
                "Les favoris du navigateur sont en retard ou indisponibles.",
                BrowserErrorPersistence::Active,
            );
        }

        let migration = self.legacy_bookmarks_migration.summary();
        let migration_state = migration["state"].as_str().unwrap_or("not_started");
        if matches!(migration_state, "running" | "verifying" | "needs_attention")
            && let Some(error) = migration["error"].as_str()
            && !error.trim().is_empty()
        {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmark-migration".to_owned(),
                error,
                BrowserErrorPersistence::Active,
            );
        } else if migration_state == "needs_attention" {
            append_browser_error(
                &mut messages,
                BrowserErrorSource::Navigator,
                "navigator:bookmark-migration".to_owned(),
                "Le transfert des anciens favoris demande une intervention.",
                BrowserErrorPersistence::Active,
            );
        }
        #[cfg(windows)]
        {
            for error in self.flow_browser.error_feedback_messages() {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Flow,
                    format!("flow:{error}"),
                    &error,
                    BrowserErrorPersistence::Active,
                );
            }
            if let Some(error) = self.browser.status_problem.as_deref() {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Navigator,
                    "navigator:browser-status".to_owned(),
                    error,
                    BrowserErrorPersistence::Active,
                );
            }
            if self.browser.automation_suspended {
                append_browser_error(
                    &mut messages,
                    BrowserErrorSource::Navigator,
                    "navigator:automation-suspended".to_owned(),
                    "Navigation de page détectée; le contrôle automatisé est suspendu.",
                    BrowserErrorPersistence::Active,
                );
            }
        }
        messages
    }

    fn prune_dismissed_browser_errors(&mut self) {
        let active = self
            .browser_error_messages()
            .into_iter()
            .filter(|message| message.persistence == BrowserErrorPersistence::Active)
            .collect::<Vec<_>>();
        self.dismissed_browser_errors
            .retain(|dismissed| active.contains(dismissed));
    }

    fn visible_browser_error_messages(&mut self) -> (Vec<BrowserErrorMessage>, bool) {
        let messages = self.browser_error_messages();
        self.dismissed_browser_errors.retain(|dismissed| {
            messages.iter().any(|message| {
                message.persistence == BrowserErrorPersistence::Active && message == dismissed
            })
        });
        let visible = messages
            .into_iter()
            .filter(|message| !self.dismissed_browser_errors.contains(message))
            .collect::<Vec<_>>();
        #[cfg(windows)]
        let show_retry_browser = should_show_browser_retry(
            self.flow_browser.can_retry_open(),
            &self.flow_browser.retry_error_feedback_messages(),
            &visible,
        );
        #[cfg(not(windows))]
        let show_retry_browser = false;
        (visible, show_retry_browser)
    }

    #[cfg(windows)]
    fn retry_browser_after_feedback(&mut self) {
        let flow_errors = self.flow_browser.retry_error_feedback_messages();
        if self
            .last_error
            .as_ref()
            .is_some_and(|error| flow_errors.iter().any(|flow_error| flow_error == error))
        {
            self.last_error = None;
        }
        self.dismissed_browser_errors.retain(|dismissed| {
            dismissed.source != BrowserErrorSource::Flow
                || !flow_errors.iter().any(|error| error == &dismissed.message)
        });
        if self.flow_browser.retry_pending_startup() {
            self.open_requested = false;
            self.restore_snapshot_requested = false;
            return;
        }
        self.request_browser_open();
    }

    /// Shows integrated browser errors in a dismissible footer that also
    /// reserves space below the native CEF child window.
    pub fn browser_error_panel_ui(&mut self, ctx: &egui::Context) {
        let (visible, show_retry_browser) = self.visible_browser_error_messages();
        if visible.is_empty() && !show_retry_browser {
            return;
        }
        let visible_text = visible
            .iter()
            .map(BrowserErrorMessage::display_text)
            .collect::<Vec<_>>();

        let mut dismiss = false;
        #[cfg(windows)]
        let mut retry_browser = false;
        egui::TopBottomPanel::bottom("navigator-error-feedback")
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(255, 244, 230))
                    .inner_margin(egui::Margin::symmetric(12, 5)),
            )
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    #[cfg(windows)]
                    if show_retry_browser {
                        retry_browser = ui
                            .add(
                                egui::Button::new("Réessayer")
                                    .fill(egui::Color32::WHITE)
                                    .stroke(egui::Stroke::new(
                                        1.0,
                                        egui::Color32::from_rgb(229, 212, 190),
                                    ))
                                    .corner_radius(egui::CornerRadius::same(6)),
                            )
                            .on_hover_text("Réessayer l’ouverture de la page Flow dans Navigateur.")
                            .clicked();
                        ui.add_space(6.0);
                    }
                    if !visible.is_empty() {
                        dismiss = ui
                            .add(
                                egui::Button::new("Fermer")
                                    .fill(egui::Color32::WHITE)
                                    .stroke(egui::Stroke::new(
                                        1.0,
                                        egui::Color32::from_rgb(229, 212, 190),
                                    ))
                                    .corner_radius(egui::CornerRadius::same(6)),
                            )
                            .on_hover_text("Fermer les notifications et masquer les erreurs actives jusqu’à leur résolution.")
                            .clicked();
                    }
                    egui::ScrollArea::vertical()
                        .max_height(80.0)
                        .show(ui, |ui| {
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.horizontal(|row| {
                                        let (badge, _) = row.allocate_exact_size(
                                            egui::vec2(20.0, 20.0),
                                            egui::Sense::hover(),
                                        );
                                        row.painter().circle_filled(
                                            badge.center(),
                                            10.0,
                                            egui::Color32::from_rgb(245, 226, 198),
                                        );
                                        row.painter().text(
                                            badge.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "!",
                                            egui::FontId::proportional(12.0),
                                            egui::Color32::from_rgb(165, 106, 42),
                                        );
                                        row.add_space(8.0);
                                        row.vertical(|messages_ui| {
                                            for message in &visible_text {
                                                messages_ui.colored_label(
                                                    egui::Color32::from_rgb(144, 83, 29),
                                                    message,
                                                );
                                            }
                                        });
                                    });
                                },
                            );
                        });
                });
            });
        if dismiss {
            self.dismiss_browser_errors(&visible);
        }
        #[cfg(windows)]
        if retry_browser {
            self.retry_browser_after_feedback();
        }
    }

    fn navigation_controls_enabled(&self) -> bool {
        #[cfg(windows)]
        {
            navigation_controls_enabled(self.flow_browser.navigation_locked())
        }
        #[cfg(not(windows))]
        {
            true
        }
    }

    fn request_browser_open(&mut self) {
        #[cfg(windows)]
        {
            if !self.open_requested {
                self.restore_snapshot_requested = false;
            }
        }
        if self.address.trim().is_empty() {
            self.address = BROWSER_HOME_URL.to_owned();
            self.address_edited = false;
            #[cfg(windows)]
            {
                if !self.flow_browser.restore_tabs_enabled() {
                    self.open_home_browser_tab();
                    return;
                }
                self.restore_snapshot_requested = true;
            }
        }
        self.open_requested = true;
    }

    fn open_native_bookmark_manager(&mut self) {
        #[cfg(windows)]
        {
            self.restore_snapshot_requested = false;
        }
        self.address = "chrome://bookmarks/".to_owned();
        self.address_edited = false;
        self.open_requested = true;
        self.last_error = None;
    }

    fn open_home_browser_tab(&mut self) {
        #[cfg(windows)]
        {
            self.restore_snapshot_requested = false;
            self.flow_mode = true;
            self.address = BROWSER_HOME_URL.to_owned();
            self.address_edited = false;
            self.address_focus_requested = true;
            self.address_page_id = self.flow_browser.active_page_id();
            self.pending_address_new_page = true;
            self.pending_address_page_selection = None;
            self.pending_address_navigation = None;
            self.last_error = self.flow_browser.new_page().err();
            if self.last_error.is_some() {
                self.pending_address_new_page = false;
            }
        }
    }

    #[cfg(windows)]
    fn sync_address_from_active_page(
        &mut self,
        pages: &[flow_browser::PageInfo],
        active_page_id: Option<i32>,
    ) {
        let active_url = active_page_id.and_then(|page_id| {
            pages
                .iter()
                .find(|page| page.id == page_id)
                .map(|page| page.url.as_str())
        });
        if let Some((expected_page_id, old_url)) = self.pending_address_navigation.clone() {
            if active_page_id != Some(expected_page_id) {
                self.pending_address_navigation = None;
            } else if active_url.is_none() || active_url == Some(old_url.as_str()) {
                return;
            } else {
                self.pending_address_navigation = None;
            }
        }
        if let Some(expected_page_id) = self.pending_address_page_selection {
            if active_page_id != Some(expected_page_id) {
                return;
            }
            self.pending_address_page_selection = None;
        }
        if self.pending_address_new_page {
            if active_page_id.is_none() || active_page_id == self.address_page_id {
                return;
            }
            self.pending_address_new_page = false;
        }
        if self.address_edited || self.address_focus_requested {
            return;
        }
        let (Some(page_id), Some(url)) = (active_page_id, active_url) else {
            return;
        };
        self.address_page_id = Some(page_id);
        self.address = if url == "about:blank" {
            String::new()
        } else {
            url.to_owned()
        };
    }

    pub fn set_restore_browser_tabs_enabled(&mut self, enabled: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            self.flow_browser.set_restore_tabs_enabled(enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            Ok(())
        }
    }

    #[cfg(windows)]
    fn browser_navigation_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        compact: bool,
    ) {
        let size = if compact {
            egui::vec2(28.0, 28.0)
        } else {
            egui::vec2(32.0, 32.0)
        };
        for (icon, action, tooltip) in [
            (crate::shell_icons::Icon::Back, "back", "Retour"),
            (crate::shell_icons::Icon::Forward, "forward", "Avancer"),
            (crate::shell_icons::Icon::Refresh, "reload", "Recharger"),
        ] {
            let response = crate::shell_icons::icon_button(
                ui,
                icon,
                false,
                !self.flow_mode || self.flow_browser.navigation_ready(),
                tooltip,
                size,
                None,
            );
            if response.clicked() {
                let result = match (action, self.flow_mode) {
                    ("back", true) => self.flow_browser.navigation("back"),
                    ("forward", true) => self.flow_browser.navigation("forward"),
                    (_, true) => self.flow_browser.navigation("reload"),
                    ("back", false) => self.browser.back(host),
                    ("forward", false) => self.browser.forward(host),
                    (_, false) => self.browser.reload(host),
                };
                if let Err(error) = result {
                    self.last_error = Some(error);
                }
            }
        }
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_flow_toolbar(&mut self) {
        self.flow_browser.prepare_diagnostic_flow_toolbar();
        self.flow_mode = true;
        self.address = "https://flow.google.com/".to_owned();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_browser(&mut self, url: &str) {
        self.flow_browser.prepare_diagnostic_controlled();
        self.address = url.to_owned();
        self.request_browser_open();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn prepare_diagnostic_dock_overlay(&mut self) {
        self.browser_tab_rail.prepare_diagnostic_dock_overlay();
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_browser_placement(&self) -> Result<Option<Value>, String> {
        self.flow_browser.diagnostic_placement()
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub fn diagnostic_flow_browser_state(&self) -> Value {
        serde_json::json!({
            "flow": self.flow_browser.diagnostic_state(),
            "last_error": self.last_error
        })
    }

    #[cfg(windows)]
    fn poll_legacy_bookmark_migration(&mut self) {
        if let Err(error) = self.legacy_bookmarks_migration.ensure_started() {
            self.last_error = Some(format!(
                "Impossible de préparer le transfert des favoris : {error}"
            ));
            return;
        }
        if self.legacy_bookmarks_migration.take_worker_restart_notice() {
            self.migration_accept_in_flight = None;
            self.migration_accept_retry_at = std::time::Instant::now();
            self.migration_next_import_requested = false;
            self.migration_next_import_retry_at = std::time::Instant::now();
        }

        let snapshot = self.bookmarks_sync.snapshot();
        if let (Some(last_success_ms), Some(tree)) =
            (snapshot.last_success_ms, snapshot.tree.as_ref())
            && self.migration_last_verified_success_ms != Some(last_success_ms)
            && self
                .migration_pending_verify
                .as_ref()
                .is_none_or(|(pending_ms, _)| *pending_ms != last_success_ms)
        {
            self.migration_pending_verify = Some((last_success_ms, tree.clone()));
            self.migration_verify_retry_at = std::time::Instant::now();
        }

        for result in self.flow_browser.take_bookmark_operation_results() {
            if self
                .favorite_add_in_flight
                .as_ref()
                .is_some_and(|request| request.request_id == result.request_id)
            {
                if let Some(request) = self.favorite_add_in_flight.take() {
                    let error = result.error.map(bookmark_operation_error).or_else(|| {
                        result
                            .item_id
                            .is_none()
                            .then(|| "Le Navigateur n’a pas confirmé le favori.".to_owned())
                    });
                    self.favorite_add_form
                        .finish_submission(&request.url, error);
                    self.bookmarks_sync.retry();
                    self.sites_screen_requested = true;
                }
            } else if self.favorite_folder_ensure_in_flight.as_deref()
                == Some(result.request_id.as_str())
            {
                self.favorite_folder_ensure_in_flight = None;
                let error = result.error.map(bookmark_operation_error).or_else(|| {
                    result
                        .item_id
                        .is_none()
                        .then(|| "Chromium n’a pas confirmé le dossier.".to_owned())
                });
                self.favorite_add_form.folder_ensure_result(error);
                self.bookmarks_sync.retry();
            } else if result.request_id.starts_with("site-content-") {
                self.last_error = Some(
                    "Résultat Chromium reçu pour une préparation de favoris obsolète.".to_owned(),
                );
            } else {
                if self.migration_import_pending.as_deref() == Some(result.request_id.as_str()) {
                    self.migration_import_pending = None;
                }
                self.migration_pending_accept.push_back((
                    result.request_id,
                    result.item_id,
                    result.error.map(bookmark_operation_error),
                ));
            }
        }

        match self.legacy_bookmarks_migration.take_accept_ack() {
            Ok(Some((command_id, result))) => {
                if self.migration_accept_in_flight == Some(command_id) {
                    self.migration_accept_in_flight = None;
                    match result {
                        Ok(()) => {
                            self.migration_pending_accept.pop_front();
                        }
                        Err(error) => {
                            self.last_error = Some(format!(
                                "Le résultat du favori n’a pas été confirmé dans SQLite : {error}"
                            ));
                            self.migration_accept_retry_at =
                                std::time::Instant::now() + Duration::from_secs(1);
                        }
                    }
                } else {
                    self.last_error = Some(
                        "Confirmation de migration reçue pour une commande obsolète; le résultat sera repris.".to_owned(),
                    );
                    self.migration_accept_in_flight = None;
                    self.migration_accept_retry_at = std::time::Instant::now();
                }
            }
            Ok(None) => {}
            Err(error) => {
                if self.migration_accept_in_flight.take().is_some() {
                    self.migration_accept_retry_at =
                        std::time::Instant::now() + Duration::from_secs(1);
                }
                self.last_error = Some(error);
            }
        }

        if self.migration_accept_in_flight.is_none()
            && std::time::Instant::now() >= self.migration_accept_retry_at
            && let Some((request_id, bookmark_id, error)) =
                self.migration_pending_accept.front().cloned()
        {
            match self.legacy_bookmarks_migration.accept_result(
                &request_id,
                bookmark_id.as_deref(),
                error.as_deref(),
            ) {
                Ok(command_id) => self.migration_accept_in_flight = Some(command_id),
                Err(error) => {
                    self.last_error = Some(error);
                    self.migration_accept_retry_at =
                        std::time::Instant::now() + Duration::from_secs(1);
                }
            }
        }

        let migration_summary = self.legacy_bookmarks_migration.summary();
        let migration_state = migration_summary["state"].as_str().unwrap_or("not_started");
        if migration_state == "complete"
            && let Some((last_success_ms, _)) = self.migration_pending_verify.take()
        {
            self.migration_last_verified_success_ms = Some(last_success_ms);
        } else if migration_state == "verifying"
            && std::time::Instant::now() >= self.migration_verify_retry_at
            && let Some((_, tree)) = self.migration_pending_verify.as_ref()
        {
            match self.legacy_bookmarks_migration.verify_persisted_tree(tree) {
                Ok(()) => {
                    self.migration_verify_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
                Err(error) => {
                    self.last_error = Some(error);
                    self.migration_verify_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
            }
        }

        let on_bookmarks_page = matches!(
            self.flow_browser.current_page(),
            Some("chrome://bookmarks/" | "chrome://bookmarks")
        ) && self.flow_browser.active_session_id() == Some("default");
        if !on_bookmarks_page {
            return;
        }

        if let Some(request_id) = self.favorite_folder_ensure_pending.clone() {
            match self
                .flow_browser
                .ensure_site_content_folder(request_id.clone())
            {
                Ok(true) => {
                    self.favorite_folder_ensure_pending = None;
                    self.favorite_folder_ensure_in_flight = Some(request_id);
                }
                Ok(false) => {}
                Err(error) => {
                    self.favorite_folder_ensure_pending = None;
                    self.favorite_add_form.folder_ensure_result(Some(error));
                }
            }
        }

        if let Some(request) = self.favorite_add_to_submit.clone() {
            match self.flow_browser.import_bookmark(&request) {
                Ok(true) => {
                    self.favorite_add_to_submit = None;
                    self.favorite_add_in_flight = Some(request);
                }
                Ok(false) => {}
                Err(error) => {
                    self.favorite_add_to_submit = None;
                    self.favorite_add_form
                        .finish_submission(&request.url, Some(error));
                    self.sites_screen_requested = true;
                }
            }
        }

        if migration_state == "running"
            && std::time::Instant::now() >= self.migration_next_import_retry_at
            && self.migration_request_to_submit.is_none()
            && self.migration_import_pending.is_none()
            && self.migration_pending_accept.is_empty()
            && !self.migration_next_import_requested
        {
            match self.legacy_bookmarks_migration.request_next_import() {
                Ok(()) => self.migration_next_import_requested = true,
                Err(error) => {
                    self.last_error = Some(error);
                    self.migration_next_import_retry_at =
                        std::time::Instant::now() + Duration::from_secs(1);
                }
            }
        }

        if self.migration_next_import_requested {
            match self.legacy_bookmarks_migration.take_import_result() {
                Ok(Some(Ok(request))) => {
                    self.migration_next_import_requested = false;
                    self.migration_request_to_submit = request;
                }
                Ok(Some(Err(error))) => {
                    self.migration_next_import_requested = false;
                    self.last_error = Some(error);
                    self.migration_next_import_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
                Ok(None) => {}
                Err(error) => {
                    self.migration_next_import_requested = false;
                    self.last_error = Some(error);
                    self.migration_next_import_retry_at =
                        std::time::Instant::now() + Duration::from_secs(2);
                }
            }
        }

        let Some(request) = self.migration_request_to_submit.clone() else {
            return;
        };
        match self.flow_browser.import_bookmark(&request) {
            Ok(true) => {
                self.migration_import_pending = Some(request.request_id.clone());
                self.migration_request_to_submit = None;
            }
            Ok(false) => {}
            Err(error) => {
                let request_id = request.request_id.clone();
                self.migration_request_to_submit = None;
                self.migration_pending_accept
                    .push_back((request_id, None, Some(error.clone())));
                self.last_error = Some(error);
            }
        }
    }

    fn browser_bookmark_status_ui(
        &mut self,
        ui: &mut egui::Ui,
        move_errors_to_footer: bool,
    ) -> bool {
        let snapshot = self.bookmarks_sync.snapshot();
        let label = match snapshot.state {
            "synchronized" => "État persistant des favoris CEF lu",
            "stale" => "Lecture CEF en retard · dernier état valide conservé",
            "reading" => "Lecture des favoris CEF…",
            _ => "Favoris CEF · profil en attente ou indisponible",
        };
        let needs_attention = matches!(snapshot.state, "stale" | "unavailable");
        let mut has_visible_status = false;
        if needs_attention && (!move_errors_to_footer || snapshot.retry_available) {
            ui.horizontal_wrapped(|ui| {
                if !needs_attention || !move_errors_to_footer {
                    ui.small(label);
                }
                if snapshot.retry_available && ui.small_button("Réessayer").clicked() {
                    self.bookmarks_sync.retry();
                }
            });
            has_visible_status = true;
        }
        if !move_errors_to_footer
            && let Some(error) = snapshot.last_error.as_deref()
            && needs_attention
        {
            ui.small(error);
            has_visible_status = true;
        }
        #[cfg(windows)]
        {
            let migration = self.legacy_bookmarks_migration.summary();
            match migration["state"].as_str().unwrap_or("not_started") {
                "running" | "verifying" => {
                    ui.small(format!(
                        "Transfert initial · {} / {} favoris",
                        migration["transferred"].as_u64().unwrap_or(0),
                        migration["total"].as_u64().unwrap_or(0)
                    ));
                    has_visible_status = true;
                    if !move_errors_to_footer && let Some(error) = migration["error"].as_str() {
                        ui.colored_label(crate::ui_theme::warning(ui), error);
                    }
                }
                "needs_attention" => {
                    if !move_errors_to_footer {
                        let color = crate::ui_theme::warning(ui);
                        ui.colored_label(
                            color,
                            migration["error"]
                                .as_str()
                                .unwrap_or("Transfert en attente d’intervention."),
                        );
                    }
                    if ui.small_button("Reprendre le transfert").clicked() {
                        match self.legacy_bookmarks_migration.retry() {
                            Ok(()) => self.open_native_bookmark_manager(),
                            Err(error) => self.last_error = Some(error),
                        }
                    }
                    has_visible_status = true;
                }
                _ => {}
            }
        }
        has_visible_status
    }

    fn report_database_error(&mut self, category: &str, error: impl std::fmt::Display) {
        let detail = error.to_string();
        let message = format!("Base Sites · {category} : {detail}");
        self.database_error_message = Some(message.clone());
        let should_report = self.last_database_error.as_ref().is_none_or(
            |(last_category, last_detail, last_reported)| {
                last_category != category
                    || last_detail != &detail
                    || last_reported.elapsed() >= Duration::from_secs(15)
            },
        );
        if should_report {
            self.last_error = Some(message);
            self.last_database_error =
                Some((category.to_owned(), detail, std::time::Instant::now()));
        }
    }

    fn clear_database_error(&mut self, category: &str) {
        if self
            .last_database_error
            .as_ref()
            .is_some_and(|(last_category, _, _)| last_category == category)
        {
            self.database_error_message = None;
            if let Some((last_category, last_detail, _)) = self.last_database_error.take() {
                let message = format!("Base Sites · {last_category} : {last_detail}");
                if self.last_error.as_deref() == Some(message.as_str()) {
                    self.last_error = None;
                }
            }
        }
    }

    fn queue_job_failure_persistence(&mut self, job_id: &str, failure: &str, reason: String) {
        self.job_failure_pending = Some((job_id.to_owned(), failure.to_owned()));
        self.job_failure_retry_at = std::time::Instant::now();
        self.last_error = Some(format!(
            "Tâche Sites {job_id} · statut durable incertain; nouvel essai de persistance prévu : {reason}"
        ));
    }

    pub fn poll(&mut self, ctx: &egui::Context, project_id: &str) -> Option<String> {
        #[cfg(windows)]
        {
            if let Err(error) = self.flow_browser.poll(ctx, project_id) {
                self.last_error = Some(error);
            }
            clear_recovered_flow_poll_error(
                &mut self.last_error,
                self.flow_browser.take_recovered_project_poll_error(),
            );
        }
        #[cfg(windows)]
        self.poll_legacy_bookmark_migration();
        #[cfg(windows)]
        if !self.address_edited
            && self.pending_navigation.is_none()
            && !self.open_requested
            && let Some(page) = self.flow_browser.current_page()
        {
            self.address = page.to_owned();
        }
        let project_changed =
            reset_jobs_for_project_change(&mut self.jobs, &mut self.jobs_project_id, project_id);
        if project_changed {
            self.jobs_generation = self.jobs_generation.wrapping_add(1);
            self.jobs_refresh_pending = true;
        }

        let mut opened_provider = None;
        let completed_job = self
            .worker
            .as_mut()
            .map(|(job_id, task)| (job_id.clone(), task.try_take()));
        if let Some((job_id, result)) = completed_job {
            match result {
                Ok(Some(Ok(result))) => {
                    if let Some(error) = result.failure {
                        match result.failure_persist_result {
                            Some(Ok(
                                SupervisorFailurePersist::Recorded
                                | SupervisorFailurePersist::AlreadyRecorded,
                            )) => {
                                self.last_error = Some(format!(
                                    "Tâche Sites {job_id} · runner en échec; statut durable confirmé dans SQLite : {error}"
                                ));
                            }
                            Some(Ok(SupervisorFailurePersist::AlreadyTransitioned(status))) => {
                                self.last_error = Some(format!(
                                    "Tâche Sites {job_id} · runner en échec ({error}); SQLite avait déjà fait passer la tâche à « {status} », statut conservé."
                                ));
                            }
                            Some(Ok(SupervisorFailurePersist::Missing)) => {
                                self.last_error = Some(format!(
                                    "Tâche Sites {job_id} · runner en échec ({error}); aucune ligne SQLite n’existe pour enregistrer cet échec."
                                ));
                            }
                            Some(Err(persist_error)) => {
                                self.queue_job_failure_persistence(&job_id, &error, persist_error);
                            }
                            None => {
                                self.queue_job_failure_persistence(
                                    &job_id,
                                    &error,
                                    "le runner n’a retourné aucune confirmation SQLite".to_owned(),
                                );
                            }
                        }
                    } else {
                        self.last_notice = Some(format!("Tâche Sites {job_id} terminée."));
                        let task_error_prefix = format!("Tâche Sites {job_id} ·");
                        if self
                            .last_error
                            .as_deref()
                            .is_some_and(|message| message.starts_with(&task_error_prefix))
                        {
                            self.last_error = None;
                        }
                    }
                    self.worker = None;
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.job_failure_pending = Some((job_id.clone(), error.clone()));
                    self.job_failure_retry_at = std::time::Instant::now();
                    self.last_error = Some(format!(
                        "Tâche Sites {job_id} · arrêt du worker; statut durable incertain, nouvel essai de persistance prévu : {error}"
                    ));
                    self.worker = None;
                }
                Ok(None) => {}
            }
        }

        let completed_job_failure = self
            .job_failure_worker
            .as_mut()
            .map(|(job_id, task)| (job_id.clone(), task.try_take()));
        if let Some((job_id, result)) = completed_job_failure {
            match result {
                Ok(Some(Ok(outcome))) => {
                    self.job_failure_worker = None;
                    self.job_failure_pending = None;
                    self.last_error = Some(match outcome {
                        SupervisorFailurePersist::Recorded
                        | SupervisorFailurePersist::AlreadyRecorded => format!(
                            "Tâche Sites {job_id} · runner indisponible; l’échec a été enregistré dans SQLite."
                        ),
                        SupervisorFailurePersist::AlreadyTransitioned(status) => format!(
                            "Tâche Sites {job_id} · runner indisponible; SQLite avait déjà fait passer la tâche à « {status} », statut conservé."
                        ),
                        SupervisorFailurePersist::Missing => format!(
                            "Tâche Sites {job_id} · runner indisponible; ligne SQLite absente, aucun échec n’a pu être enregistré."
                        ),
                    });
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.job_failure_worker = None;
                    self.job_failure_retry_at = std::time::Instant::now() + Duration::from_secs(2);
                    self.last_error = Some(format!(
                        "Tâche Sites {job_id} · statut durable incertain; nouvelle tentative prévue : {error}"
                    ));
                }
                Ok(None) => {}
            }
        }

        let completed_poll = self.database_poll.as_mut().map(jobs_poll::Task::try_take);
        if let Some(result) = completed_poll {
            match result {
                Ok(Some(Ok(result))) => {
                    self.database_poll = None;
                    let result_is_current =
                        sites_poll_matches_project(&result, project_id, self.jobs_generation);
                    match result.data {
                        Err(error) => self.report_database_error("open", error),
                        Ok(data) => {
                            self.clear_database_error("open");
                            match data.open_request {
                                Ok(Some(provider_id)) => {
                                    self.clear_database_error("open-request");
                                    self.selected_provider = provider_id.clone();
                                    self.address = provider(&provider_id)
                                        .map(|entry| entry.url.to_owned())
                                        .unwrap_or_default();
                                    self.address_edited = false;
                                    self.open_requested = true;
                                    opened_provider = Some(provider_id);
                                }
                                Ok(None) => self.clear_database_error("open-request"),
                                Err(error) => self.report_database_error("open-request", error),
                            }
                            match data.claimed_job {
                                Some(Ok(Some(job))) => {
                                    self.clear_database_error("claim-job");
                                    let job_id = job.job_id.clone();
                                    let worker_job_id = job_id.clone();
                                    let task = jobs_poll::Task::spawn(
                                        "sites-job-runner",
                                        ctx.clone(),
                                        move || {
                                            let run_result = std::panic::catch_unwind(
                                                std::panic::AssertUnwindSafe(|| {
                                                    run_job_under_shared_scheduler(&worker_job_id)
                                                }),
                                            )
                                            .unwrap_or_else(|_| {
                                                Err("Le runner Sites s’est arrêté après une panique."
                                                    .to_owned())
                                            });
                                            match run_result {
                                                Ok(()) => Ok(SitesJobRunResult {
                                                    failure: None,
                                                    failure_persist_result: None,
                                                }),
                                                Err(error) => Ok(SitesJobRunResult {
                                                    failure: Some(error.clone()),
                                                    failure_persist_result: Some(
                                                        fail_supervisor_job(&worker_job_id, &error),
                                                    ),
                                                }),
                                            }
                                        },
                                    );
                                    match task {
                                        Ok(task) => self.worker = Some((job_id, task)),
                                        Err(error) => {
                                            self.job_failure_pending = Some((
                                                job_id.clone(),
                                                format!(
                                                    "Le runner réclamé n’a pas démarré : {error}"
                                                ),
                                            ));
                                            self.job_failure_retry_at = std::time::Instant::now();
                                            self.last_error = Some(format!(
                                                "Tâche Sites {job_id} · {error} · statut durable incertain; nouvel essai de persistance prévu."
                                            ));
                                        }
                                    }
                                }
                                Some(Ok(None)) => self.clear_database_error("claim-job"),
                                Some(Err(error)) => self.report_database_error("claim-job", error),
                                None => {}
                            }
                            if let Some(jobs) = data.jobs
                                && result_is_current
                            {
                                match jobs {
                                    Ok(jobs) => {
                                        self.jobs = jobs;
                                        self.clear_database_error("list-jobs");
                                    }
                                    Err(error) => self.report_database_error("list-jobs", error),
                                }
                            }
                        }
                    }
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.database_poll = None;
                    self.report_database_error("worker", error);
                }
                Ok(None) => {}
            }
        }

        if self.job_failure_worker.is_none()
            && std::time::Instant::now() >= self.job_failure_retry_at
            && let Some((job_id, failure)) = self.job_failure_pending.clone()
        {
            let worker_job_id = job_id.clone();
            match jobs_poll::Task::spawn("sites-job-failure-persist", ctx.clone(), move || {
                fail_supervisor_job(&worker_job_id, &failure)
            }) {
                Ok(task) => self.job_failure_worker = Some((job_id, task)),
                Err(error) => {
                    self.job_failure_retry_at = std::time::Instant::now() + Duration::from_secs(2);
                    self.last_error = Some(format!(
                        "Tâche Sites {job_id} · statut durable incertain; démarrage de la persistance échoué, nouvel essai prévu : {error}"
                    ));
                }
            }
        }

        if self.database_poll.is_none() && self.last_poll.elapsed() >= Duration::from_millis(800) {
            let now = std::time::Instant::now();
            let should_refresh_jobs = self.jobs_refresh_pending
                || self.last_job_refresh.elapsed() >= Duration::from_millis(1200);
            let should_claim_job = sites_job_claim_allowed(
                self.worker.is_some(),
                self.job_failure_pending.is_some(),
                self.job_failure_worker.is_some(),
            );
            let worker_project_id = project_id.to_owned();
            let worker_generation = self.jobs_generation;
            self.last_poll = now;
            let task = jobs_poll::Task::spawn("sites-database-poll", ctx.clone(), move || {
                Ok(poll_sites_database(
                    worker_project_id,
                    worker_generation,
                    should_claim_job,
                    should_refresh_jobs,
                ))
            });
            match task {
                Ok(task) => {
                    self.database_poll = Some(task);
                    if should_refresh_jobs {
                        self.last_job_refresh = now;
                        self.jobs_refresh_pending = false;
                    }
                }
                Err(error) => self.report_database_error("worker", error),
            }
        }
        ctx.request_repaint_after(Duration::from_millis(350));
        opened_provider
    }

    pub fn unified_panel_ui(&mut self, ui: &mut egui::Ui, project_id: &str) {
        if project_id.trim().is_empty() {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Sélectionne un projet natif avant de rechercher ou d’enregistrer des médias.",
            );
            ui.add_space(6.0);
        }

        self.search_panel(ui, project_id, false);
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        self.favorites_panel(ui);
        ui.add_space(8.0);
        self.tasks_panel(ui, project_id);
    }

    fn favorites_panel(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.bookmarks_sync.snapshot();
        match favorites_panel::show(ui, &snapshot, &mut self.favorite_add_form) {
            Some(favorites_panel::Action::Manage) => {
                self.open_native_bookmark_manager();
                self.favorite_add_form.begin_folder_ensure();
                self.favorite_folder_ensure_pending = Some(format!(
                    "site-content-folder-{}",
                    uuid::Uuid::new_v4().simple()
                ));
                self.favorite_folder_ensure_in_flight = None;
                self.browser_screen_requested = true;
            }
            Some(favorites_panel::Action::Retry) => self.bookmarks_sync.retry(),
            Some(favorites_panel::Action::Open(url)) => match normalize_navigation_url(&url) {
                Ok(url) => {
                    self.address = url.to_string();
                    self.address_edited = false;
                    self.open_requested = true;
                    self.pending_navigation = None;
                    #[cfg(windows)]
                    {
                        self.restore_snapshot_requested = false;
                        self.pending_address_page_selection = None;
                        self.pending_address_new_page = false;
                    }
                    self.last_error = None;
                    self.last_notice =
                        Some("Le site sera ouvert dans le Navigateur intégré.".to_owned());
                    self.browser_screen_requested = true;
                }
                Err(error) => self.last_error = Some(error),
            },
            Some(favorites_panel::Action::Submit { title, url }) => {
                if self.favorite_add_to_submit.is_some() || self.favorite_add_in_flight.is_some() {
                    self.favorite_add_form
                        .validation_error("Un ajout de favori est déjà en cours.".to_owned());
                } else {
                    match bookmarks::ImportRequest::for_site_content(&title, &url) {
                        Ok(request) => {
                            self.favorite_add_form.begin_submission();
                            self.favorite_add_to_submit = Some(request);
                            self.open_native_bookmark_manager();
                            self.browser_screen_requested = true;
                        }
                        Err(error) => self.favorite_add_form.validation_error(error),
                    }
                }
            }
            None => {}
        }
    }

    pub fn take_browser_screen_request(&mut self) -> bool {
        std::mem::take(&mut self.browser_screen_requested)
    }

    pub fn take_sites_screen_request(&mut self) -> bool {
        std::mem::take(&mut self.sites_screen_requested)
    }

    fn browser_panel_header_ui(
        &mut self,
        ui: &mut egui::Ui,
        inline_flow_context: bool,
        flow_context_enabled: bool,
        move_errors_to_footer: bool,
        show_return_to_previous: bool,
    ) -> bool {
        let navigation_enabled = self.navigation_controls_enabled();
        let mut return_to_previous = false;
        let return_action_width = if show_return_to_previous {
            BROWSER_RETURN_BUTTON_WIDTH
                + ui.spacing().item_spacing.x
                + BROWSER_RETURN_BUTTON_RIGHT_PADDING
        } else {
            0.0
        };
        let action_width = (if inline_flow_context {
            BROWSER_HEADER_ACTIONS_WITH_FLOW_WIDTH
        } else {
            216.0
        }) + return_action_width;
        let inline_actions = ui.available_width() >= action_width + 224.0;
        ui.horizontal(|ui| {
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
            ui.painter().rect_filled(
                icon_rect,
                egui::CornerRadius::same(9),
                crate::ui_theme::accent(ui),
            );
            crate::shell_icons::paint(
                ui.painter(),
                icon_rect.shrink(9.0),
                crate::shell_icons::Icon::Sites,
                crate::ui_theme::accent_text(ui),
            );
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("SOURCES · NAVIGATION")
                        .size(9.0)
                        .strong()
                        .color(ui.visuals().weak_text_color()),
                );
                ui.heading("Navigateur intégré");
            });
            if inline_actions {
                if inline_flow_context {
                    ui.add_space(BROWSER_RETURN_BUTTON_RIGHT_PADDING);
                    let context_width = (ui.available_width() - action_width - 24.0).max(0.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(context_width, 36.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |context| {
                            #[cfg(windows)]
                            context.add_enabled_ui(flow_context_enabled, |context| {
                                self.flow_browser.browser_panel_project_context_ui(
                                    context,
                                    !move_errors_to_footer,
                                )
                            });
                            #[cfg(not(windows))]
                            let _ = (context, flow_context_enabled);
                        },
                    );
                    ui.add_space(12.0);
                } else {
                    ui.add_space((ui.available_width() - action_width).max(0.0));
                }
                return_to_previous |= self.browser_header_actions_ui(
                    ui,
                    navigation_enabled,
                    true,
                    inline_flow_context,
                    flow_context_enabled,
                    show_return_to_previous,
                );
            }
        });
        if !inline_actions {
            ui.horizontal(|ui| {
                return_to_previous |= self.browser_header_actions_ui(
                    ui,
                    navigation_enabled,
                    false,
                    false,
                    flow_context_enabled,
                    show_return_to_previous,
                )
            });
        }
        return_to_previous
    }

    fn browser_header_actions_ui(
        &mut self,
        ui: &mut egui::Ui,
        navigation_enabled: bool,
        right_aligned: bool,
        inline_flow_context: bool,
        flow_context_enabled: bool,
        show_return_to_previous: bool,
    ) -> bool {
        #[cfg(not(windows))]
        let _ = (inline_flow_context, flow_context_enabled);
        let right_aligned = right_aligned || show_return_to_previous;
        let mut return_requested = false;
        let mut actions = |ui: &mut egui::Ui| {
            if right_aligned {
                if show_return_to_previous {
                    // In the right-to-left row, this spacer creates the 12px
                    // outer inset before the return button.
                    ui.add_space(12.0);
                    if crate::shell_icons::icon_button(
                        ui,
                        crate::shell_icons::Icon::Browser,
                        true,
                        true,
                        "Revenir à l’écran précédent",
                        egui::vec2(BROWSER_RETURN_BUTTON_WIDTH, BROWSER_RETURN_BUTTON_HEIGHT),
                        None,
                    )
                    .clicked()
                    {
                        return_requested = true;
                    }
                }
                self.browser_favorites_button(ui, navigation_enabled);
                #[cfg(windows)]
                if inline_flow_context {
                    ui.add_space(8.0);
                    ui.add_enabled_ui(flow_context_enabled, |ui| {
                        self.flow_browser.media_toolbar_buttons_rtl_ui(ui)
                    });
                }
            } else {
                #[cfg(windows)]
                if inline_flow_context {
                    ui.add_enabled_ui(flow_context_enabled, |ui| {
                        self.flow_browser.media_toolbar_buttons_ui(ui)
                    });
                    ui.add_space(8.0);
                }
                self.browser_favorites_button(ui, navigation_enabled);
            }
        };
        if right_aligned {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
        } else {
            actions(ui);
        }
        return_requested
    }

    fn browser_favorites_button(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let response = crate::shell_icons::text_icon_button(
            ui,
            crate::shell_icons::Icon::Bookmark,
            "Favoris",
            false,
            enabled,
            "Ouvrir les favoris gérés par le navigateur",
            egui::vec2(112.0, 34.0),
            ui.visuals().widgets.inactive.bg_fill,
            ui.visuals().widgets.noninteractive.bg_stroke,
            None,
        );
        if response.clicked() {
            self.open_native_bookmark_manager();
        }
    }

    /// Renders the browser header, responsive controls, page rail and CEF surface.
    pub fn compact_browser_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
    ) -> Option<egui::Rect> {
        self.compact_browser_ui_impl(ui, host, reserve_resize_grip, false, false)
            .0
    }

    pub fn navigator_browser_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
        active_surface: BrowserSurface,
    ) -> (Option<egui::Rect>, bool, Option<BrowserSurface>) {
        #[cfg(windows)]
        {
            let _ = reserve_resize_grip;
            self.navigator_browser_screen_ui(ui, host, active_surface)
        }
        #[cfg(not(windows))]
        {
            let (browser_rect, return_to_previous) =
                self.compact_browser_ui_impl(ui, host, reserve_resize_grip, true, true);
            (browser_rect, return_to_previous, None)
        }
    }

    #[cfg(windows)]
    fn navigator_browser_screen_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        active_surface: BrowserSurface,
    ) -> (Option<egui::Rect>, bool, Option<BrowserSurface>) {
        self.navigator_browser_layout_ui(ui, host, true, None, false, active_surface)
    }

    #[cfg(windows)]
    fn navigator_browser_dock_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
    ) -> Option<egui::Rect> {
        self.navigator_browser_layout_ui(
            ui,
            host,
            false,
            reserve_resize_grip,
            true,
            BrowserSurface::Navigator,
        )
        .0
    }

    #[cfg(windows)]
    fn navigator_browser_layout_ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        show_return_to_previous: bool,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
        show_dock_error_footer: bool,
        active_surface: BrowserSurface,
    ) -> (Option<egui::Rect>, bool, Option<BrowserSurface>) {
        self.ensure_browser_home_on_entry();
        configure_navigator_visuals(ui);

        let navigation_enabled = self.navigation_controls_enabled();
        let native_navigation = self.flow_mode && self.flow_browser.native_navigation_ready();
        let flow_context_enabled = self.flow_mode && (!native_navigation || navigation_enabled);
        if native_navigation && self.address_focus_requested && !self.pending_address_new_page {
            if let Err(error) = self.flow_browser.focus_native_address() {
                self.last_error = Some(error);
            }
            self.address_focus_requested = false;
            self.address_edited = false;
        }
        let full_bounds = ui.max_rect();
        let (dock_errors, show_retry_browser) = if show_dock_error_footer {
            self.visible_browser_error_messages()
        } else {
            (Vec::new(), false)
        };
        let dock_error_text = dock_errors
            .iter()
            .map(BrowserErrorMessage::display_text)
            .collect::<Vec<_>>();
        let footer_height = if show_dock_error_footer {
            navigator_error_feedback::footer_height(
                full_bounds.width(),
                &dock_error_text,
                show_retry_browser,
            )
        } else {
            0.0
        };
        let bounds = egui::Rect::from_min_max(
            full_bounds.min,
            egui::pos2(
                full_bounds.right(),
                (full_bounds.bottom() - footer_height).max(full_bounds.top()),
            ),
        );
        let _screen_response = ui.allocate_response(full_bounds.size(), egui::Sense::hover());

        let pages = self.flow_browser.pages().to_vec();
        let active_page_id = self.flow_browser.active_page_id();
        self.sync_address_from_active_page(&pages, active_page_id);
        let tabs_locked = self.flow_browser.tab_actions_locked();
        let sessions = self.flow_browser.sessions().to_vec();
        let active_session_id = self.flow_browser.active_session_id().map(str::to_owned);
        let catalog_needs_retry = self.flow_browser.browser_sessions_need_retry();
        let catalog_busy = self.flow_browser.browser_sessions_busy();
        let browser_workspace_rail_collapsed = self.browser_workspace_rail_collapsed;
        let (main_rect, actions) = if show_dock_error_footer {
            self.browser_tab_rail.show_navigator_dock(
                ui,
                bounds,
                &pages,
                active_page_id,
                &sessions,
                active_session_id.as_deref(),
                catalog_needs_retry,
                catalog_busy,
                tabs_locked,
            )
        } else {
            self.browser_tab_rail.show_navigator(
                ui,
                bounds,
                &pages,
                active_page_id,
                &sessions,
                active_session_id.as_deref(),
                catalog_needs_retry,
                catalog_busy,
                tabs_locked,
                active_surface,
                browser_workspace_rail_collapsed,
            )
        };
        let selected_surface = actions.select_surface;
        if actions.toggle_workspace_rail {
            self.toggle_browser_workspace_rail();
        }
        self.apply_browser_tab_actions(actions, &pages, active_page_id, ui.ctx());
        if let Some(result) = self.flow_browser.take_catalog_action_result() {
            match result {
                Ok(result) => {
                    self.browser_tab_rail.finish_session_edit();
                    if result.kind == "create" {
                        if let Err(error) =
                            self.flow_browser.switch_browser_session(&result.session_id)
                        {
                            self.last_error = Some(error);
                        }
                    }
                }
                Err(error) => self.last_error = Some(error),
            }
        }

        let stacked_toolbar = main_rect.width() - 40.0 < BROWSER_FLOW_TOOLBAR_STACK_BREAKPOINT;
        let header_height = if stacked_toolbar {
            BROWSER_FLOW_TOOLBAR_STACKED_HEIGHT
        } else {
            BROWSER_FLOW_TOOLBAR_SINGLE_ROW_HEIGHT
        };
        let header_rect = egui::Rect::from_min_max(
            main_rect.left_top(),
            egui::pos2(
                main_rect.right(),
                (main_rect.top() + header_height).min(main_rect.bottom()),
            ),
        );
        let body_rect = egui::Rect::from_min_max(
            egui::pos2(main_rect.left(), header_rect.bottom()),
            main_rect.right_bottom(),
        );
        let painter = ui.painter_at(main_rect);
        painter.rect_filled(main_rect, egui::CornerRadius::ZERO, NAVIGATOR_STONE);
        ui.painter_at(header_rect).rect_filled(
            header_rect,
            egui::CornerRadius::ZERO,
            NAVIGATOR_PLUM,
        );

        let mut header = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header_rect.shrink2(egui::vec2(20.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        header.set_clip_rect(header_rect);
        header.spacing_mut().item_spacing = egui::Vec2::ZERO;
        configure_navigator_toolbar_visuals(&mut header);
        let return_to_previous = self.navigator_toolbar_ui(
            &mut header,
            navigation_enabled,
            flow_context_enabled,
            show_return_to_previous,
            stacked_toolbar,
        );

        let mut transient = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body_rect.shrink2(egui::vec2(12.0, 0.0)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        transient.set_clip_rect(body_rect);
        let mut has_transient_content = self.browser_bookmark_status_ui(&mut transient, true);
        if self.flow_mode {
            has_transient_content |= self
                .flow_browser
                .browser_panel_status_ui(&mut transient, true);
        } else {
            if !self.browser.status.trim().is_empty() {
                transient.small(&self.browser.status);
                has_transient_content = true;
            }
            if self.browser.automation_suspended {
                transient.colored_label(
                    crate::ui_theme::warning(&transient),
                    "Navigation de page détectée; le contrôle automatisé est suspendu.",
                );
                has_transient_content = true;
            }
        }
        if !native_navigation {
            transient.add_space(4.0);
            transient.horizontal_wrapped(|row| {
                row.add_enabled_ui(!self.flow_mode || navigation_enabled, |row| {
                    self.browser_navigation_ui(row, host, true)
                });
            });
            has_transient_content = true;
        }
        let transient_bottom = if has_transient_content {
            transient.min_rect().bottom().max(body_rect.top())
        } else {
            body_rect.top()
        };
        let frame_top = transient_bottom.max(body_rect.top()).min(bounds.bottom());
        let frame_rect = egui::Rect::from_min_max(
            egui::pos2(main_rect.left(), frame_top),
            egui::pos2(main_rect.right(), bounds.bottom()),
        );
        let frame_painter = ui.painter_at(frame_rect);
        if self.flow_mode {
            self.flow_browser.browser_presentation_ui(ui, frame_rect);
        } else {
            frame_painter.rect_filled(frame_rect, egui::CornerRadius::ZERO, egui::Color32::WHITE);
        }
        let browser_rect = frame_rect;
        if !self.flow_mode && !self.flow_browser.has_page_view() {
            browser_empty_state_ui(ui, browser_rect);
        }
        let browser_rect = if let Some(dock) = reserve_resize_grip {
            let inset = ui.style().interaction.resize_grab_radius_side + 2.0;
            reserve_browser_resize_grip(browser_rect, dock, inset)
        } else {
            browser_rect
        };
        if footer_height > 0.0 {
            let footer_rect = egui::Rect::from_min_max(
                egui::pos2(full_bounds.left(), bounds.bottom()),
                full_bounds.right_bottom(),
            );
            let (dismiss, retry) = navigator_error_feedback::show(
                ui,
                footer_rect,
                &dock_error_text,
                show_retry_browser,
            );
            if dismiss {
                self.dismiss_browser_errors(&dock_errors);
            }
            if retry {
                self.retry_browser_after_feedback();
            }
        }
        (Some(browser_rect), return_to_previous, selected_surface)
    }

    #[cfg(windows)]
    fn navigator_toolbar_ui(
        &mut self,
        ui: &mut egui::Ui,
        navigation_enabled: bool,
        flow_context_enabled: bool,
        show_return_to_previous: bool,
        stacked_toolbar: bool,
    ) -> bool {
        let draw_flow_pill = |pill: &mut egui::Ui| {
            let (flow_rect, _) =
                pill.allocate_exact_size(egui::vec2(66.0, 32.0), egui::Sense::hover());
            pill.painter()
                .rect_filled(flow_rect, egui::CornerRadius::same(8), NAVIGATOR_PLUM_PILL);
            pill.painter().rect_stroke(
                flow_rect,
                egui::CornerRadius::same(8),
                egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE),
                egui::StrokeKind::Inside,
            );
            pill.painter().circle_filled(
                egui::pos2(flow_rect.left() + 14.0, flow_rect.center().y),
                4.0,
                egui::Color32::from_rgb(99, 196, 141),
            );
            pill.painter().text(
                egui::pos2(flow_rect.left() + 25.0, flow_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "FLOW",
                egui::FontId::proportional(9.0),
                egui::Color32::from_rgb(247, 242, 248),
            );
        };

        if stacked_toolbar {
            ui.vertical(|header| {
                header.add_space(8.0);
                header.horizontal(|row| {
                    draw_flow_pill(row);
                    row.add_space(24.0);
                    let target_width = row.available_width().min(280.0);
                    self.navigator_toolbar_project_target_ui(row, target_width);
                });
                header.add_space(4.0);
                let actions_width = header.available_width();
                header
                    .allocate_ui_with_layout(
                        egui::vec2(actions_width, 32.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |actions| {
                            self.navigator_toolbar_actions_ui(
                                actions,
                                navigation_enabled,
                                flow_context_enabled,
                                show_return_to_previous,
                            )
                        },
                    )
                    .inner
            })
            .inner
        } else {
            ui.horizontal(|row| {
                draw_flow_pill(row);
                row.add_space(24.0);
                let target_width = (row.available_width()
                    - BROWSER_FLOW_TOOLBAR_ACTIONS_WIDTH
                    - BROWSER_FLOW_TOOLBAR_ACTIONS_GAP)
                    .clamp(160.0, 280.0);
                self.navigator_toolbar_project_target_ui(row, target_width);
                row.add_space(BROWSER_FLOW_TOOLBAR_ACTIONS_GAP);
                row.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |actions| {
                        self.navigator_toolbar_actions_ui(
                            actions,
                            navigation_enabled,
                            flow_context_enabled,
                            show_return_to_previous,
                        )
                    },
                )
                .inner
            })
            .inner
        }
    }

    #[cfg(windows)]
    fn navigator_toolbar_project_target_ui(&mut self, ui: &mut egui::Ui, target_width: f32) {
        ui.allocate_ui_with_layout(
            egui::vec2(target_width, 42.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |target| {
                target.set_clip_rect(target.max_rect());
                target.visuals_mut().override_text_color =
                    Some(egui::Color32::from_rgb(247, 242, 248));
                self.flow_browser.browser_screen_project_target_ui(target);
            },
        );
    }

    #[cfg(windows)]
    fn navigator_toolbar_actions_ui(
        &mut self,
        actions: &mut egui::Ui,
        navigation_enabled: bool,
        flow_context_enabled: bool,
        show_return_to_previous: bool,
    ) -> bool {
        let mut return_to_previous = false;
        let dock_overlay_open =
            !show_return_to_previous && self.browser_tab_rail.dock_overlay_is_open();
        if show_return_to_previous {
            let return_button = actions.add(
                egui::Button::new("")
                    .min_size(egui::vec2(32.0, 32.0))
                    .fill(NAVIGATOR_PLUM)
                    .stroke(egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE))
                    .corner_radius(egui::CornerRadius::same(7)),
            );
            crate::shell_icons::paint(
                actions.painter(),
                return_button.rect.shrink(8.0),
                crate::shell_icons::Icon::Back,
                egui::Color32::from_rgb(245, 237, 247),
            );
            return_to_previous = return_button
                .on_hover_text("Revenir à l’écran précédent")
                .clicked();
            actions.add_space(12.0);
        } else {
            let sessions_and_tabs = crate::shell_icons::toolbar_icon_button(
                actions,
                crate::shell_icons::Icon::Navigation,
                true,
                "Sessions et onglets",
                if dock_overlay_open {
                    "Fermer les sessions et onglets"
                } else {
                    "Afficher les sessions et onglets"
                },
                egui::vec2(32.0, 32.0),
                if dock_overlay_open {
                    egui::Color32::WHITE
                } else {
                    NAVIGATOR_PLUM
                },
                egui::Stroke::new(
                    1.0,
                    if dock_overlay_open {
                        egui::Color32::from_rgb(229, 223, 231)
                    } else {
                        NAVIGATOR_PLUM_EDGE
                    },
                ),
                if dock_overlay_open {
                    NAVIGATOR_PLUM
                } else {
                    egui::Color32::from_rgb(245, 237, 247)
                },
            );
            if sessions_and_tabs.clicked() {
                self.browser_tab_rail.toggle_dock_overlay();
            }
            actions.add_space(12.0);
        }
        let favorites = crate::shell_icons::toolbar_icon_button(
            actions,
            crate::shell_icons::Icon::Bookmark,
            navigation_enabled,
            "Favoris",
            "Ouvrir les favoris gérés par le navigateur",
            egui::vec2(32.0, 32.0),
            egui::Color32::WHITE,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(229, 223, 231)),
            if navigation_enabled {
                NAVIGATOR_PLUM
            } else {
                NAVIGATOR_MUTED
            },
        );
        if favorites.clicked() {
            self.open_native_bookmark_manager();
        }
        actions.add_space(12.0);
        actions.spacing_mut().item_spacing.x = 12.0;
        actions.add_enabled_ui(flow_context_enabled, |actions| {
            self.flow_browser
                .browser_screen_media_toolbar_rtl_ui(actions)
        });
        return_to_previous
    }

    fn compact_browser_ui_impl(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut EmbeddedWebViewHost,
        reserve_resize_grip: Option<crate::layout::DockPosition>,
        move_errors_to_footer: bool,
        show_return_to_previous: bool,
    ) -> (Option<egui::Rect>, bool) {
        #[cfg(windows)]
        if !move_errors_to_footer && !show_return_to_previous {
            return (
                self.navigator_browser_dock_ui(ui, host, reserve_resize_grip),
                false,
            );
        }
        #[cfg(windows)]
        self.ensure_browser_home_on_entry();
        let navigation_enabled = self.navigation_controls_enabled();
        #[cfg(windows)]
        let native_navigation = self.flow_mode && self.flow_browser.native_navigation_ready();
        #[cfg(not(windows))]
        let native_navigation = false;
        #[cfg(windows)]
        let inline_flow_context =
            self.flow_mode && ui.available_width() >= BROWSER_FLOW_CONTEXT_INLINE_WIDTH;
        #[cfg(not(windows))]
        let inline_flow_context = false;
        #[cfg(windows)]
        let flow_context_enabled = self.flow_mode && (!native_navigation || navigation_enabled);
        #[cfg(not(windows))]
        let flow_context_enabled = true;
        let return_to_previous = self.browser_panel_header_ui(
            ui,
            inline_flow_context,
            flow_context_enabled,
            move_errors_to_footer,
            show_return_to_previous,
        );
        #[cfg(windows)]
        if !native_navigation {
            ui.add_enabled_ui(!self.flow_mode || navigation_enabled, |ui| {
                ui.horizontal_wrapped(|ui| self.browser_navigation_ui(ui, host, true));
            });
        }
        if native_navigation {
            #[cfg(windows)]
            {
                if self.address_focus_requested && !self.pending_address_new_page {
                    if let Err(error) = self.flow_browser.focus_native_address() {
                        self.last_error = Some(error);
                    }
                    self.address_focus_requested = false;
                    self.address_edited = false;
                }
            }
        }
        self.browser_bookmark_status_ui(ui, move_errors_to_footer);
        #[cfg(windows)]
        if self.flow_mode {
            if !inline_flow_context {
                if native_navigation {
                    ui.add_enabled_ui(navigation_enabled, |ui| {
                        self.flow_browser
                            .browser_panel_controls_ui(ui, !move_errors_to_footer)
                    });
                } else {
                    self.flow_browser
                        .browser_panel_controls_ui(ui, !move_errors_to_footer);
                }
            }
            self.flow_browser
                .browser_panel_status_ui(ui, move_errors_to_footer);
        } else if !move_errors_to_footer {
            ui.small(&self.browser.status);
            if self.browser.automation_suspended {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Navigation de page détectée; le contrôle automatisé est suspendu.",
                );
            }
        }
        if !move_errors_to_footer && let Some(error) = self.last_error.as_deref() {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        ui.add_space(6.0);

        let available = ui.available_size_before_wrap().max(egui::Vec2::ZERO);
        let response = ui.allocate_response(available, egui::Sense::hover());
        #[cfg(windows)]
        let viewport_rect = {
            let pages = self.flow_browser.pages().to_vec();
            let active_page_id = self.flow_browser.active_page_id();
            self.sync_address_from_active_page(&pages, active_page_id);
            let tabs_locked = self.flow_browser.tab_actions_locked();
            let sessions = self.flow_browser.sessions().to_vec();
            let active_session_id = self.flow_browser.active_session_id().map(str::to_owned);
            let catalog_needs_retry = self.flow_browser.browser_sessions_need_retry();
            let catalog_busy = self.flow_browser.browser_sessions_busy();
            let (rail_viewport_rect, actions) = self.browser_tab_rail.show(
                ui,
                response.rect,
                &pages,
                active_page_id,
                &sessions,
                active_session_id.as_deref(),
                catalog_needs_retry,
                catalog_busy,
                tabs_locked,
            );
            self.apply_browser_tab_actions(actions, &pages, active_page_id, ui.ctx());
            if let Some(result) = self.flow_browser.take_catalog_action_result() {
                match result {
                    Ok(result) => {
                        self.browser_tab_rail.finish_session_edit();
                        if result.kind == "create" {
                            if let Err(error) =
                                self.flow_browser.switch_browser_session(&result.session_id)
                            {
                                self.last_error = Some(error);
                            }
                        }
                    }
                    Err(error) => self.last_error = Some(error),
                }
            }
            let painter = ui.painter_at(rail_viewport_rect);
            painter.rect_filled(rail_viewport_rect, 0.0, ui.visuals().faint_bg_color);
            painter.rect_stroke(
                rail_viewport_rect,
                0.0,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );
            if !self.flow_browser.has_page_view() {
                browser_empty_state_ui(ui, rail_viewport_rect);
            }
            rail_viewport_rect
        };
        #[cfg(not(windows))]
        let viewport_rect = {
            let (_, _, viewport_rect) = browser_tabs_layout(response.rect);
            let painter = ui.painter_at(viewport_rect);
            painter.rect_filled(viewport_rect, 0.0, ui.visuals().faint_bg_color);
            painter.rect_stroke(
                viewport_rect,
                0.0,
                ui.visuals().widgets.noninteractive.bg_stroke,
                egui::StrokeKind::Inside,
            );
            painter.text(
                viewport_rect.center(),
                egui::Align2::CENTER_CENTER,
                "La vue WebView2 est disponible dans la cible Windows.",
                egui::FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
            viewport_rect
        };
        #[cfg(windows)]
        {
            // The CEF child HWND receives native pointer input above egui.
            // Keep the SidePanel's drag target clear when this browser is docked.
            let mut browser_rect = viewport_rect;
            if let Some(dock) = reserve_resize_grip {
                let inset = ui.style().interaction.resize_grab_radius_side + 2.0;
                browser_rect = reserve_browser_resize_grip(browser_rect, dock, inset);
            }
            (Some(browser_rect), return_to_previous)
        }
        #[cfg(not(windows))]
        {
            (None, return_to_previous)
        }
    }

    #[cfg(windows)]
    fn apply_browser_tab_actions(
        &mut self,
        actions: browser_tab_rail::Actions,
        pages: &[flow_browser::PageInfo],
        active_page_id: Option<i32>,
        ctx: &egui::Context,
    ) {
        let close_dock_overlay = actions.cancel_session_edit
            || actions.retry_catalog
            || actions.select_session.is_some()
            || actions.create_session_name.is_some()
            || actions.rename_session.is_some()
            || actions.open_page_in_session.is_some()
            || actions.create_page
            || actions.activate_page.is_some()
            || actions.close_page.is_some();
        if actions.retry_catalog {
            self.flow_browser.retry_browser_sessions_catalog();
        }
        if actions.select_session.is_some()
            || actions.create_session_name.is_some()
            || actions.rename_session.is_some()
            || actions.open_page_in_session.is_some()
        {
            self.flow_mode = true;
        }
        if let Some(session_id) = actions.select_session {
            if let Err(error) = self.flow_browser.switch_browser_session(&session_id) {
                self.last_error = Some(error);
            }
        }
        if let Some(name) = actions.create_session_name {
            if let Err(error) = self.flow_browser.create_browser_session(&name, ctx) {
                self.last_error = Some(error);
            }
        }
        if let Some((session_id, name)) = actions.rename_session {
            if let Err(error) = self
                .flow_browser
                .rename_browser_session(&session_id, &name, ctx)
            {
                self.last_error = Some(error);
            }
        }
        if let Some((url, session_id)) = actions.open_page_in_session {
            if let Err(error) = self.flow_browser.open_page_in_session(&url, &session_id) {
                self.last_error = Some(error);
            }
        }
        if actions.create_page {
            self.flow_mode = true;
            self.address.clear();
            self.address_edited = false;
            self.address_focus_requested = true;
            self.address_page_id = active_page_id;
            self.pending_address_new_page = true;
            self.pending_address_page_selection = None;
            self.pending_address_navigation = None;
            if let Err(error) = self.flow_browser.new_page() {
                self.pending_address_new_page = false;
                self.last_error = Some(error);
            }
        }
        if let Some(page_id) = actions.activate_page {
            self.flow_mode = true;
            if let Some(page) = pages.iter().find(|page| page.id == page_id) {
                self.address = if page.url == "about:blank" {
                    String::new()
                } else {
                    page.url.clone()
                };
                self.address_edited = false;
            }
            // A restarted CEF process assigns new IDs. Only wait for this ID
            // when switching an existing live view, not when reopening its URL.
            self.pending_address_page_selection =
                self.flow_browser.has_page_view().then_some(page_id);
            self.pending_address_new_page = false;
            self.pending_address_navigation = None;
            self.last_error = self.flow_browser.activate_page(page_id).err();
            if self.last_error.is_some() {
                self.pending_address_page_selection = None;
            }
        }
        if let Some(page_id) = actions.close_page {
            self.flow_mode = true;
            if active_page_id == Some(page_id) {
                self.address_edited = false;
            }
            if let Err(error) = self.flow_browser.close_page(page_id) {
                self.last_error = Some(error);
            }
        }
        if close_dock_overlay {
            self.browser_tab_rail.close_dock_overlay();
        }
    }

    fn search_panel(&mut self, ui: &mut egui::Ui, project_id: &str, horizontal_band: bool) {
        if horizontal_band && self.selected_provider == "meta-ai" {
            let mut selected_provider = self.selected_provider.clone();
            ui.columns(3, |columns| {
                columns[0].vertical(|intro| {
                    intro.heading("Recherche de médias");
                    intro.label(
                        "Trouve des vidéos ou des images avec le fournisseur sélectionné.",
                    );
                });
                columns[1].vertical(|provider_ui| {
                    provider_ui.label("Fournisseur d’agent");
                    egui::ComboBox::from_id_salt("sites-agent-provider")
                        .selected_text(
                            provider(&selected_provider)
                                .map(|item| item.title)
                                .unwrap_or("Choisir"),
                        )
                        .show_ui(provider_ui, |ui| {
                            for item in PROVIDERS {
                                ui.selectable_value(
                                    &mut selected_provider,
                                    item.id.to_owned(),
                                    item.title,
                                );
                            }
                        });
                    provider_ui.small(
                        "La navigation et la gestion des favoris sont dans le panneau droit, onglet Navigateur.",
                    );
                });
                columns[2].label(
                    "Connecte-toi dans le Navigateur du panneau droit. L’envoi de prompts et la récupération des originaux restent désactivés jusqu’à la validation du parcours connecté.",
                );
            });
            if selected_provider != self.selected_provider {
                self.selected_provider = selected_provider;
                self.api_key_input.clear();
            }
            if let Some(error) = &self.last_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(error) = &self.database_error_message {
                if self.last_error.as_deref() != Some(error.as_str()) {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            }
            if let Some(notice) = &self.last_notice {
                ui.small(notice);
            }
            ui.separator();
            return;
        }

        ui.heading("Recherche de médias");
        ui.label("Trouve des vidéos ou des images avec le fournisseur sélectionné.");
        let mut selected_provider = self.selected_provider.clone();
        ui.horizontal(|ui| {
            ui.label("Fournisseur d’agent");
            egui::ComboBox::from_id_salt("sites-agent-provider")
                .selected_text(
                    provider(&selected_provider)
                        .map(|item| item.title)
                        .unwrap_or("Choisir"),
                )
                .show_ui(ui, |ui| {
                    for item in PROVIDERS {
                        ui.selectable_value(&mut selected_provider, item.id.to_owned(), item.title);
                    }
                });
        });
        if selected_provider != self.selected_provider {
            self.selected_provider = selected_provider;
            self.api_key_input.clear();
        }
        ui.small("La navigation et la gestion des favoris sont dans le panneau droit, onglet Navigateur.");
        match self.selected_provider.as_str() {
            "pexels" | "pixabay" => {
                let key_status = api_key_saved(&self.selected_provider)
                    .map(|saved| {
                        if saved {
                            "clé enregistrée dans Windows"
                        } else {
                            "clé API absente"
                        }
                    })
                    .unwrap_or("Gestionnaire Windows indisponible");
                ui.small(key_status);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.api_key_input).password(true).hint_text("clé API").desired_width((ui.available_width() - 100.0).max(80.0)));
                    if ui.button("Enregistrer").clicked() {
                        match save_api_key(&self.selected_provider, &self.api_key_input) {
                            Ok(()) => { self.api_key_input.clear(); self.last_notice = Some("Clé stockée dans le Gestionnaire d’informations d’identification Windows.".to_owned()); self.last_error = None; }
                            Err(error) => self.last_error = Some(error),
                        }
                    }
                });
                if ui.small_button("Supprimer la clé enregistrée").clicked() {
                    match delete_api_key(&self.selected_provider) {
                        Ok(()) => {
                            self.last_notice =
                                Some("Clé API supprimée du Gestionnaire Windows.".to_owned())
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
                ui.separator();
                ui.label("Recherche média par API officielle");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("sites-media-type")
                        .selected_text(if self.search_media_type == "photos" {
                            "Images"
                        } else {
                            "Vidéos"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.search_media_type,
                                "videos".to_owned(),
                                "Vidéos",
                            );
                            ui.selectable_value(
                                &mut self.search_media_type,
                                "photos".to_owned(),
                                "Images",
                            );
                        });
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.search_query)
                        .hint_text("termes de recherche")
                        .desired_width(ui.available_width()),
                );
                if ui
                    .add_enabled(
                        !project_id.is_empty() && !self.search_query.trim().is_empty(),
                        egui::Button::new("Rechercher via l’API"),
                    )
                    .clicked()
                {
                    let request = SiteRequest {
                        schema_version: 1,
                        request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
                        project_id: project_id.to_owned(),
                        provider: self.selected_provider.clone(),
                        action: "media.search".to_owned(),
                        params: json!({"media_type":self.search_media_type,"query":self.search_query,"per_page":20}),
                    };
                    match submit_request(request) {
                        Ok(result) if result["cache_hit"] == true => {
                            self.last_notice = Some(format!(
                                "Résultats récents réutilisés ({}) sans nouvel appel API.",
                                result["cached_from_request_id"].as_str().unwrap_or("cache")
                            ));
                            self.last_error = None;
                        }
                        Ok(_) => {
                            self.last_notice = Some(
                                "Recherche mise en file; le scheduler partagé la lancera."
                                    .to_owned(),
                            );
                            self.last_error = None;
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
            }
            "meta-ai" => {
                ui.label("Connecte-toi dans le Navigateur du panneau droit. L’envoi de prompts et la récupération des originaux restent désactivés jusqu’à la validation du parcours connecté.");
            }
            "google-flow" => {
                ui.label("Ouvre le favori Google Flow dans le Navigateur du panneau droit. La génération par agent reste désactivée jusqu’à validation du projet, du quota gratuit et du téléchargement MP4.");
            }
            "google-vids" => {
                ui.label("Connecte-toi à Google Vids dans le Navigateur du panneau droit. La préparation et l’export par l’agent restent à valider avant activation.");
            }
            _ => {}
        }
        if let Some(error) = &self.last_error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(error) = &self.database_error_message {
            if self.last_error.as_deref() != Some(error.as_str()) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        }
        if let Some(notice) = &self.last_notice {
            ui.small(notice);
        }
        ui.separator();
    }

    fn tasks_panel(&mut self, ui: &mut egui::Ui, project_id: &str) {
        ui.horizontal(|ui| {
            ui.label("Tâches");
            if self.worker.is_some() {
                ui.spinner();
            }
        });
        let visible_jobs = if self.jobs_project_id == project_id {
            self.jobs.clone()
        } else {
            Vec::new()
        };
        egui::ScrollArea::vertical().id_salt("sites-recent-jobs").auto_shrink([false, false]).show(ui, |ui| {
            if visible_jobs.is_empty() { ui.small("Aucune tâche pour ce projet."); }
            for job in visible_jobs {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(format!("{} · {}", job.provider, job.action));
                    ui.label(format!("{} · {}", job.status, job.request_id));
                    ui.small(&job.status_message);
                    ui.horizontal_wrapped(|ui| {
                        match job.status.as_str() {
                            "queued" | "running" => {
                                if ui.small_button("Pause").clicked() {
                                    match transition_job(&job.request_id, "pause") {
                                        Ok(_) => self.last_notice = Some("Pause demandée.".to_owned()),
                                        Err(error) => self.last_error = Some(error),
                                    }
                                }
                            }
                            "paused" | "interrupted" => { if ui.small_button("Reprendre").clicked() { match transition_job(&job.request_id, "resume") { Ok(_) => self.last_notice = Some("Reprise demandée.".to_owned()), Err(error) => self.last_error = Some(error) } } }
                            _ => {}
                        }
                        if matches!(job.status.as_str(), "queued" | "running" | "paused" | "pause_requested" | "interrupted") {
                            if ui.small_button("Annuler").clicked() { match transition_job(&job.request_id, "cancel") { Ok(_) => self.last_notice = Some("Annulation demandée.".to_owned()), Err(error) => self.last_error = Some(error) } }
                        }
                    });
                    if job.action == "media.search" && job.status == "completed" {
                        if let Some(items) = job.outputs.as_ref().and_then(|outputs| outputs.get("items")).and_then(Value::as_array) {
                            ui.small(format!("{} résultat(s)", items.len()));
                            for item in items.iter().take(6) {
                                let media_id = item.get("id").and_then(Value::as_str).unwrap_or_default();
                                let title = item.get("title").and_then(Value::as_str).unwrap_or(media_id);
                                ui.horizontal(|ui| {
                                    ui.label(title);
                                    if ui.small_button("Télécharger l’original").clicked() && !project_id.is_empty() {
                                        let download = SiteRequest {
                                            schema_version: 1,
                                            request_id: format!("desktop-{}", uuid::Uuid::new_v4().simple()),
                                            project_id: project_id.to_owned(), provider: job.provider.clone(), action: "media.download".to_owned(),
                                            params: json!({"source_request_id":job.request_id,"media_id":media_id}),
                                        };
                                        match submit_request(download) { Ok(_) => self.last_notice = Some("Téléchargement original mis en file.".to_owned()), Err(error) => self.last_error = Some(error) }
                                    }
                                });
                            }
                        }
                    }
                });
            }
        });
    }

    pub fn take_imported_project(&mut self) -> Option<String> {
        #[cfg(windows)]
        {
            return self.flow_browser.take_imported_project();
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn media_import_busy(&self) -> bool {
        #[cfg(windows)]
        {
            return self.flow_browser.import_busy();
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub fn take_project_media_request(&mut self) -> Option<(String, Option<String>)> {
        #[cfg(windows)]
        {
            return self.flow_browser.take_project_media_request();
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub fn project_destination_selected(&mut self, project_id: &str) {
        #[cfg(windows)]
        self.flow_browser.project_destination_selected(project_id);
        #[cfg(not(windows))]
        let _ = project_id;
    }

    pub fn take_project_selection_request(&mut self) -> bool {
        #[cfg(windows)]
        {
            return self.flow_browser.take_project_selection_request();
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    #[cfg(windows)]
    fn ensure_browser_home_on_entry(&mut self) {
        if self.browser_was_visible {
            return;
        }
        self.browser_was_visible = true;
        if !self.open_requested && self.flow_browser.pending_open_url().is_none() {
            self.flow_browser.request_background_start();
        }
        self.request_browser_home_if_missing();
    }

    #[cfg(windows)]
    fn should_request_initial_browser_home(&self) -> bool {
        if self.browser.was_opened
            || self.flow_browser.background_requested()
            || !self.flow_browser.pages().is_empty()
            || self.flow_browser.has_page_view()
            || self.flow_browser.has_pending_startup_contents()
            || self.pending_navigation.is_some()
        {
            return false;
        }
        true
    }

    #[cfg(windows)]
    fn request_browser_home_if_missing(&mut self) {
        if self.flow_browser.background_requested() {
            // Opening the Browser route reveals the session prepared by the
            // application loop; it must not be mistaken for a missing page and
            // replaced with another startup request.
            self.flow_mode = true;
            return;
        }
        if let Some(pending_url) = self.flow_browser.pending_open_url().map(str::to_owned) {
            self.flow_mode = true;
            if !self.open_requested {
                self.address = pending_url.clone();
                self.address_edited = false;
                self.restore_snapshot_requested = pending_url == BROWSER_HOME_URL
                    && self.flow_browser.restore_tabs_enabled();
                self.open_requested = true;
                return;
            }
        }
        if self.browser.was_opened
            || !self.flow_browser.pages().is_empty()
            || self.flow_browser.has_page_view()
            || self.pending_navigation.is_some()
        {
            return;
        }
        if self.open_requested {
            if !self.address_edited
                && (self.address.trim().is_empty() || self.address == BROWSER_HOME_URL)
                && self.flow_browser.restore_tabs_enabled()
            {
                self.restore_snapshot_requested = true;
            }
            return;
        }
        self.flow_mode = true;
        if self.address_edited && !self.address.trim().is_empty() {
            self.restore_snapshot_requested = false;
        } else {
            self.address = BROWSER_HOME_URL.to_owned();
            self.address_edited = false;
            self.restore_snapshot_requested = true;
        }
        self.open_requested = true;
    }

    #[cfg(windows)]
    pub fn sync_browser(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        visible: bool,
        rect: Option<egui::Rect>,
        primary_section_popup_open: bool,
        host: &mut EmbeddedWebViewHost,
    ) {
        let frame_nr = ctx.cumulative_frame_nr();
        let local_tools_menu = ctx.data(|data| {
            data.get_temp::<(u64, bool, egui::Rect, Option<egui::Rect>)>(egui::Id::new(
                "track-content-work-panel-add-menu-geometry",
            ))
            .filter(|(frame, _, _, _)| *frame == frame_nr)
        });
        let (local_tools_menu_open, trigger_rect, popup_rect) = local_tools_menu
            .map(|(_, open, trigger, popup)| (open, Some(trigger), popup))
            .unwrap_or((false, None, None));
        self.flow_browser
            .set_local_tools_menu_mouse_capture(visible && local_tools_menu_open);
        if visible {
            self.ensure_browser_home_on_entry();
        }
        let previous_error = self.last_error.clone();
        let restore_snapshot = self.restore_snapshot_requested
            && self.open_requested
            && self.pending_navigation.is_none();
        let request = self
            .pending_navigation
            .as_deref()
            .or_else(|| self.open_requested.then_some(self.address.as_str()));
        if let Some(request) = request {
            self.restore_snapshot_requested = false;
            let destination = flow_browser::destination(request);
            if let Some(destination) = destination {
                let previous_page = self
                    .flow_browser
                    .has_page_view()
                    .then(|| {
                        self.flow_browser
                            .active_page_id()
                            .zip(self.flow_browser.current_page().map(str::to_owned))
                    })
                    .flatten();
                self.pending_navigation = None;
                self.open_requested = false;
                self.flow_mode = true;
                self.address = destination;
                self.address_edited = false;
                self.pending_address_page_selection = None;
                self.pending_address_new_page = false;
                host.suspend(Surface::Sites);
                self.last_error = self
                    .flow_browser
                    .open(&self.address, restore_snapshot)
                    .err();
                self.pending_address_navigation = if self.last_error.is_none() {
                    previous_page
                } else {
                    None
                };
            } else {
                if let Err(error) = normalize_navigation_url(request) {
                    self.pending_navigation = None;
                    self.open_requested = false;
                    self.last_error = Some(error);
                    ctx.request_repaint();
                    return;
                }
                self.flow_mode = false;
            }
        }
        if !visible {
            self.browser_was_visible = false;
            self.browser.sync(false, None, host, false);
            if let Err(error) = self
                .flow_browser
                .sync(ctx, frame, true, false, false, None, false, None, None)
            {
                self.last_error = Some(error);
            }
            return;
        }
        let popup_open = (egui::Popup::is_any_open(ctx)
            && !primary_section_popup_open
            && !local_tools_menu_open)
            || ctx.memory(|memory| memory.top_modal_layer().is_some());
        let hide_viewport_for_overlay = self.browser_tab_rail.should_hide_viewport_for_overlay();
        if let Err(error) = self.flow_browser.sync(
            ctx,
            frame,
            true,
            self.flow_mode,
            self.flow_mode && !popup_open && !hide_viewport_for_overlay,
            rect,
            local_tools_menu_open,
            popup_rect,
            trigger_rect,
        ) {
            self.last_error = Some(error);
        }
        if self.flow_mode {
            self.browser.sync(false, None, host, false);
            if self.last_error != previous_error {
                ctx.request_repaint();
            }
            return;
        }
        if self.browser.was_opened
            && !host.has_view(Surface::Sites)
            && !self.open_requested
            && self.pending_navigation.is_none()
        {
            self.address = if self.browser.current_url.is_empty() {
                provider(&self.selected_provider)
                    .map(|entry| entry.url.to_owned())
                    .unwrap_or_default()
            } else {
                self.browser.current_url.clone()
            };
            self.address_edited = false;
            self.open_requested = true;
        }
        if let Some(url) = self.pending_navigation.take() {
            let result = if host.has_view(Surface::Sites) {
                self.browser.navigate(&url, host)
            } else if let Some(rect) = rect {
                self.browser.open(frame, &url, rect, host)
            } else {
                Err("La zone de la vue intégrée n’a pas pu être calculée.".to_owned())
            };
            match result {
                Ok(()) => {
                    self.address_edited = false;
                    self.last_error = None;
                }
                Err(error) => {
                    self.last_error = Some(error);
                }
            }
        }
        if self.open_requested {
            self.open_requested = false;
            if let Some(rect) = rect {
                let result = if host.has_view(Surface::Sites) {
                    self.browser.navigate(&self.address, host)
                } else {
                    self.browser.open(frame, &self.address, rect, host)
                };
                if let Err(error) = result {
                    self.last_error = Some(error);
                } else {
                    self.last_error = None;
                }
            } else {
                self.last_error =
                    Some("La zone de la vue intégrée n’a pas pu être calculée.".to_owned());
            }
        }
        self.browser.sync(
            !hide_viewport_for_overlay,
            rect,
            host,
            hide_viewport_for_overlay,
        );
        if !self.address_edited && !self.browser.current_url.is_empty() {
            self.address = self.browser.current_url.clone();
        }
        if self.last_error != previous_error {
            ctx.request_repaint();
        }
    }

    #[cfg(not(windows))]
    pub fn sync_browser(
        &mut self,
        _ctx: &egui::Context,
        _frame: &eframe::Frame,
        _visible: bool,
        _rect: Option<egui::Rect>,
        _primary_section_popup_open: bool,
        _host: &mut EmbeddedWebViewHost,
    ) {
    }
}

#[cfg(windows)]
fn browser_page_title(page: &flow_browser::PageInfo) -> String {
    if !page.title.trim().is_empty() {
        return page.title.clone();
    }
    if page.url == "about:blank" {
        return "Accueil".to_owned();
    }
    let Ok(url) = url::Url::parse(&page.url) else {
        return page.url.clone();
    };
    if url.scheme() == "chrome" {
        return match url.host_str().unwrap_or_default() {
            "bookmarks" => "Favoris".to_owned(),
            "newtab" => "Nouvel onglet".to_owned(),
            host if !host.is_empty() => format!("Chrome · {host}"),
            _ => "Page Chromium".to_owned(),
        };
    }
    url.host_str()
        .filter(|host| !host.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| page.url.clone())
}

#[cfg(windows)]
pub struct EmbeddedBrowser {
    context: Option<wry::WebContext>,
    event_tx: std::sync::mpsc::Sender<BrowserEvent>,
    event_rx: std::sync::mpsc::Receiver<BrowserEvent>,
    pub current_url: String,
    pub status: String,
    status_problem: Option<String>,
    pub automation_suspended: bool,
    last_programmatic_url: Option<String>,
    was_opened: bool,
}

#[cfg(windows)]
enum BrowserEvent {
    Navigated(String),
    NavigationBlocked(String),
    Popup(String),
    DownloadStarted(String),
    DownloadBlocked(String),
    Download(String, Option<String>, bool),
}

#[cfg(windows)]
impl Default for EmbeddedBrowser {
    fn default() -> Self {
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        Self {
            context: None,
            event_tx,
            event_rx,
            current_url: String::new(),
            status: "WebView2 n’est pas encore initialisé.".to_owned(),
            status_problem: None,
            automation_suspended: false,
            last_programmatic_url: None,
            was_opened: false,
        }
    }
}

#[cfg(windows)]
impl EmbeddedBrowser {
    fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
        self.status_problem = None;
    }

    fn set_problem_status(&mut self, status: impl Into<String>) {
        let status = status.into();
        self.status = status.clone();
        self.status_problem = Some(status);
    }

    pub fn navigate(&mut self, url: &str, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let parsed = normalize_navigation_url(url)?;
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Ouvre d’abord un site dans la vue intégrée.".to_owned())?;
        view.load_url(parsed.as_str())
            .map_err(|error| format!("Navigation intégrée refusée par WebView2 : {error}"))?;
        self.last_programmatic_url = Some(parsed.to_string());
        self.set_status(format!(
            "Navigation vers {} demandée.",
            parsed.host_str().unwrap_or("site")
        ));
        Ok(())
    }

    pub fn open(
        &mut self,
        frame: &eframe::Frame,
        initial_url: &str,
        rect: egui::Rect,
        host: &mut EmbeddedWebViewHost,
    ) -> Result<(), String> {
        let runtime_version = check_webview_runtime()?;
        let initial_url = normalize_navigation_url(initial_url)?;
        let local_app_data = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR) : le profil WebView2 local ne peut pas être créé.".to_owned()
            })?;
        let profile = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("sites-profile");
        let profile_label = profile.display().to_string();
        fs::create_dir_all(&profile).map_err(|error| {
            format!(
                "Impossible de créer le profil WebView2 {} : {error}",
                profile.display()
            )
        })?;
        let mut context = self
            .context
            .take()
            .unwrap_or_else(|| wry::WebContext::new(Some(profile)));
        let nav_tx = self.event_tx.clone();
        let blocked_tx = self.event_tx.clone();
        let popup_tx = self.event_tx.clone();
        let download_started_tx = self.event_tx.clone();
        let download_completed_tx = self.event_tx.clone();
        let downloads = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("site-downloads");
        fs::create_dir_all(&downloads).map_err(|error| {
            format!("Dossier temporaire de téléchargement WebView2 indisponible : {error}")
        })?;
        let builder = wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_additional_browser_args(crate::browser_cdp::WEBVIEW2_BROWSER_ARGUMENTS)
            .with_url(initial_url.as_str())
            .with_bounds(crate::webview_host::browser_bounds(rect))
            .with_focused(true)
            .with_navigation_handler(move |target| {
                if normalize_navigation_url(&target).is_ok() {
                    true
                } else {
                    let _ =
                        blocked_tx.send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                    false
                }
            })
            .with_on_page_load_handler(move |_event, target| {
                let _ = nav_tx.send(BrowserEvent::Navigated(target));
            })
            .with_new_window_req_handler(move |target, _features| {
                if normalize_navigation_url(&target).is_ok() {
                    let _ = popup_tx.send(BrowserEvent::Popup(safe_url_label(&target)));
                } else {
                    let _ = popup_tx.send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                }
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(move |target, suggested| {
                let basename = suggested
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("download.bin");
                let extension = Path::new(basename)
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(
                    extension.as_str(),
                    "jpg" | "jpeg" | "png" | "webp" | "avif" | "mp4" | "webm" | "mov"
                ) {
                    let _ = download_started_tx
                        .send(BrowserEvent::DownloadBlocked(safe_url_label(&target)));
                    return false;
                }
                let stem = Path::new(basename)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("media");
                let sanitized = safe_filename(stem, &extension);
                *suggested =
                    downloads.join(format!("{}-{sanitized}", uuid::Uuid::new_v4().simple()));
                let _ = download_started_tx
                    .send(BrowserEvent::DownloadStarted(safe_url_label(&target)));
                true
            })
            .with_download_completed_handler(move |target, path, success| {
                let _ = self_dummy_browser_event(
                    &download_completed_tx,
                    safe_url_label(&target),
                    path,
                    success,
                );
            });
        let built = builder.build_as_child(frame);
        self.context = Some(context);
        let view = built.map_err(|error| format!("WebView2 ne peut pas ouvrir la page dans le profil Sites {}. Vérifie le runtime Microsoft Edge WebView2. Détail : {error}", profile_label))?;
        host.install(Surface::Sites, view);
        self.current_url = initial_url.to_string();
        self.last_programmatic_url = Some(initial_url.to_string());
        self.was_opened = true;
        self.set_status(format!(
            "Site ouvert dans le profil privé du logiciel (WebView2 {runtime_version}). CDP access toujours activé; endpoint disponible avec `browser cdp`.",
        ));
        self.automation_suspended = false;
        Ok(())
    }

    pub fn sync(
        &mut self,
        visible: bool,
        rect: Option<egui::Rect>,
        host: &mut EmbeddedWebViewHost,
        preserve_hidden_view: bool,
    ) {
        if !visible {
            if let Some(view) = host.view(Surface::Sites) {
                match view.url() {
                    Ok(url) => self.current_url = url,
                    Err(error) => {
                        self.set_problem_status(format!(
                            "Impossible de conserver l’adresse Sites avant le changement d’écran : {error}"
                        ))
                    }
                }
                if preserve_hidden_view {
                    if let Err(error) = view.set_visible(false) {
                        self.set_problem_status(format!(
                            "Impossible de masquer la WebView Sites sous l’overlay : {error}"
                        ));
                    }
                } else {
                    host.suspend(Surface::Sites);
                    self.automation_suspended = true;
                }
            }
        } else if let Some(view) = host.view(Surface::Sites) {
            let geometry_ready = if let Some(rect) = rect {
                match view.set_bounds(crate::webview_host::browser_bounds(rect)) {
                    Ok(()) => true,
                    Err(error) => {
                        self.set_problem_status(format!(
                            "Impossible d’ajuster la taille de la WebView Sites : {error}"
                        ));
                        false
                    }
                }
            } else {
                self.set_problem_status("La géométrie de la vue Sites est indisponible; la WebView reste masquée jusqu’au prochain rendu.");
                false
            };
            if let Err(error) = view.set_visible(geometry_ready) {
                let status = if geometry_ready {
                    format!("Impossible d’afficher la WebView Sites : {error}")
                } else {
                    format!("Impossible de masquer la WebView Sites sans géométrie : {error}")
                };
                self.set_problem_status(status);
            }
            match view.url() {
                Ok(url) => self.current_url = url,
                Err(error) => self.set_problem_status(format!(
                    "Impossible de lire l’URL courante de la WebView Sites : {error}"
                )),
            }
        }
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                BrowserEvent::Navigated(url) => {
                    if self.last_programmatic_url.as_deref() == Some(url.as_str()) {
                        self.last_programmatic_url = None;
                    } else {
                        self.automation_suspended = true;
                        self.set_problem_status("Navigation détectée; CDP reste actif et garde le contrôle direct de cette page.");
                    }
                    self.current_url = url;
                }
                BrowserEvent::NavigationBlocked(url) => {
                    self.set_problem_status(blocked_navigation_message(&url));
                }
                BrowserEvent::Popup(url) => {
                    self.automation_suspended = true;
                    self.set_problem_status(format!(
                        "La page a demandé une fenêtre séparée ({url}); cette version conserve une seule vue et a bloqué la fenêtre. Termine la connexion dans le Navigateur du panneau droit si possible."
                    ));
                }
                BrowserEvent::DownloadBlocked(url) => {
                    self.set_problem_status(format!(
                        "Téléchargement bloqué depuis {url} : seuls les fichiers image et vidéo usuels sont acceptés."
                    ));
                }
                BrowserEvent::DownloadStarted(url) => {
                    self.set_status(format!("Téléchargement WebView2 démarré depuis {url}."));
                }
                BrowserEvent::Download(url, path, success) => {
                    let status = format!(
                        "Téléchargement WebView2 {} : {}{}",
                        if success { "terminé" } else { "interrompu" },
                        url,
                        path.map(|path| format!(
                            " · {}",
                            Path::new(&path)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                        ))
                        .unwrap_or_default()
                    );
                    if success {
                        self.set_status(status);
                    } else {
                        self.set_problem_status(status);
                    }
                }
            }
        }
    }

    pub fn back(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active pour revenir en arrière.".to_owned())?;
        view.go_back().map_err(|error| {
            format!("WebView2 n’a pas pu revenir à la page Sites précédente : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
    pub fn forward(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active pour avancer.".to_owned())?;
        view.go_forward().map_err(|error| {
            format!("WebView2 n’a pas pu avancer dans l’historique Sites : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
    pub fn reload(&mut self, host: &EmbeddedWebViewHost) -> Result<(), String> {
        let view = host
            .view(Surface::Sites)
            .ok_or_else(|| "Aucune WebView Sites active à recharger.".to_owned())?;
        view.reload().map_err(|error| {
            format!("WebView2 n’a pas pu recharger le fournisseur Sites : {error}")
        })?;
        self.automation_suspended = true;
        Ok(())
    }
}

#[cfg(windows)]
fn self_dummy_browser_event(
    tx: &std::sync::mpsc::Sender<BrowserEvent>,
    url: String,
    path: Option<PathBuf>,
    success: bool,
) -> Result<(), ()> {
    tx.send(BrowserEvent::Download(
        url,
        path.map(|path| path.display().to_string()),
        success,
    ))
    .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::{
        BrowserErrorMessage, BrowserErrorPersistence, BrowserErrorSource,
        IntegratedBrowserErrorSource, ProjectMediaCategory, SiteJobFailureCode, SiteRequest, SitesPollResult,
        SupervisorFailurePersist, ValidatedAction, Workspace, blocked_navigation_message,
        claim_next_job, classify_supervisor_failure_row, cleanup_after_failure,
        cleanup_partial_downloads, clear_recovered_flow_poll_error, combine_secondary_error,
        enqueue_validated, existing_request_response, get_job, hash_existing_download,
        host_allowed, normalize_navigation_url, read_search_result, recover_interrupted,
        reset_jobs_for_project_change, row_to_site_job, runtime_status, safe_media_url,
        safe_url_label, should_show_browser_retry, site_project_exists, sites_job_claim_allowed,
        sites_poll_matches_project, supervisor_failure_is_recorded, transition_job_in_database,
        media_category_for_mime, site_media_filename, validate_action, write_stream_to_staging,
    };
    use crate::storage::Database;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::io::{Cursor, Read};
    use std::sync::{Arc, Barrier};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct FailingReader;

    #[test]
    fn provider_media_names_and_categories_follow_the_hub_contract() {
        assert_eq!(media_category_for_mime("video/mp4").unwrap(), ProjectMediaCategory::Broll);
        assert_eq!(media_category_for_mime("image/jpeg; charset=binary").unwrap(), ProjectMediaCategory::Images);
        assert!(media_category_for_mime("application/octet-stream").is_err());
        assert_eq!(
            site_media_filename("pexels", "123", ProjectMediaCategory::Broll, "mp4"),
            "GLOBAL_BROLL_pexels-123_raw.mp4"
        );
        let unsafe_media_id_hash = format!("{:x}", Sha256::digest("1028:unsafe"));
        assert_eq!(
            site_media_filename("pixabay", "1028:unsafe", ProjectMediaCategory::Images, "jpg"),
            format!(
                "GLOBAL_IMG_pixabay-1028-unsafe-{}_raw.jpg",
                &unsafe_media_id_hash[..12]
            )
        );
        assert_ne!(
            site_media_filename("pixabay", "1028:unsafe", ProjectMediaCategory::Images, "jpg"),
            site_media_filename("pixabay", "1028/unsafe", ProjectMediaCategory::Images, "jpg")
        );
    }

    #[test]
    fn integrated_surface_feedback_keeps_source_and_resolution_semantics() {
        let mut sites = Workspace::default();
        let message = "Erreur de rendu vidéo.".to_owned();

        sites.push_integrated_browser_error_event(
            IntegratedBrowserErrorSource::HyperframesStudio,
            message.clone(),
        );
        assert!(!sites.push_integrated_browser_error_event(
            IntegratedBrowserErrorSource::HyperframesStudio,
            message.clone(),
        ));
        assert_eq!(
            sites
                .browser_error_messages()
                .iter()
                .filter(|candidate| candidate.message == message)
                .count(),
            1
        );

        let visible = sites.visible_browser_error_messages().0;
        assert!(
            visible
                .iter()
                .any(|entry| entry.display_text().starts_with("HyperFrames Studio"))
        );
        sites.dismiss_browser_errors(&visible);
        assert!(
            !sites
                .visible_browser_error_messages()
                .0
                .iter()
                .any(|entry| entry.source == BrowserErrorSource::HyperframesStudio)
        );

        sites.replace_integrated_browser_error_state(
            IntegratedBrowserErrorSource::HyperframesStudio,
            Vec::new(),
        );
        sites.replace_integrated_browser_error_state(
            IntegratedBrowserErrorSource::HyperframesStudio,
            [message],
        );
        assert!(
            sites
                .visible_browser_error_messages()
                .0
                .iter()
                .any(|entry| entry.source == BrowserErrorSource::HyperframesStudio)
        );
    }

    #[test]
    fn browser_retry_is_offered_only_for_visible_retryable_flow_errors() {
        let navigator_error = BrowserErrorMessage {
            source: BrowserErrorSource::Navigator,
            key: "nav-event".to_owned(),
            message: "Navigation interrompue.".to_owned(),
            persistence: BrowserErrorPersistence::Event,
        };
        let flow_error = BrowserErrorMessage {
            source: BrowserErrorSource::Flow,
            key: "flow-start".to_owned(),
            message: "Le navigateur Flow ne peut pas démarrer.".to_owned(),
            persistence: BrowserErrorPersistence::Active,
        };

        assert!(!should_show_browser_retry(
            true,
            std::slice::from_ref(&flow_error.message),
            std::slice::from_ref(&navigator_error),
        ));
        assert!(should_show_browser_retry(
            true,
            std::slice::from_ref(&flow_error.message),
            std::slice::from_ref(&flow_error),
        ));
        assert!(!should_show_browser_retry(
            false,
            std::slice::from_ref(&flow_error.message),
            std::slice::from_ref(&flow_error),
        ));
    }

    #[cfg(windows)]
    #[test]
    fn browser_entry_starts_the_session_only_when_the_screen_is_entered() {
        let mut sites = Workspace::default();
        assert!(!sites.flow_browser.background_requested());

        sites.ensure_browser_home_on_entry();

        assert!(sites.flow_browser.background_requested());
        assert_eq!(
            sites.flow_browser.lifecycle_diagnostics()["pending_open"].as_bool(),
            Some(true)
        );
        assert!(sites.flow_mode);
        assert!(!sites.open_requested);
    }

    #[test]
    fn changing_sites_project_invalidates_other_jobs_and_same_project_refresh_keeps_cache() {
        let mut jobs = vec!["project-a job"];
        let mut cached_project_id = "project-a".to_owned();

        assert!(reset_jobs_for_project_change(
            &mut jobs,
            &mut cached_project_id,
            "project-b"
        ));
        assert!(jobs.is_empty());
        assert_eq!(cached_project_id, "project-b");

        jobs.push("project-b job");
        assert!(!reset_jobs_for_project_change(
            &mut jobs,
            &mut cached_project_id,
            "project-b"
        ));
        assert_eq!(jobs, ["project-b job"]);
    }

    #[test]
    fn sites_poll_results_are_scoped_to_project_and_generation() {
        let result = SitesPollResult {
            project_id: "project-a".to_owned(),
            generation: 4,
            data: Err("fixture result".to_owned()),
        };

        assert!(sites_poll_matches_project(&result, "project-a", 4));
        assert!(!sites_poll_matches_project(&result, "project-a", 5));
        assert!(!sites_poll_matches_project(&result, "project-b", 4));
    }

    #[test]
    fn recovered_flow_poll_error_clears_only_its_own_visible_message() {
        let mut last_error = Some("Flow catalog unavailable".to_owned());
        clear_recovered_flow_poll_error(
            &mut last_error,
            Some("Flow catalog unavailable".to_owned()),
        );
        assert_eq!(last_error, None);

        let mut unrelated_error = Some("A different action failed".to_owned());
        clear_recovered_flow_poll_error(
            &mut unrelated_error,
            Some("Flow catalog unavailable".to_owned()),
        );
        assert_eq!(
            unrelated_error.as_deref(),
            Some("A different action failed")
        );
    }

    #[test]
    fn sites_does_not_claim_another_job_until_failed_status_is_persisted() {
        assert!(sites_job_claim_allowed(false, false, false));
        assert!(!sites_job_claim_allowed(true, false, false));
        assert!(!sites_job_claim_allowed(false, true, false));
        assert!(!sites_job_claim_allowed(false, true, true));
        assert!(!sites_job_claim_allowed(false, false, true));
    }

    #[test]
    fn supervisor_failure_is_confirmed_only_for_the_same_durable_failure() {
        assert!(supervisor_failure_is_recorded(
            "failed",
            "runner failed",
            "scheduler_unavailable",
            "runner failed"
        ));
        assert!(!supervisor_failure_is_recorded(
            "completed",
            "runner failed",
            "scheduler_unavailable",
            "runner failed"
        ));
        assert!(!supervisor_failure_is_recorded(
            "failed",
            "another failure",
            "scheduler_unavailable",
            "runner failed"
        ));
    }

    #[test]
    fn supervisor_zero_row_update_distinguishes_transition_missing_and_uncertain() {
        assert_eq!(
            classify_supervisor_failure_row(
                Some((
                    "failed".into(),
                    Some("runner failed".into()),
                    Some("scheduler_unavailable".into())
                )),
                "runner failed"
            ),
            Ok(SupervisorFailurePersist::AlreadyRecorded)
        );
        assert_eq!(
            classify_supervisor_failure_row(
                Some(("cancelled".into(), None, None)),
                "runner failed"
            ),
            Ok(SupervisorFailurePersist::AlreadyTransitioned(
                "cancelled".into()
            ))
        );
        assert_eq!(
            classify_supervisor_failure_row(None, "runner failed"),
            Ok(SupervisorFailurePersist::Missing)
        );
        assert!(
            classify_supervisor_failure_row(Some(("running".into(), None, None)), "runner failed")
                .is_err()
        );
    }

    impl Read for FailingReader {
        fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "injected read failure",
            ))
        }
    }

    #[test]
    fn site_job_failure_codes_preserve_known_prefixes_and_fallback() {
        let cases = [
            ("quota_exhausted: details", "quota_exhausted"),
            ("credential_invalid: details", "credential_invalid"),
            ("provider_error: details", "provider_error"),
            (
                "unavailable_adapter_not_verified: details",
                "unavailable_adapter_not_verified",
            ),
            ("download_interrupted: details", "download_interrupted"),
            ("download_failed: details", "download_failed"),
            ("an unprefixed failure", "generation_failed"),
            ("unknown_code: details", "generation_failed"),
        ];

        for (message, expected_code) in cases {
            assert_eq!(
                SiteJobFailureCode::from_error_message(message).as_str(),
                expected_code,
                "message: {message}"
            );
        }
    }

    #[test]
    fn secondary_error_details_are_appended_without_replacing_the_primary_failure() {
        assert_eq!(
            combine_secondary_error(
                "download_interrupted: réseau arrêté",
                "Nettoyage du fichier temporaire impossible.",
                "accès refusé"
            ),
            "download_interrupted: réseau arrêté Nettoyage du fichier temporaire impossible. : accès refusé"
        );

        let missing_is_already_clean = cleanup_after_failure(
            "échec primaire".to_owned(),
            "nettoyage impossible",
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "déjà supprimé",
            )),
        );
        assert_eq!(missing_is_already_clean, "échec primaire");

        let cleanup_failure = cleanup_after_failure(
            "échec primaire".to_owned(),
            "nettoyage impossible",
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "accès refusé",
            )),
        );
        assert_eq!(
            cleanup_failure,
            "échec primaire nettoyage impossible : accès refusé"
        );
    }

    #[test]
    fn failed_download_read_keeps_the_io_cause_and_removes_its_partial_file() {
        let root = test_root();
        std::fs::create_dir_all(&root).unwrap();
        let staging = root.join("media.part");

        let error = write_stream_to_staging(FailingReader, 0, &staging, |_, _| Ok(())).unwrap_err();

        assert!(error.contains("download_interrupted"));
        assert!(error.contains("injected read failure"));
        assert!(!staging.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn request(provider: &str, action: &str, params: serde_json::Value) -> SiteRequest {
        SiteRequest {
            schema_version: 1,
            request_id: "req-1".into(),
            project_id: "project-1".into(),
            provider: provider.into(),
            action: action.into(),
            params,
        }
    }

    #[test]
    fn search_requests_are_versioned_bounded_and_closed_to_unknown_fields() {
        assert!(matches!(
            validate_action(&request(
                "pexels",
                "media.search",
                json!({"media_type":"videos","query":"ocean"})
            ))
            .unwrap(),
            ValidatedAction::Search(_)
        ));
        assert!(
            validate_action(&request(
                "pexels",
                "media.search",
                json!({"media_type":"videos","query":"ocean","shell":"cmd.exe"})
            ))
            .is_err()
        );
        assert!(
            validate_action(&request(
                "pixabay",
                "media.search",
                json!({"media_type":"anything","query":"ocean"})
            ))
            .is_err()
        );
        assert!(
            validate_action(&request(
                "pixabay",
                "media.search",
                json!({"media_type":"photos","query":" "})
            ))
            .is_err()
        );
    }

    #[test]
    fn unverified_generation_requests_parse_but_remain_unavailable() {
        assert!(matches!(
            validate_action(&request(
                "meta-ai",
                "images.generate",
                json!({"prompt":"A quiet forest"})
            ))
            .unwrap(),
            ValidatedAction::Unsupported
        ));
        assert!(matches!(
            validate_action(&request(
                "google-flow",
                "videos.generate",
                json!({"prompt":"A slow camera move"})
            ))
            .unwrap(),
            ValidatedAction::Unsupported
        ));
        assert!(matches!(
            validate_action(&request(
                "google-vids",
                "videos.prepare-export",
                json!({"brief":"A short explainer"})
            ))
            .unwrap(),
            ValidatedAction::Unsupported
        ));
    }

    #[test]
    fn download_hosts_are_allowlisted_and_https_only() {
        assert!(host_allowed("pexels", "images.pexels.com"));
        assert!(!host_allowed("pexels", "evil.example"));
        assert!(safe_media_url("pixabay", "https://cdn.pixabay.com/photo/example.jpg").is_ok());
        assert!(safe_media_url("pixabay", "http://cdn.pixabay.com/photo/example.jpg").is_err());
        assert!(
            safe_media_url("pixabay", "https://cdn.pixabay.com:444/photo/example.jpg").is_err()
        );
        assert!(safe_media_url("pixabay", "https://127.0.0.1/private").is_err());
        assert_eq!(
            safe_url_label("https://cdn.pixabay.com/get?token=secret"),
            "https://cdn.pixabay.com/…"
        );
    }

    #[test]
    fn integrated_navigation_allows_web_domains_and_rejects_unsafe_schemes() {
        for url in [
            "https://www.meta.ai/",
            "https://flow.google.com/",
            "https://docs.google.com/document/d/example",
            "https://www.pexels.com/videos/",
            "https://pixabay.com/fr/",
            "https://example.com/",
            "https://accounts.google.com/",
            "http://example.org:8080/path",
            "example.net/path",
            "example.net:8080/path",
        ] {
            assert!(normalize_navigation_url(url).is_ok(), "{url}");
        }
        for url in [
            "javascript:alert(1)",
            "file:///C:/private.txt",
            "data:text/html,example",
            "ftp://example.com/file",
            "https://user:secret@example.com/",
        ] {
            assert!(normalize_navigation_url(url).is_err(), "{url}");
        }
        let diagnostic = blocked_navigation_message("https://accounts.google.com/…");
        assert!(diagnostic.contains("Navigation bloquée"));
        assert!(diagnostic.contains("HTTP et HTTPS"));
    }

    #[test]
    fn webview_runtime_probe_reports_status_without_offer_to_download() {
        let status = runtime_status();
        assert_eq!(status["schema_version"], 1);
        assert!(status["available"].is_boolean());
        assert_eq!(status["automatic_download"], false);
    }

    fn test_root() -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "track-content-sites-{stamp}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn add_project(database: &Database, project_id: &str) {
        database.connection.execute(
            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',1,1)",
            rusqlite::params![project_id, project_id],
        ).unwrap();
    }

    #[test]
    fn site_job_row_keeps_a_sql_null_as_missing_outputs() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        let job = connection
            .query_row(
                "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,NULL,0,1,NULL,NULL",
                [],
                row_to_site_job,
            )
            .unwrap();

        assert_eq!(job.outputs, None);
    }

    #[test]
    fn site_job_row_parses_valid_outputs_json() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        let job = connection
            .query_row(
                "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,?1,0,1,NULL,NULL",
                [r#"{"items":[]}"#],
                row_to_site_job,
            )
            .unwrap();

        assert_eq!(job.outputs, Some(serde_json::json!({"items": []})));
    }

    #[test]
    fn site_job_row_reports_corrupt_outputs_as_a_conversion_error() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        let error = connection
            .query_row(
                "SELECT 'job','request','project','pexels','media.search','completed','done',NULL,?1,0,1,NULL,NULL",
                ["{ invalid"],
                row_to_site_job,
            )
            .unwrap_err();

        match error {
            rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, cause) => {
                assert!(cause.to_string().contains("line 1 column"));
            }
            other => panic!("expected outputs_json conversion error, got {other}"),
        }
    }

    #[test]
    fn request_id_is_idempotent_and_cannot_be_reused_with_other_parameters() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        let request = request(
            "pexels",
            "media.search",
            json!({"media_type":"photos","query":"forest"}),
        );
        let first = enqueue_validated(&mut database, request.clone()).unwrap();
        let repeated = enqueue_validated(&mut database, request.clone()).unwrap();
        assert_eq!(first["job"]["job_id"], repeated["job"]["job_id"]);
        let submitted_again = existing_request_response(&database, &request)
            .unwrap()
            .unwrap();
        assert_eq!(submitted_again["job"]["job_id"], first["job"]["job_id"]);
        let changed = SiteRequest {
            params: json!({"media_type":"photos","query":"ocean"}),
            ..request
        };
        assert!(existing_request_response(&database, &changed).is_err());
        assert!(enqueue_validated(&mut database, changed).is_err());
        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM site_jobs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn completed_pixabay_searches_are_reused_for_24_hours_by_exact_request_scope() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        add_project(&database, "project-2");
        let original_request = request(
            "pixabay",
            "media.search",
            json!({"media_type":"videos","query":"deep forest","per_page":20,"page":1}),
        );
        enqueue_validated(&mut database, original_request.clone()).unwrap();
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        database.connection.execute(
            "UPDATE site_jobs SET status='completed',outputs_json=?1,completed_at_ms=?2,updated_at_ms=?2 WHERE request_id=?3",
            rusqlite::params![json!({"items":[]}).to_string(), completed_at_ms, original_request.request_id],
        ).unwrap();

        let repeated_request = SiteRequest {
            request_id: "req-2".into(),
            ..original_request.clone()
        };
        let reused = enqueue_validated(&mut database, repeated_request).unwrap();
        assert_eq!(reused["cache_hit"], true);
        assert_eq!(reused["requested_request_id"], "req-2");
        assert_eq!(reused["cached_from_request_id"], "req-1");
        assert_eq!(reused["job"]["request_id"], "req-1");

        let changed_query = SiteRequest {
            request_id: "req-3".into(),
            params: json!({"media_type":"videos","query":"forest at sunrise","per_page":20,"page":1}),
            ..original_request.clone()
        };
        assert_eq!(
            enqueue_validated(&mut database, changed_query).unwrap()["existing"],
            false
        );

        let other_project = SiteRequest {
            request_id: "req-4".into(),
            project_id: "project-2".into(),
            ..original_request.clone()
        };
        assert_eq!(
            enqueue_validated(&mut database, other_project).unwrap()["existing"],
            false
        );

        let expired_at_ms = completed_at_ms - super::MEDIA_SEARCH_CACHE_TTL_MS - 1;
        database
            .connection
            .execute(
                "UPDATE site_jobs SET completed_at_ms=?1 WHERE request_id='req-1'",
                [expired_at_ms],
            )
            .unwrap();
        let expired_request = SiteRequest {
            request_id: "req-5".into(),
            ..original_request
        };
        let expired = enqueue_validated(&mut database, expired_request).unwrap();
        assert_eq!(expired["existing"], false);
        assert_ne!(expired["job"]["request_id"], "req-1");

        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM site_jobs", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 4);
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn media_preflight_accepts_active_canonical_registry_projects() {
        let root = test_root();
        let database = Database::open_at(&root).unwrap();
        add_project(&database, "legacy-native-project");
        database.connection.execute(
            "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
             VALUES('00000099','canonical-registry-project','Canonical registry project','draft-99',0,'verified',?1,1)",
            ["a".repeat(64)],
        ).unwrap();
        database.connection.execute(
            "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
             VALUES('00000100','archived-registry-project','Archived registry project','draft-100',1,'verified',?1,1)",
            ["b".repeat(64)],
        ).unwrap();

        assert!(site_project_exists(&database, "legacy-native-project").unwrap());
        assert!(site_project_exists(&database, "canonical-registry-project").unwrap());
        assert!(!site_project_exists(&database, "archived-registry-project").unwrap());
        assert!(!site_project_exists(&database, "unknown-project").unwrap());

        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_queued_site_job_can_be_claimed_only_once_across_connections() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        enqueue_validated(
            &mut database,
            request(
                "pexels",
                "media.search",
                json!({"media_type":"videos","query":"river"}),
            ),
        )
        .unwrap();
        drop(database);
        let barrier = Arc::new(Barrier::new(3));
        let mut workers = Vec::new();
        for _ in 0..2 {
            let root = root.clone();
            let barrier = barrier.clone();
            workers.push(std::thread::spawn(move || {
                let mut database = Database::open_at(&root).unwrap();
                barrier.wait();
                claim_next_job(&mut database).unwrap()
            }));
        }
        barrier.wait();
        let claimed = workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .filter(Option::is_some)
            .count();
        assert_eq!(claimed, 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pause_resume_cancel_and_project_isolation_are_enforced() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        add_project(&database, "project-2");
        enqueue_validated(
            &mut database,
            request(
                "pexels",
                "media.search",
                json!({"media_type":"photos","query":"forest"}),
            ),
        )
        .unwrap();
        let paused = transition_job_in_database(&mut database, "req-1", "pause").unwrap();
        assert_eq!(paused["job"]["status"], "paused");
        let resumed = transition_job_in_database(&mut database, "req-1", "resume").unwrap();
        assert_eq!(resumed["job"]["status"], "queued");
        let cancelled = transition_job_in_database(&mut database, "req-1", "cancel").unwrap();
        assert_eq!(cancelled["job"]["status"], "cancelled");

        let outputs = json!({"items":[{"id":"44","download_url":"https://images.pexels.com/photo.jpg","source_url":"https://pexels.com/photo"}]});
        database.connection.execute(
            "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,outputs_json,created_at_ms,updated_at_ms) VALUES('source-job','source-search','project-1','pexels','media.search','{}','completed',?1,1,1)",
            [outputs.to_string()],
        ).unwrap();
        assert!(
            read_search_result(&database, "project-1", "pexels", "source-search", "44").is_ok()
        );
        assert!(
            read_search_result(&database, "project-2", "pexels", "source-search", "44").is_err()
        );
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn interrupted_safe_jobs_requeue_but_cancelled_and_uncertain_jobs_do_not_resubmit() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        enqueue_validated(
            &mut database,
            request(
                "pexels",
                "media.search",
                json!({"media_type":"photos","query":"forest"}),
            ),
        )
        .unwrap();
        let claimed = claim_next_job(&mut database).unwrap().unwrap();
        database
            .connection
            .execute(
                "UPDATE site_jobs SET status='cancel_requested',cancel_requested=1 WHERE job_id=?1",
                [&claimed.job_id],
            )
            .unwrap();
        database
            .connection
            .execute(
                "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,created_at_ms,updated_at_ms) VALUES('uncertain-job','uncertain-request','project-1','meta-ai','images.generate','{}','running',1,1)",
                [],
            )
            .unwrap();

        assert_eq!(recover_interrupted(&mut database).unwrap(), 2);
        assert_eq!(
            get_job(&database, "req-1").unwrap().unwrap().status,
            "cancelled"
        );
        let uncertain = get_job(&database, "uncertain-request").unwrap().unwrap();
        assert_eq!(uncertain.status, "interrupted");
        assert!(uncertain.submission_uncertain);
        assert!(transition_job_in_database(&mut database, "uncertain-request", "resume").is_err());
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn interrupted_partial_download_removes_the_staging_file() {
        let root = test_root();
        let staging = root.join("media.part");
        let mut checks = 0;
        let result =
            write_stream_to_staging(Cursor::new(b"partially-read"), 0, &staging, |_, _| {
                checks += 1;
                if checks > 1 {
                    Err("control_cancelled: test".to_owned())
                } else {
                    Ok(())
                }
            });
        assert!(result.is_err());
        assert!(!staging.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn recovery_reuses_a_hash_checked_final_file_and_removes_crash_partials() {
        let root = test_root();
        let completed = root.join("pexels-44.jpg");
        std::fs::write(&completed, b"verified-media").unwrap();
        let (size, sha256) = hash_existing_download(&completed).unwrap();
        assert_eq!(size, b"verified-media".len() as u64);
        assert_eq!(sha256, format!("{:x}", Sha256::digest(b"verified-media")));

        let partial = root.join(".download-crash.part");
        std::fs::write(&partial, b"partial").unwrap();
        assert_eq!(cleanup_partial_downloads(&root).unwrap(), 1);
        assert!(!partial.exists());
        assert!(completed.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn normalize_pixabay_and_pexels_extract_titles_tags_and_image_thumbnails() {
        let pixabay_videos = super::normalize_pixabay(
            &json!({"hits":[{
                "id": 48657,
                "pageURL": "https://pixabay.com/videos/id-48657/",
                "tags": "man, portrait, studio",
                "duration": 24,
                "user": "thuamvc",
                "videos": {
                    "large": {"url": "https://cdn.pixabay.com/video/large.mp4", "width": 1920, "height": 1080},
                    "small": {"url": "https://cdn.pixabay.com/video/small.mp4", "thumbnail": "https://cdn.pixabay.com/vimeo/48657_640x360.jpg"}
                }
            }]}),
            "videos",
        );
        assert_eq!(pixabay_videos.len(), 1);
        assert_eq!(pixabay_videos[0]["title"], "Man, portrait, studio");
        assert_eq!(pixabay_videos[0]["tags"], "man, portrait, studio");
        assert_eq!(
            pixabay_videos[0]["thumbnail_url"],
            "https://cdn.pixabay.com/vimeo/48657_640x360.jpg"
        );
        assert_eq!(pixabay_videos[0]["width"], 1920);

        let pixabay_picture_id_fallback = super::normalize_pixabay(
            &json!({"hits":[{
                "id": 99,
                "pageURL": "https://pixabay.com/videos/man-walking-99/",
                "picture_id": "555111",
                "duration": 10,
                "user": "author",
                "videos": {
                    "medium": {"url": "https://cdn.pixabay.com/video/medium.mp4", "width": 1280, "height": 720}
                }
            }]}),
            "videos",
        );
        assert_eq!(pixabay_picture_id_fallback[0]["title"], "Man walking");
        assert_eq!(
            pixabay_picture_id_fallback[0]["thumbnail_url"],
            "https://i.vimeocdn.com/video/555111_640x360.jpg"
        );

        let pexels_videos = super::normalize_pexels(
            &json!({"videos":[{
                "id": 3195394,
                "url": "https://www.pexels.com/video/a-man-looking-at-a-laptop-3195394/",
                "image": "https://images.pexels.com/videos/3195394/free-video-3195394.jpg",
                "duration": 15,
                "user": {"name": "PexelsCreator"},
                "video_files": [{"file_type": "video/mp4", "quality": "hd", "width": 1920, "height": 1080, "link": "https://videos.pexels.com/3195394.mp4"}]
            }]}),
            "videos",
        );
        assert_eq!(pexels_videos[0]["title"], "A man looking at a laptop");
        assert_eq!(
            pexels_videos[0]["thumbnail_url"],
            "https://images.pexels.com/videos/3195394/free-video-3195394.jpg"
        );
    }

    #[test]
    fn stale_search_cache_without_normalizer_version_is_refreshed() {
        let root = test_root();
        let mut database = Database::open_at(&root).unwrap();
        add_project(&database, "project-1");
        let original_request = request(
            "pixabay",
            "media.search",
            json!({"media_type":"videos","query":"guy","per_page":20,"page":1}),
        );
        enqueue_validated(&mut database, original_request.clone()).unwrap();
        let completed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        database.connection.execute(
            "UPDATE site_jobs SET status='completed',outputs_json=?1,completed_at_ms=?2,updated_at_ms=?2 WHERE request_id=?3",
            rusqlite::params![
                json!({"items":[{"id":"48657","title":"Vidéo Pixabay 48657"}]}).to_string(),
                completed_at_ms,
                original_request.request_id
            ],
        ).unwrap();

        let retry = SiteRequest {
            request_id: "req-refresh".into(),
            ..original_request
        };
        let result = enqueue_validated(&mut database, retry).unwrap();
        assert_eq!(result["existing"], false);
        assert_ne!(result["job"]["request_id"], "req-1");
        drop(database);
        let _ = std::fs::remove_dir_all(root);
    }
}
