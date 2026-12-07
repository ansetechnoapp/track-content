//! Responsive vertical page rail for the embedded Chromium surface.
use super::browser_sessions::BrowserSession;
use super::flow_browser::PageInfo;
use eframe::egui;
use std::sync::Arc;

const MIN_WIDTH: f32 = super::BROWSER_TABS_COMPACT_RAIL_WIDTH;
const MAX_WIDTH: f32 = super::BROWSER_TABS_MAX_LIST_WIDTH;
const DEFAULT_WIDTH: f32 = MAX_WIDTH;
const VIEWPORT_MIN_WIDTH: f32 = super::BROWSER_TABS_MIN_VIEWPORT_WIDTH;
const SPLITTER_WIDTH: f32 = 8.0;
const ICONS_ONLY_BREAKPOINT: f32 = 106.0;
const SUBTITLE_BREAKPOINT: f32 = 160.0;
const NAVIGATOR_SCREEN_WIDTH: f32 = 220.0;
const SESSION_MENU_MAX_HEIGHT: f32 = 184.0;
const SESSION_ROW_HEIGHT: f32 = 30.0;
const SESSION_RENAME_WIDTH: f32 = 58.0;

#[derive(Default)]
pub(super) struct Actions {
    pub select_surface: Option<super::BrowserSurface>,
    pub toggle_workspace_rail: bool,
    pub create_page: bool,
    pub activate_page: Option<i32>,
    pub close_page: Option<i32>,
    pub select_session: Option<String>,
    pub create_session_name: Option<String>,
    pub rename_session: Option<(String, String)>,
    pub open_page_in_session: Option<(String, String)>,
    pub retry_catalog: bool,
    pub cancel_session_edit: bool,
}

pub(super) struct BrowserTabRail {
    width: f32,
    drag_start_width: Option<f32>,
    session_menu_open: bool,
    principal_view: bool,
    name_editor: Option<(Option<String>, String)>,
    open_page_menu: Option<i32>,
    hide_viewport_for_overlay: bool,
    dock_overlay_open: bool,
}

impl Default for BrowserTabRail {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            drag_start_width: None,
            session_menu_open: false,
            principal_view: false,
            name_editor: None,
            open_page_menu: None,
            hide_viewport_for_overlay: false,
            dock_overlay_open: false,
        }
    }
}

impl BrowserTabRail {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        bounds: egui::Rect,
        pages: &[PageInfo],
        active_page_id: Option<i32>,
        sessions: &[BrowserSession],
        active_session_id: Option<&str>,
        catalog_needs_retry: bool,
        catalog_busy: bool,
        locked: bool,
    ) -> (egui::Rect, Actions) {
        if self.dock_overlay_open {
            self.close_dock_overlay();
        }
        self.show_impl(
            ui,
            bounds,
            pages,
            active_page_id,
            sessions,
            active_session_id,
            catalog_needs_retry,
            catalog_busy,
            locked,
            false,
            false,
            false,
            None,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn show_navigator(
        &mut self,
        ui: &mut egui::Ui,
        bounds: egui::Rect,
        pages: &[PageInfo],
        active_page_id: Option<i32>,
        sessions: &[BrowserSession],
        active_session_id: Option<&str>,
        catalog_needs_retry: bool,
        catalog_busy: bool,
        locked: bool,
        active_surface: super::BrowserSurface,
        workspace_rail_collapsed: bool,
    ) -> (egui::Rect, Actions) {
        if self.dock_overlay_open {
            self.close_dock_overlay();
        }
        self.show_impl(
            ui,
            bounds,
            pages,
            active_page_id,
            sessions,
            active_session_id,
            catalog_needs_retry,
            catalog_busy,
            locked,
            true,
            true,
            false,
            Some(active_surface),
            workspace_rail_collapsed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn show_navigator_dock(
        &mut self,
        ui: &mut egui::Ui,
        bounds: egui::Rect,
        pages: &[PageInfo],
        active_page_id: Option<i32>,
        sessions: &[BrowserSession],
        active_session_id: Option<&str>,
        catalog_needs_retry: bool,
        catalog_busy: bool,
        locked: bool,
    ) -> (egui::Rect, Actions) {
        if !self.dock_overlay_open {
            self.hide_viewport_for_overlay = false;
            return (bounds, Actions::default());
        }

        let ctx = ui.ctx().clone();
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.close_dock_overlay();
            return (bounds, Actions::default());
        }

        let backdrop_response =
            egui::Area::new(egui::Id::new("sites-browser-dock-overlay-backdrop"))
                .fixed_pos(bounds.min)
                .order(egui::Order::Middle)
                .constrain(false)
                .movable(false)
                .interactable(true)
                .show(&ctx, |backdrop| {
                    backdrop.set_min_size(bounds.size());
                    backdrop.set_max_size(bounds.size());
                    let (rect, response) =
                        backdrop.allocate_exact_size(bounds.size(), egui::Sense::click());
                    backdrop.painter().rect_filled(
                        rect,
                        egui::CornerRadius::ZERO,
                        egui::Color32::from_black_alpha(88),
                    );
                    response
                })
                .inner;
        if backdrop_response.clicked() {
            self.close_dock_overlay();
            return (bounds, Actions::default());
        }

        let drawer_width = bounds.width().min(NAVIGATOR_SCREEN_WIDTH);
        let mut actions = Actions::default();
        let mut close_clicked = false;
        egui::Area::new(egui::Id::new("sites-browser-dock-overlay-panel"))
            .fixed_pos(bounds.min)
            .order(egui::Order::Foreground)
            .constrain(false)
            .movable(false)
            .interactable(true)
            .show(&ctx, |panel| {
                panel.set_min_size(egui::vec2(drawer_width, bounds.height()));
                panel.set_max_size(egui::vec2(drawer_width, bounds.height()));
                let drawer_rect = egui::Rect::from_min_size(
                    bounds.min,
                    egui::vec2(drawer_width, bounds.height()),
                );
                panel.painter().rect_filled(
                    drawer_rect.translate(egui::vec2(4.0, 0.0)),
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(36),
                );
                let (_, collected_actions) = self.show_impl(
                    panel,
                    bounds,
                    pages,
                    active_page_id,
                    sessions,
                    active_session_id,
                    catalog_needs_retry,
                    catalog_busy,
                    locked,
                    true,
                    true,
                    true,
                    None,
                    false,
                );
                actions = collected_actions;

                let close_rect = egui::Rect::from_min_size(
                    egui::pos2(drawer_rect.right() - 34.0, drawer_rect.top() + 10.0),
                    egui::vec2(24.0, 24.0),
                );
                let close = panel
                    .put(
                        close_rect,
                        egui::Button::new("")
                            .fill(egui::Color32::WHITE)
                            .stroke(egui::Stroke::new(
                                1.0,
                                egui::Color32::from_rgb(218, 211, 202),
                            ))
                            .corner_radius(egui::CornerRadius::same(5)),
                    )
                    .on_hover_text("Fermer les sessions et onglets");
                close.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        "Fermer les sessions et onglets",
                    )
                });
                crate::shell_icons::paint(
                    panel.painter(),
                    close.rect.shrink(6.0),
                    crate::shell_icons::Icon::Close,
                    egui::Color32::from_rgb(92, 83, 94),
                );
                close_clicked = close.clicked();
            });
        if close_clicked {
            self.close_dock_overlay();
        }
        (bounds, actions)
    }

    #[allow(clippy::too_many_arguments)]
    fn show_impl(
        &mut self,
        ui: &mut egui::Ui,
        bounds: egui::Rect,
        pages: &[PageInfo],
        active_page_id: Option<i32>,
        sessions: &[BrowserSession],
        active_session_id: Option<&str>,
        catalog_needs_retry: bool,
        catalog_busy: bool,
        locked: bool,
        navigator_screen: bool,
        navigator_identity: bool,
        dock_overlay: bool,
        active_surface: Option<super::BrowserSurface>,
        workspace_rail_collapsed: bool,
    ) -> (egui::Rect, Actions) {
        let selectable_surface = active_surface.filter(|_| !dock_overlay);
        let workspace_rail_collapsed = workspace_rail_collapsed && selectable_surface.is_some();
        let layout_width = if navigator_screen {
            NAVIGATOR_SCREEN_WIDTH
        } else {
            self.width
        };
        let pages = if self.principal_view {
            pages.iter().collect::<Vec<_>>()
        } else {
            pages_for_active_session(pages, active_session_id)
        };
        let create_page_hint = if self.principal_view {
            let session_name = sessions
                .iter()
                .find(|session| Some(session.id.as_str()) == active_session_id)
                .map(|session| session.name.as_str())
                .unwrap_or("la session par défaut");
            format!("Nouvel onglet d’accueil dans {session_name}")
        } else {
            "Nouvel onglet d’accueil".to_owned()
        };
        let (wide_dock, rail_rect, _) = if dock_overlay {
            let rail_rect = egui::Rect::from_min_size(
                bounds.min,
                egui::vec2(bounds.width().min(NAVIGATOR_SCREEN_WIDTH), bounds.height()),
            );
            (true, rail_rect, bounds)
        } else {
            super::browser_workspace_layout_for_width(
                bounds,
                layout_width,
                workspace_rail_collapsed,
            )
        };
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.session_menu_open = false;
            self.name_editor = None;
            self.open_page_menu = None;
        }
        let outside_content_right = if wide_dock && !navigator_screen {
            rail_rect.right() - SPLITTER_WIDTH
        } else {
            rail_rect.right()
        };
        let outside_click = (!dock_overlay).then(|| {
            ui.interact(
                bounds,
                ui.id().with("browser-session-menu-outside"),
                egui::Sense::click(),
            )
        });
        let outside_overlay_open =
            self.session_menu_open || self.name_editor.is_some() || self.open_page_menu.is_some();
        let outside_labeled_rail = wide_dock && rail_rect.width() >= ICONS_ONLY_BREAKPOINT;
        // Wide rails can contain these menus without crossing the native CEF child.
        // Compact rails still use a flyout, so their overlapping viewport is masked.
        let outside_overlay_right = if outside_overlay_open {
            if outside_labeled_rail {
                outside_content_right
            } else {
                (rail_rect.left() + 236.0).min(bounds.right())
            }
        } else {
            outside_content_right
        };
        let outside_interactive_rail_rect = egui::Rect::from_min_max(
            rail_rect.left_top(),
            egui::pos2(outside_overlay_right, rail_rect.bottom()),
        );
        if outside_click.is_some_and(|response| response.clicked())
            && ui
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|position| !outside_interactive_rail_rect.contains(position))
        {
            self.session_menu_open = false;
            self.name_editor = None;
            self.open_page_menu = None;
        }
        let mut splitter_response = None;
        if wide_dock && !navigator_screen {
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

        let updated_layout_width = if navigator_screen {
            NAVIGATOR_SCREEN_WIDTH
        } else {
            self.width
        };
        let (wide_dock, rail_rect, viewport_rect) = if dock_overlay {
            (true, rail_rect, bounds)
        } else {
            super::browser_workspace_layout_for_width(
                bounds,
                updated_layout_width,
                workspace_rail_collapsed,
            )
        };
        let content_right = if wide_dock && !navigator_screen {
            rail_rect.right() - SPLITTER_WIDTH
        } else {
            rail_rect.right()
        };
        let overlay_open =
            self.session_menu_open || self.name_editor.is_some() || self.open_page_menu.is_some();
        let labeled_rail = wide_dock && rail_rect.width() >= ICONS_ONLY_BREAKPOINT;
        let overlay_right = if overlay_open {
            if labeled_rail {
                content_right
            } else {
                (rail_rect.left() + 236.0).min(bounds.right())
            }
        } else {
            content_right
        };
        let show_tab_labels = wide_dock && rail_rect.width() >= ICONS_ONLY_BREAKPOINT;
        let show_subtitles = show_tab_labels && rail_rect.width() >= SUBTITLE_BREAKPOINT;
        let icons_only = !show_tab_labels;
        let navigator_wide_rail = navigator_identity && show_tab_labels;
        let visuals = ui.visuals().clone();
        let painter = ui.painter();
        painter.rect_filled(rail_rect, egui::CornerRadius::ZERO, visuals.panel_fill);
        painter.line_segment(
            [rail_rect.right_top(), rail_rect.right_bottom()],
            visuals.widgets.noninteractive.bg_stroke,
        );

        if wide_dock && !navigator_screen {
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

        let horizontal_inset = (if navigator_wide_rail {
            12.0_f32
        } else if show_tab_labels {
            8.0_f32
        } else {
            4.0_f32
        })
        .min((content_right - rail_rect.left()).max(0.0_f32) * 0.5_f32);
        let vertical_inset = (if navigator_wide_rail {
            18.0_f32
        } else if show_tab_labels {
            10.0_f32
        } else {
            7.0_f32
        })
        .min(rail_rect.height().max(0.0_f32) * 0.5_f32);
        let toggle_rect =
            selectable_surface.map(|_| crate::shell_icons::workspace_rail_toggle_rect(rail_rect));
        let content_bottom = toggle_rect
            .map(|rect| (rect.top() - 8.0).min(rail_rect.bottom() - vertical_inset))
            .unwrap_or(rail_rect.bottom() - vertical_inset);
        let content_rect = egui::Rect::from_min_max(
            egui::pos2(
                rail_rect.left() + horizontal_inset,
                rail_rect.top() + vertical_inset,
            ),
            egui::pos2(
                (overlay_right - horizontal_inset).max(rail_rect.left() + horizontal_inset),
                content_bottom,
            ),
        );
        let mut rail = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(content_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        rail.set_clip_rect(content_rect);
        rail.spacing_mut().item_spacing = egui::vec2(
            0.0,
            if navigator_wide_rail {
                2.0
            } else if show_tab_labels {
                8.0
            } else {
                5.0
            },
        );

        let mut actions = Actions::default();
        if workspace_rail_collapsed {
            self.close_workspace_popovers();
        } else if navigator_wide_rail {
            if let Some(active_surface) = selectable_surface {
                actions.select_surface =
                    super::browser_workspace_surface_picker(&mut rail, active_surface);
                rail.add_space(12.0);
            } else {
                navigator_identity_header(&mut rail);
                rail.add_space(12.0);
            }
            rail.separator();
            rail.add_space(13.0);
            self.session_controls(
                &mut rail,
                sessions,
                active_session_id,
                catalog_needs_retry,
                catalog_busy,
                catalog_needs_retry,
                locked,
                &mut actions,
                true,
                true,
            );
            rail.add_space(15.0);
            rail.horizontal(|header| {
                header.label(
                    egui::RichText::new("ONGLETS")
                        .size(9.0)
                        .strong()
                        .color(header.visuals().weak_text_color()),
                );
                header.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |actions_ui| {
                        actions.create_page = actions_ui
                            .add_enabled(
                                !locked,
                                egui::Button::new("+")
                                    .small()
                                    .min_size(egui::vec2(26.0, 26.0)),
                            )
                            .on_hover_text(&create_page_hint)
                            .clicked();
                        if !pages.is_empty() {
                            actions_ui.add_space(7.0);
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgb(231, 225, 218))
                                .corner_radius(egui::CornerRadius::same(9))
                                .inner_margin(egui::Margin::symmetric(5, 2))
                                .show(actions_ui, |count| {
                                    count.label(
                                        egui::RichText::new(format!("{:02}", pages.len()))
                                            .size(9.0)
                                            .color(count.visuals().weak_text_color()),
                                    );
                                });
                        }
                    },
                );
            });
            rail.add_space(0.0);
            if pages.is_empty() && (!self.principal_view || sessions.is_empty()) {
                empty_rail_state(&mut rail);
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("sites-browser-page-list-screen")
                    .auto_shrink([false, false])
                    .show(&mut rail, |list| {
                        list.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
                        self.render_page_rows(
                            list,
                            &pages,
                            sessions,
                            active_page_id,
                            locked,
                            false,
                            false,
                            navigator_identity,
                            true,
                            &mut actions,
                        );
                    });
            }
        } else if show_tab_labels {
            if let Some(active_surface) = selectable_surface {
                actions.select_surface =
                    super::browser_workspace_surface_picker(&mut rail, active_surface);
                rail.add_space(7.0);
                rail.separator();
                rail.add_space(7.0);
            }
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
                            .on_hover_text(&create_page_hint)
                            .clicked();
                    },
                );
            });
            rail.add_space(2.0);
            rail.separator();
            rail.add_space(3.0);

            self.session_controls(
                &mut rail,
                sessions,
                active_session_id,
                catalog_needs_retry,
                catalog_busy,
                catalog_needs_retry,
                locked,
                &mut actions,
                true,
                false,
            );
            rail.add_space(3.0);

            if pages.is_empty() && (!self.principal_view || sessions.is_empty() || icons_only) {
                empty_rail_state(&mut rail);
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("sites-browser-page-list")
                    .auto_shrink([false, false])
                    .show(&mut rail, |list| {
                        list.spacing_mut().item_spacing =
                            egui::vec2(0.0, if show_tab_labels { 8.0 } else { 5.0 });
                        self.render_page_rows(
                            list,
                            &pages,
                            sessions,
                            active_page_id,
                            locked,
                            show_subtitles,
                            icons_only,
                            false,
                            show_tab_labels,
                            &mut actions,
                        );
                    });
            }
        } else {
            if let Some(active_surface) = selectable_surface {
                actions.select_surface =
                    super::browser_workspace_surface_picker(&mut rail, active_surface);
                rail.add_space(5.0);
            }
            rail.vertical_centered(|header| {
                actions.create_page = header
                    .add_enabled(
                        !locked,
                        egui::Button::new("+")
                            .small()
                            .min_size(egui::vec2(26.0, 26.0)),
                    )
                    .on_hover_text(&create_page_hint)
                    .clicked();
            });
            self.session_controls(
                &mut rail,
                sessions,
                active_session_id,
                catalog_needs_retry,
                catalog_busy,
                catalog_needs_retry,
                locked,
                &mut actions,
                false,
                false,
            );
            rail.add_space(2.0);
            if pages.is_empty() && (!self.principal_view || sessions.is_empty()) {
                empty_rail_state(&mut rail);
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("sites-browser-page-rail")
                    .auto_shrink([false, false])
                    .show(&mut rail, |list| {
                        list.vertical_centered(|list| {
                            list.spacing_mut().item_spacing = egui::vec2(0.0, 5.0);
                            self.render_page_rows(
                                list,
                                &pages,
                                sessions,
                                active_page_id,
                                locked,
                                show_subtitles,
                                icons_only,
                                false,
                                true,
                                &mut actions,
                            );
                        });
                    });
            }
        }
        if actions.open_page_in_session.is_some() {
            self.open_page_menu = None;
        }
        if selectable_surface.is_some() {
            actions.toggle_workspace_rail = crate::shell_icons::workspace_rail_toggle_button(
                ui,
                rail_rect,
                workspace_rail_collapsed,
            )
            .clicked();
        }
        self.hide_viewport_for_overlay = dock_overlay && self.dock_overlay_open;
        self.hide_viewport_for_overlay |=
            (self.session_menu_open || self.name_editor.is_some() || self.open_page_menu.is_some())
                && !wide_dock;
        (viewport_rect, actions)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_page_rows(
        &mut self,
        list: &mut egui::Ui,
        pages: &[&PageInfo],
        sessions: &[BrowserSession],
        active_page_id: Option<i32>,
        locked: bool,
        show_subtitle: bool,
        icons_only: bool,
        compact_row: bool,
        folder_headers: bool,
        actions: &mut Actions,
    ) {
        if !self.principal_view {
            for page in pages {
                self.render_page_row(
                    list,
                    page,
                    sessions,
                    active_page_id,
                    locked,
                    show_subtitle,
                    icons_only,
                    compact_row,
                    actions,
                );
            }
            return;
        }

        let mut rendered_groups = 0;
        for session in sessions {
            let group_pages = pages
                .iter()
                .copied()
                .filter(|page| page.session_id == session.id)
                .collect::<Vec<_>>();
            if folder_headers {
                if rendered_groups > 0 {
                    list.add_space(2.0);
                }
                self.render_session_folder(
                    list,
                    session.id.as_str(),
                    &session.name,
                    &group_pages,
                    sessions,
                    active_page_id,
                    locked,
                    show_subtitle,
                    icons_only,
                    compact_row,
                    actions,
                );
                rendered_groups += 1;
            } else if !group_pages.is_empty() {
                if rendered_groups > 0 {
                    list.add_space(3.0);
                    list.separator();
                    list.add_space(3.0);
                }
                for page in group_pages {
                    self.render_page_row(
                        list,
                        page,
                        sessions,
                        active_page_id,
                        locked,
                        show_subtitle,
                        icons_only,
                        compact_row,
                        actions,
                    );
                }
                rendered_groups += 1;
            }
        }

        let ungrouped_pages = pages
            .iter()
            .copied()
            .filter(|page| !sessions.iter().any(|session| session.id == page.session_id))
            .collect::<Vec<_>>();
        let has_ungrouped_pages = !ungrouped_pages.is_empty();
        if !ungrouped_pages.is_empty() {
            if folder_headers {
                if rendered_groups > 0 {
                    list.add_space(2.0);
                }
                self.render_session_folder(
                    list,
                    "unavailable-session-group",
                    "Session indisponible",
                    &ungrouped_pages,
                    sessions,
                    active_page_id,
                    locked,
                    show_subtitle,
                    icons_only,
                    compact_row,
                    actions,
                );
            } else {
                if rendered_groups > 0 {
                    list.add_space(3.0);
                    list.separator();
                    list.add_space(3.0);
                }
                for page in &ungrouped_pages {
                    self.render_page_row(
                        list,
                        page,
                        sessions,
                        active_page_id,
                        locked,
                        show_subtitle,
                        icons_only,
                        compact_row,
                        actions,
                    );
                }
            }
        }

        if rendered_groups == 0 && !has_ungrouped_pages {
            empty_rail_state(list);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_session_folder(
        &mut self,
        list: &mut egui::Ui,
        folder_id: &str,
        folder_name: &str,
        pages: &[&PageInfo],
        sessions: &[BrowserSession],
        active_page_id: Option<i32>,
        locked: bool,
        show_subtitle: bool,
        icons_only: bool,
        compact_row: bool,
        actions: &mut Actions,
    ) {
        let count = pages.len();
        let suffix = if count == 1 { "onglet" } else { "onglets" };
        let compact_label = folder_name
            .chars()
            .next()
            .map(|character| character.to_uppercase().to_string())
            .unwrap_or_else(|| "S".to_owned());
        let title = if icons_only {
            format!("{compact_label} · {count}")
        } else {
            format!("{folder_name} · {count} {suffix}")
        };
        let response = egui::CollapsingHeader::new(
            egui::RichText::new(title)
                .size(10.0)
                .strong()
                .color(list.visuals().text_color()),
        )
        .id_salt(("browser-session-folder", folder_id))
        .default_open(true)
        .show(list, |folder| {
            folder.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
            if pages.is_empty() {
                folder.label(
                    egui::RichText::new("Aucun onglet")
                        .size(10.0)
                        .color(folder.visuals().weak_text_color()),
                );
            } else {
                for page in pages {
                    self.render_page_row(
                        folder,
                        page,
                        sessions,
                        active_page_id,
                        locked,
                        show_subtitle,
                        icons_only,
                        compact_row,
                        actions,
                    );
                }
            }
        });
        response
            .header_response
            .on_hover_text(format!("{folder_name} · {count} {suffix}"));
    }

    #[allow(clippy::too_many_arguments)]
    fn render_page_row(
        &mut self,
        list: &mut egui::Ui,
        page: &PageInfo,
        sessions: &[BrowserSession],
        active_page_id: Option<i32>,
        locked: bool,
        show_subtitle: bool,
        icons_only: bool,
        compact_row: bool,
        actions: &mut Actions,
    ) {
        let session_name = sessions
            .iter()
            .find(|session| session.id == page.session_id)
            .map(|session| session.name.as_str())
            .unwrap_or("Session indisponible");
        let (activate, close, open_menu) = page_row(
            list,
            page,
            active_page_id == Some(page.id),
            locked,
            show_subtitle,
            icons_only,
            session_name,
            compact_row,
        );
        if open_menu {
            self.open_page_menu = (self.open_page_menu != Some(page.id)).then_some(page.id);
        }
        if activate {
            self.open_page_menu = None;
            actions.activate_page = Some(page.id);
        }
        if close {
            self.open_page_menu = None;
            actions.close_page = Some(page.id);
        }
        if self.open_page_menu == Some(page.id) {
            page_session_menu(list, page, sessions, actions);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn session_controls(
        &mut self,
        rail: &mut egui::Ui,
        sessions: &[BrowserSession],
        active_session_id: Option<&str>,
        catalog_needs_retry: bool,
        catalog_busy: bool,
        catalog_write_blocked: bool,
        locked: bool,
        actions: &mut Actions,
        wide: bool,
        navigator_screen: bool,
    ) {
        let active = sessions
            .iter()
            .find(|session| Some(session.id.as_str()) == active_session_id);
        let current_session_name = active
            .map(|session| session.name.as_str())
            .unwrap_or("Session");
        let selected_name = if self.principal_view {
            "Principal"
        } else {
            current_session_name
        };
        let selector_help = "Choisir une session ou la vue Principal";
        let catalog_locked = locked || catalog_busy;
        let catalog_edits_locked = catalog_locked || catalog_write_blocked;
        if navigator_screen {
            rail.vertical(|column| {
                column.label(
                    egui::RichText::new("SESSION")
                        .size(9.0)
                        .strong()
                        .color(column.visuals().weak_text_color()),
                );
                column.add_space(5.0);
                let (button_id, button_rect) =
                    column.allocate_space(egui::vec2(column.available_width(), 34.0));
                let sense = if catalog_locked {
                    egui::Sense::hover()
                } else {
                    egui::Sense::click()
                };
                let response = column.interact(
                    button_rect,
                    button_id.with("browser-screen-session-select"),
                    sense,
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        !catalog_locked,
                        selected_name,
                    )
                });
                let response = response.on_hover_text(selector_help);
                let visuals = column.visuals().clone();
                let fill = if response.hovered() {
                    egui::Color32::from_rgb(249, 247, 243)
                } else {
                    egui::Color32::WHITE
                };
                column
                    .painter()
                    .rect_filled(button_rect, egui::CornerRadius::same(7), fill);
                column.painter().rect_stroke(
                    button_rect,
                    egui::CornerRadius::same(7),
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(218, 211, 202)),
                    egui::StrokeKind::Inside,
                );
                column.painter().circle_filled(
                    egui::pos2(button_rect.left() + 14.0, button_rect.center().y),
                    4.0,
                    egui::Color32::from_rgb(157, 205, 106),
                );
                column.painter().text(
                    egui::pos2(button_rect.left() + 26.0, button_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    truncate_name_to_width(
                        column,
                        selected_name,
                        (button_rect.width() - 48.0).max(0.0),
                    ),
                    egui::FontId::proportional(12.0),
                    visuals.text_color(),
                );
                let chevron = egui::pos2(button_rect.right() - 12.0, button_rect.center().y);
                column.painter().add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(chevron.x - 3.0, chevron.y - 1.5),
                        egui::pos2(chevron.x + 3.0, chevron.y - 1.5),
                        egui::pos2(chevron.x, chevron.y + 2.0),
                    ],
                    visuals.weak_text_color(),
                    egui::Stroke::NONE,
                ));
                if response.clicked() {
                    self.session_menu_open = !self.session_menu_open;
                    if self.session_menu_open {
                        self.open_page_menu = None;
                    } else {
                        self.name_editor = None;
                    }
                }
            });
        } else if wide {
            rail.horizontal(|row| {
                row.label(
                    egui::RichText::new("Session")
                        .size(10.0)
                        .color(row.visuals().weak_text_color()),
                );
                let button_width = row.available_width().max(0.0);
                let label =
                    truncate_name_to_width(row, selected_name, (button_width - 24.0).max(0.0));
                let response = row.add_enabled(
                    !catalog_locked,
                    egui::Button::new(label)
                        .small()
                        .min_size(egui::vec2(button_width, 22.0)),
                );
                let button_rect = response.rect;
                if response.clicked() {
                    self.session_menu_open = !self.session_menu_open;
                    if self.session_menu_open {
                        self.open_page_menu = None;
                    } else {
                        self.name_editor = None;
                    }
                }
                response.on_hover_text(selector_help);
                let center = egui::pos2(button_rect.right() - 9.0, button_rect.center().y);
                row.painter().add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(center.x - 4.0, center.y - 2.0),
                        egui::pos2(center.x + 4.0, center.y - 2.0),
                        egui::pos2(center.x, center.y + 3.0),
                    ],
                    row.visuals().text_color(),
                    egui::Stroke::NONE,
                ));
            });
        } else {
            rail.vertical_centered(|row| {
                let glyph = selected_name
                    .chars()
                    .next()
                    .unwrap_or('S')
                    .to_uppercase()
                    .to_string();
                let response = row.add_enabled(
                    !catalog_locked,
                    egui::Button::new(glyph)
                        .small()
                        .min_size(egui::vec2(30.0, 28.0)),
                );
                if response.clicked() {
                    self.session_menu_open = !self.session_menu_open;
                    if self.session_menu_open {
                        self.open_page_menu = None;
                    } else {
                        self.name_editor = None;
                    }
                }
                let help = if self.principal_view {
                    "Vue Principal · onglets de toutes les sessions".to_owned()
                } else {
                    format!("Session active : {current_session_name}")
                };
                response.on_hover_text(help);
            });
        }
        if !self.session_menu_open {
            self.name_editor = None;
            return;
        }
        let frame = egui::Frame::new()
            .fill(egui::Color32::WHITE)
            .stroke(egui::Stroke::new(
                1.0,
                egui::Color32::from_rgb(220, 212, 204),
            ))
            .corner_radius(egui::CornerRadius::same(9))
            .inner_margin(egui::Margin::symmetric(6, 5));
        let mut cancel_editor = false;
        frame.show(rail, |menu| {
            menu.set_min_width(menu.available_width());
            if catalog_needs_retry
                && menu
                    .add(egui::Button::new("Réessayer le chargement").small())
                    .clicked()
            {
                actions.retry_catalog = true;
            }
            egui::ScrollArea::vertical()
                .max_height(SESSION_MENU_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(menu, |list| {
                    list.spacing_mut().item_spacing.y = 3.0;
                    let principal_response =
                        principal_session_menu_row(list, self.principal_view, catalog_locked);
                    if principal_response.clicked() {
                        self.principal_view = true;
                        self.session_menu_open = false;
                        self.name_editor = None;
                        self.open_page_menu = None;
                    }
                    list.add_space(2.0);
                    list.separator();
                    list.add_space(2.0);
                    for session in sessions {
                        let active_session = Some(session.id.as_str()) == active_session_id;
                        let selected = !self.principal_view && active_session;
                        let (response, rename_response) = session_menu_row(
                            list,
                            session,
                            selected,
                            active_session,
                            catalog_locked,
                            catalog_edits_locked,
                        );
                        if response.clicked() {
                            self.principal_view = false;
                            actions.select_session = Some(session.id.clone());
                            self.session_menu_open = false;
                            self.name_editor = None;
                            self.open_page_menu = None;
                        }
                        if rename_response.is_some_and(|response| response.clicked()) {
                            self.name_editor =
                                Some((Some(session.id.clone()), session.name.clone()));
                        }
                    }
                });
            if self.name_editor.is_none() {
                menu.add_space(2.0);
                menu.separator();
                menu.add_space(3.0);
                let create_label = egui::RichText::new("+ Nouvelle session")
                    .size(10.0)
                    .strong()
                    .color(egui::Color32::from_rgb(53, 39, 58));
                if menu
                    .add_enabled(
                        !catalog_edits_locked,
                        egui::Button::new(create_label)
                            .fill(egui::Color32::from_rgb(248, 244, 247))
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(egui::CornerRadius::same(6))
                            .min_size(egui::vec2(menu.available_width(), 26.0)),
                    )
                    .clicked()
                {
                    self.name_editor = Some((None, String::new()));
                }
            }
            if let Some((session_id, name)) = self.name_editor.as_mut() {
                menu.add_space(3.0);
                menu.add_enabled(
                    !catalog_edits_locked,
                    egui::TextEdit::singleline(name)
                        .hint_text("Nom de la session")
                        .desired_width(menu.available_width()),
                );
                menu.horizontal(|row| {
                    if row
                        .add_enabled(
                            !catalog_edits_locked,
                            egui::Button::new(if session_id.is_some() {
                                "Enregistrer"
                            } else {
                                "Créer"
                            })
                            .small(),
                        )
                        .clicked()
                    {
                        if let Some(session_id) = session_id.clone() {
                            actions.rename_session = Some((session_id, name.trim().to_owned()));
                        } else {
                            actions.create_session_name = Some(name.trim().to_owned());
                        }
                    }
                    if row.add(egui::Button::new("Annuler").small()).clicked() {
                        cancel_editor = true;
                        actions.cancel_session_edit = true;
                    }
                });
            }
        });
        if cancel_editor {
            self.name_editor = None;
        }
    }

    pub(super) fn finish_session_edit(&mut self) {
        self.name_editor = None;
        self.session_menu_open = false;
    }

    pub(super) fn close_workspace_popovers(&mut self) {
        self.session_menu_open = false;
        self.name_editor = None;
        self.open_page_menu = None;
    }

    pub(super) fn dock_overlay_is_open(&self) -> bool {
        self.dock_overlay_open
    }

    pub(super) fn toggle_dock_overlay(&mut self) {
        if self.dock_overlay_open {
            self.close_dock_overlay();
        } else {
            self.dock_overlay_open = true;
        }
    }

    pub(super) fn set_dock_overlay_open(&mut self, open: bool) {
        self.dock_overlay_open = open;
    }

    pub(super) fn close_dock_overlay(&mut self) {
        self.dock_overlay_open = false;
        self.session_menu_open = false;
        self.name_editor = None;
        self.open_page_menu = None;
        // Keep the embedded child hidden for the close frame; the next closed-dock
        // frame clears this after the overlay has stopped being painted.
    }

    pub(super) fn set_principal_view(&mut self, principal: bool) {
        self.principal_view = principal;
    }

    pub(super) fn principal_view_is_open(&self) -> bool {
        self.principal_view
    }

    #[cfg(feature = "gui-diagnostics")]
    pub(super) fn prepare_diagnostic_dock_overlay(&mut self) {
        self.dock_overlay_open = true;
    }

    pub(super) fn should_hide_viewport_for_overlay(&self) -> bool {
        self.hide_viewport_for_overlay
    }
}

fn principal_session_menu_row(
    ui: &mut egui::Ui,
    selected: bool,
    selection_locked: bool,
) -> egui::Response {
    let row_width = ui.available_width().max(0.0);
    let (row_rect, allocation) = ui.allocate_exact_size(
        egui::vec2(row_width, SESSION_ROW_HEIGHT),
        egui::Sense::hover(),
    );
    let sense = if selection_locked {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let response = ui.interact(
        row_rect,
        allocation.id.with("browser-principal-session-view"),
        sense,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            !selection_locked,
            "Principal · tous les onglets",
        )
    });
    let response = response.on_hover_text("Afficher les onglets de toutes les sessions");
    let fill = if selected {
        egui::Color32::from_rgb(241, 234, 240)
    } else if response.hovered() {
        egui::Color32::from_rgb(248, 245, 242)
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(row_rect, egui::CornerRadius::same(7), fill);
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(row_rect.left() + 1.0, row_rect.top() + 6.0),
                egui::pos2(row_rect.left() + 4.0, row_rect.bottom() - 6.0),
            ),
            egui::CornerRadius::same(1),
            egui::Color32::from_rgb(238, 119, 104),
        );
    }
    let folder_left = row_rect.left() + 10.0;
    let folder_top = row_rect.center().y - 5.0;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(folder_left, folder_top),
            egui::pos2(folder_left + 5.0, folder_top),
            egui::pos2(folder_left + 7.0, folder_top + 2.0),
            egui::pos2(folder_left + 15.0, folder_top + 2.0),
            egui::pos2(folder_left + 14.0, folder_top + 10.0),
            egui::pos2(folder_left, folder_top + 10.0),
        ],
        egui::Color32::from_rgb(231, 223, 235),
        egui::Stroke::new(1.0, egui::Color32::from_rgb(151, 137, 157)),
    ));
    ui.painter().text(
        egui::pos2(row_rect.left() + 31.0, row_rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Principal",
        egui::FontId::proportional(12.0),
        ui.visuals().text_color(),
    );
    ui.painter().text(
        egui::pos2(row_rect.right() - 8.0, row_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "Tous les onglets",
        egui::FontId::proportional(9.0),
        ui.visuals().weak_text_color(),
    );
    response
}

fn session_menu_row(
    ui: &mut egui::Ui,
    session: &BrowserSession,
    selected: bool,
    rename_visible: bool,
    selection_locked: bool,
    rename_locked: bool,
) -> (egui::Response, Option<egui::Response>) {
    let row_width = ui.available_width().max(0.0);
    let (row_rect, _) = ui.allocate_exact_size(
        egui::vec2(row_width, SESSION_ROW_HEIGHT),
        egui::Sense::hover(),
    );
    let rename_rect = rename_visible.then(|| {
        egui::Rect::from_center_size(
            egui::pos2(
                row_rect.right() - 4.0 - SESSION_RENAME_WIDTH * 0.5,
                row_rect.center().y,
            ),
            egui::vec2(SESSION_RENAME_WIDTH, 25.0),
        )
    });
    let name_right = rename_rect
        .map(|rect| rect.left() - 4.0)
        .unwrap_or(row_rect.right() - 4.0);
    let name_left = row_rect.left() + if selected { 22.0 } else { 8.0 };
    let selection_rect = egui::Rect::from_min_max(
        row_rect.left_top(),
        egui::pos2(name_right, row_rect.bottom()),
    );
    let sense = if selection_locked {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let response = ui.interact(
        selection_rect,
        ui.id()
            .with(("browser-session-select", session.id.as_str())),
        sense,
    );
    let fill = if selected {
        egui::Color32::from_rgb(241, 234, 240)
    } else if response.hovered() {
        egui::Color32::from_rgb(248, 245, 242)
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(row_rect, egui::CornerRadius::same(7), fill);
    }
    if selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(row_rect.left() + 1.0, row_rect.top() + 6.0),
                egui::pos2(row_rect.left() + 4.0, row_rect.bottom() - 6.0),
            ),
            egui::CornerRadius::same(1),
            egui::Color32::from_rgb(238, 119, 104),
        );
        ui.painter().circle_filled(
            egui::pos2(row_rect.left() + 12.0, row_rect.center().y),
            4.0,
            egui::Color32::from_rgb(145, 190, 95),
        );
    }
    let label = truncate_name_to_width(ui, &session.name, (name_right - name_left - 4.0).max(0.0));
    ui.painter().text(
        egui::pos2(name_left, row_rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.0),
        ui.visuals().text_color(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            !selection_locked,
            session.name.as_str(),
        )
    });
    let response = response.on_hover_text(&session.name);

    let rename_response = rename_rect.map(|rect| {
        ui.add_enabled_ui(!rename_locked, |button_ui| {
            button_ui.put(
                rect,
                egui::Button::new(
                    egui::RichText::new("Renommer")
                        .size(10.0)
                        .strong()
                        .color(egui::Color32::from_rgb(53, 39, 58)),
                )
                .fill(egui::Color32::from_rgb(255, 254, 252))
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgb(224, 214, 222),
                ))
                .corner_radius(egui::CornerRadius::same(6)),
            )
        })
        .inner
    });
    (response, rename_response)
}

fn max_width_for(bounds_width: f32) -> f32 {
    (bounds_width - VIEWPORT_MIN_WIDTH)
        .max(MIN_WIDTH)
        .min(MAX_WIDTH)
}

fn navigator_identity_header(ui: &mut egui::Ui) {
    ui.horizontal(|row| {
        let (icon_rect, _) = row.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
        row.painter().rect_filled(
            icon_rect,
            egui::CornerRadius::same(9),
            egui::Color32::from_rgb(83, 119, 70),
        );
        crate::shell_icons::paint(
            row.painter(),
            icon_rect.shrink(8.0),
            crate::shell_icons::Icon::Sites,
            egui::Color32::WHITE,
        );
        row.add_space(10.0);
        row.vertical(|text| {
            text.label(
                egui::RichText::new("SOURCES")
                    .size(9.0)
                    .strong()
                    .color(egui::Color32::from_rgb(111, 92, 118)),
            );
            text.label(
                egui::RichText::new("Navigateur intégré")
                    .size(14.0)
                    .strong()
                    .color(egui::Color32::from_rgb(49, 37, 55)),
            );
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn page_row(
    ui: &mut egui::Ui,
    page: &PageInfo,
    selected: bool,
    locked: bool,
    show_subtitle: bool,
    icons_only: bool,
    session_name: &str,
    compact_row: bool,
) -> (bool, bool, bool) {
    let width = ui.available_width().max(0.0);
    let height = if compact_row {
        38.0
    } else if icons_only {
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
            "{}\n{}\nSession : {}\nNavigation indisponible pendant l’import",
            title, page.url, session_name
        )
    } else {
        format!(
            "{}\n{}\nSession : {}\nCliquer pour activer",
            title, page.url, session_name
        )
    });
    let focused = select.has_focus();
    let visuals = ui.visuals().clone();
    let fill = if selected {
        visuals.selection.bg_fill
    } else if hover.hovered() || focused {
        if compact_row {
            egui::Color32::from_rgb(236, 232, 226)
        } else {
            visuals.widgets.hovered.bg_fill
        }
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter().rect_filled(
        row_rect,
        egui::CornerRadius::same(if compact_row { 7 } else { 8 }),
        fill,
    );
    if focused {
        ui.painter().rect_stroke(
            row_rect.shrink(1.0),
            egui::CornerRadius::same(if compact_row { 6 } else { 7 }),
            visuals.selection.stroke,
            egui::StrokeKind::Inside,
        );
    }

    if selected {
        let accent = egui::Rect::from_min_max(
            egui::pos2(
                row_rect.left() + 1.0,
                row_rect.top() + if compact_row { 9.0 } else { 10.0 },
            ),
            egui::pos2(
                row_rect.left() + 4.0,
                row_rect.bottom() - if compact_row { 9.0 } else { 10.0 },
            ),
        );
        ui.painter()
            .rect_filled(accent, egui::CornerRadius::same(2), visuals.hyperlink_color);
    }

    let icon_size = if icons_only || compact_row {
        21.0
    } else {
        24.0
    };
    let icon_center = if icons_only {
        row_rect.center()
    } else {
        egui::pos2(row_rect.left() + 23.0, row_rect.center().y)
    };
    let icon_rect =
        egui::Rect::from_center_size(icon_center, egui::vec2(icon_size + 8.0, icon_size + 8.0));
    let icon_fill = if selected {
        if compact_row {
            egui::Color32::from_rgb(73, 57, 79)
        } else {
            visuals.selection.bg_fill
        }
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
            if compact_row {
                egui::Color32::from_rgb(235, 224, 238)
            } else {
                visuals.hyperlink_color
            }
        } else {
            visuals.weak_text_color()
        },
    );
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    page.session_id.hash(&mut hasher);
    let palette = [
        egui::Color32::from_rgb(72, 141, 219),
        egui::Color32::from_rgb(127, 109, 210),
        egui::Color32::from_rgb(36, 156, 130),
        egui::Color32::from_rgb(206, 127, 51),
        egui::Color32::from_rgb(192, 91, 117),
    ];
    let badge_color = palette[(hasher.finish() as usize) % palette.len()];
    let badge_center = egui::pos2(icon_rect.right() - 1.5, icon_rect.bottom() - 1.5);
    ui.painter().circle_filled(
        badge_center,
        if compact_row { 5.0 } else { 6.5 },
        badge_color,
    );
    let initial = session_name
        .chars()
        .next()
        .unwrap_or('S')
        .to_uppercase()
        .to_string();
    ui.painter().text(
        badge_center,
        egui::Align2::CENTER_CENTER,
        initial,
        egui::FontId::proportional(if compact_row { 6.5 } else { 8.0 }),
        egui::Color32::WHITE,
    );

    if !icons_only {
        let text_left = icon_rect.right() + 8.0;
        let text_right = row_rect.right() - if compact_row && selected { 58.0 } else { 52.0 };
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
            if compact_row && selected {
                egui::Color32::WHITE
            } else {
                visuals.text_color()
            },
        );
        if show_subtitle {
            paint_fitted_line(
                ui,
                &format!("{session_name} · {}", page_subtitle(page)),
                egui::pos2(text_left, row_rect.center().y + 5.0),
                max_text_width,
                egui::FontId::proportional(10.0),
                visuals.weak_text_color(),
            );
        }
    }

    let close_visible = !locked && (selected || (!compact_row && hover.hovered()));
    let compact_actions = compact_row && selected;
    let open_menu_clicked = if close_visible && icons_only {
        select.secondary_clicked()
    } else if close_visible && compact_actions {
        let menu_size = 25.0;
        let close_inset = 14.5;
        let menu_rect = egui::Rect::from_center_size(
            egui::pos2(
                row_rect.right() - close_inset - menu_size - 3.0,
                row_rect.center().y,
            ),
            egui::vec2(menu_size, menu_size),
        );
        page_row_action_button(
            ui,
            menu_rect,
            row_id.with("open-menu"),
            PageRowActionGlyph::More,
            "Ouvrir cette page dans une autre session",
            "Ouvrir cette page dans une autre session",
            PageRowActionStyle {
                fill: egui::Color32::from_rgb(75, 58, 82),
                hover_fill: egui::Color32::from_rgb(93, 73, 101),
                stroke: egui::Color32::from_rgb(137, 119, 144),
                hover_stroke: egui::Color32::from_rgb(197, 184, 200),
                text: egui::Color32::WHITE,
            },
        )
        .clicked()
    } else if close_visible {
        let menu_size = 22.0;
        let menu_rect = egui::Rect::from_center_size(
            egui::pos2(row_rect.right() - 40.0, row_rect.center().y),
            egui::vec2(menu_size, menu_size),
        );
        let menu_button = egui::Button::new(
            egui::RichText::new("…")
                .size(14.0)
                .color(visuals.text_color()),
        )
        .small();
        let response = ui.put(menu_rect, menu_button);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                "Ouvrir cette page dans une autre session",
            )
        });
        response
            .on_hover_text("Ouvrir cette page dans une autre session")
            .clicked()
    } else {
        false
    };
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
        } else if compact_actions {
            let close_size = 25.0;
            let close_rect = egui::Rect::from_center_size(
                egui::pos2(row_rect.right() - 14.5, row_rect.center().y),
                egui::vec2(close_size, close_size),
            );
            page_row_action_button(
                ui,
                close_rect,
                row_id.with("close"),
                PageRowActionGlyph::Close,
                "Fermer la page",
                "Fermer cette page",
                PageRowActionStyle {
                    fill: egui::Color32::from_rgb(241, 232, 239),
                    hover_fill: egui::Color32::from_rgb(231, 217, 230),
                    stroke: egui::Color32::from_rgb(205, 190, 203),
                    hover_stroke: egui::Color32::from_rgb(156, 131, 157),
                    text: egui::Color32::from_rgb(62, 45, 67),
                },
            )
            .clicked()
        } else {
            let close_size = 22.0;
            let close_rect = egui::Rect::from_center_size(
                egui::pos2(row_rect.right() - 15.0, row_rect.center().y),
                egui::vec2(close_size, close_size),
            );
            let close_button = egui::Button::new(
                egui::RichText::new("×")
                    .size(14.0)
                    .color(visuals.text_color()),
            )
            .small()
            .corner_radius(egui::CornerRadius::same(5));
            let response = ui.put(close_rect, close_button);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Fermer la page")
            });
            response.on_hover_text("Fermer cette page").clicked()
        }
    } else {
        false
    };
    (
        select.clicked() && !close_clicked && !open_menu_clicked,
        close_clicked,
        open_menu_clicked,
    )
}

fn pages_for_active_session<'a>(
    pages: &'a [PageInfo],
    active_session_id: Option<&str>,
) -> Vec<&'a PageInfo> {
    let Some(active_session_id) = active_session_id else {
        return Vec::new();
    };
    pages
        .iter()
        .filter(|page| page.session_id == active_session_id)
        .collect()
}

#[derive(Clone, Copy)]
enum PageRowActionGlyph {
    More,
    Close,
}

#[derive(Clone, Copy)]
struct PageRowActionStyle {
    fill: egui::Color32,
    hover_fill: egui::Color32,
    stroke: egui::Color32,
    hover_stroke: egui::Color32,
    text: egui::Color32,
}

fn page_row_action_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    glyph: PageRowActionGlyph,
    label: &str,
    hover_text: &str,
    style: PageRowActionStyle,
) -> egui::Response {
    let response = ui.interact(rect, id, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let response = response.on_hover_text(hover_text);
    let emphasized = response.hovered() || response.has_focus();
    let stroke_width = if response.has_focus() { 2.0 } else { 1.0 };
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(5),
        if emphasized {
            style.hover_fill
        } else {
            style.fill
        },
    );
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(5),
        egui::Stroke::new(
            stroke_width,
            if emphasized {
                style.hover_stroke
            } else {
                style.stroke
            },
        ),
        egui::StrokeKind::Inside,
    );
    let center = rect.center();
    match glyph {
        PageRowActionGlyph::More => {
            for offset in [-5.0, 0.0, 5.0] {
                ui.painter().circle_filled(
                    egui::pos2(center.x + offset, center.y),
                    1.7,
                    style.text,
                );
            }
        }
        PageRowActionGlyph::Close => {
            let half_size = 4.5;
            let stroke = egui::Stroke::new(1.7, style.text);
            ui.painter().line_segment(
                [
                    egui::pos2(center.x - half_size, center.y - half_size),
                    egui::pos2(center.x + half_size, center.y + half_size),
                ],
                stroke,
            );
            ui.painter().line_segment(
                [
                    egui::pos2(center.x + half_size, center.y - half_size),
                    egui::pos2(center.x - half_size, center.y + half_size),
                ],
                stroke,
            );
        }
    }
    response
}

fn page_session_menu(
    ui: &mut egui::Ui,
    page: &PageInfo,
    sessions: &[BrowserSession],
    actions: &mut Actions,
) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .inner_margin(egui::Margin::same(5))
        .show(ui, |menu| {
            menu.label(egui::RichText::new("Ouvrir dans…").size(10.0).strong());
            for session in sessions
                .iter()
                .filter(|session| session.id != page.session_id)
            {
                let width = menu.available_width().max(0.0);
                let label = truncate_name_to_width(menu, &session.name, (width - 12.0).max(0.0));
                if menu
                    .add(
                        egui::Button::new(label)
                            .small()
                            .min_size(egui::vec2(width, 20.0)),
                    )
                    .on_hover_text(&session.name)
                    .clicked()
                {
                    actions.open_page_in_session = Some((page.url.clone(), session.id.clone()));
                }
            }
        });
}

fn truncate_name_to_width(ui: &egui::Ui, name: &str, max_width: f32) -> String {
    let color = ui.visuals().text_color();
    let font = egui::FontId::proportional(12.0);
    let painter = ui.painter();
    if painter
        .layout_no_wrap(name.to_owned(), font.clone(), color)
        .size()
        .x
        <= max_width
    {
        return name.to_owned();
    }
    let chars: Vec<char> = name.chars().collect();
    for keep in (0..chars.len()).rev() {
        let mut candidate: String = chars[..keep].iter().collect();
        candidate.push('…');
        if painter
            .layout_no_wrap(candidate.clone(), font.clone(), color)
            .size()
            .x
            <= max_width
        {
            return candidate;
        }
    }
    String::new()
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

    #[test]
    fn page_rail_only_lists_tabs_from_the_active_session() {
        let pages = vec![
            PageInfo {
                id: 1,
                session_id: "default".into(),
                ..PageInfo::default()
            },
            PageInfo {
                id: 2,
                session_id: "research".into(),
                ..PageInfo::default()
            },
            PageInfo {
                id: 3,
                session_id: "test".into(),
                ..PageInfo::default()
            },
            PageInfo {
                id: 4,
                session_id: "research".into(),
                ..PageInfo::default()
            },
        ];

        let visible = pages_for_active_session(&pages, Some("research"));

        assert_eq!(
            visible.iter().map(|page| page.id).collect::<Vec<_>>(),
            [2, 4]
        );
        assert!(pages_for_active_session(&pages, None).is_empty());
    }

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
                        viewport = rail
                            .show(ui, ui.max_rect(), &[], None, &[], None, false, false, false)
                            .0;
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
        // Start below MAX_WIDTH and on the splitter's center so the drag stays captured.
        let mut rail = BrowserTabRail {
            width: (MIN_WIDTH + MAX_WIDTH) * 0.5,
            ..BrowserTabRail::default()
        };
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
