//! Responsive vertical page rail for the embedded Chromium surface.
use super::flow_browser::PageInfo;
use eframe::egui;
use std::sync::Arc;

const DEFAULT_WIDTH: f32 = super::BROWSER_TABS_WIDE_LIST_WIDTH;
const MIN_WIDTH: f32 = super::BROWSER_TABS_COMPACT_RAIL_WIDTH;
const MAX_WIDTH: f32 = super::BROWSER_TABS_MAX_LIST_WIDTH;
const VIEWPORT_MIN_WIDTH: f32 = super::BROWSER_TABS_MIN_VIEWPORT_WIDTH;
const SPLITTER_WIDTH: f32 = 8.0;
const ICONS_ONLY_BREAKPOINT: f32 = 106.0;
const SUBTITLE_BREAKPOINT: f32 = 160.0;

#[derive(Default)]
pub(super) struct Actions {
    pub create_page: bool,
    pub activate_page: Option<i32>,
    pub close_page: Option<i32>,
}

pub(super) struct BrowserTabRail {
    width: f32,
    drag_start_width: Option<f32>,
}

impl Default for BrowserTabRail {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            drag_start_width: None,
        }
    }
}

impl BrowserTabRail {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        bounds: egui::Rect,
        pages: &[PageInfo],
        active_page_id: Option<i32>,
        locked: bool,
    ) -> (egui::Rect, Actions) {
        let (wide_dock, rail_rect, _) = super::browser_tabs_layout_for_width(bounds, self.width);
        let mut splitter_response = None;
        if wide_dock {
            let splitter_rect = egui::Rect::from_min_max(
                egui::pos2(rail_rect.right() - SPLITTER_WIDTH, rail_rect.top()),
                rail_rect.right_bottom(),
            );
            let response = ui
                .interact(
                    splitter_rect,
                    ui.id().with("sites-browser-tab-rail-splitter"),
                    egui::Sense::click_and_drag(),
                )
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                .on_hover_text(
                    "Redimensionner la liste · glisser ou utiliser les flèches gauche et droite",
                );

            if response.clicked() {
                response.request_focus();
            }
            if response.drag_started() {
                self.drag_start_width = Some(self.width);
            }
            if response.dragged() {
                let start = self.drag_start_width.unwrap_or(self.width);
                let drag_delta = response.total_drag_delta().unwrap_or_default().x;
                let max_width = max_width_for(bounds.width());
                self.width = (start + drag_delta).clamp(MIN_WIDTH, max_width);
            }
            if response.drag_stopped() {
                self.drag_start_width = None;
            }
            if response.has_focus() {
                let width_delta = ui.input_mut(|input| {
                    if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft) {
                        Some(-12.0)
                    } else if input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight) {
                        Some(12.0)
                    } else {
                        None
                    }
                });
                if let Some(delta) = width_delta {
                    self.width =
                        (self.width + delta).clamp(MIN_WIDTH, max_width_for(bounds.width()));
                }
            }
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Slider,
                    true,
                    "Largeur du rail des onglets",
                )
            });
            splitter_response = Some(response);
        }

        let (wide_dock, rail_rect, viewport_rect) =
            super::browser_tabs_layout_for_width(bounds, self.width);
        let show_tab_labels = wide_dock && rail_rect.width() >= ICONS_ONLY_BREAKPOINT;
        let show_subtitles = show_tab_labels && rail_rect.width() >= SUBTITLE_BREAKPOINT;
        let icons_only = !show_tab_labels;
        let visuals = ui.visuals().clone();
        let painter = ui.painter();
        painter.rect_filled(rail_rect, egui::CornerRadius::ZERO, visuals.panel_fill);
        painter.line_segment(
            [rail_rect.right_top(), rail_rect.right_bottom()],
            visuals.widgets.noninteractive.bg_stroke,
        );

        if wide_dock {
            let grip_color = splitter_response
                .as_ref()
                .filter(|response| response.hovered() || response.dragged() || response.has_focus())
                .map(|_| visuals.hyperlink_color)
                .unwrap_or_else(|| visuals.weak_text_color());
            let grip_rect = egui::Rect::from_center_size(
                egui::pos2(
                    rail_rect.right() - SPLITTER_WIDTH * 0.5,
                    rail_rect.center().y,
                ),
                egui::vec2(2.0, (rail_rect.height() * 0.16).clamp(28.0, 44.0)),
            );
            painter.rect_filled(grip_rect, egui::CornerRadius::same(1), grip_color);
        }

        let content_right = if wide_dock {
            rail_rect.right() - SPLITTER_WIDTH
        } else {
            rail_rect.right()
        };
        let content_rect = egui::Rect::from_min_max(
            egui::pos2(rail_rect.left() + 4.0, rail_rect.top() + 7.0),
            egui::pos2(
                (content_right - 4.0).max(rail_rect.left() + 4.0),
                rail_rect.bottom() - 7.0,
            ),
        );
        let mut rail = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(content_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        rail.set_clip_rect(content_rect);
        rail.spacing_mut().item_spacing = egui::vec2(0.0, 5.0);

        let mut actions = Actions::default();
        if show_tab_labels {
            rail.horizontal(|header| {
                header.label(
                    egui::RichText::new("ONGLETS")
                        .size(10.0)
                        .strong()
                        .color(header.visuals().weak_text_color()),
                );
                header.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |actions_ui| {
                        if !pages.is_empty() {
                            actions_ui.label(
                                egui::RichText::new(format!("{:02}", pages.len()))
                                    .size(10.0)
                                    .color(actions_ui.visuals().weak_text_color()),
                            );
                        }
                        actions.create_page = actions_ui
                            .add_enabled(
                                !locked,
                                egui::Button::new("+")
                                    .small()
                                    .min_size(egui::vec2(26.0, 26.0)),
                            )
                            .on_hover_text("Nouvel onglet d’accueil")
                            .clicked();
                    },
                );
            });
            rail.add_space(2.0);
            rail.separator();
            rail.add_space(3.0);

            if pages.is_empty() {
                empty_rail_state(&mut rail);
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("sites-browser-page-list")
                    .auto_shrink([false, false])
                    .show(&mut rail, |list| {
                        list.spacing_mut().item_spacing = egui::vec2(0.0, 5.0);
                        for page in pages {
                            let (activate, close) = page_row(
                                list,
                                page,
                                active_page_id == Some(page.id),
                                locked,
                                show_subtitles,
                                icons_only,
                            );
                            if activate {
                                actions.activate_page = Some(page.id);
                            }
                            if close {
                                actions.close_page = Some(page.id);
                            }
                        }
                    });
            }
        } else {
            rail.vertical_centered(|header| {
                actions.create_page = header
                    .add_enabled(
                        !locked,
                        egui::Button::new("+")
                            .small()
                            .min_size(egui::vec2(26.0, 26.0)),
                    )
                    .on_hover_text("Nouvel onglet d’accueil")
                    .clicked();
            });
            rail.add_space(2.0);
            egui::ScrollArea::vertical()
                .id_salt("sites-browser-page-rail")
                .auto_shrink([false, false])
                .show(&mut rail, |list| {
                    list.vertical_centered(|list| {
                        list.spacing_mut().item_spacing = egui::vec2(0.0, 5.0);
                        for page in pages {
                            let (activate, close) = page_row(
                                list,
                                page,
                                active_page_id == Some(page.id),
                                locked,
                                show_subtitles,
                                icons_only,
                            );
                            if activate {
                                actions.activate_page = Some(page.id);
                            }
                            if close {
                                actions.close_page = Some(page.id);
                            }
                        }
                    });
                });
        }
        (viewport_rect, actions)
    }
}

fn max_width_for(bounds_width: f32) -> f32 {
    (bounds_width - VIEWPORT_MIN_WIDTH)
        .max(MIN_WIDTH)
        .min(MAX_WIDTH)
}

fn page_row(
    ui: &mut egui::Ui,
    page: &PageInfo,
    selected: bool,
    locked: bool,
    show_subtitle: bool,
    icons_only: bool,
) -> (bool, bool) {
    let width = ui.available_width().max(0.0);
    let height = if icons_only {
        40.0
    } else if show_subtitle {
        58.0
    } else {
        46.0
    };
    let (row_rect, allocation) =
        ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let row_id = allocation.id.with(("browser-page", page.id));
    let hover = ui.interact(row_rect, row_id.with("hover"), egui::Sense::hover());
    let click_sense = if locked {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let title = super::browser_page_title(page);
    let select = ui.interact(row_rect, row_id.with("select"), click_sense);
    select.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !locked, &title));
    let select = select.on_hover_text(if locked {
        format!(
            "{}\n{}\nNavigation indisponible pendant l’import",
            title, page.url
        )
    } else {
        format!("{}\n{}\nCliquer pour activer", title, page.url)
    });
    let focused = select.has_focus();
    let visuals = ui.visuals().clone();
    let fill = if selected {
        visuals.selection.bg_fill
    } else if hover.hovered() || focused {
        visuals.widgets.hovered.bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(row_rect, egui::CornerRadius::same(8), fill);
    if focused {
        ui.painter().rect_stroke(
            row_rect.shrink(1.0),
            egui::CornerRadius::same(7),
            visuals.selection.stroke,
            egui::StrokeKind::Inside,
        );
    }

    if selected {
        let accent = egui::Rect::from_min_max(
            egui::pos2(row_rect.left() + 1.0, row_rect.top() + 10.0),
            egui::pos2(row_rect.left() + 4.0, row_rect.bottom() - 10.0),
        );
        ui.painter()
            .rect_filled(accent, egui::CornerRadius::same(2), visuals.hyperlink_color);
    }

    let icon_size = if icons_only { 21.0 } else { 24.0 };
    let icon_center = if icons_only {
        row_rect.center()
    } else {
        egui::pos2(row_rect.left() + 23.0, row_rect.center().y)
    };
    let icon_rect =
        egui::Rect::from_center_size(icon_center, egui::vec2(icon_size + 8.0, icon_size + 8.0));
    let icon_fill = if selected {
        visuals.selection.bg_fill
    } else {
        visuals.faint_bg_color
    };
    ui.painter()
        .rect_filled(icon_rect, egui::CornerRadius::same(7), icon_fill);
    crate::shell_icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(icon_center, egui::vec2(icon_size, icon_size)),
        crate::shell_icons::Icon::Sites,
        if selected {
            visuals.hyperlink_color
        } else {
            visuals.weak_text_color()
        },
    );

    if !icons_only {
        let text_left = icon_rect.right() + 8.0;
        let text_right = row_rect.right() - 29.0;
        let max_text_width = (text_right - text_left).max(8.0);
        let title_y = if show_subtitle {
            row_rect.center().y - 11.0
        } else {
            row_rect.center().y - 7.0
        };
        paint_fitted_line(
            ui,
            &title,
            egui::pos2(text_left, title_y),
            max_text_width,
            egui::FontId::proportional(12.0),
            visuals.text_color(),
        );
        if show_subtitle {
            paint_fitted_line(
                ui,
                &page_subtitle(page),
                egui::pos2(text_left, row_rect.center().y + 5.0),
                max_text_width,
                egui::FontId::proportional(10.0),
                visuals.weak_text_color(),
            );
        }
    }

    let close_visible = !locked && (selected || hover.hovered());
    let close_clicked = if close_visible {
        if icons_only {
            let close_rect = egui::Rect::from_center_size(
                egui::pos2(row_rect.right() - 8.0, row_rect.top() + 8.0),
                egui::vec2(15.0, 15.0),
            );
            let response = ui.interact(close_rect, row_id.with("close"), egui::Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Fermer la page")
            });
            let response = response.on_hover_text("Fermer cette page");
            let badge_fill = if response.hovered() || response.has_focus() {
                visuals.widgets.hovered.bg_fill
            } else {
                visuals.widgets.inactive.bg_fill
            };
            ui.painter()
                .circle_filled(close_rect.center(), 6.5, badge_fill);
            if response.has_focus() {
                ui.painter()
                    .circle_stroke(close_rect.center(), 7.0, visuals.selection.stroke);
            }
            ui.painter().text(
                close_rect.center(),
                egui::Align2::CENTER_CENTER,
                "×",
                egui::FontId::proportional(10.0),
                visuals.text_color(),
            );
            response.clicked()
        } else {
            let close_rect = egui::Rect::from_center_size(
                egui::pos2(row_rect.right() - 15.0, row_rect.center().y),
                egui::vec2(22.0, 22.0),
            );
            let response = ui.put(
                close_rect,
                egui::Button::new("×")
                    .small()
                    .corner_radius(egui::CornerRadius::same(5)),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Fermer la page")
            });
            response.on_hover_text("Fermer cette page").clicked()
        }
    } else {
        false
    };
    (select.clicked() && !close_clicked, close_clicked)
}

fn page_subtitle(page: &PageInfo) -> String {
    if page.url == "about:blank" {
        return "Accueil".to_owned();
    }
    if let Ok(url) = url::Url::parse(&page.url) {
        if url.scheme() == "chrome" {
            return "Page interne".to_owned();
        }
        if let Some(host) = url.host_str() {
            return host.to_owned();
        }
    }
    "Page web".to_owned()
}

fn paint_fitted_line(
    ui: &egui::Ui,
    text: &str,
    position: egui::Pos2,
    max_width: f32,
    font_id: egui::FontId,
    color: egui::Color32,
) {
    let galley = fitted_galley(ui, text, max_width, font_id, color);
    ui.painter().galley(position, galley, color);
}

fn fitted_galley(
    ui: &egui::Ui,
    text: &str,
    max_width: f32,
    font_id: egui::FontId,
    color: egui::Color32,
) -> Arc<egui::text::Galley> {
    let painter = ui.painter();
    let full = painter.layout_no_wrap(text.to_owned(), font_id.clone(), color);
    if full.size().x <= max_width {
        return full;
    }
    let chars: Vec<char> = text.chars().collect();
    for keep in (0..chars.len()).rev() {
        let mut candidate: String = chars[..keep].iter().collect();
        candidate.push('…');
        let galley = painter.layout_no_wrap(candidate, font_id.clone(), color);
        if galley.size().x <= max_width {
            return galley;
        }
    }
    painter.layout_no_wrap("…".to_owned(), font_id, color)
}

fn empty_rail_state(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(10),
            ui.visuals().faint_bg_color,
        );
        crate::shell_icons::paint(
            ui.painter(),
            rect.shrink(10.0),
            crate::shell_icons::Icon::Sites,
            ui.visuals().weak_text_color(),
        );
        ui.add_space(7.0);
        ui.label(
            egui::RichText::new("Ouverture en cours…")
                .size(11.0)
                .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new("Chargement de l’accueil")
                .size(10.0)
                .color(ui.visuals().weak_text_color()),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(
        ctx: &egui::Context,
        rail: &mut BrowserTabRail,
        events: Vec<egui::Event>,
    ) -> egui::Rect {
        let mut viewport = egui::Rect::NOTHING;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new())
                    .show(ctx, |ui| {
                        viewport = rail.show(ui, ui.max_rect(), &[], None, false).0;
                    });
            },
        );
        viewport
    }

    fn pointer_button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn resizing_tracks_cumulative_drag_and_keeps_width_after_release() {
        let ctx = egui::Context::default();
        let mut rail = BrowserTabRail::default();
        let initial_viewport = draw(&ctx, &mut rail, vec![]);
        let start = egui::pos2(
            initial_viewport.left() - SPLITTER_WIDTH * 0.5,
            initial_viewport.center().y,
        );

        draw(&ctx, &mut rail, vec![egui::Event::PointerMoved(start)]);
        draw(&ctx, &mut rail, vec![pointer_button(start, true)]);

        let mut dragged_viewport = initial_viewport;
        for step in 1..=4 {
            let pointer = start + egui::vec2(step as f32 * 7.0, 0.0);
            dragged_viewport = draw(&ctx, &mut rail, vec![egui::Event::PointerMoved(pointer)]);
        }

        assert!(
            (dragged_viewport.left() - initial_viewport.left() - 28.0).abs() < 0.1,
            "expected a 28-point increase, initial={initial_viewport:?}, dragged={dragged_viewport:?}"
        );

        let released = start + egui::vec2(28.0, 0.0);
        draw(&ctx, &mut rail, vec![pointer_button(released, false)]);
        let stable_viewport = draw(&ctx, &mut rail, vec![]);
        assert!(
            (stable_viewport.left() - dragged_viewport.left()).abs() < 0.1,
            "released width changed: dragged={dragged_viewport:?}, stable={stable_viewport:?}"
        );
    }
}
