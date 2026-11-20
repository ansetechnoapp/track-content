//! Navigation, panels, and the application shell UI.

#[cfg(not(windows))]
use super::project_selector_ui::active_project_selector;
use super::{
    ArtifactRecord, BrowserSurface, Database, Duration, Instant, Path, RightPanelTab, Screen,
    TrackContentApp, Value, WorkspaceTab, egui,
};
use std::sync::mpsc::{self, TryRecvError};

#[derive(Clone, Copy, Default)]
struct ApplicationMenuActions {
    toggle_terminal: bool,
    toggle_work_panel: bool,
    toggle_right_panel_focus: bool,
}

#[derive(Clone, Copy)]
enum NavigationRailEntry {
    Library,
    Separator,
    Destination {
        screen: Screen,
        icon: crate::shell_icons::Icon,
        tooltip: &'static str,
    },
    Settings,
}

const NAVIGATION_RAIL_ORDER: [NavigationRailEntry; 10] = [
    NavigationRailEntry::Library,
    NavigationRailEntry::Separator,
    NavigationRailEntry::Destination {
        screen: Screen::Home,
        icon: crate::shell_icons::Icon::Home,
        tooltip: "Accueil agents",
    },
    NavigationRailEntry::Destination {
        screen: Screen::Projects,
        icon: crate::shell_icons::Icon::Projects,
        tooltip: "Projets",
    },
    NavigationRailEntry::Destination {
        screen: Screen::Production,
        icon: crate::shell_icons::Icon::Production,
        tooltip: "Nouvelle production",
    },
    NavigationRailEntry::Destination {
        screen: Screen::History,
        icon: crate::shell_icons::Icon::History,
        tooltip: "Opérations et résultats",
    },
    NavigationRailEntry::Separator,
    NavigationRailEntry::Settings,
    NavigationRailEntry::Separator,
    NavigationRailEntry::Destination {
        screen: Screen::Sites,
        icon: crate::shell_icons::Icon::Sites,
        tooltip: "Sites et médias",
    },
];

fn is_fixed_right_dock_screen(screen: Screen) -> bool {
    matches!(screen, Screen::EditingStudio | Screen::HyperframesStudio)
}

fn work_panel_dock_control_enabled(screen: Screen, dock: crate::layout::DockPosition) -> bool {
    !is_fixed_right_dock_screen(screen) || dock == crate::layout::DockPosition::Right
}

fn layout_save_result_is_current(saved_generation: u64, current_generation: u64) -> bool {
    saved_generation == current_generation
}

fn layout_save_retry_delay(attempt: u8) -> Duration {
    let exponent = attempt.saturating_sub(1).min(5) as u32;
    Duration::from_secs((2_u64 * 2_u64.pow(exponent)).min(60))
}

#[derive(Default)]
struct WorkPanelAddActions {
    tab: Option<RightPanelTab>,
    new_terminal: bool,
    open_media_viewer: bool,
}

fn work_panel_add_menu(
    ui: &mut egui::Ui,
    panel: &crate::work_panel::Workspace,
    tabs: &[RightPanelTab],
) -> WorkPanelAddActions {
    let mut actions = WorkPanelAddActions::default();
    let mut popup_rect = None;
    let ctx = ui.ctx().clone();
    let frame_nr = ctx.cumulative_frame_nr();
    let response = ui.menu_button("+", |ui| {
        ui.set_min_width(204.0);
        ui.label(
            egui::RichText::new("OUTILS LOCAUX")
                .size(10.0)
                .strong()
                .color(ui.visuals().weak_text_color()),
        );
        ui.separator();
        for tab in tabs {
            let label = if *tab == RightPanelTab::Browser {
                "Navigateur intégré"
            } else {
                tab.label()
            };
            if ui
                .selectable_label(panel.is_tab_open(*tab), label)
                .clicked()
            {
                actions.tab = Some(*tab);
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Nouveau terminal").clicked() {
            actions.new_terminal = true;
            ui.close();
        }
        if ui.button("Ouvrir une image ou une vidéo…").clicked() {
            actions.open_media_viewer = true;
            ui.close();
        }
        // The native CEF child can paint above egui's popup. Publish the menu
        // frame and its configured shadow bounds so the host clips only pixels
        // the popup paints over the embedded page.
        let frame = egui::Frame::menu(ui.style());
        let frame_rect = ui.min_rect() + frame.total_margin();
        popup_rect = Some(frame_rect + ui.style().visuals.popup_shadow.margin());
    });
    let trigger_rect = response.response.rect;
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new("track-content-work-panel-add-menu-geometry"),
            (frame_nr, popup_rect.is_some(), trigger_rect, popup_rect),
        );
    });
    response
        .response
        .on_hover_text("Ouvrir les onglets et outils du panneau partagé");
    actions
}

fn application_titlebar_visuals() -> egui::Visuals {
    let background = egui::Color32::from_rgb(31, 31, 31);
    let foreground = egui::Color32::from_rgb(189, 192, 196);
    let hover_background = egui::Color32::from_rgb(55, 56, 59);
    let active_background = egui::Color32::from_rgb(67, 68, 71);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = background;
    visuals.window_fill = egui::Color32::from_rgb(38, 39, 41);
    visuals.window_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(65, 66, 69));
    visuals.window_corner_radius = egui::CornerRadius::same(4);
    visuals.menu_corner_radius = egui::CornerRadius::same(4);
    visuals.hyperlink_color = foreground;

    visuals.widgets.noninteractive.bg_fill = background;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, foreground);

    visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, foreground);

    visuals.widgets.hovered.weak_bg_fill = hover_background;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.hovered.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(232, 234, 237));

    visuals.widgets.active.weak_bg_fill = active_background;
    visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.active.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(232, 234, 237));

    visuals.selection.bg_fill = egui::Color32::from_rgb(40, 55, 26);
    visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(198, 237, 114));
    visuals.widgets.open = visuals.widgets.hovered;
    visuals
}

fn effective_work_panel_dock(
    screen: Screen,
    preferred: crate::layout::DockPosition,
) -> crate::layout::DockPosition {
    if is_fixed_right_dock_screen(screen) {
        crate::layout::DockPosition::Right
    } else {
        preferred
    }
}

fn work_panel_dock_active(
    screen: Screen,
    panel_visible: bool,
    preferred: crate::layout::DockPosition,
    dock: crate::layout::DockPosition,
) -> bool {
    panel_visible && effective_work_panel_dock(screen, preferred) == dock
}

fn studio_dock_click_toggles_panel_visibility(
    screen: Screen,
    dock: crate::layout::DockPosition,
    effective_dock: crate::layout::DockPosition,
) -> bool {
    is_fixed_right_dock_screen(screen) && dock == effective_dock
}

fn primary_section_label(screen: Screen) -> &'static str {
    match screen {
        Screen::Browser => "Navigateur",
        Screen::Tools => "Outils web",
        Screen::EditingStudio => "Studio de montage",
        Screen::HyperframesStudio => "HyperFrames Studio",
        // Sites is a separate rail destination; the selector remains a route back to the Atelier.
        Screen::Sites => "Atelier natif",
        _ => "Atelier natif",
    }
}

#[derive(Clone, Copy)]
enum PrimarySectionAction {
    Native,
    EditingStudio,
    Browser,
}

fn primary_section_options(
    from_tools: bool,
) -> [(PrimarySectionAction, &'static str, &'static str); 3] {
    [
        (
            PrimarySectionAction::Native,
            "Atelier natif",
            if from_tools {
                "Enregistre /tools puis revient au dernier écran natif consulté."
            } else {
                "Revient au dernier écran natif consulté."
            },
        ),
        (
            PrimarySectionAction::EditingStudio,
            "Studio de montage",
            if from_tools {
                "Enregistre /tools puis ouvre le Studio de revue des rendus."
            } else {
                "Présente les rendus et recueille des commentaires image par image."
            },
        ),
        (
            PrimarySectionAction::Browser,
            "Navigateur",
            if from_tools {
                "Enregistre /tools puis ouvre le navigateur intégré."
            } else {
                "Ouvre le navigateur intégré sur toute la surface de travail."
            },
        ),
    ]
}

/// Titre du panneau latéral, style Codex : libellé sobre + chevron, même menu de sections que
/// le sélecteur global.
fn sidebar_workspace_title_selector(
    ui: &mut egui::Ui,
    screen: Screen,
    popup_open: &mut bool,
) -> Option<PrimarySectionAction> {
    use crate::app::studio_shell_theme as tokens;

    let active_section = primary_section_label(screen);
    let menu_active_section = match screen {
        Screen::Tools | Screen::HyperframesStudio => "Navigateur",
        _ => active_section,
    };
    let base_style = ui.style().as_ref().clone();
    let mut title_style = base_style.clone();
    for widget in [
        &mut title_style.visuals.widgets.inactive,
        &mut title_style.visuals.widgets.hovered,
        &mut title_style.visuals.widgets.active,
        &mut title_style.visuals.widgets.open,
    ] {
        widget.bg_fill = egui::Color32::TRANSPARENT;
        widget.weak_bg_fill = egui::Color32::TRANSPARENT;
        widget.bg_stroke = egui::Stroke::NONE;
        widget.fg_stroke = egui::Stroke::new(1.0, tokens::TEXT_PRIMARY);
    }

    let mut selected_action = None;
    let selector = ui.scope(|ui| {
        *ui.style_mut() = title_style;
        egui::ComboBox::from_id_salt("sidebar-workspace-title")
            .selected_text(
                egui::RichText::new("Track Content")
                    .size(13.5)
                    .strong()
                    .color(tokens::TEXT_PRIMARY),
            )
            .icon(|ui, rect, _visuals, _open| {
                crate::shell_icons::paint(
                    ui.painter(),
                    rect,
                    crate::shell_icons::Icon::ChevronDown,
                    tokens::TEXT_SECONDARY,
                );
            })
            // Le titre cède la place aux deux icônes de l'en-tête (2 × 26 + espacements).
            .width((ui.available_width() - 60.0).max(90.0))
            .show_ui(ui, |ui| {
                *ui.style_mut() = base_style.clone();
                for (action, label, tooltip) in primary_section_options(screen == Screen::Tools) {
                    let is_active = menu_active_section == label;
                    let menu_label = if is_active {
                        format!("{label} · ACTIF")
                    } else {
                        label.to_owned()
                    };
                    if ui
                        .selectable_label(is_active, menu_label)
                        .on_hover_text(tooltip)
                        .clicked()
                    {
                        selected_action = Some(action);
                    }
                }
            })
    });
    *popup_open = egui::Popup::is_id_open(ui.ctx(), selector.inner.response.id.with("popup"));
    #[cfg(feature = "gui-diagnostics")]
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            egui::Id::new("diagnostic-primary-section-selector-popup"),
            selector.inner.response.id.with("popup"),
        );
    });
    selector
        .inner
        .response
        .on_hover_text(format!("Section active : {active_section}"));
    selected_action
}

fn primary_section_selector(
    ui: &mut egui::Ui,
    screen: Screen,
    popup_open: &mut bool,
) -> Option<PrimarySectionAction> {
    let active_section = primary_section_label(screen);
    let menu_active_section = match screen {
        Screen::Tools | Screen::HyperframesStudio => "Navigateur",
        _ => active_section,
    };
    let selector_label = if cfg!(windows) {
        format!("Espace · {menu_active_section}")
    } else {
        menu_active_section.to_owned()
    };
    let active_tooltip = match active_section {
        "Outils web" => {
            "Ouvre /tools dans cette fenêtre et conserve sa session. Sites et médias reste une destination séparée."
        }
        "Studio de montage" => "Présente les rendus et recueille des commentaires image par image.",
        "HyperFrames Studio" => {
            "Ouvre le Studio HyperFrames sur le port de projet réservé à ce worktree."
        }
        "Navigateur" => "Ouvre le navigateur intégré sur toute la surface de travail.",
        _ => "Revient au dernier écran natif consulté.",
    };
    let from_tools = screen == Screen::Tools;
    let base_style = ui.style().as_ref().clone();
    let mut selector_style = base_style.clone();
    let mut selected_visuals = selector_style.visuals.widgets.inactive;
    selected_visuals.weak_bg_fill = selector_style.visuals.selection.bg_fill;
    selected_visuals.bg_fill = selector_style.visuals.selection.bg_fill;
    selected_visuals.fg_stroke = selector_style.visuals.selection.stroke;
    selector_style.visuals.widgets.inactive = selected_visuals;
    selector_style.visuals.widgets.hovered = selected_visuals;
    selector_style.visuals.widgets.active = selected_visuals;
    selector_style.visuals.widgets.open = selected_visuals;

    let mut selected_action = None;
    let selector = ui.scope(|ui| {
        *ui.style_mut() = selector_style;
        egui::ComboBox::from_id_salt("primary-section-selector")
            .selected_text(selector_label)
            .width(if cfg!(windows) { 210.0 } else { 158.0 })
            .show_ui(ui, |ui| {
                *ui.style_mut() = base_style.clone();
                let options = primary_section_options(from_tools);
                for (action, label, tooltip) in options {
                    let is_active = menu_active_section == label;
                    let menu_label = if is_active {
                        format!("{label} · ACTIF")
                    } else {
                        label.to_owned()
                    };
                    if ui
                        .selectable_label(is_active, menu_label)
                        .on_hover_text(tooltip)
                        .clicked()
                    {
                        selected_action = Some(action);
                    }
                }
            })
    });
    *popup_open = egui::Popup::is_id_open(ui.ctx(), selector.inner.response.id.with("popup"));
    #[cfg(feature = "gui-diagnostics")]
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            egui::Id::new("diagnostic-primary-section-selector-popup"),
            selector.inner.response.id.with("popup"),
        );
    });
    selector.inner.response.on_hover_text(active_tooltip);
    selected_action
}

impl TrackContentApp {
    fn workspace_tab_label(
        &self,
        index: usize,
        tab: &WorkspaceTab,
    ) -> (String, crate::shell_icons::Icon) {
        let (mut title, icon) = match tab.screen {
            Screen::Home => ("Accueil agents".to_owned(), crate::shell_icons::Icon::Home),
            Screen::Settings => ("Paramètres".to_owned(), crate::shell_icons::Icon::Settings),
            Screen::Tools => ("Outils web".to_owned(), crate::shell_icons::Icon::Tools),
            Screen::Browser => ("Navigateur".to_owned(), crate::shell_icons::Icon::Browser),
            Screen::EditingStudio => (
                "Studio de montage".to_owned(),
                crate::shell_icons::Icon::Play,
            ),
            Screen::HyperframesStudio => (
                "HyperFrames Studio".to_owned(),
                crate::shell_icons::Icon::Play,
            ),
            Screen::Sites => (
                "Sites et médias".to_owned(),
                crate::shell_icons::Icon::Sites,
            ),
            Screen::Production => (
                "Nouvelle production".to_owned(),
                crate::shell_icons::Icon::Production,
            ),
            Screen::History => (
                "Opérations et résultats".to_owned(),
                crate::shell_icons::Icon::History,
            ),
            Screen::Projects => ("Projets".to_owned(), crate::shell_icons::Icon::Projects),
            Screen::Module => (
                tab.selected_tool_id
                    .as_deref()
                    .and_then(crate::tool_catalog::find_module)
                    .map(|module| module.title.to_owned())
                    .unwrap_or_else(|| "Module de production".to_owned()),
                crate::shell_icons::Icon::Tools,
            ),
            Screen::Reference => (
                tab.selected_reference_id
                    .as_deref()
                    .and_then(|id| {
                        crate::tool_catalog::search_reference_pages("")
                            .into_iter()
                            .find(|page| page.id == id)
                    })
                    .map(|page| page.title.to_owned())
                    .unwrap_or_else(|| "Ressource de référence".to_owned()),
                crate::shell_icons::Icon::Context,
            ),
            Screen::Import => (
                "Importer les projets".to_owned(),
                crate::shell_icons::Icon::Import,
            ),
        };
        let occurrence = self.shell.open_tabs[..=index]
            .iter()
            .filter(|candidate| Self::tabs_match(candidate, tab))
            .count();
        if occurrence > 1 {
            title = format!("{title} ({occurrence})");
        }
        (title, icon)
    }

    fn tabs_match(left: &WorkspaceTab, right: &WorkspaceTab) -> bool {
        left.screen == right.screen
            && match left.screen {
                Screen::Module => left.selected_tool_id == right.selected_tool_id,
                Screen::Reference => left.selected_reference_id == right.selected_reference_id,
                _ => true,
            }
    }

    fn is_tools_tab(tab: &WorkspaceTab) -> bool {
        tab.screen == Screen::Tools
            || (tab.screen == Screen::Browser && tab.browser_surface == BrowserSurface::Tools)
    }

    fn is_tools_surface(screen: Screen, surface: BrowserSurface) -> bool {
        screen == Screen::Tools || (screen == Screen::Browser && surface == BrowserSurface::Tools)
    }

    pub(super) fn tools_surface_active(&self) -> bool {
        Self::is_tools_surface(self.shell.screen, self.shell.browser_surface)
    }

    pub(super) fn restore_tools_surface(&mut self, previous_screen: Screen) {
        if previous_screen == Screen::Browser {
            self.shell.screen = Screen::Browser;
            self.shell.browser_surface = BrowserSurface::Tools;
        } else {
            self.shell.screen = Screen::Tools;
        }
    }

    pub(super) fn sync_active_tab_from_screen(&mut self) {
        if self.shell.screen == Screen::Tools {
            return;
        }
        if self.shell.open_tabs.is_empty() {
            self.shell
                .open_tabs
                .push(WorkspaceTab::for_screen(Screen::Home));
            self.shell.active_tab_index = 0;
        }
        self.shell.active_tab_index = self
            .shell
            .active_tab_index
            .min(self.shell.open_tabs.len() - 1);
        self.shell.open_tabs[self.shell.active_tab_index] = WorkspaceTab {
            screen: self.shell.screen,
            browser_surface: self.shell.browser_surface,
            selected_tool_id: (self.shell.screen == Screen::Module)
                .then(|| self.shell.selected_tool_id.clone()),
            selected_reference_id: (self.shell.screen == Screen::Reference)
                .then(|| self.shell.selected_reference_id.clone()),
        };
    }

    fn current_workspace_tab(&self) -> WorkspaceTab {
        self.shell
            .open_tabs
            .get(self.shell.active_tab_index)
            .cloned()
            .unwrap_or_else(|| match self.shell.screen {
                Screen::Module => WorkspaceTab::module(&self.shell.selected_tool_id),
                Screen::Reference => WorkspaceTab::reference(&self.shell.selected_reference_id),
                screen => WorkspaceTab::for_screen(screen),
            })
    }

    pub(super) fn activate_tab(&mut self, index: usize) {
        let Some(tab) = self.shell.open_tabs.get(index).cloned() else {
            return;
        };
        self.shell.active_tab_index = index;
        self.shell.screen = tab.screen;
        self.shell.browser_surface = tab.browser_surface;
        if Self::is_tools_tab(&tab) {
            self.workspaces.panel.expanded = false;
        }
        if self.shell.screen == Screen::Browser {
            self.workspaces.panel.browser_open = true;
            self.workspaces.panel.select(RightPanelTab::Browser);
        }
        if let Some(tool_id) = tab.selected_tool_id {
            self.shell.selected_tool_id = tool_id;
        }
        if let Some(reference_id) = tab.selected_reference_id {
            self.shell.selected_reference_id = reference_id;
        }
        self.refresh_screen_on_activation();
    }

    fn refresh_screen_on_activation(&mut self) {
        if self.shell.screen == Screen::Projects {
            self.refresh_projects();
        } else if self.shell.screen == Screen::History {
            self.refresh_operations();
        }
        if Self::is_native_mode_screen(self.shell.screen) {
            self.shell.last_native_screen = self.shell.screen;
        }
    }

    fn tab_index_for(&self, target: &WorkspaceTab) -> Option<usize> {
        self.shell
            .open_tabs
            .iter()
            .position(|tab| Self::tabs_match(tab, target))
    }

    pub(super) fn open_or_focus_tab(&mut self, target: WorkspaceTab) -> bool {
        self.sync_active_tab_from_screen();
        let target_surface = target.browser_surface;
        let index = if let Some(index) = self.tab_index_for(&target) {
            index
        } else {
            self.shell.open_tabs.push(target);
            self.shell.open_tabs.len() - 1
        };
        self.request_tab_activation(index, target_surface)
    }

    fn open_new_tab(&mut self, target: WorkspaceTab) -> bool {
        self.sync_active_tab_from_screen();
        if target.screen == Screen::Browser {
            return self.open_or_focus_tab(target);
        }
        if Self::is_tools_tab(&target) && Self::is_native_mode_screen(self.shell.screen) {
            self.shell.last_native_screen = self.shell.screen;
        }
        let target_surface = target.browser_surface;
        self.shell.open_tabs.push(target);
        self.request_tab_activation(self.shell.open_tabs.len() - 1, target_surface)
    }

    fn open_navigation_destination(&mut self, screen: Screen) {
        let target = WorkspaceTab::for_screen(screen);
        if target.screen == Screen::Browser {
            self.open_or_focus_tab(target);
            return;
        }
        self.open_new_tab(target);
    }

    fn navigate_current_tab(&mut self, target: WorkspaceTab) {
        if self.tools_surface_active() {
            self.open_or_focus_tab(target);
            return;
        }
        if self.shell.open_tabs.is_empty() {
            self.shell.open_tabs.push(target);
            self.shell.active_tab_index = 0;
        } else {
            self.shell.active_tab_index = self
                .shell
                .active_tab_index
                .min(self.shell.open_tabs.len() - 1);
            self.shell.open_tabs[self.shell.active_tab_index] = target;
        }
        let surface = self.shell.open_tabs[self.shell.active_tab_index].browser_surface;
        self.request_tab_activation(self.shell.active_tab_index, surface);
    }

    fn request_tab_activation(&mut self, index: usize, browser_surface: BrowserSurface) -> bool {
        let Some(target) = self.shell.open_tabs.get(index).cloned() else {
            return false;
        };
        let mut target = target;
        if target.screen == Screen::Browser {
            target.browser_surface = browser_surface;
        }
        // A queued Tools departure owns its destination until the page confirms the transition.
        if self.tools_surface_active() && self.workspaces.pending_screen_after_tools.is_some() {
            return false;
        }
        if target.screen == Screen::Browser && self.shell.screen != Screen::Browser {
            self.sync_active_tab_from_screen();
            self.shell.browser_return_tab = Some(self.current_workspace_tab());
        }
        if self.tools_surface_active() && !Self::is_tools_tab(&target) {
            self.workspaces.pending_screen_after_tools = Some(target.screen);
            self.workspaces.pending_tab_after_tools = Some(index);
            self.workspaces.pending_browser_surface_after_tools =
                (target.screen == Screen::Browser).then_some(target.browser_surface);
            if self
                .workspaces
                .tools_web_workspace
                .request_prepare_hide(&mut self.workspaces.webview_host)
            {
                self.workspaces.pending_screen_after_tools = None;
                self.workspaces.pending_tab_after_tools = None;
                self.workspaces.pending_browser_surface_after_tools = None;
                if target.screen == Screen::Browser {
                    self.shell.open_tabs[index].browser_surface = target.browser_surface;
                }
                self.activate_tab(index);
                return true;
            }
            return false;
        }
        if target.screen == Screen::Browser {
            self.shell.open_tabs[index].browser_surface = target.browser_surface;
        }
        self.activate_tab(index);
        false
    }

    pub(super) fn toggle_browser_screen(&mut self) -> bool {
        if self.shell.screen != Screen::Browser {
            return self.open_or_focus_tab(WorkspaceTab::browser(BrowserSurface::Navigator));
        }

        let target = self.shell.browser_return_tab.take().unwrap_or_else(|| {
            let screen = Self::native_mode_destination(self.shell.last_native_screen);
            match screen {
                Screen::Module => WorkspaceTab::module(&self.shell.selected_tool_id),
                Screen::Reference => WorkspaceTab::reference(&self.shell.selected_reference_id),
                screen => WorkspaceTab::for_screen(screen),
            }
        });
        let index = self.tab_index_for(&target).unwrap_or_else(|| {
            self.shell.open_tabs.push(target);
            self.shell.open_tabs.len() - 1
        });
        let surface = self.shell.open_tabs[index].browser_surface;
        self.request_tab_activation(index, surface)
    }

    pub(super) fn navigate_to_primary(&mut self, screen: Screen) {
        self.open_or_focus_tab(WorkspaceTab::for_screen(screen));
    }

    pub(super) fn close_tab_now(&mut self, index: usize) {
        if index >= self.shell.open_tabs.len() {
            return;
        }
        let removed = self.shell.open_tabs.remove(index);
        if self.shell.open_tabs.is_empty() {
            self.shell
                .open_tabs
                .push(WorkspaceTab::for_screen(Screen::Home));
        }
        if self.shell.last_native_screen == removed.screen
            && !self
                .shell
                .open_tabs
                .iter()
                .any(|tab| tab.screen == self.shell.last_native_screen)
        {
            self.shell.last_native_screen = Screen::Home;
        }
        if self.shell.active_tab_index == index {
            self.activate_tab(index.min(self.shell.open_tabs.len() - 1));
        } else {
            if self.shell.active_tab_index > index {
                self.shell.active_tab_index -= 1;
            }
            self.sync_active_tab_from_screen();
        }
    }

    fn close_tab(&mut self, index: usize) -> bool {
        if index >= self.shell.open_tabs.len() {
            return false;
        }
        if self.tools_surface_active() && index == self.shell.active_tab_index {
            if self.workspaces.pending_screen_after_tools.is_some() {
                return false;
            }
            let next_index = if index + 1 < self.shell.open_tabs.len() {
                Some(index + 1)
            } else if index > 0 {
                Some(index - 1)
            } else {
                None
            };
            if next_index.is_some_and(|next| Self::is_tools_tab(&self.shell.open_tabs[next])) {
                self.close_tab_now(index);
                return false;
            }
            self.workspaces.pending_close_tab_after_tools = Some(index);
            self.workspaces.pending_tab_after_tools = next_index;
            self.workspaces.pending_screen_after_tools = Some(
                next_index
                    .map(|next| self.shell.open_tabs[next].screen)
                    .unwrap_or(Screen::Home),
            );
            self.workspaces.pending_browser_surface_after_tools = next_index
                .filter(|next| self.shell.open_tabs[*next].screen == Screen::Browser)
                .map(|next| self.shell.open_tabs[next].browser_surface);
            if self
                .workspaces
                .tools_web_workspace
                .request_prepare_hide(&mut self.workspaces.webview_host)
            {
                self.workspaces.pending_close_tab_after_tools = None;
                self.workspaces.pending_tab_after_tools = None;
                self.workspaces.pending_screen_after_tools = None;
                self.workspaces.pending_browser_surface_after_tools = None;
                self.close_tab_now(index);
                return true;
            }
            return false;
        }
        self.close_tab_now(index);
        false
    }

    pub(super) fn is_native_mode_screen(screen: Screen) -> bool {
        !matches!(
            screen,
            Screen::Tools
                | Screen::Browser
                | Screen::Sites
                | Screen::EditingStudio
                | Screen::HyperframesStudio
        )
    }

    pub(super) fn native_mode_destination(last_native_screen: Screen) -> Screen {
        if Self::is_native_mode_screen(last_native_screen) {
            last_native_screen
        } else {
            Screen::Home
        }
    }

    fn switch_to_native_mode(&mut self) -> bool {
        let destination = Self::native_mode_destination(self.shell.last_native_screen);
        let target = if destination == Screen::Module {
            WorkspaceTab::module(&self.shell.selected_tool_id)
        } else if destination == Screen::Reference {
            WorkspaceTab::reference(&self.shell.selected_reference_id)
        } else {
            WorkspaceTab::for_screen(destination)
        };
        let index = self.tab_index_for(&target).unwrap_or_else(|| {
            self.shell.open_tabs.push(target);
            self.shell.open_tabs.len() - 1
        });
        let surface = self.shell.open_tabs[index].browser_surface;
        self.request_tab_activation(index, surface)
    }

    fn layout_surface(&self) -> crate::layout::LayoutSurface {
        match self.shell.screen {
            Screen::Tools => crate::layout::LayoutSurface::Tools,
            Screen::Browser => match self.shell.browser_surface {
                BrowserSurface::Navigator => crate::layout::LayoutSurface::Browser,
                BrowserSurface::Tools => crate::layout::LayoutSurface::Tools,
                BrowserSurface::HyperframesStudio => {
                    crate::layout::LayoutSurface::HyperframesStudio
                }
            },
            Screen::Sites => crate::layout::LayoutSurface::Sites,
            Screen::EditingStudio => crate::layout::LayoutSurface::EditingStudio,
            Screen::HyperframesStudio => crate::layout::LayoutSurface::HyperframesStudio,
            _ => crate::layout::LayoutSurface::Workspace,
        }
    }

    pub(super) fn effective_layout(&self, ctx: &egui::Context) -> crate::layout::EffectiveLayout {
        let expanded = self.workspaces.panel.expanded && !self.tools_surface_active();
        let project_sidebar_width = if cfg!(windows) && self.shell.project_panel_open {
            crate::layout::PROJECT_SIDEBAR_WIDTH
        } else {
            0.0
        };
        self.shell.layout_preferences.effective(
            self.layout_surface(),
            (ctx.viewport_rect().width() - project_sidebar_width).max(0.0),
            expanded,
        )
    }

    #[cfg(windows)]
    pub(super) fn update_project_panel_responsive_state(&mut self, ctx: &egui::Context) {
        let editing_studio = self.shell.screen == Screen::EditingStudio;
        if !editing_studio {
            self.shell.editing_studio_project_dock_initialized = false;
        } else if !self.shell.editing_studio_project_dock_initialized {
            if self.shell.project_panel_open {
                self.shell.project_panel_open = false;
                self.shell
                    .project_panel_interaction
                    .close_for_compact_layout();
            }
            self.shell.editing_studio_project_dock_initialized = true;
        }

        let right_work_panel_open = self.shell.layout_preferences.panel_visible
            && self.effective_work_panel_dock() == crate::layout::DockPosition::Right;
        let compact_threshold = if right_work_panel_open {
            crate::layout::EDITING_STUDIO_COMPACT_THRESHOLD
        } else {
            crate::layout::EDITING_STUDIO_COMPACT_NO_RIGHT_DOCK_THRESHOLD
        };
        let compact = editing_studio && ctx.viewport_rect().width() < compact_threshold;
        if compact && !self.shell.editing_studio_compact_layout && self.shell.project_panel_open {
            self.shell.project_panel_open = false;
            self.shell
                .project_panel_interaction
                .close_for_compact_layout();
        }
        self.shell.editing_studio_compact_layout = compact;
    }

    fn toggle_navigation_panel(&mut self) {
        self.shell.layout_preferences.navigation_visible =
            !self.shell.layout_preferences.navigation_visible;
        self.mark_layout_preferences_dirty();
    }

    #[cfg(test)]
    pub(super) fn toggle_tools_status_panel(&mut self) {
        let show_status = !self.workspaces.tools_web_workspace.header_visible();
        self.workspaces.tools_web_workspace.toggle_header();
        if show_status {
            self.shell.layout_preferences.panel_visible = true;
            self.workspaces.panel.set_visible(true);
            self.workspaces.panel.activate(RightPanelTab::Journal);
            self.mark_layout_preferences_dirty();
        }
    }

    pub(super) fn artifact_video_preview_available(&self) -> bool {
        self.artifacts.video_preview_project_id == self.shell.project_id
            && self.artifacts.video_preview_name.is_some()
            && (self.artifacts.video_preview_loading
                || self.artifacts.video_preview_error.is_some()
                || self
                    .artifacts
                    .player
                    .external_video_path
                    .as_ref()
                    .is_some_and(|path| path.is_file()))
    }

    pub(super) fn hyperframes_mp4_artifact_for_run(
        &self,
        project_id: &str,
        run_id: &str,
    ) -> Option<ArtifactRecord> {
        self.shell
            .artifacts
            .iter()
            .find(|artifact| {
                artifact.project_id == project_id
                    && artifact.tool_id == "hyperframes"
                    && artifact.metadata.get("agentRunId").and_then(Value::as_str) == Some(run_id)
                    && Path::new(&artifact.storage_ref)
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("mp4"))
            })
            .cloned()
    }

    pub(super) fn right_panel_has_content(&self) -> bool {
        true
    }

    fn work_panel_dock_control_enabled(&self, dock: crate::layout::DockPosition) -> bool {
        work_panel_dock_control_enabled(self.shell.screen, dock)
    }

    fn right_panel_control_active(&self) -> bool {
        self.work_panel_dock_active(crate::layout::DockPosition::Right)
    }

    fn work_panel_dock_active(&self, dock: crate::layout::DockPosition) -> bool {
        work_panel_dock_active(
            self.shell.screen,
            self.shell.layout_preferences.panel_visible,
            self.shell.layout_preferences.panel_dock,
            dock,
        )
    }

    pub(super) fn effective_work_panel_dock(&self) -> crate::layout::DockPosition {
        effective_work_panel_dock(self.shell.screen, self.shell.layout_preferences.panel_dock)
    }

    fn work_panel_dock_tooltip(&self, dock: crate::layout::DockPosition) -> &'static str {
        if self.shell.screen == Screen::EditingStudio {
            return match dock {
                crate::layout::DockPosition::Bottom => {
                    "L’ancrage inférieur est désactivé dans le Studio de montage."
                }
                crate::layout::DockPosition::Right => {
                    "Afficher ou masquer le panneau partagé à droite du Studio de montage."
                }
            };
        }
        if self.shell.screen == Screen::HyperframesStudio {
            return match dock {
                crate::layout::DockPosition::Bottom => {
                    "L’ancrage inférieur est désactivé dans HyperFrames Studio."
                }
                crate::layout::DockPosition::Right => {
                    "Afficher ou masquer le panneau partagé à droite de HyperFrames Studio."
                }
            };
        }
        let preferences = &self.shell.layout_preferences;
        match (dock, preferences.panel_dock, preferences.panel_visible) {
            (crate::layout::DockPosition::Right, crate::layout::DockPosition::Right, true) => {
                "Masquer le panneau droit en conservant son contenu ouvert."
            }
            (crate::layout::DockPosition::Right, crate::layout::DockPosition::Bottom, true) => {
                "Déplacer le panneau inférieur à droite."
            }
            (crate::layout::DockPosition::Right, _, _) => "Afficher le panneau à droite.",
            (crate::layout::DockPosition::Bottom, crate::layout::DockPosition::Bottom, true) => {
                "Masquer le panneau inférieur en conservant son contenu ouvert."
            }
            (crate::layout::DockPosition::Bottom, crate::layout::DockPosition::Right, true) => {
                "Déplacer le panneau droit vers le bas."
            }
            (crate::layout::DockPosition::Bottom, _, _) => "Afficher le panneau inférieur.",
        }
    }

    pub(super) fn select_fallback_right_panel_tab(&mut self) {
        let tab = self
            .workspaces
            .panel
            .open_tabs()
            .iter()
            .rev()
            .copied()
            .find(|tab| match tab {
                RightPanelTab::Browser => {
                    self.workspaces.panel.browser_open && !self.tools_surface_active()
                }
                RightPanelTab::ArtifactPreview => self.artifact_video_preview_available(),
                RightPanelTab::MediaViewer => self.media_viewer.open,
                _ => true,
            })
            .unwrap_or(RightPanelTab::Browser);
        if tab == RightPanelTab::Browser {
            self.workspaces.panel.browser_open = true;
        }
        self.workspaces.panel.select(tab);
    }

    pub(super) fn set_work_panel_visible(&mut self, visible: bool, ctx: &egui::Context) {
        self.shell.layout_preferences.panel_visible = visible;
        self.workspaces.panel.set_visible(visible);
        if !visible {
            self.workspaces.panel.expanded = false;
        }
        self.mark_layout_preferences_dirty();
        ctx.request_repaint();
    }

    pub(super) fn toggle_work_panel_visibility(&mut self, ctx: &egui::Context) {
        if matches!(self.shell.screen, Screen::Tools | Screen::Browser) {
            return;
        }
        self.set_work_panel_visible(!self.shell.layout_preferences.panel_visible, ctx);
    }

    fn toggle_work_panel_dock(&mut self, dock: crate::layout::DockPosition, ctx: &egui::Context) {
        if matches!(self.shell.screen, Screen::Tools | Screen::Browser) {
            return;
        }
        if is_fixed_right_dock_screen(self.shell.screen) {
            if studio_dock_click_toggles_panel_visibility(
                self.shell.screen,
                dock,
                self.effective_work_panel_dock(),
            ) {
                self.toggle_work_panel_visibility(ctx);
            }
            return;
        }
        self.workspaces
            .panel
            .toggle_dock(&mut self.shell.layout_preferences, dock);
        self.mark_layout_preferences_dirty();
        ctx.request_repaint();
    }

    fn right_panel_focus_control_enabled(&self) -> bool {
        self.shell.screen != Screen::Browser
            && (self.workspaces.panel.expanded
                || (self.shell.screen != Screen::Tools
                    && self.shell.layout_preferences.panel_visible))
    }

    pub(super) fn toggle_right_panel_focus(&mut self, ctx: &egui::Context) {
        if matches!(self.shell.screen, Screen::Tools | Screen::Browser) {
            return;
        }
        if self.workspaces.panel.expanded {
            self.workspaces.panel.expanded = false;
        } else if self.shell.layout_preferences.panel_visible {
            self.workspaces.panel.expanded = true;
        } else {
            return;
        }
        ctx.request_repaint();
    }

    pub(super) fn open_terminal_tab(&mut self, ctx: &egui::Context) {
        if self.tools_surface_active() {
            return;
        }
        self.shell.layout_preferences.panel_visible = true;
        self.choose_right_panel_tab(RightPanelTab::Terminal, ctx);
    }

    pub(super) fn choose_right_panel_tab(&mut self, tab: RightPanelTab, ctx: &egui::Context) {
        let tab = if tab == RightPanelTab::Agents {
            RightPanelTab::Home
        } else {
            tab
        };
        self.activate_right_panel_tab(tab, ctx);
        if self.workspaces.panel.active_tab == tab && tab.usage_index().is_some() {
            self.workspaces
                .panel
                .record_explicit_choice(&mut self.shell.layout_preferences);
            self.mark_layout_preferences_dirty();
        }
    }

    pub(super) fn activate_right_panel_tab(&mut self, tab: RightPanelTab, ctx: &egui::Context) {
        match tab {
            RightPanelTab::Home | RightPanelTab::Agents => {
                self.shell.layout_preferences.panel_visible = true;
                self.workspaces.panel.activate(RightPanelTab::Home);
                self.mark_layout_preferences_dirty();
            }
            RightPanelTab::Terminal => {
                self.shell.layout_preferences.panel_visible = true;
                self.workspaces.panel.activate(RightPanelTab::Terminal);
                self.mark_layout_preferences_dirty();
            }
            RightPanelTab::Browser => {
                self.shell.layout_preferences.panel_visible = true;
                self.mark_layout_preferences_dirty();
                self.workspaces.panel.browser_open = true;
                if self.tools_surface_active() {
                    self.workspaces.panel.select(RightPanelTab::Browser);
                    self.workspaces.panel.pending_tab = Some(RightPanelTab::Browser);
                    if self.switch_to_native_mode() {
                        self.workspaces.panel.pending_tab = None;
                        self.workspaces.panel.activate(RightPanelTab::Browser);
                    } else if self.workspaces.pending_screen_after_tools.is_none() {
                        self.workspaces.panel.pending_tab = None;
                        self.select_fallback_right_panel_tab();
                    }
                } else {
                    self.workspaces.panel.activate(RightPanelTab::Browser);
                }
            }
            RightPanelTab::ArtifactPreview => {
                if !self.artifact_video_preview_available() {
                    return;
                }
                self.shell.layout_preferences.panel_visible = true;
                self.mark_layout_preferences_dirty();
                self.workspaces
                    .panel
                    .activate(RightPanelTab::ArtifactPreview);
            }
            RightPanelTab::MediaViewer => {
                self.shell.layout_preferences.panel_visible = true;
                self.media_viewer.open = true;
                self.mark_layout_preferences_dirty();
                self.workspaces.panel.activate(RightPanelTab::MediaViewer);
            }
            RightPanelTab::Journal | RightPanelTab::Ports | RightPanelTab::Output => {
                self.shell.layout_preferences.panel_visible = true;
                self.workspaces.panel.activate(tab);
                self.mark_layout_preferences_dirty();
            }
        }
        ctx.request_repaint();
    }

    pub(super) fn reset_layout_preferences(&mut self) {
        self.shell.layout_preferences = crate::layout::LayoutPreferences::default();
        self.workspaces.panel.expanded = false;
        self.workspaces.panel.terminal.set_visible(false);
        self.workspaces.panel.browser_open = true;
        self.workspaces.panel.select(RightPanelTab::Browser);
        self.mark_layout_preferences_dirty();
    }

    pub(super) fn mark_layout_preferences_dirty(&mut self) {
        self.shell.layout_preferences_dirty = true;
        self.shell.layout_save_generation = self.shell.layout_save_generation.wrapping_add(1);
        self.shell.layout_save_attempts = 0;
        self.shell.layout_save_retry_at = None;
    }

    pub(super) fn flush_layout_preferences(&mut self, ctx: &egui::Context) {
        let completed_save = match self.shell.layout_save_rx.as_ref() {
            Some((generation, receiver)) => match receiver.try_recv() {
                Ok(result) => Some((*generation, result)),
                Err(TryRecvError::Disconnected) => Some((
                    *generation,
                    Err("L’écriture des préférences de disposition s’est interrompue.".into()),
                )),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(120));
                    return;
                }
            },
            None => None,
        };
        if let Some((generation, result)) = completed_save {
            self.shell.layout_save_rx = None;
            if layout_save_result_is_current(generation, self.shell.layout_save_generation) {
                match result {
                    Ok(()) => {
                        self.shell.layout_preferences_dirty = false;
                        self.shell.layout_save_attempts = 0;
                        self.shell.layout_save_retry_at = None;
                        self.shell.layout_feedback = Some(Ok(
                            "Disposition enregistrée sur ce profil Desktop.".to_owned(),
                        ));
                    }
                    Err(error) => {
                        self.shell.layout_save_attempts =
                            self.shell.layout_save_attempts.saturating_add(1);
                        self.shell.layout_preferences_dirty = true;
                        let retry_delay = layout_save_retry_delay(self.shell.layout_save_attempts);
                        let retry_at = Instant::now() + retry_delay;
                        self.shell.layout_save_retry_at = Some(retry_at);
                        self.shell.layout_feedback = Some(Err(format!(
                            "La disposition reste active pour cette session, mais son enregistrement a échoué (tentative {}) : {error}. Nouvelle tentative automatique dans {} s.",
                            self.shell.layout_save_attempts,
                            retry_delay.as_secs()
                        )));
                        ctx.request_repaint_after(retry_delay);
                    }
                }
            }
            ctx.request_repaint();
        }

        if !self.shell.layout_preferences_dirty
            || ctx.input(|input| input.pointer.button_down(egui::PointerButton::Primary))
        {
            if self.shell.layout_preferences_dirty {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            return;
        }
        if let Some(retry_at) = self.shell.layout_save_retry_at {
            let now = Instant::now();
            if retry_at > now {
                ctx.request_repaint_after(retry_at.duration_since(now));
                return;
            }
        }
        self.shell.layout_preferences = self.shell.layout_preferences.clone().normalized();
        let preferences = self.shell.layout_preferences.clone();
        let generation = self.shell.layout_save_generation;
        let (sender, receiver) = mpsc::sync_channel(1);
        self.shell.layout_save_rx = Some((generation, receiver));
        std::thread::spawn(move || {
            let result = serde_json::to_value(&preferences)
                .map_err(|error| {
                    format!("Impossible de préparer les préférences de disposition : {error}")
                })
                .and_then(|serialized| {
                    Database::open().and_then(|mut database| {
                        database.set_setting_value(crate::layout::LAYOUT_SETTING_KEY, &serialized)
                    })
                });
            let _ = sender.send(result);
        });
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    fn tools_mode_bar(&mut self, ctx: &egui::Context) -> bool {
        let mut return_to_native = false;
        let mut open_studio = false;
        let mut open_browser = false;
        let mut start_tools_session = false;
        let mut navigate_tools_back = false;
        let mut navigate_tools_forward = false;
        let mut reload_tools = false;
        let mut context_anchor = None;
        let mut context_hovered = false;
        let mut context_clicked = false;
        let mut primary_section_popup_open = false;
        let tools_view_ready = self
            .workspaces
            .webview_host
            .view(crate::webview_host::Surface::Tools)
            .is_some();
        let narrow_toolbar = ctx.available_rect().width() < 1180.0;
        let workspace_selector_in_toolbar = !cfg!(windows);
        let mut draw_primary_actions = |ui: &mut egui::Ui| {
            if workspace_selector_in_toolbar {
                if let Some(action) =
                    primary_section_selector(ui, Screen::Tools, &mut primary_section_popup_open)
                {
                    match action {
                        PrimarySectionAction::Native => return_to_native = true,
                        PrimarySectionAction::EditingStudio => open_studio = true,
                        PrimarySectionAction::Browser => open_browser = true,
                    }
                }
                ui.separator();
            }
            let context_response = crate::shell_icons::icon_button(
                ui,
                crate::shell_icons::Icon::Context,
                self.shell.context_popover_pinned,
                true,
                "Contexte actif",
                egui::vec2(36.0, 34.0),
                None,
            );
            context_anchor = Some(context_response.rect);
            context_hovered = context_response.hovered();
            context_clicked = context_response.clicked();
            let session_action_label = self.workspaces.tools_web_workspace.session_action_label();
            if ui
                .add_enabled(
                    self.workspaces.tools_web_workspace.session_action_enabled(),
                    egui::Button::new(
                        egui::RichText::new(session_action_label)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(37, 99, 235)),
                )
                .on_hover_text(
                    "Démarrer le superviseur local ou vérifier /tools et sa connexion D1.",
                )
                .clicked()
            {
                start_tools_session = true;
            }
        };
        let mut draw_navigation_actions = |ui: &mut egui::Ui| {
            let navigation_icon_color = if tools_view_ready {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgb(148, 163, 184)
            };
            ui.separator();
            if crate::shell_icons::icon_button(
                ui,
                crate::shell_icons::Icon::Refresh,
                false,
                tools_view_ready,
                "Recharger /tools après sauvegarde.",
                egui::vec2(36.0, 34.0),
                Some(navigation_icon_color),
            )
            .clicked()
            {
                reload_tools = true;
            }
            if crate::shell_icons::icon_button(
                ui,
                crate::shell_icons::Icon::Forward,
                false,
                tools_view_ready,
                "Ouvrir la page suivante dans l’historique /tools.",
                egui::vec2(36.0, 34.0),
                Some(navigation_icon_color),
            )
            .clicked()
            {
                navigate_tools_forward = true;
            }
            if crate::shell_icons::icon_button(
                ui,
                crate::shell_icons::Icon::Back,
                false,
                tools_view_ready,
                "Revenir à la page précédente dans /tools.",
                egui::vec2(36.0, 34.0),
                Some(navigation_icon_color),
            )
            .clicked()
            {
                navigate_tools_back = true;
            }
        };
        egui::TopBottomPanel::top("tools-mode-toolbar")
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(15, 23, 42))
                    .inner_margin(egui::Margin::symmetric(18, 8)),
            )
            .show(ctx, |ui| {
                if narrow_toolbar {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| draw_primary_actions(ui),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            draw_navigation_actions(ui)
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            draw_primary_actions(ui);
                            draw_navigation_actions(ui);
                        });
                    });
                }
            });
        self.shell.primary_section_popup_open = primary_section_popup_open;
        self.render_active_context_access(ctx, context_anchor, context_hovered, context_clicked);
        if navigate_tools_back {
            self.workspaces
                .tools_web_workspace
                .navigate_back(&mut self.workspaces.webview_host);
        }
        if navigate_tools_forward {
            self.workspaces
                .tools_web_workspace
                .navigate_forward(&mut self.workspaces.webview_host);
        }
        if reload_tools {
            self.workspaces
                .tools_web_workspace
                .reload(&mut self.workspaces.webview_host);
        }
        if start_tools_session {
            self.workspaces
                .tools_web_workspace
                .request_session_from_toolbar();
        }
        if open_browser {
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Browser))
        } else if open_studio {
            self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio))
        } else if return_to_native {
            self.switch_to_native_mode()
        } else {
            false
        }
    }

    #[cfg(windows)]
    pub(super) fn window_titlebar(&mut self, ctx: &egui::Context) -> bool {
        let application_menus_visible = true;
        let workspace_actions_visible = self.shell.screen != Screen::Tools;
        let browser_screen = self.shell.screen == Screen::Browser;
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        let panel_was_open = self.shell.project_panel_open;
        let mut menu_actions = ApplicationMenuActions::default();
        let mut window_control = None;
        let mut action_responses = crate::app::native_titlebar::ActionButtonResponses::default();
        let mut work_panel_add_actions = WorkPanelAddActions::default();
        let (context_message_visible, context_message_error) = {
            let workspace = &self.workspaces.editing_studio;
            let status = workspace
                .composition_render
                .status_for_project(&workspace.project_id);
            (
                status.is_some()
                    || workspace
                        .composition_render
                        .running_for_other_project(&workspace.project_id),
                status.is_some_and(|status| status.error.is_some()),
            )
        };

        egui::TopBottomPanel::top("application-window-titlebar")
            .exact_height(crate::app::native_titlebar::HEIGHT)
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(31, 31, 31))
                    .stroke(egui::Stroke::NONE)
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(ctx, |ui| {
                ui.style_mut().visuals = application_titlebar_visuals();
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.horizontal(|ui| {
                    ui.add_space(1.0);
                    let project_panel_toggle_response =
                        super::project_selector_ui::project_panel_toggle_button(ui, panel_was_open);
                    self.shell.project_panel_interaction.observe_toggle(
                        ctx,
                        &project_panel_toggle_response,
                        &mut self.shell.project_panel_open,
                    );
                    if application_menus_visible {
                        ui.add_space(8.0);
                        menu_actions = self.draw_application_menus(ui);
                    }

                    let controls_width = crate::app::native_titlebar::CONTROL_WIDTH * 3.0;
                    let action_width = if workspace_actions_visible {
                        if browser_screen {
                            crate::app::native_titlebar::BROWSER_ACTION_WIDTH
                        } else {
                            crate::app::native_titlebar::WORKSPACE_ACTION_WIDTH
                        }
                    } else {
                        0.0
                    };
                    let action_gap = if workspace_actions_visible {
                        crate::app::native_titlebar::WORKSPACE_ACTION_GAP
                    } else {
                        0.0
                    };
                    let studio_actions_visible = self.shell.screen == Screen::EditingStudio;
                    let studio_actions_width = if studio_actions_visible {
                        crate::app::studio_shell_theme::TITLEBAR_STUDIO_ACTIONS_WIDTH
                    } else {
                        0.0
                    };
                    let middle_width = (ui.available_width()
                        - controls_width
                        - action_width
                        - action_gap
                        - studio_actions_width)
                        .max(0.0);
                    let capsule_width = (middle_width * 0.35)
                        .clamp(200.0, 480.0)
                        .min(middle_width)
                        .max(0.0);
                    let drag_left_width = ((middle_width - capsule_width) / 2.0).max(0.0);
                    let drag_right_width = (middle_width - capsule_width - drag_left_width).max(0.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(middle_width, crate::app::native_titlebar::HEIGHT),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            crate::app::native_titlebar::titlebar_drag_zone(
                                ui,
                                drag_left_width,
                                maximized,
                            );
                            let capsule = crate::app::native_titlebar::project_capsule_ui(
                                ui,
                                capsule_width,
                                &self.shell.project_title,
                            );
                            if capsule.clicked() {
                                self.shell
                                    .project_panel_interaction
                                    .toggle_pinned(ctx, &mut self.shell.project_panel_open);
                            }
                            crate::app::native_titlebar::titlebar_drag_zone(
                                ui,
                                drag_right_width,
                                maximized,
                            );
                        },
                    );
                    if studio_actions_visible {
                        let block_width =
                            (ui.available_width() - controls_width - action_width - action_gap)
                                .max(0.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(block_width, crate::app::native_titlebar::HEIGHT),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.add_space(8.0);
                                crate::app::native_titlebar::titlebar_vertical_divider(ui);
                                ui.add_space(8.0);

                                let workspaces = &mut self.workspaces;
                                let workspace = &mut workspaces.editing_studio;
                                let editor_ui = &mut workspaces.editing_studio_ui;
                                let editing_view_active = matches!(
                                    editor_ui.view,
                                    super::app_state::EditingStudioView::MontageVideo
                                        | super::app_state::EditingStudioView::Timeline
                                        | super::app_state::EditingStudioView::TextAudioWorkshop
                                        | super::app_state::EditingStudioView::AudioWorkshop
                                );
                                super::editing_studio_ui::composition_export_button(
                                    ui,
                                    workspace,
                                    editing_view_active,
                                );
                                ui.add_space(8.0);
                                super::editing_studio_editor_ui::studio_view_visibility_control(
                                    ui, ctx, workspace, editor_ui,
                                );
                                ui.add_space(8.0);
                                let composition = &workspace.composition;
                                let (status_label, status_color) = if composition.error.is_some() {
                                    (
                                        "Montage en erreur",
                                        super::editing_studio_theme::ERROR,
                                    )
                                } else if composition.loading {
                                    ("Chargement…", crate::app::studio_shell_theme::TEXT_SECONDARY)
                                } else if composition.saving {
                                    (
                                        "Enregistrement…",
                                        crate::app::studio_shell_theme::TEXT_SECONDARY,
                                    )
                                } else if composition.dirty {
                                    ("À enregistrer", crate::app::studio_shell_theme::TEXT_SECONDARY)
                                } else if composition.active.is_some() {
                                    ("Enregistré", crate::app::studio_shell_theme::ACCENT)
                                } else {
                                    ("Aucun montage", crate::app::studio_shell_theme::TEXT_SECONDARY)
                                };
                                let save_on_click =
                                    composition.dirty && !composition.saving;
                                let chip = crate::app::native_titlebar::studio_status_chip_ui(
                                    ui,
                                    status_label,
                                    status_color,
                                );
                                // La pastille d'état porte l'enregistrement : le bandeau de page a disparu.
                                if save_on_click {
                                    let chip = chip
                                        .on_hover_text("Montage non enregistré — cliquer pour enregistrer");
                                    if chip.clicked() {
                                        workspace.composition.retry_save();
                                    }
                                }
                            },
                        );
                    }
                    if workspace_actions_visible {
                        let right_panel = crate::layout::DockPosition::Right;
                        let bottom_panel = crate::layout::DockPosition::Bottom;
                        action_responses = crate::app::native_titlebar::workspace_action_buttons_ui(
                            ui,
                            crate::app::native_titlebar::ActionButtonState {
                                browser_selected: browser_screen,
                                show_context_and_panels: !browser_screen,
                                context_selected: self.shell.context_popover_pinned,
                                context_message_visible,
                                context_message_error,
                                right_panel_active: self.right_panel_control_active(),
                                right_panel_enabled: self
                                    .work_panel_dock_control_enabled(right_panel),
                                right_panel_tooltip: self.work_panel_dock_tooltip(right_panel),
                                bottom_panel_active: self.work_panel_dock_active(bottom_panel),
                                bottom_panel_enabled: self
                                    .work_panel_dock_control_enabled(bottom_panel),
                                bottom_panel_tooltip: self.work_panel_dock_tooltip(bottom_panel),
                            },
                            |ui| {
                                let tabs = self.work_panel_menu_views();
                                work_panel_add_actions = ui
                                    .allocate_ui_with_layout(
                                        egui::vec2(28.0, 26.0),
                                        egui::Layout::centered_and_justified(
                                            egui::Direction::TopDown,
                                        ),
                                        |ui| work_panel_add_menu(ui, &self.workspaces.panel, &tabs),
                                    )
                                    .inner;
                            },
                        );
                        ui.add_space(6.0);
                        crate::app::native_titlebar::titlebar_vertical_divider(ui);
                        ui.add_space(4.0);
                    }
                    if crate::app::native_titlebar::window_control_button(
                        ui,
                        crate::app::native_titlebar::WindowControl::Minimize,
                        maximized,
                    )
                    .clicked()
                    {
                        window_control = Some(crate::app::native_titlebar::WindowControl::Minimize);
                    }
                    if crate::app::native_titlebar::window_control_button(
                        ui,
                        crate::app::native_titlebar::WindowControl::Maximize,
                        maximized,
                    )
                    .clicked()
                    {
                        window_control = Some(crate::app::native_titlebar::WindowControl::Maximize);
                    }
                    if crate::app::native_titlebar::window_control_button(
                        ui,
                        crate::app::native_titlebar::WindowControl::Close,
                        maximized,
                    )
                    .clicked()
                    {
                        window_control = Some(crate::app::native_titlebar::WindowControl::Close);
                    }
                });
            });

        self.apply_application_menu_actions(ctx, menu_actions);
        if let Some(tab) = work_panel_add_actions.tab {
            self.choose_right_panel_tab(tab, ctx);
        }
        if work_panel_add_actions.new_terminal {
            self.workspaces.panel.terminal.create_tab(ctx);
            self.choose_right_panel_tab(RightPanelTab::Terminal, ctx);
        }
        if work_panel_add_actions.open_media_viewer {
            self.open_media_viewer(ctx);
        }
        self.render_active_context_access(
            ctx,
            action_responses.context_anchor,
            action_responses.context_hovered,
            action_responses.context_clicked,
        );
        if action_responses.right_panel_clicked {
            self.toggle_work_panel_dock(crate::layout::DockPosition::Right, ctx);
        }
        if action_responses.bottom_panel_clicked {
            self.toggle_work_panel_dock(crate::layout::DockPosition::Bottom, ctx);
        }
        let mut departure_authorized = false;
        if action_responses.browser_clicked {
            departure_authorized |= self.toggle_browser_screen();
        }
        match window_control {
            Some(crate::app::native_titlebar::WindowControl::Minimize) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            Some(crate::app::native_titlebar::WindowControl::Maximize) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            Some(crate::app::native_titlebar::WindowControl::Close) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
        departure_authorized
    }

    fn draw_application_menus(&mut self, ui: &mut egui::Ui) -> ApplicationMenuActions {
        let mut actions = ApplicationMenuActions::default();
        let right_panel_focus_enabled = self.right_panel_focus_control_enabled();

        ui.menu_button("Fichier", |ui| {
            if ui.button("Nouvelle production").clicked() {
                self.navigate_to_primary(Screen::Production);
                ui.close();
            }
            if ui.button("Projets").clicked() {
                self.navigate_to_primary(Screen::Projects);
                ui.close();
            }
            if ui.button("Importer les projets").clicked() {
                self.shell.screen = Screen::Import;
                ui.close();
            }
            ui.separator();
            if ui.button("Quitter Track Content Desktop").clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                ui.close();
            }
        });
        #[cfg(windows)]
        ui.add_space(7.0);
        ui.menu_button("Modifier", |ui| {
            let can_copy_project = !self.shell.project_id.is_empty();
            if ui
                .add_enabled(
                    can_copy_project,
                    egui::Button::new("Copier le projectId actif"),
                )
                .clicked()
            {
                ui.ctx().copy_text(self.shell.project_id.clone());
                ui.close();
            }
            let can_copy_draft = !self.shell.draft_id.is_empty();
            if ui
                .add_enabled(
                    can_copy_draft,
                    egui::Button::new("Copier le draftId CapCut lié"),
                )
                .clicked()
            {
                ui.ctx().copy_text(self.shell.draft_id.clone());
                ui.close();
            }
            if ui.button("Effacer les recherches").clicked() {
                self.shell.module_search.clear();
                self.scripts.search.clear();
                self.shell.operations_search.clear();
                self.dossier.search.clear();
                self.media.search_query.clear();
                self.capcut.history_search.clear();
                self.speech.search.clear();
                ui.close();
            }
        });
        #[cfg(windows)]
        ui.add_space(7.0);
        ui.menu_button("Affichage", |ui| {
            if ui
                .add_enabled(
                    right_panel_focus_enabled,
                    egui::Button::new(if self.workspaces.panel.expanded {
                        "Restaurer la disposition côte à côte"
                    } else {
                        "Agrandir le panneau"
                    }),
                )
                .on_hover_text(if self.workspaces.panel.expanded {
                    "Restaurer les dimensions normales du panneau; ses sessions restent ouvertes."
                } else {
                    "Étendre le panneau sur la zone de travail."
                })
                .clicked()
            {
                actions.toggle_right_panel_focus = true;
                ui.close();
            }
            if ui
                .button(if self.shell.layout_preferences.panel_visible {
                    "Masquer le panneau  Ctrl+J"
                } else {
                    "Afficher le panneau  Ctrl+J"
                })
                .clicked()
            {
                actions.toggle_work_panel = true;
                ui.close();
            }
            if ui.button("Ouvrir l’onglet Terminal").clicked() {
                actions.toggle_terminal = true;
                ui.close();
            }
            ui.separator();
            if ui
                .button(if self.shell.layout_preferences.navigation_visible {
                    "Fermer la bibliothèque de modules"
                } else {
                    "Ouvrir la bibliothèque de modules"
                })
                .clicked()
            {
                self.toggle_navigation_panel();
                ui.close();
            }
            ui.separator();
            if ui.button("Studio de montage").clicked() {
                self.navigate_to_primary(Screen::EditingStudio);
                ui.close();
            }
            if ui.button("Accueil agents").clicked() {
                self.navigate_to_primary(Screen::Home);
                ui.close();
            }
            if ui.button("Navigateur").clicked() {
                self.navigate_to_primary(Screen::Browser);
                ui.close();
            }
            if ui.button("Outils web").clicked() {
                self.navigate_to_primary(Screen::Tools);
                ui.close();
            }
            if ui.button("HyperFrames Studio").clicked() {
                self.navigate_to_primary(Screen::HyperframesStudio);
                ui.close();
            }
            ui.separator();
            if ui.button("Projets").clicked() {
                self.navigate_to_primary(Screen::Projects);
                ui.close();
            }
            if ui.button("Nouvelle production").clicked() {
                self.navigate_to_primary(Screen::Production);
                ui.close();
            }
            if ui.button("Opérations et résultats").clicked() {
                self.shell.screen = Screen::History;
                self.refresh_operations();
                ui.close();
            }
            if ui.button("Sites et médias").clicked() {
                self.navigate_to_primary(Screen::Sites);
                ui.close();
            }
            if ui.button("Scripts agents").clicked() {
                self.shell.selected_tool_id = "scripts".to_owned();
                self.shell.screen = Screen::Module;
                ui.close();
            }
        });
        #[cfg(windows)]
        ui.add_space(7.0);
        ui.menu_button("Aide", |ui| {
            if ui.button("Paramètres et informations").clicked() {
                self.shell.screen = Screen::Settings;
                ui.close();
            }
        });
        actions
    }

    fn apply_application_menu_actions(
        &mut self,
        ctx: &egui::Context,
        actions: ApplicationMenuActions,
    ) {
        if actions.toggle_terminal {
            self.open_terminal_tab(ctx);
        }
        if actions.toggle_work_panel {
            self.toggle_work_panel_visibility(ctx);
        }
        if actions.toggle_right_panel_focus {
            self.toggle_right_panel_focus(ctx);
        }
    }

    pub(super) fn top_toolbar(&mut self, ctx: &egui::Context) -> bool {
        if self.shell.screen == Screen::Tools {
            self.shell.primary_section_popup_open = false;
            self.shell.active_project_selector_popup_open = false;
            return self.tools_mode_bar(ctx);
        }
        #[cfg(windows)]
        if self.shell.screen == Screen::EditingStudio {
            // The Windows title bar keeps navigation available while the Studio row is hidden.
            return false;
        }
        let browser_screen = self.shell.screen == Screen::Browser;
        if browser_screen {
            let mut primary_open = false;
            #[cfg(windows)]
            let project_open = false;
            #[cfg(not(windows))]
            let mut project_open = false;
            #[cfg(windows)]
            let selected: Option<crate::storage::ProjectRegistryProjection> = None;
            #[cfg(not(windows))]
            let mut selected: Option<crate::storage::ProjectRegistryProjection> = None;
            let mut section = None;
            #[cfg(not(windows))]
            let project_selector_was_open = self.shell.project_selector_popup_was_open;
            if !cfg!(windows) {
                egui::TopBottomPanel::top("browser-global-project")
                    .frame(
                        egui::Frame::new()
                            .fill(ctx.style().visuals.window_fill)
                            .inner_margin(egui::Margin::symmetric(14, 4)),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            section =
                                primary_section_selector(ui, Screen::Browser, &mut primary_open);
                            ui.separator();
                            #[cfg(not(windows))]
                            {
                                (selected, project_open) = active_project_selector(
                                    ui,
                                    &self.project_catalog.registry_projects,
                                    &self.shell.project_id,
                                    &self.shell.project_title,
                                    &mut self.shell.project_selector_search_query,
                                    project_selector_was_open,
                                    false,
                                );
                            }
                        });
                    });
            }
            self.shell.primary_section_popup_open = primary_open;
            self.shell.active_project_selector_popup_open = project_open;
            self.shell.project_selector_popup_was_open = project_open;
            if let Some(project) = selected {
                self.activate_project_identity(
                    &project.project_id,
                    &project.title,
                    project.draft_id.as_deref().unwrap_or_default(),
                );
            }
            match section {
                Some(PrimarySectionAction::Native) => {
                    self.switch_to_native_mode();
                }
                Some(PrimarySectionAction::EditingStudio) => {
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
                }
                _ => {}
            }
            return false;
        }
        #[cfg(not(windows))]
        let mut return_to_native_mode = false;
        #[cfg(not(windows))]
        let mut requested_studio = false;
        #[cfg(not(windows))]
        let mut requested_browser = false;
        let mut inline_tab_departure_authorized = false;
        #[cfg(windows)]
        let primary_section_popup_open = false;
        #[cfg(not(windows))]
        let mut primary_section_popup_open = false;
        let active_project_selector_popup_open = false;
        #[cfg(not(windows))]
        let mut requested_work_panel_dock = None;
        #[cfg(not(windows))]
        let mut requested_work_panel_tab = None;
        #[cfg(not(windows))]
        let mut requested_new_terminal = false;
        #[cfg(not(windows))]
        let mut requested_open_media_viewer = false;
        #[cfg(not(windows))]
        let mut context_anchor = None;
        #[cfg(not(windows))]
        let mut context_hovered = false;
        #[cfg(not(windows))]
        let mut context_clicked = false;
        let panel_controls_available = !browser_screen;
        #[cfg(not(windows))]
        let right_panel_active = panel_controls_available && self.right_panel_control_active();
        #[cfg(not(windows))]
        let right_panel_enabled = panel_controls_available
            && self.work_panel_dock_control_enabled(crate::layout::DockPosition::Right);
        #[cfg(not(windows))]
        let bottom_panel_enabled = panel_controls_available
            && self.work_panel_dock_control_enabled(crate::layout::DockPosition::Bottom);
        #[cfg(not(windows))]
        let bottom_panel_active = panel_controls_available
            && self.work_panel_dock_active(crate::layout::DockPosition::Bottom);
        #[cfg(not(windows))]
        let mut menu_actions = ApplicationMenuActions::default();
        let show_application_toolbar = !(cfg!(windows) && self.shell.screen == Screen::EditingStudio);
        if show_application_toolbar {
            egui::TopBottomPanel::top("application-toolbar")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.window_fill)
                    .inner_margin(egui::Margin::symmetric(14, 2)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Keep the browser workspace focused on its page controls.
                    if !browser_screen {
                        #[cfg(not(windows))]
                        {
                            menu_actions = self.draw_application_menus(ui);
                            ui.separator();
                        }
                        let tab_width = if cfg!(windows) {
                            ui.available_width()
                        } else {
                            (ui.available_width() - 560.0).clamp(120.0, 920.0)
                        };
                        ui.allocate_ui_with_layout(
                            egui::vec2(tab_width, ui.available_height()),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                inline_tab_departure_authorized |= self.workspace_tab_strip(ui);
                            },
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        #[cfg(windows)]
                        let _ = ui;
                        #[cfg(not(windows))]
                        if !browser_screen {
                            if let Some(action) = primary_section_selector(
                                ui,
                                self.shell.screen,
                                &mut primary_section_popup_open,
                            ) {
                                match action {
                                    PrimarySectionAction::Native => return_to_native_mode = true,
                                    PrimarySectionAction::EditingStudio => requested_studio = true,
                                    PrimarySectionAction::Browser => requested_browser = true,
                                }
                            }
                        }
                        if panel_controls_available {
                            #[cfg(not(windows))]
                            {
                                ui.separator();
                                if crate::shell_icons::icon_button(
                                    ui,
                                    crate::shell_icons::Icon::BottomPanel,
                                    bottom_panel_active,
                                    bottom_panel_enabled,
                                    self.work_panel_dock_tooltip(
                                        crate::layout::DockPosition::Bottom,
                                    ),
                                    egui::vec2(32.0, 30.0),
                                    None,
                                )
                                .clicked()
                                {
                                    requested_work_panel_dock =
                                        Some(crate::layout::DockPosition::Bottom);
                                }
                                if crate::shell_icons::icon_button(
                                    ui,
                                    crate::shell_icons::Icon::RightPanel,
                                    right_panel_active,
                                    right_panel_enabled,
                                    self.work_panel_dock_tooltip(
                                        crate::layout::DockPosition::Right,
                                    ),
                                    egui::vec2(32.0, 30.0),
                                    None,
                                )
                                .clicked()
                                {
                                    requested_work_panel_dock =
                                        Some(crate::layout::DockPosition::Right);
                                }
                            }
                            #[cfg(not(windows))]
                            {
                                let actions = work_panel_add_menu(
                                    ui,
                                    &self.workspaces.panel,
                                    &self.work_panel_menu_views(),
                                );
                                requested_work_panel_tab = actions.tab;
                                requested_new_terminal = actions.new_terminal;
                                requested_open_media_viewer = actions.open_media_viewer;
                            }
                        }
                        #[cfg(not(windows))]
                        if !browser_screen {
                            let context_response = crate::shell_icons::icon_button(
                                ui,
                                crate::shell_icons::Icon::Context,
                                self.shell.context_popover_pinned,
                                true,
                                "Contexte actif",
                                egui::vec2(32.0, 30.0),
                                None,
                            );
                            context_anchor = Some(context_response.rect);
                            context_hovered = context_response.hovered();
                            context_clicked = context_response.clicked();
                        }
                        #[cfg(not(windows))]
                        if crate::shell_icons::icon_button(
                            ui,
                            crate::shell_icons::Icon::Browser,
                            self.shell.screen == Screen::Browser,
                            true,
                            if browser_screen {
                                "Revenir à l’écran précédent"
                            } else {
                                "Ouvrir le navigateur intégré"
                            },
                            egui::vec2(32.0, 30.0),
                            None,
                        )
                        .clicked()
                        {
                            requested_browser = true;
                        }
                    });
                });
            });
        }
        self.shell.primary_section_popup_open = primary_section_popup_open;
        self.shell.active_project_selector_popup_open = active_project_selector_popup_open;
        self.shell.project_selector_popup_was_open = active_project_selector_popup_open;
        #[cfg(not(windows))]
        self.apply_application_menu_actions(ctx, menu_actions);
        #[cfg(not(windows))]
        self.render_active_context_access(ctx, context_anchor, context_hovered, context_clicked);
        #[cfg(not(windows))]
        if let Some(dock) = requested_work_panel_dock {
            self.toggle_work_panel_dock(dock, ctx);
        }
        #[cfg(not(windows))]
        if let Some(tab) = requested_work_panel_tab {
            self.choose_right_panel_tab(tab, ctx);
        }
        #[cfg(not(windows))]
        if requested_new_terminal {
            self.workspaces.panel.terminal.create_tab(ctx);
            self.choose_right_panel_tab(RightPanelTab::Terminal, ctx);
        }
        #[cfg(not(windows))]
        if requested_open_media_viewer {
            self.open_media_viewer(ctx);
        }
        #[cfg(not(windows))]
        {
            if requested_browser {
                return self.toggle_browser_screen();
            }
            if requested_studio {
                return self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
            }
            if return_to_native_mode {
                return self.switch_to_native_mode() || inline_tab_departure_authorized;
            }
        }
        inline_tab_departure_authorized
    }

    fn workspace_tab_strip(&mut self, ui: &mut egui::Ui) -> bool {
        self.sync_active_tab_from_screen();
        let tabs = self.shell.open_tabs.clone();
        let mut close_tab_index = None;
        let mut activate_tab_index = None;
        let mut open_new_target = None;
        let enabled = self.workspaces.pending_screen_after_tools.is_none();
        ui.add_enabled_ui(enabled, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("workspace-tabs-scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (index, tab) in tabs.iter().enumerate() {
                            let (title, icon) = self.workspace_tab_label(index, tab);
                            let selected = self.shell.active_tab_index == index
                                && self.shell.screen == tab.screen;
                            let accent = ui.visuals().selection.stroke.color;
                            let icon_color = if selected {
                                accent
                            } else {
                                ui.visuals().text_color()
                            };
                            let text_color = ui.visuals().text_color();

                            let label_width = ui
                                .painter()
                                .layout_no_wrap(
                                    title.clone(),
                                    egui::FontId::proportional(12.5),
                                    text_color,
                                )
                                .size()
                                .x;
                            let tab_size = egui::vec2(label_width + 54.0, 26.0);
                            let (tab_rect, tab_response) =
                                ui.allocate_exact_size(tab_size, egui::Sense::click());

                            // Paint the capsule before its contents so hover never covers text.
                            if selected {
                                ui.painter().rect_filled(
                                    tab_rect,
                                    egui::CornerRadius::same(6),
                                    ui.visuals().selection.bg_fill,
                                );
                                ui.painter().rect_stroke(
                                    tab_rect,
                                    egui::CornerRadius::same(6),
                                    egui::Stroke::new(1.0, accent),
                                    egui::StrokeKind::Inside,
                                );
                            } else if tab_response.hovered() {
                                ui.painter().rect_filled(
                                    tab_rect,
                                    egui::CornerRadius::same(6),
                                    ui.visuals().widgets.hovered.bg_fill,
                                );
                                ui.painter().rect_stroke(
                                    tab_rect,
                                    egui::CornerRadius::same(6),
                                    ui.visuals().widgets.hovered.bg_stroke,
                                    egui::StrokeKind::Inside,
                                );
                            } else {
                                ui.painter().rect_filled(
                                    tab_rect,
                                    egui::CornerRadius::same(6),
                                    ui.visuals().faint_bg_color,
                                );
                                ui.painter().rect_stroke(
                                    tab_rect,
                                    egui::CornerRadius::same(6),
                                    ui.visuals().widgets.noninteractive.bg_stroke,
                                    egui::StrokeKind::Inside,
                                );
                            }

                            let mut close_clicked = false;
                            let mut close_hovered = false;
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .id_salt(("workspace-tab-content", index))
                                    .max_rect(tab_rect.shrink2(egui::vec2(7.0, 2.0)))
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;

                                    // Icône compacte 15×15
                                    let (icon_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(15.0, 15.0),
                                        egui::Sense::hover(),
                                    );
                                    crate::shell_icons::paint(
                                        ui.painter(),
                                        icon_rect,
                                        icon,
                                        icon_color,
                                    );

                                    // Libellé mono-ligne, sans retour à la ligne
                                    let label = if selected {
                                        egui::RichText::new(&title)
                                            .size(12.5)
                                            .strong()
                                            .color(text_color)
                                    } else {
                                        egui::RichText::new(&title).size(12.5).color(text_color)
                                    };
                                    ui.add(
                                        egui::Label::new(label)
                                            .wrap_mode(egui::TextWrapMode::Extend),
                                    );

                                    // Micro-bouton de fermeture vectoriel (16×16)
                                    let (close_rect, close_response) = ui.allocate_exact_size(
                                        egui::vec2(16.0, 16.0),
                                        egui::Sense::click(),
                                    );
                                    let close_response = close_response
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Fermer l’onglet");
                                    close_response.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Button,
                                            ui.is_enabled(),
                                            "Fermer l’onglet",
                                        )
                                    });
                                    close_hovered = close_response.hovered();
                                    if close_hovered {
                                        ui.painter().rect_filled(
                                            close_rect,
                                            egui::CornerRadius::same(4),
                                            ui.visuals().widgets.hovered.bg_fill,
                                        );
                                    }
                                    let cross_color = if close_hovered {
                                        ui.visuals().text_color()
                                    } else if selected {
                                        accent
                                    } else {
                                        ui.visuals().weak_text_color()
                                    };
                                    // The icon painter already leaves a 1.5 pt inset; use the full
                                    // hitbox so the close glyph matches the 6 pt mockup mark.
                                    crate::shell_icons::paint(
                                        ui.painter(),
                                        close_rect,
                                        crate::shell_icons::Icon::Close,
                                        cross_color,
                                    );
                                    close_clicked = close_response.clicked();
                                },
                            );

                            if close_clicked {
                                close_tab_index = Some(index);
                            }

                            let tab_response =
                                tab_response.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let tab_response = if close_hovered {
                                tab_response
                            } else {
                                tab_response.on_hover_text(if selected {
                                    format!("{title} · onglet actif")
                                } else {
                                    title.clone()
                                })
                            };
                            if close_tab_index.is_none() && tab_response.clicked() {
                                activate_tab_index = Some(index);
                            }
                        }

                        let add_response = ui.menu_button("+", |ui| {
                            ui.set_min_width(200.0);
                            ui.label(
                                egui::RichText::new("ESPACES PRINCIPAUX")
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            );
                            if ui.button("Studio de montage").clicked() {
                                open_new_target =
                                    Some(WorkspaceTab::for_screen(Screen::EditingStudio));
                                ui.close();
                            }
                            if ui.button("Accueil agents").clicked() {
                                open_new_target = Some(WorkspaceTab::for_screen(Screen::Home));
                                ui.close();
                            }
                            if ui.button("Navigateur").clicked() {
                                open_new_target =
                                    Some(WorkspaceTab::browser(BrowserSurface::Navigator));
                                ui.close();
                            }
                            if ui.button("Outils web").clicked() {
                                open_new_target =
                                    Some(WorkspaceTab::browser(BrowserSurface::Tools));
                                ui.close();
                            }
                            if ui.button("HyperFrames Studio").clicked() {
                                open_new_target =
                                    Some(WorkspaceTab::browser(BrowserSurface::HyperframesStudio));
                                ui.close();
                            }
                            ui.separator();
                            ui.label(
                                egui::RichText::new("VUES DE PRODUCTION")
                                    .small()
                                    .color(ui.visuals().weak_text_color()),
                            );
                            if ui.button("Projets").clicked() {
                                open_new_target = Some(WorkspaceTab::for_screen(Screen::Projects));
                                ui.close();
                            }
                            if ui.button("Nouvelle production").clicked() {
                                open_new_target =
                                    Some(WorkspaceTab::for_screen(Screen::Production));
                                ui.close();
                            }
                            if ui.button("Opérations et résultats").clicked() {
                                open_new_target = Some(WorkspaceTab::for_screen(Screen::History));
                                ui.close();
                            }
                            if ui.button("Sites et médias").clicked() {
                                open_new_target = Some(WorkspaceTab::for_screen(Screen::Sites));
                                ui.close();
                            }
                            if ui.button("Scripts agents").clicked() {
                                open_new_target = Some(WorkspaceTab::module("scripts"));
                                ui.close();
                            }
                        });
                        add_response
                            .response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text("Ouvrir une vue ou un espace de travail");
                    });
                });
        });
        let mut tools_departure_authorized = false;
        if let Some(target) = open_new_target {
            tools_departure_authorized |= self.open_or_focus_tab(target);
        }
        if let Some(index) = activate_tab_index {
            let surface = self.shell.open_tabs[index].browser_surface;
            tools_departure_authorized |= self.request_tab_activation(index, surface);
        }
        if let Some(index) = close_tab_index {
            tools_departure_authorized |= self.close_tab(index);
        }
        tools_departure_authorized
    }

    pub(super) fn tab_bar(&mut self, ctx: &egui::Context) -> bool {
        if self.shell.screen != Screen::Tools {
            return false;
        }
        let mut tools_departure_authorized = false;
        #[cfg(windows)]
        let mut requested_work_panel_tab = None;
        #[cfg(windows)]
        let mut requested_new_terminal = false;
        #[cfg(windows)]
        let mut requested_open_media_viewer = false;
        egui::TopBottomPanel::top("primary-tabs")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    #[cfg(windows)]
                    {
                        ui.add_space(6.0);
                        let actions = work_panel_add_menu(
                            ui,
                            &self.workspaces.panel,
                            &self.work_panel_menu_views(),
                        );
                        requested_work_panel_tab = actions.tab;
                        requested_new_terminal = actions.new_terminal;
                        requested_open_media_viewer = actions.open_media_viewer;
                        ui.add_space(8.0);
                    }
                    tools_departure_authorized |= self.workspace_tab_strip(ui);
                });
            });

        #[cfg(windows)]
        {
            self.shell.active_project_selector_popup_open = false;
            self.shell.project_selector_popup_was_open = false;
            if let Some(tab) = requested_work_panel_tab {
                let was_tools_screen = self.tools_surface_active();
                self.choose_right_panel_tab(tab, ctx);
                tools_departure_authorized |= was_tools_screen && !self.tools_surface_active();
            }
            if requested_new_terminal {
                self.workspaces.panel.terminal.create_tab(ctx);
                self.choose_right_panel_tab(RightPanelTab::Terminal, ctx);
            }
            if requested_open_media_viewer {
                self.open_media_viewer(ctx);
            }
        }
        tools_departure_authorized
    }

    #[cfg(windows)]
    pub(super) fn active_project_sidebar(&mut self, ctx: &egui::Context) -> bool {
        #[cfg(feature = "gui-diagnostics")]
        if std::mem::take(&mut self.diagnostic_open_project_picker) {
            self.shell
                .project_panel_interaction
                .pin_open(&mut self.shell.project_panel_open);
        }

        let panel_open = self.shell.project_panel_open;
        let screen = self.shell.screen;
        let mut primary_section_popup_open = false;
        let mut requested_primary_section = None;
        let sidebar = super::project_selector_ui::active_project_sidebar(
            ctx,
            panel_open,
            &self.project_catalog.registry_projects,
            &self.shell.project_id,
            &mut self.shell.project_selector_search_query,
            &self.workspaces.editing_studio,
            &self.workspaces.editing_studio_ui,
            |ui| {
                requested_primary_section =
                    sidebar_workspace_title_selector(ui, screen, &mut primary_section_popup_open);
            },
        );
        self.shell
            .project_panel_interaction
            .update_hover_visibility(ctx, sidebar.rect, &mut self.shell.project_panel_open);
        if panel_open {
            self.shell.primary_section_popup_open = primary_section_popup_open;
        }

        let tools_departure_authorized = match requested_primary_section {
            Some(PrimarySectionAction::Native) => self.switch_to_native_mode(),
            Some(PrimarySectionAction::EditingStudio) => {
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio))
            }
            Some(PrimarySectionAction::Browser) => {
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Browser))
            }
            None => false,
        };

        let sidebar_departure_authorized = match sidebar.request {
            Some(super::project_selector_ui::ProjectSidebarRequest::OpenDossiersModule) => {
                self.open_or_focus_tab(WorkspaceTab::module("dossiers"))
            }
            Some(super::project_selector_ui::ProjectSidebarRequest::NewBlankComposition) => {
                let project_id = self.workspaces.editing_studio.project_id.clone();
                self.workspaces.editing_studio_ui.view =
                    crate::app::app_state::EditingStudioView::MontageVideo;
                self.workspaces.editing_studio_ui.design_board_open = false;
                self.workspaces.editing_studio_ui.library_drawer_open = false;
                self.workspaces
                    .editing_studio
                    .composition
                    .create_blank(&project_id);
                self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio))
            }
            Some(super::project_selector_ui::ProjectSidebarRequest::StudioViewSelected(view)) => {
                self.workspaces.editing_studio_ui.view = view;
                self.workspaces.editing_studio_ui.design_board_open = false;
                if self.shell.screen != Screen::EditingStudio {
                    self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio))
                } else {
                    ctx.request_repaint();
                    false
                }
            }
            None => false,
        };
        let tools_departure_authorized = tools_departure_authorized || sidebar_departure_authorized;

        if let Some(project) = sidebar.selected_project {
            if let Err(error) = self.try_activate_project_identity(
                &project.project_id,
                &project.title,
                project.draft_id.as_deref().unwrap_or_default(),
            ) {
                self.shell.error = Some(error);
            }
        }
        tools_departure_authorized
    }

    pub(super) fn navigation_rail(&mut self, ctx: &egui::Context) {
        let mut selected_screen = None;
        let mut toggle_library = false;
        egui::SidePanel::left("navigation-rail")
            .exact_width(76.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
            .show(ctx, |ui| {
                ui.add_space(14.0);
                let rail_button = |ui: &mut egui::Ui,
                                   icon: crate::shell_icons::Icon,
                                   tooltip: &str,
                                   selected: bool,
                                   enabled: bool| {
                    crate::shell_icons::rail_button(ui, icon, tooltip, selected, enabled)
                };
                egui::ScrollArea::vertical()
                    .id_salt("navigation-rail-destinations")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            for entry in NAVIGATION_RAIL_ORDER {
                                match entry {
                                    NavigationRailEntry::Library => {
                                        if rail_button(
                                            ui,
                                            crate::shell_icons::Icon::Navigation,
                                            "Bibliothèque des modules et ressources",
                                            self.shell.layout_preferences.navigation_visible,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            toggle_library = true;
                                        }
                                        ui.add_space(4.0);
                                    }
                                    NavigationRailEntry::Separator => {
                                        ui.separator();
                                    }
                                    NavigationRailEntry::Destination {
                                        screen,
                                        icon,
                                        tooltip,
                                    } => {
                                        if rail_button(
                                            ui,
                                            icon,
                                            tooltip,
                                            self.shell.screen == screen,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            selected_screen = Some(screen);
                                        }
                                        ui.add_space(4.0);
                                    }
                                    NavigationRailEntry::Settings => {
                                        if rail_button(
                                            ui,
                                            crate::shell_icons::Icon::Settings,
                                            "Paramètres",
                                            self.shell.screen == Screen::Settings,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            selected_screen = Some(Screen::Settings);
                                        }
                                    }
                                }
                            }
                        });
                    });
            });
        if toggle_library {
            self.toggle_navigation_panel();
        }
        if let Some(screen) = selected_screen {
            self.open_navigation_destination(screen);
        }
    }

    pub(super) fn sidebar(&mut self, ctx: &egui::Context, width: f32) -> Option<f32> {
        let available = ctx.available_rect();
        let mut close_library = false;
        egui::Area::new(egui::Id::new("navigation-library-drawer"))
            .order(egui::Order::Foreground)
            .fixed_pos(available.min)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(ctx.style().visuals.window_fill)
                    .stroke(ctx.style().visuals.widgets.noninteractive.bg_stroke)
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.set_width(width.clamp(260.0, 360.0));
                        ui.set_min_height(available.height());
                        ui.add_space(5.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("Bibliothèque").size(19.0).strong());
                                ui.small("Modules de production · ressources de référence");
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if crate::shell_icons::icon_button(
                                        ui,
                                        crate::shell_icons::Icon::Close,
                                        false,
                                        true,
                                        "Fermer la bibliothèque",
                                        egui::vec2(28.0, 28.0),
                                        None,
                                    )
                                    .clicked()
                                    {
                                        close_library = true;
                                    }
                                },
                            );
                        });
                        ui.separator();
                        let mut clear_module_search = false;
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.shell.module_search)
                                    .desired_width(ui.available_width() - 30.0)
                                    .hint_text("Rechercher un module ou une ressource…"),
                            );
                            if !self.shell.module_search.is_empty()
                                && ui.small_button("×").clicked()
                            {
                                clear_module_search = true;
                            }
                        });
                        if clear_module_search {
                            self.shell.module_search.clear();
                        }
                        let module_matches =
                            crate::tool_catalog::search_modules(&self.shell.module_search);
                        let reference_matches =
                            crate::tool_catalog::search_reference_pages(&self.shell.module_search);
                        ui.small(format!(
                            "{} module(s) · {} ressource(s)",
                            module_matches.len(),
                            reference_matches.len()
                        ));
                        let mut current_tab_navigation = None;
                        let mut new_tab_navigation = None;
                        egui::ScrollArea::vertical()
                            .id_salt("sidebar-modules-and-references")
                            .max_height((ui.available_height() - 110.0).max(120.0))
                            .show(ui, |ui| {
                                for module in &module_matches {
                                    let selected = self.shell.screen == Screen::Module
                                        && self.shell.selected_tool_id == module.id;
                                    ui.horizontal(|ui| {
                                        if crate::shell_icons::icon_button(
                                            ui,
                                            crate::shell_icons::Icon::NewTab,
                                            false,
                                            true,
                                            "Ouvrir ce module dans un nouvel onglet",
                                            egui::vec2(20.0, 20.0),
                                            None,
                                        )
                                        .clicked()
                                        {
                                            new_tab_navigation =
                                                Some(WorkspaceTab::module(module.id));
                                        }
                                        if ui
                                            .selectable_label(selected, module.title)
                                            .on_hover_text("Ouvrir ce module dans l’onglet courant")
                                            .clicked()
                                        {
                                            current_tab_navigation =
                                                Some(WorkspaceTab::module(module.id));
                                        }
                                    });
                                }
                                if module_matches.is_empty() {
                                    ui.small("Aucun module correspondant.");
                                }
                                if !reference_matches.is_empty() {
                                    ui.separator();
                                    ui.small("RESSOURCES DE RÉFÉRENCE");
                                }
                                for page in &reference_matches {
                                    let selected = self.shell.screen == Screen::Reference
                                        && self.shell.selected_reference_id == page.id;
                                    ui.horizontal(|ui| {
                                        if crate::shell_icons::icon_button(
                                            ui,
                                            crate::shell_icons::Icon::NewTab,
                                            false,
                                            true,
                                            "Ouvrir cette ressource dans un nouvel onglet",
                                            egui::vec2(20.0, 20.0),
                                            None,
                                        )
                                        .clicked()
                                        {
                                            new_tab_navigation =
                                                Some(WorkspaceTab::reference(page.id));
                                        }
                                        if ui
                                            .selectable_label(selected, page.title)
                                            .on_hover_text(
                                                "Ouvrir cette ressource dans l’onglet courant",
                                            )
                                            .clicked()
                                        {
                                            current_tab_navigation =
                                                Some(WorkspaceTab::reference(page.id));
                                        }
                                    });
                                }
                            });
                        if let Some(target) = new_tab_navigation {
                            self.open_new_tab(target);
                        } else if let Some(target) = current_tab_navigation {
                            self.navigate_current_tab(target);
                        }
                        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                            ui.separator();
                            if let Some(active) = self
                                .project_catalog
                                .projects
                                .iter()
                                .find(|project| project.project_id == self.shell.project_id)
                            {
                                let label = if active.project_id == "gui-fixture"
                                    && active.draft_id.as_deref() == Some("GUI-FIXTURE-DRAFT")
                                {
                                    "Démonstration"
                                } else {
                                    "Projet actif"
                                };
                                ui.small(format!("{label} · {}", active.title));
                            } else {
                                ui.small("Aucun projet actif");
                            }
                            ui.small("Rust · egui · SQLite");
                        });
                    });
            });
        if close_library {
            self.toggle_navigation_panel();
        }
        None
    }

    fn active_context_signature(&self) -> String {
        let module_id = if self.shell.screen == Screen::Module {
            self.shell.selected_tool_id.as_str()
        } else {
            ""
        };
        format!(
            "{}|{}|{}|{}|{}",
            self.screen_context_title(),
            module_id,
            self.shell.project_id,
            self.shell.draft_id,
            self.shell.project_title
        )
    }

    fn active_context_notification_text(&self) -> String {
        let screen_title = if self.shell.screen == Screen::Module {
            crate::tool_catalog::find_module(&self.shell.selected_tool_id)
                .map(|module| module.title)
                .unwrap_or("Module de production")
        } else {
            self.screen_context_title()
        };
        if self.shell.project_title.trim().is_empty() {
            screen_title.to_owned()
        } else {
            format!("{screen_title} · {}", self.shell.project_title.trim())
        }
    }

    fn track_active_context_change(&mut self, ctx: &egui::Context) {
        let signature = self.active_context_signature();
        if self
            .shell
            .active_context_signature
            .as_ref()
            .is_some_and(|previous| previous != &signature)
        {
            let now = Instant::now();
            self.shell.context_notification_text = self.active_context_notification_text();
            self.shell.context_notification_started_at = Some(now);
            self.shell.context_notification_until = Some(now + Duration::from_secs(3));
            ctx.request_repaint_after(Duration::from_secs(3));
        }
        self.shell.active_context_signature = Some(signature);
    }

    fn render_active_context_access(
        &mut self,
        ctx: &egui::Context,
        anchor: Option<egui::Rect>,
        anchor_hovered: bool,
        anchor_clicked: bool,
    ) {
        let Some(anchor) = anchor else {
            return;
        };
        self.track_active_context_change(ctx);

        let now = Instant::now();
        let pointer_position = ctx.input(|input| input.pointer.interact_pos());
        let pointer_over_previous_popup = self
            .shell
            .context_popup_rect
            .is_some_and(|rect| pointer_position.is_some_and(|position| rect.contains(position)));
        let escape_pressed = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        if escape_pressed {
            self.shell.context_popover_pinned = false;
            self.shell.context_hover_suppressed = true;
            self.shell.context_hover_until = None;
        }

        if anchor_clicked {
            if self.shell.context_popover_pinned {
                self.shell.context_popover_pinned = false;
                self.shell.context_hover_suppressed = true;
                self.shell.context_hover_until = None;
            } else {
                self.shell.context_popover_pinned = true;
                self.shell.context_hover_suppressed = false;
            }
        }

        if !anchor_hovered && !pointer_over_previous_popup {
            self.shell.context_hover_suppressed = false;
        }
        if anchor_hovered && !self.shell.context_hover_suppressed {
            self.shell.context_hover_until = Some(now + Duration::from_millis(220));
        } else if pointer_over_previous_popup && !self.shell.context_hover_suppressed {
            self.shell.context_hover_until = Some(now + Duration::from_millis(220));
        }

        let outside_click = ctx.input(|input| {
            input.pointer.button_pressed(egui::PointerButton::Primary)
                && input.pointer.interact_pos().is_some_and(|position| {
                    !anchor.contains(position)
                        && !self
                            .shell
                            .context_popup_rect
                            .is_some_and(|rect| rect.contains(position))
                })
        });
        if self.shell.context_popover_pinned && outside_click {
            self.shell.context_popover_pinned = false;
            self.shell.context_hover_until = None;
        }

        let hover_open = !self.shell.context_hover_suppressed
            && self
                .shell
                .context_hover_until
                .is_some_and(|deadline| deadline > now);
        let show_popover = self.shell.context_popover_pinned || hover_open;
        let screen_rect = ctx.viewport_rect();
        let popup_width = 378.0_f32.min((screen_rect.width() - 16.0).max(240.0));
        let popup_max_height = (screen_rect.height() * 0.58).clamp(240.0, 520.0);
        let titlebar_anchor = cfg!(windows) && anchor.top() < crate::app::native_titlebar::HEIGHT;
        let popup_anchor_bottom = anchor.bottom()
            + if titlebar_anchor {
                crate::app::native_titlebar::HEIGHT
            } else {
                0.0
            };
        let popup_position = egui::pos2(
            (anchor.right() - popup_width).clamp(
                screen_rect.left() + 8.0,
                (screen_rect.right() - popup_width - 8.0).max(screen_rect.left() + 8.0),
            ),
            (popup_anchor_bottom + 7.0)
                .min(screen_rect.bottom() - popup_max_height - 8.0)
                .max(screen_rect.top() + 8.0),
        );

        if show_popover {
            let output = egui::Area::new(egui::Id::new("active-context-popover"))
                .order(egui::Order::Foreground)
                .fixed_pos(popup_position)
                .show(ctx, |ui| {
                    let stroke = egui::Stroke::new(1.0, crate::ui_theme::accent(ui));
                    egui::Frame::popup(ui.style())
                        .stroke(stroke)
                        .show(ui, |ui| {
                            ui.set_width(popup_width - 16.0);
                            self.render_context_panel(ui, popup_max_height - 24.0);
                        });
                });
            self.shell.context_popup_rect = Some(output.response.rect);
            if pointer_position.is_some_and(|position| output.response.rect.contains(position)) {
                self.shell.context_hover_until = Some(now + Duration::from_millis(220));
            }
        } else {
            self.shell.context_popup_rect = None;
        }

        if !anchor_hovered && !pointer_over_previous_popup && !self.shell.context_popover_pinned {
            if let Some(remaining) = self
                .shell
                .context_hover_until
                .map(|deadline| deadline.saturating_duration_since(now))
                .filter(|remaining| !remaining.is_zero())
            {
                ctx.request_repaint_after(remaining);
            }
        }

        let notification_remaining = self
            .shell
            .context_notification_until
            .map(|deadline| deadline.saturating_duration_since(now));
        let show_notification =
            !show_popover && notification_remaining.is_some_and(|remaining| !remaining.is_zero());
        if show_notification {
            let elapsed = self
                .shell
                .context_notification_started_at
                .map(|started| now.saturating_duration_since(started))
                .unwrap_or_default();
            let fade_in = (elapsed.as_secs_f32() / 0.14).clamp(0.0, 1.0);
            let fade_in = fade_in * fade_in * (3.0 - 2.0 * fade_in);
            let remaining = notification_remaining.unwrap_or_default();
            let fade_out = (remaining.as_secs_f32() / 0.18).clamp(0.0, 1.0);
            let fade_out = fade_out * fade_out * (3.0 - 2.0 * fade_out);
            let opacity = fade_in.min(fade_out);
            if elapsed < Duration::from_millis(140) || remaining <= Duration::from_millis(180) {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
            let toast_width = 340.0_f32.min((screen_rect.width() - 16.0).max(220.0));
            let mut toast_position = egui::pos2(
                (anchor.right() - toast_width).clamp(
                    screen_rect.left() + 8.0,
                    (screen_rect.right() - toast_width - 8.0).max(screen_rect.left() + 8.0),
                ),
                (anchor.bottom() + 7.0)
                    .min(screen_rect.bottom() - 82.0)
                    .max(screen_rect.top() + 8.0),
            );
            toast_position.y += (1.0 - opacity) * 4.0;
            let mut notification_clicked = false;
            egui::Area::new(egui::Id::new("active-context-notification"))
                .order(egui::Order::Foreground)
                .fixed_pos(toast_position)
                .show(ctx, |ui| {
                    ui.set_opacity(opacity);
                    let accent = crate::ui_theme::accent(ui);
                    let frame = egui::Frame::popup(ui.style())
                        .stroke(egui::Stroke::new(1.0, accent))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(toast_width - 24.0);
                            ui.label(
                                egui::RichText::new("CONTEXTE ACTIF")
                                    .size(10.0)
                                    .strong()
                                    .color(accent),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&self.shell.context_notification_text)
                                        .size(13.0),
                                )
                                .truncate(),
                            );
                            ui.small("Cliquer pour ouvrir la fiche complète");
                        });
                    notification_clicked = ui
                        .interact(
                            frame.response.rect,
                            egui::Id::new("active-context-notification-click"),
                            egui::Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked();
                });
            if notification_clicked {
                self.shell.context_popover_pinned = true;
                self.shell.context_hover_suppressed = false;
                self.shell.context_notification_started_at = None;
                self.shell.context_notification_until = None;
            } else if let Some(remaining) = notification_remaining {
                ctx.request_repaint_after(remaining);
            }
        } else if notification_remaining.is_some_and(|remaining| remaining.is_zero()) {
            self.shell.context_notification_started_at = None;
            self.shell.context_notification_until = None;
        }
    }

    fn render_context_panel(&self, ui: &mut egui::Ui, max_height: f32) {
        egui::ScrollArea::vertical()
            .id_salt("workbench-context-panel")
            .auto_shrink([false, true])
            .max_height(max_height)
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.label(
                            egui::RichText::new("CONTEXTE ACTIF")
                                .size(10.5)
                                .strong()
                                .color(crate::ui_theme::accent(ui)),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(self.screen_context_title())
                                .size(18.0)
                                .strong(),
                        );

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(12.0);
                        super::studio_message_center::composition_render_messages_ui(
                            ui,
                            &self.workspaces.editing_studio,
                        );

                        if self.shell.screen == Screen::Module {
                            ui.add_space(10.0);
                            if let Some(module) =
                                crate::tool_catalog::find_module(&self.shell.selected_tool_id)
                            {
                                ui.label(egui::RichText::new(module.category).strong());
                                ui.label(module.summary);
                                ui.add_space(8.0);
                                ui.label(egui::RichText::new("État natif").strong());
                                ui.label(module.native_status);
                            } else {
                                ui.label("Aucun module reconnu n’est sélectionné.");
                            }
                        }

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new("Projet actif")
                                .size(11.0)
                                .strong()
                                .color(crate::ui_theme::accent(ui)),
                        );
                        ui.add_space(5.0);
                        let project = self
                            .project_catalog
                            .projects
                            .iter()
                            .find(|project| project.project_id == self.shell.project_id);
                        let project_title = project
                            .map(|project| project.title.as_str())
                            .filter(|title| !title.trim().is_empty())
                            .or_else(|| {
                                let title = self.shell.project_title.trim();
                                (!title.is_empty()).then_some(title)
                            });
                        if let Some(project_title) = project_title {
                            ui.label(egui::RichText::new(project_title).size(16.0).strong());
                            ui.add_space(6.0);
                            let capcut_associated = project.is_some_and(|project| {
                                project
                                    .draft_id
                                    .as_deref()
                                    .is_some_and(|id| !id.trim().is_empty())
                            }) || !self.shell.draft_id.trim().is_empty();
                            ui.label(
                                egui::RichText::new(if capcut_associated {
                                    "Un projet CapCut est associé."
                                } else {
                                    "Aucun projet CapCut associé."
                                })
                                .size(12.0)
                                .color(if capcut_associated {
                                    crate::ui_theme::success(ui)
                                } else {
                                    ui.visuals().weak_text_color()
                                }),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Aucun projet actif.")
                                    .size(13.0)
                                    .color(ui.visuals().weak_text_color()),
                            );
                        }
                    });
            });
    }

    pub(super) fn browser_workspace_screen(
        &mut self,
        ui: &mut egui::Ui,
        _ctx: &egui::Context,
    ) -> (Option<egui::Rect>, Option<egui::Rect>, Option<egui::Rect>) {
        if self.shell.browser_surface == BrowserSurface::Navigator {
            return (self.browser_screen(ui), None, None);
        }
        let bounds = ui.available_rect_before_wrap();
        let current_surface = self.shell.browser_surface;
        let mut requested_surface = None;
        let mut sites_browser_rect = None;
        let mut tools_browser_rect = None;
        let mut hyperframes_browser_rect = None;
        let rail_collapsed = self
            .workspaces
            .sites_workspace
            .browser_workspace_rail_collapsed();
        let rail_width = if rail_collapsed {
            crate::sites::BROWSER_WORKSPACE_COLLAPSED_RAIL_WIDTH
        } else {
            (bounds.width() * 0.19).clamp(168.0, 204.0)
        };
        let mut toggle_clicked = false;

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(bounds)
                .layout(egui::Layout::left_to_right(egui::Align::Min)),
            |root| {
                let rail_rect = root
                    .allocate_exact_size(
                        egui::vec2(rail_width, bounds.height()),
                        egui::Sense::hover(),
                    )
                    .0;
                root.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(rail_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                    |rail| {
                        if rail_collapsed {
                            let visuals = rail.visuals().clone();
                            let painter = rail.painter_at(rail_rect);
                            painter.rect_filled(
                                rail_rect,
                                egui::CornerRadius::ZERO,
                                visuals.window_fill,
                            );
                            painter.line_segment(
                                [rail_rect.right_top(), rail_rect.right_bottom()],
                                visuals.widgets.noninteractive.bg_stroke,
                            );
                            toggle_clicked = crate::shell_icons::workspace_rail_toggle_button(
                                rail, rail_rect, true,
                            )
                            .clicked();
                        } else {
                            egui::Frame::new()
                                .fill(rail.visuals().window_fill)
                                .stroke(rail.visuals().widgets.noninteractive.bg_stroke)
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(10, 12))
                                .show(rail, |rail| {
                                    rail.set_min_width(rail_width - 24.0);
                                    rail.set_min_height(bounds.height() - 2.0);
                                    requested_surface =
                                        crate::sites::browser_workspace_surface_picker(
                                            rail,
                                            current_surface,
                                        );

                                    rail.add_space(8.0);
                                    rail.separator();
                                    rail.add_space(8.0);
                                    if self.workspaces.pending_screen_after_tools.is_some() {
                                        rail.small("Enregistrement de /tools avant la bascule…");
                                    } else {
                                        rail.small(
                                            "Le projet actif reste partagé entre les espaces.",
                                        );
                                    }
                                });
                            toggle_clicked = crate::shell_icons::workspace_rail_toggle_button(
                                rail, rail_rect, false,
                            )
                            .clicked();
                        }
                    },
                );
                if !rail_collapsed {
                    root.add_space(10.0);
                }
                let content_rect = root.available_rect_before_wrap();
                root.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                    |content| match current_surface {
                        BrowserSurface::Navigator => {
                            sites_browser_rect = self.browser_screen(content);
                        }
                        BrowserSurface::Tools => {
                            tools_browser_rect = self
                                .workspaces
                                .tools_web_workspace
                                .ui(content, &mut self.workspaces.webview_host);
                        }
                        BrowserSurface::HyperframesStudio => {
                            hyperframes_browser_rect = self.workspaces.hyperframes_studio.ui(
                                content,
                                &self.shell.project_id,
                                true,
                            );
                        }
                    },
                );
            },
        );

        if toggle_clicked {
            self.workspaces
                .sites_workspace
                .toggle_browser_workspace_rail();
        }
        if let Some(surface) = requested_surface.filter(|surface| *surface != current_surface) {
            self.open_or_focus_tab(WorkspaceTab::browser(surface));
        }
        (
            sites_browser_rect,
            tools_browser_rect,
            hyperframes_browser_rect,
        )
    }

    fn screen_context_title(&self) -> &'static str {
        match self.shell.screen {
            Screen::Home => "Accueil agents",
            Screen::Settings => "Paramètres",
            Screen::Tools => "Outils web",
            Screen::Browser => "Navigateur",
            Screen::EditingStudio => "Studio de montage",
            Screen::HyperframesStudio => "HyperFrames Studio",
            Screen::Sites => "Sites et médias",
            Screen::Production => "Nouvelle production",
            Screen::History => "Opérations et résultats",
            Screen::Projects => "Projets",
            Screen::Module => "Module de production",
            Screen::Reference => "Ressource de référence",
            Screen::Import => "Importer les projets",
        }
    }
}

#[cfg(test)]
mod navigation_rail_order_tests {
    use super::{NAVIGATION_RAIL_ORDER, NavigationRailEntry, Screen, primary_section_label};

    #[test]
    fn sites_is_the_final_rail_destination_below_settings() {
        assert!(matches!(
            NAVIGATION_RAIL_ORDER.first(),
            Some(NavigationRailEntry::Library)
        ));
        assert!(matches!(
            NAVIGATION_RAIL_ORDER.get(7),
            Some(NavigationRailEntry::Settings)
        ));
        assert!(matches!(
            NAVIGATION_RAIL_ORDER.get(8),
            Some(NavigationRailEntry::Separator)
        ));
        assert!(matches!(
            NAVIGATION_RAIL_ORDER.last(),
            Some(NavigationRailEntry::Destination {
                screen: Screen::Sites,
                icon: crate::shell_icons::Icon::Sites,
                tooltip: "Sites et médias",
            })
        ));
        assert_eq!(
            NAVIGATION_RAIL_ORDER
                .iter()
                .filter(|entry| matches!(entry, NavigationRailEntry::Separator))
                .count(),
            3
        );

        let destinations: Vec<_> = NAVIGATION_RAIL_ORDER
            .iter()
            .filter_map(|entry| match entry {
                NavigationRailEntry::Destination { screen, .. } => Some(*screen),
                _ => None,
            })
            .collect();
        assert!(
            destinations
                == [
                    Screen::Home,
                    Screen::Projects,
                    Screen::Production,
                    Screen::History,
                    Screen::Sites,
                ],
            "navigation rail destinations changed order"
        );
    }

    #[test]
    fn sites_does_not_appear_as_a_primary_section() {
        assert_eq!(primary_section_label(Screen::Sites), "Atelier natif");
    }
}

#[cfg(test)]
mod work_panel_dock_control_tests {
    use super::{
        Screen, effective_work_panel_dock, studio_dock_click_toggles_panel_visibility,
        work_panel_dock_active, work_panel_dock_control_enabled,
    };
    use crate::layout::DockPosition;

    #[test]
    fn both_studios_keep_only_the_right_dock_action_available() {
        for screen in [Screen::EditingStudio, Screen::HyperframesStudio] {
            assert!(work_panel_dock_control_enabled(screen, DockPosition::Right));
            assert!(!work_panel_dock_control_enabled(
                screen,
                DockPosition::Bottom
            ));
            assert_eq!(
                effective_work_panel_dock(screen, DockPosition::Bottom),
                DockPosition::Right
            );
            assert!(work_panel_dock_active(
                screen,
                true,
                DockPosition::Bottom,
                DockPosition::Right
            ));
            assert!(!work_panel_dock_active(
                screen,
                true,
                DockPosition::Bottom,
                DockPosition::Bottom
            ));
            assert!(!work_panel_dock_active(
                screen,
                false,
                DockPosition::Bottom,
                DockPosition::Right
            ));
            assert!(studio_dock_click_toggles_panel_visibility(
                screen,
                DockPosition::Right,
                DockPosition::Right
            ));
            assert!(!studio_dock_click_toggles_panel_visibility(
                screen,
                DockPosition::Bottom,
                DockPosition::Right
            ));
        }
    }

    #[test]
    fn other_screens_keep_their_preferred_dock_and_both_actions() {
        for screen in [Screen::Home, Screen::Tools] {
            for dock in [DockPosition::Bottom, DockPosition::Right] {
                assert!(work_panel_dock_control_enabled(screen, dock));
                assert_eq!(effective_work_panel_dock(screen, dock), dock);
            }
        }
    }
}

#[cfg(test)]
mod layout_preferences_save_policy_tests {
    use super::{layout_save_result_is_current, layout_save_retry_delay};
    use std::time::Duration;

    #[test]
    fn only_the_latest_preference_generation_can_apply_a_save_result() {
        assert!(layout_save_result_is_current(7, 7));
        assert!(!layout_save_result_is_current(6, 7));
    }

    #[test]
    fn failed_saves_use_a_bounded_growing_retry_delay() {
        assert_eq!(layout_save_retry_delay(1), Duration::from_secs(2));
        assert_eq!(layout_save_retry_delay(2), Duration::from_secs(4));
        assert_eq!(layout_save_retry_delay(8), Duration::from_secs(60));
    }
}

#[cfg(test)]
mod navigation_workspace_tests {
    use super::*;

    #[test]
    fn workspace_destinations_produce_valid_tabs() {
        let screens = [
            Screen::EditingStudio,
            Screen::Home,
            Screen::Projects,
            Screen::Production,
            Screen::History,
            Screen::Sites,
            Screen::Tools,
            Screen::HyperframesStudio,
        ];
        for screen in screens {
            let tab = WorkspaceTab::for_screen(screen);
            assert!(matches!(
                tab.screen,
                Screen::EditingStudio
                    | Screen::Home
                    | Screen::Projects
                    | Screen::Production
                    | Screen::History
                    | Screen::Sites
                    | Screen::Browser
            ));
        }
    }
}
