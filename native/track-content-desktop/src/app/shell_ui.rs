//! Navigation, panels, and the application shell UI.

use super::{
    ArtifactRecord, Database, Duration, Instant, Path, RightPanelTab, Screen, TrackContentApp,
    Value, WorkspaceTab, egui, summarize_task_statuses,
};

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
                    .unwrap_or_else(|| "Ressource Stickman".to_owned()),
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
            selected_tool_id: (self.shell.screen == Screen::Module)
                .then(|| self.shell.selected_tool_id.clone()),
            selected_reference_id: (self.shell.screen == Screen::Reference)
                .then(|| self.shell.selected_reference_id.clone()),
        };
    }

    pub(super) fn activate_tab(&mut self, index: usize) {
        let Some(tab) = self.shell.open_tabs.get(index).cloned() else {
            return;
        };
        self.shell.active_tab_index = index;
        self.shell.screen = tab.screen;
        if self.shell.screen == Screen::Tools {
            self.shell.right_panel_focused = false;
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
        let index = if let Some(index) = self.tab_index_for(&target) {
            index
        } else {
            self.shell.open_tabs.push(target);
            self.shell.open_tabs.len() - 1
        };
        self.request_tab_activation(index)
    }

    fn open_new_tab(&mut self, target: WorkspaceTab) -> bool {
        self.sync_active_tab_from_screen();
        if target.screen == Screen::Tools && Self::is_native_mode_screen(self.shell.screen) {
            self.shell.last_native_screen = self.shell.screen;
        }
        self.shell.open_tabs.push(target);
        self.request_tab_activation(self.shell.open_tabs.len() - 1)
    }

    fn open_navigation_destination(&mut self, screen: Screen) {
        if screen == Screen::Tools {
            if Self::is_native_mode_screen(self.shell.screen) {
                self.shell.last_native_screen = self.shell.screen;
            }
            self.workspaces.pending_screen_after_tools = None;
            self.workspaces.pending_tab_after_tools = None;
            self.workspaces.pending_close_tab_after_tools = None;
        }
        self.open_new_tab(WorkspaceTab::for_screen(screen));
    }

    fn navigate_current_tab(&mut self, target: WorkspaceTab) {
        if self.shell.screen == Screen::Tools {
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
        self.activate_tab(self.shell.active_tab_index);
    }

    fn request_tab_activation(&mut self, index: usize) -> bool {
        let Some(target) = self.shell.open_tabs.get(index).cloned() else {
            return false;
        };
        if self.shell.screen == Screen::Tools && target.screen != Screen::Tools {
            if self.workspaces.pending_screen_after_tools.is_some() {
                return false;
            }
            self.workspaces.pending_screen_after_tools = Some(target.screen);
            self.workspaces.pending_tab_after_tools = Some(index);
            if self
                .workspaces
                .tools_web_workspace
                .request_prepare_hide(&mut self.workspaces.webview_host)
            {
                self.workspaces.pending_screen_after_tools = None;
                self.workspaces.pending_tab_after_tools = None;
                self.activate_tab(index);
                return true;
            }
            return false;
        }
        self.activate_tab(index);
        false
    }

    fn navigate_to_primary(&mut self, screen: Screen) {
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
        if self.shell.screen == Screen::Tools && index == self.shell.active_tab_index {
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
            if next_index.is_some_and(|next| self.shell.open_tabs[next].screen == Screen::Tools) {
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
            if self
                .workspaces
                .tools_web_workspace
                .request_prepare_hide(&mut self.workspaces.webview_host)
            {
                self.workspaces.pending_close_tab_after_tools = None;
                self.workspaces.pending_tab_after_tools = None;
                self.workspaces.pending_screen_after_tools = None;
                self.close_tab_now(index);
                return true;
            }
            return false;
        }
        self.close_tab_now(index);
        false
    }

    pub(super) fn is_native_mode_screen(screen: Screen) -> bool {
        !matches!(screen, Screen::Tools | Screen::Sites)
    }

    pub(super) fn native_mode_destination(last_native_screen: Screen) -> Screen {
        if Self::is_native_mode_screen(last_native_screen) {
            last_native_screen
        } else {
            Screen::Home
        }
    }

    fn switch_to_tools_mode(&mut self) {
        if Self::is_native_mode_screen(self.shell.screen) {
            self.shell.last_native_screen = self.shell.screen;
        }
        self.shell.right_panel_focused = false;
        self.workspaces.pending_screen_after_tools = None;
        self.workspaces.pending_tab_after_tools = None;
        self.workspaces.pending_close_tab_after_tools = None;
        self.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Tools));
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
        if self.shell.screen == Screen::Tools {
            if self.workspaces.pending_screen_after_tools.is_some() {
                return false;
            }
            self.workspaces.pending_screen_after_tools = Some(self.shell.open_tabs[index].screen);
            self.workspaces.pending_tab_after_tools = Some(index);
            if self
                .workspaces
                .tools_web_workspace
                .request_prepare_hide(&mut self.workspaces.webview_host)
            {
                self.workspaces.pending_screen_after_tools = None;
                self.workspaces.pending_tab_after_tools = None;
                self.activate_tab(index);
                return true;
            }
            return false;
        }
        self.activate_tab(index);
        false
    }

    fn layout_surface(&self) -> crate::layout::LayoutSurface {
        match self.shell.screen {
            Screen::Tools => crate::layout::LayoutSurface::Tools,
            Screen::Sites => crate::layout::LayoutSurface::Sites,
            _ => crate::layout::LayoutSurface::Workspace,
        }
    }

    pub(super) fn effective_layout(&self, ctx: &egui::Context) -> crate::layout::EffectiveLayout {
        let browser_right_panel = (self.shell.right_panel_browser_open
            && self.shell.right_panel_tab == RightPanelTab::Browser)
            || self.shell.pending_right_panel_tab == Some(RightPanelTab::Browser);
        let artifact_preview_right_panel = self.shell.right_panel_tab
            == RightPanelTab::ArtifactPreview
            && self.artifact_video_preview_available();
        let surface = self.layout_surface();
        let available_width = ctx.viewport_rect().width();
        let mut effective = if browser_right_panel || artifact_preview_right_panel {
            self.shell
                .layout_preferences
                .effective_with_auxiliary_right_panel(surface, available_width, true)
        } else {
            self.shell
                .layout_preferences
                .effective(surface, available_width)
        };
        if self.shell.right_panel_focused
            && surface != crate::layout::LayoutSurface::Tools
            && self.shell.layout_preferences.right_panel_visible
            && self.right_panel_has_content()
        {
            let rail_width = 76.0;
            let mut navigation_visible = self.shell.layout_preferences.navigation_visible;
            let mut navigation_width = if navigation_visible {
                self.shell.layout_preferences.navigation_width
            } else {
                0.0
            };
            if available_width - rail_width - navigation_width < 260.0 {
                navigation_visible = false;
                navigation_width = 0.0;
            }
            effective.navigation_visible = navigation_visible;
            effective.navigation_compacted =
                self.shell.layout_preferences.navigation_visible && !navigation_visible;
            effective.context_visible = surface != crate::layout::LayoutSurface::Sites
                && self.shell.layout_preferences.context_visible;
            effective.context_compacted = false;
            effective.right_panel_width =
                (available_width - rail_width - navigation_width).max(0.0);
        }
        effective
    }

    fn toggle_navigation_panel(&mut self) {
        self.shell.layout_preferences.navigation_visible =
            !self.shell.layout_preferences.navigation_visible;
        self.mark_layout_preferences_dirty();
    }

    fn toggle_context_panel(&mut self) {
        self.shell.layout_preferences.context_visible =
            !self.shell.layout_preferences.context_visible;
        if self.shell.layout_preferences.context_visible {
            self.shell.layout_preferences.right_panel_visible = true;
        }
        self.mark_layout_preferences_dirty();
        if self.shell.layout_preferences.context_visible {
            self.shell.right_panel_tab = RightPanelTab::Context;
        }
    }

    pub(super) fn toggle_tools_status_panel(&mut self) {
        let show_status = !self.workspaces.tools_web_workspace.header_visible();
        self.workspaces.tools_web_workspace.toggle_header();
        if show_status {
            self.workspaces.bottom_panel.set_open(true);
        }
    }

    fn artifact_video_preview_available(&self) -> bool {
        self.artifacts.video_preview_project_id == self.shell.project_id
            && self.artifacts.video_preview_name.is_some()
            && (self.artifacts.video_preview_loading
                || self.artifacts.video_preview_error.is_some()
                || self
                    .stickman
                    .stickman_player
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
        let show_context =
            self.shell.screen != Screen::Sites && self.shell.layout_preferences.context_visible;
        let show_terminal = self.workspaces.terminal_workspace.is_open()
            && self.workspaces.terminal_workspace.position() == crate::layout::DockPosition::Right;
        let show_browser = self.shell.right_panel_browser_open
            && self.shell.right_panel_tab == RightPanelTab::Browser
            && self.shell.screen != Screen::Tools;
        let pending_browser = self.shell.pending_right_panel_tab == Some(RightPanelTab::Browser);
        let show_artifact_preview = self.shell.right_panel_tab == RightPanelTab::ArtifactPreview
            && self.artifact_video_preview_available();
        show_context || show_terminal || show_browser || pending_browser || show_artifact_preview
    }

    fn right_panel_control_enabled(&self) -> bool {
        self.layout_surface() != crate::layout::LayoutSurface::Sites
            || self.right_panel_has_content()
    }

    fn right_panel_control_active(&self) -> bool {
        self.shell.layout_preferences.right_panel_visible && self.right_panel_has_content()
    }

    fn toggle_right_panel_visibility(&mut self, ctx: &egui::Context) {
        if !self.right_panel_control_enabled() {
            return;
        }
        if self.right_panel_control_active() {
            self.shell.layout_preferences.right_panel_visible = false;
            self.shell.right_panel_focused = false;
        } else {
            self.shell.layout_preferences.right_panel_visible = true;
            if !self.right_panel_has_content() {
                self.shell.layout_preferences.context_visible = true;
                self.shell.right_panel_tab = RightPanelTab::Context;
            }
        }
        self.mark_layout_preferences_dirty();
        ctx.request_repaint();
    }

    fn right_panel_focus_control_enabled(&self) -> bool {
        self.shell.right_panel_focused
            || (self.shell.screen != Screen::Tools
                && self.shell.layout_preferences.right_panel_visible
                && self.right_panel_has_content())
    }

    fn toggle_right_panel_focus(&mut self, ctx: &egui::Context) {
        if self.shell.screen == Screen::Tools {
            return;
        }
        if self.shell.right_panel_focused {
            self.shell.right_panel_focused = false;
        } else if self.shell.layout_preferences.right_panel_visible
            && self.right_panel_has_content()
        {
            self.shell.right_panel_focused = true;
        } else {
            return;
        }
        ctx.request_repaint();
    }

    pub(super) fn toggle_terminal_panel_visibility(&mut self, ctx: &egui::Context) {
        let visible = if self.workspaces.terminal_workspace.is_open() {
            self.workspaces.terminal_workspace.set_visible(false);
            false
        } else {
            self.workspaces.terminal_workspace.open_and_start(ctx);
            true
        };
        if visible
            && self.workspaces.terminal_workspace.position() == crate::layout::DockPosition::Right
        {
            self.shell.layout_preferences.right_panel_visible = true;
            self.shell.right_panel_tab = RightPanelTab::Terminal;
        } else if !visible && self.shell.right_panel_tab == RightPanelTab::Terminal {
            self.shell.right_panel_tab = RightPanelTab::Context;
        }
        self.sync_terminal_layout_preferences();
        ctx.request_repaint();
    }

    pub(super) fn activate_right_panel_tab(&mut self, tab: RightPanelTab, ctx: &egui::Context) {
        match tab {
            RightPanelTab::Context => {
                self.shell.layout_preferences.right_panel_visible = true;
                self.shell.layout_preferences.context_visible = true;
                self.mark_layout_preferences_dirty();
                self.shell.right_panel_tab = RightPanelTab::Context;
            }
            RightPanelTab::Terminal => {
                self.shell.layout_preferences.right_panel_visible = true;
                self.mark_layout_preferences_dirty();
                self.workspaces
                    .terminal_workspace
                    .set_position(crate::layout::DockPosition::Right);
                self.workspaces.terminal_workspace.open_and_start(ctx);
                self.shell.right_panel_tab = RightPanelTab::Terminal;
                self.sync_terminal_layout_preferences();
            }
            RightPanelTab::Browser => {
                self.shell.layout_preferences.right_panel_visible = true;
                self.mark_layout_preferences_dirty();
                self.shell.right_panel_browser_open = true;
                if self.shell.screen == Screen::Tools {
                    self.shell.pending_right_panel_tab = Some(RightPanelTab::Browser);
                    if self.switch_to_native_mode() {
                        self.shell.pending_right_panel_tab = None;
                        self.shell.right_panel_tab = RightPanelTab::Browser;
                    } else if self.workspaces.pending_screen_after_tools.is_none() {
                        self.shell.pending_right_panel_tab = None;
                    }
                } else {
                    if self.shell.screen == Screen::Sites {
                        self.shell.screen =
                            Self::native_mode_destination(self.shell.last_native_screen);
                    }
                    self.shell.right_panel_tab = RightPanelTab::Browser;
                }
            }
            RightPanelTab::ArtifactPreview => {
                if !self.artifact_video_preview_available() {
                    return;
                }
                self.shell.layout_preferences.right_panel_visible = true;
                self.mark_layout_preferences_dirty();
                self.shell.right_panel_tab = RightPanelTab::ArtifactPreview;
            }
        }
        ctx.request_repaint();
    }

    pub(super) fn reset_layout_preferences(&mut self) {
        self.shell.layout_preferences = crate::layout::LayoutPreferences::default();
        self.shell.right_panel_focused = false;
        self.workspaces.terminal_workspace.set_visible(false);
        self.workspaces
            .terminal_workspace
            .set_position(crate::layout::DockPosition::Bottom);
        self.shell.right_panel_tab = RightPanelTab::Context;
        self.mark_layout_preferences_dirty();
    }

    pub(super) fn mark_layout_preferences_dirty(&mut self) {
        self.shell.layout_preferences_dirty = true;
        self.shell.layout_save_attempts = 0;
        self.shell.layout_save_retry_at = None;
    }

    pub(super) fn flush_layout_preferences(&mut self, ctx: &egui::Context) {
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
        let serialized = match serde_json::to_value(&self.shell.layout_preferences) {
            Ok(value) => value,
            Err(error) => {
                self.shell.layout_feedback = Some(Err(format!(
                    "Impossible de préparer les préférences de disposition : {error}"
                )));
                self.shell.layout_preferences_dirty = false;
                self.shell.layout_save_retry_at = None;
                return;
            }
        };
        match Database::open().and_then(|mut database| {
            database.set_setting_value(crate::layout::LAYOUT_SETTING_KEY, &serialized)
        }) {
            Ok(()) => {
                self.shell.layout_preferences_dirty = false;
                self.shell.layout_save_attempts = 0;
                self.shell.layout_save_retry_at = None;
                self.shell.layout_feedback = Some(Ok(
                    "Disposition enregistrée sur ce profil Desktop.".to_owned(),
                ));
            }
            Err(error) => {
                self.shell.layout_save_attempts = self.shell.layout_save_attempts.saturating_add(1);
                self.shell.layout_preferences_dirty = self.shell.layout_save_attempts < 2;
                self.shell.layout_save_retry_at = self
                    .shell
                    .layout_preferences_dirty
                    .then(|| Instant::now() + Duration::from_secs(2));
                self.shell.layout_feedback = Some(Err(format!(
                    "La disposition reste active pour cette session, mais son enregistrement a échoué (tentative {}/2) : {error}",
                    self.shell.layout_save_attempts
                )));
                if let Some(retry_at) = self.shell.layout_save_retry_at {
                    ctx.request_repaint_after(retry_at.saturating_duration_since(Instant::now()));
                }
            }
        }
    }

    pub(super) fn sync_terminal_layout_preferences(&mut self) {
        let terminal_visible = self.workspaces.terminal_workspace.is_open();
        let terminal_dock = self.workspaces.terminal_workspace.position();
        if self.shell.layout_preferences.terminal_visible != terminal_visible {
            self.shell.layout_preferences.terminal_visible = terminal_visible;
            self.mark_layout_preferences_dirty();
        }
        if self.shell.layout_preferences.terminal_dock != terminal_dock {
            self.shell.layout_preferences.terminal_dock = terminal_dock;
            self.mark_layout_preferences_dirty();
        }
    }

    fn tools_mode_bar(&mut self, ctx: &egui::Context) -> bool {
        let mut return_to_native = false;
        let mut toggle_terminal = false;
        let mut toggle_right_panel = false;
        let mut toggle_bottom_panel = false;
        let mut start_tools_session = false;
        let mut open_tools_downloads = false;
        let mut toggle_tools_workspace_header = false;
        let mut navigate_tools_back = false;
        let mut navigate_tools_forward = false;
        let mut reload_tools = false;
        let terminal_open = self.workspaces.terminal_workspace.is_open();
        let right_panel_active = self.right_panel_control_active();
        let right_panel_enabled = self.right_panel_control_enabled();
        let tools_view_ready = self
            .workspaces
            .webview_host
            .view(crate::webview_host::Surface::Tools)
            .is_some();
        let narrow_toolbar = ctx.available_rect().width() < 1180.0;
        let draw_identity = |ui: &mut egui::Ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(37, 99, 235))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(9, 5))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("TC")
                            .size(14.0)
                            .strong()
                            .color(egui::Color32::WHITE),
                    );
                });
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("TRACK CONTENT")
                        .size(13.0)
                        .strong()
                        .color(egui::Color32::WHITE),
                );
                ui.label(
                    egui::RichText::new("ESPACE OUTILS WEB")
                        .size(10.0)
                        .strong()
                        .color(egui::Color32::from_rgb(147, 197, 253)),
                );
            });
        };
        let mut draw_primary_actions = |ui: &mut egui::Ui| {
            let header_visible = self.workspaces.tools_web_workspace.header_visible();
            let alert = self.workspaces.tools_web_workspace.collapsed_header_alert();
            let icon = if alert.is_some() {
                crate::shell_icons::Icon::Warning
            } else if header_visible {
                crate::shell_icons::Icon::ChevronUp
            } else {
                crate::shell_icons::Icon::ChevronDown
            };
            let color = alert
                .as_ref()
                .map(|(color, _)| *color)
                .unwrap_or(egui::Color32::WHITE);
            let tooltip = alert
                .as_ref()
                .map(|(_, message)| {
                    format!("Avertissement /tools : {message} Cliquez pour le réafficher dans le panneau inférieur.")
                })
                .unwrap_or_else(|| {
                    if header_visible {
                        "Masquer l’état /tools et ses détails dans le panneau inférieur."
                    } else {
                        "Afficher l’état /tools et ses détails dans le panneau inférieur."
                    }
                    .to_owned()
                });
            if crate::shell_icons::icon_button(
                ui,
                icon,
                header_visible,
                true,
                &tooltip,
                egui::vec2(34.0, 32.0),
                Some(color),
            )
            .clicked()
            {
                toggle_tools_workspace_header = true;
            }
            ui.separator();
            if crate::shell_icons::text_icon_button(
                ui,
                crate::shell_icons::Icon::Terminal,
                "Terminal",
                terminal_open,
                true,
                "Affiche ou masque le terminal du panneau droit (Ctrl+J). Démarrer lance sa session PowerShell.",
                egui::vec2(100.0, 34.0),
                if terminal_open {
                    egui::Color32::from_rgb(37, 99, 235)
                } else {
                    egui::Color32::from_rgb(30, 41, 59)
                },
                egui::Stroke::new(1.0, egui::Color32::from_rgb(71, 85, 105)),
                Some(egui::Color32::WHITE),
            )
            .clicked()
            {
                toggle_terminal = true;
            }
            if crate::shell_icons::icon_button(
                ui,
                crate::shell_icons::Icon::RightPanel,
                right_panel_active,
                right_panel_enabled,
                if !right_panel_enabled {
                    "Le panneau d’informations du projet n’est pas disponible dans Sites et médias."
                } else if right_panel_active {
                    "Masquer tout le panneau latéral droit (Infos projet, Terminal et Navigateur)."
                } else {
                    "Afficher le panneau latéral droit. Le Terminal et ses sessions restent conservés."
                },
                egui::vec2(36.0, 34.0),
                None,
            )
            .clicked()
            {
                toggle_right_panel = true;
            }
            if crate::shell_icons::text_icon_button(
                ui,
                crate::shell_icons::Icon::Download,
                "Téléchargements",
                false,
                true,
                "Ouvrir le dossier des téléchargements /tools.",
                egui::vec2(148.0, 34.0),
                egui::Color32::from_rgb(30, 41, 59),
                egui::Stroke::new(1.0, egui::Color32::from_rgb(71, 85, 105)),
                Some(egui::Color32::WHITE),
            )
            .clicked()
            {
                open_tools_downloads = true;
            }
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
            let bottom_panel_open = self.workspaces.bottom_panel.is_open();
            if crate::shell_icons::icon_button(
                ui,
                crate::shell_icons::Icon::BottomPanel,
                bottom_panel_open,
                true,
                "Afficher ou masquer le panneau inférieur : Terminal, Journal, Ports et Sortie.",
                egui::vec2(36.0, 34.0),
                None,
            )
            .clicked()
            {
                toggle_bottom_panel = true;
            }
        };
        let mut draw_navigation_actions = |ui: &mut egui::Ui| {
            let navigation_icon_color = if tools_view_ready {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgb(148, 163, 184)
            };
            if ui
                .add_sized(
                    [142.0, 34.0],
                    egui::Button::new(
                        egui::RichText::new("←  Atelier natif")
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(30, 41, 59))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(71, 85, 105))),
                )
                .on_hover_text("Enregistre /tools avant de revenir au dernier écran natif.")
                .clicked()
            {
                return_to_native = true;
            }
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
        egui::TopBottomPanel::top("application-menu")
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(15, 23, 42))
                    .inner_margin(egui::Margin::symmetric(18, 8)),
            )
            .show(ctx, |ui| {
                if narrow_toolbar {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            draw_identity(ui);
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
                        draw_identity(ui);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            draw_primary_actions(ui);
                            draw_navigation_actions(ui);
                        });
                    });
                }
            });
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
        if toggle_tools_workspace_header {
            self.toggle_tools_status_panel();
        }
        if toggle_terminal {
            self.toggle_terminal_panel_visibility(ctx);
        }
        if toggle_right_panel {
            self.toggle_right_panel_visibility(ctx);
        }
        if toggle_bottom_panel {
            self.workspaces.bottom_panel.toggle();
        }
        if start_tools_session {
            self.workspaces
                .tools_web_workspace
                .request_session_from_toolbar();
        }
        if open_tools_downloads {
            self.workspaces
                .tools_web_workspace
                .open_downloads_directory();
        }
        if return_to_native {
            self.switch_to_native_mode()
        } else {
            false
        }
    }

    pub(super) fn menu_bar(&mut self, ctx: &egui::Context) -> bool {
        if self.shell.screen == Screen::Tools {
            return self.tools_mode_bar(ctx);
        }
        let mut requested_mode = None;
        let mut toggle_terminal = false;
        let mut toggle_right_panel = false;
        let mut toggle_right_panel_focus = false;
        let mut toggle_bottom_panel = false;
        let terminal_open = self.workspaces.terminal_workspace.is_open();
        let effective_layout = self.effective_layout(ctx);
        let right_panel_active = self.right_panel_control_active();
        let right_panel_enabled = self.right_panel_control_enabled();
        let right_panel_focus_enabled = self.right_panel_focus_control_enabled();
        egui::TopBottomPanel::top("application-menu")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.window_fill)
                    .inner_margin(egui::Margin::symmetric(14, 2)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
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
                            self.workspaces.comparison_tasks.media_search.clear();
                            ui.close();
                        }
                    });
                    ui.menu_button("Affichage", |ui| {
                        if ui
                            .add_enabled(
                                right_panel_enabled,
                                egui::Button::new(if right_panel_active {
                                    "Masquer le panneau droit"
                                } else {
                                    "Afficher le panneau droit"
                                }),
                            )
                            .on_hover_text(if right_panel_enabled {
                                "Masquer ou réafficher le panneau latéral droit."
                            } else {
                                "Le panneau d’informations du projet n’est pas disponible dans Sites et médias."
                            })
                            .clicked()
                        {
                            toggle_right_panel = true;
                            ui.close();
                        }
                        if ui
                            .add_enabled(
                                right_panel_focus_enabled,
                                egui::Button::new(if self.shell.right_panel_focused {
                                    "Restaurer la disposition côte à côte"
                                } else {
                                    "Agrandir le panneau droit"
                                }),
                            )
                            .on_hover_text(if self.shell.right_panel_focused {
                                "Rétablir la vue côte à côte et réafficher les panneaux inférieurs; les sessions restent ouvertes."
                            } else {
                                "Étendre le contenu actif à la zone de travail. La navigation reste visible; les panneaux inférieurs et leurs sessions sont conservés."
                            })
                            .clicked()
                        {
                            toggle_right_panel_focus = true;
                            ui.close();
                        }
                        if ui.button(if terminal_open { "Masquer le terminal  Ctrl+J" } else { "Afficher le terminal  Ctrl+J" }).clicked() {
                            toggle_terminal = true;
                            ui.close();
                        }
                        if ui.button(if self.workspaces.bottom_panel.is_open() { "Masquer le panneau inférieur" } else { "Afficher le panneau inférieur" }).clicked() {
                            toggle_bottom_panel = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(if self.shell.layout_preferences.navigation_visible { "Masquer la navigation gauche" } else { "Afficher la navigation gauche" }).clicked() {
                            self.toggle_navigation_panel();
                            ui.close();
                        }
                        if self.shell.screen != Screen::Sites
                            && ui.button(if self.shell.layout_preferences.context_visible { "Masquer le contexte à droite" } else { "Afficher le contexte à droite" }).clicked()
                        {
                            self.toggle_context_panel();
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Accueil agents").clicked() {
                            self.navigate_to_primary(Screen::Home);
                            ui.close();
                        }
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
                        if ui.button("Scripts agents").clicked() {
                            self.shell.selected_tool_id = "scripts".to_owned();
                            self.shell.screen = Screen::Module;
                            ui.close();
                        }
                    });
                    ui.menu_button("Aide", |ui| {
                        if ui.button("Paramètres et informations").clicked() {
                            self.shell.screen = Screen::Settings;
                            ui.close();
                        }
                    });
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui
                                .selectable_label(terminal_open, ">_ Terminal")
                                .on_hover_text("Affiche ou masque le panneau Terminal (Ctrl+J); utilisez Démarrer dans le panneau pour lancer PowerShell.")
                                .clicked()
                            {
                                toggle_terminal = true;
                            }
                            if ui
                                .selectable_label(self.workspaces.bottom_panel.is_open(), "Panneau bas")
                                .on_hover_text(
                                    "Ouvre le panneau indépendant du bas avec Terminal, Journal, Ports et Sortie.",
                                )
                                .clicked()
                            {
                                toggle_bottom_panel = true;
                            }
                            ui.separator();
                            let context_tooltip = if self.shell.screen == Screen::Sites {
                                "Sites et médias possède son propre panneau de résultats."
                            } else if self.shell.layout_preferences.context_visible
                                && !effective_layout.context_visible
                            {
                                "Le contexte est temporairement replié pour préserver l’espace central. Masquez la navigation gauche pour le faire apparaître."
                            } else {
                                "Afficher ou masquer le contexte à droite."
                            };
                            if crate::shell_icons::icon_button(
                                ui,
                                crate::shell_icons::Icon::RightPanel,
                                right_panel_active,
                                right_panel_enabled,
                                if !right_panel_enabled {
                                    "Le panneau d’informations du projet n’est pas disponible dans Sites et médias."
                                } else if right_panel_active {
                                    "Masquer tout le panneau latéral droit (Infos projet, Terminal et Navigateur)."
                                } else {
                                    "Afficher le panneau latéral droit. Le Terminal et ses sessions restent conservés."
                                },
                                egui::vec2(32.0, 30.0),
                                None,
                            )
                            .clicked()
                            {
                                toggle_right_panel = true;
                            }
                            if crate::shell_icons::icon_button(
                                ui,
                                crate::shell_icons::Icon::Context,
                                self.shell.layout_preferences.context_visible,
                                self.shell.screen != Screen::Sites,
                                context_tooltip,
                                egui::vec2(32.0, 30.0),
                                None,
                            )
                            .clicked()
                            {
                                self.toggle_context_panel();
                            }
                            if crate::shell_icons::icon_button(
                                ui,
                                crate::shell_icons::Icon::Terminal,
                                self.workspaces.terminal_workspace.is_open(),
                                true,
                                if self.workspaces.terminal_workspace.position()
                                    == crate::layout::DockPosition::Right
                                {
                                    "Afficher ou masquer Terminal, actuellement docké à droite."
                                } else {
                                    "Afficher ou masquer le panneau Terminal en bas."
                                },
                                egui::vec2(32.0, 30.0),
                                None,
                            )
                            .clicked()
                            {
                                self.toggle_terminal_panel_visibility(ctx);
                            }
                            if crate::shell_icons::icon_button(
                                ui,
                                crate::shell_icons::Icon::Navigation,
                                self.shell.layout_preferences.navigation_visible,
                                true,
                                if self.shell.layout_preferences.navigation_visible
                                    && !effective_layout.navigation_visible
                                {
                                    "La navigation textuelle est temporairement repliée pour préserver le Terminal docké à droite."
                                } else if self.shell.layout_preferences.navigation_visible {
                                    "Masquer la navigation textuelle gauche; le rail reste visible."
                                } else {
                                    "Afficher la navigation textuelle gauche."
                                },
                                egui::vec2(32.0, 30.0),
                                None,
                            )
                            .clicked()
                            {
                                self.toggle_navigation_panel();
                            }
                            if ui
                                .selectable_label(self.shell.screen == Screen::Tools, "Outils web")
                                .on_hover_text(
                                    "Ouvre /tools dans cette fenêtre et conserve sa session. Sites et médias reste une destination séparée.",
                                )
                                .clicked()
                            {
                                requested_mode = Some(false);
                            }
                            if ui
                                .selectable_label(
                                    Self::is_native_mode_screen(self.shell.screen),
                                    "Atelier natif",
                                )
                                .on_hover_text(
                                    "Revient au dernier écran natif consulté.",
                                )
                                .clicked()
                            {
                                requested_mode = Some(true);
                            }
                        },
                    );
                });
            });
        if toggle_terminal {
            self.toggle_terminal_panel_visibility(ctx);
        }
        if toggle_right_panel {
            self.toggle_right_panel_visibility(ctx);
        }
        if toggle_right_panel_focus {
            self.toggle_right_panel_focus(ctx);
        }
        if toggle_bottom_panel {
            self.workspaces.bottom_panel.toggle();
        }
        match requested_mode {
            Some(true) => self.switch_to_native_mode(),
            Some(false) => {
                self.switch_to_tools_mode();
                false
            }
            None => false,
        }
    }

    pub(super) fn tab_bar(&mut self, ctx: &egui::Context) -> bool {
        self.sync_active_tab_from_screen();
        let tabs = self.shell.open_tabs.clone();
        let mut close_tab_index = None;
        let mut activate_tab_index = None;
        egui::TopBottomPanel::top("primary-tabs")
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ctx, |ui| {
                let enabled = self.workspaces.pending_screen_after_tools.is_none();
                ui.add_enabled_ui(enabled, |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("workspace-tabs-scroll")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (index, tab) in tabs.iter().enumerate() {
                                    let (title, icon) = self.workspace_tab_label(index, tab);
                                    let selected = self.shell.active_tab_index == index
                                        && self.shell.screen == tab.screen;
                                    let accent = if selected {
                                        ui.visuals().selection.stroke.color
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    let text_color = ui.visuals().text_color();
                                    let response = egui::Frame::new()
                                        .fill(if selected {
                                            ui.visuals().selection.bg_fill
                                        } else {
                                            egui::Color32::TRANSPARENT
                                        })
                                        .stroke(if selected {
                                            egui::Stroke::new(
                                                1.0,
                                                ui.visuals().selection.stroke.color,
                                            )
                                        } else {
                                            egui::Stroke::NONE
                                        })
                                        .corner_radius(egui::CornerRadius::same(7))
                                        .inner_margin(egui::Margin::symmetric(8, 3))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                crate::shell_icons::inline(
                                                    ui, icon, accent, &title,
                                                );
                                                if ui
                                                    .selectable_label(
                                                        selected,
                                                        egui::RichText::new(&title)
                                                            .size(13.5)
                                                            .strong()
                                                            .color(text_color),
                                                    )
                                                    .on_hover_text(if selected {
                                                        format!("{title} · onglet actif")
                                                    } else {
                                                        title.clone()
                                                    })
                                                    .clicked()
                                                {
                                                    activate_tab_index = Some(index);
                                                }
                                                if crate::shell_icons::icon_button(
                                                    ui,
                                                    crate::shell_icons::Icon::Close,
                                                    false,
                                                    true,
                                                    "Fermer l’onglet",
                                                    egui::vec2(22.0, 22.0),
                                                    None,
                                                )
                                                .clicked()
                                                {
                                                    close_tab_index = Some(index);
                                                }
                                            });
                                        });
                                    if selected {
                                        let rect = response.response.rect;
                                        ui.painter().rect_filled(
                                            egui::Rect::from_min_max(
                                                egui::pos2(rect.left() + 9.0, rect.bottom() - 2.0),
                                                egui::pos2(rect.right() - 9.0, rect.bottom()),
                                            ),
                                            egui::CornerRadius::same(1),
                                            accent,
                                        );
                                    }
                                }
                            });
                        });
                });
            });
        let mut tools_departure_authorized = false;
        if let Some(index) = activate_tab_index {
            tools_departure_authorized |= self.request_tab_activation(index);
        }
        if let Some(index) = close_tab_index {
            tools_departure_authorized |= self.close_tab(index);
        }
        tools_departure_authorized
    }

    pub(super) fn navigation_rail(&mut self, ctx: &egui::Context) {
        let mut selected_screen = None;
        egui::SidePanel::left("navigation-rail")
            .exact_width(76.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
            .show(ctx, |ui| {
                ui.add_space(14.0);
                let rail_button = |ui: &mut egui::Ui,
                                   icon: crate::shell_icons::Icon,
                                   title: &str,
                                   selected: bool,
                                   enabled: bool| {
                    let tooltip = title.replace('\n', " ");
                    crate::shell_icons::rail_button(ui, icon, title, &tooltip, selected, enabled)
                };
                egui::ScrollArea::vertical()
                    .id_salt("navigation-rail-destinations")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            let destinations = [
                                (
                                    Screen::Home,
                                    crate::shell_icons::Icon::Home,
                                    "Accueil\nagents",
                                ),
                                (
                                    Screen::Projects,
                                    crate::shell_icons::Icon::Projects,
                                    "Projets",
                                ),
                                (
                                    Screen::Import,
                                    crate::shell_icons::Icon::Import,
                                    "Importer\nles projets",
                                ),
                                (
                                    Screen::Production,
                                    crate::shell_icons::Icon::Production,
                                    "Nouvelle\nproduction",
                                ),
                                (
                                    Screen::History,
                                    crate::shell_icons::Icon::History,
                                    "Opérations\net résultats",
                                ),
                                (
                                    Screen::Tools,
                                    crate::shell_icons::Icon::Tools,
                                    "Outils web\n/tools",
                                ),
                                (
                                    Screen::Sites,
                                    crate::shell_icons::Icon::Sites,
                                    "Sites et\nmédias",
                                ),
                            ];
                            for (screen, icon, title) in destinations {
                                if rail_button(ui, icon, title, self.shell.screen == screen, true)
                                    .clicked()
                                {
                                    selected_screen = Some(screen);
                                }
                                ui.add_space(4.0);
                            }
                            ui.separator();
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
                        });
                    });
            });
        if let Some(screen) = selected_screen {
            self.open_navigation_destination(screen);
        }
    }

    pub(super) fn sidebar(&mut self, ctx: &egui::Context, width: f32) -> Option<f32> {
        let output = egui::SidePanel::left("navigation")
            .default_width(width)
            .min_width(220.0)
            .max_width(340.0)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(13, 10)),
            )
            .show(ctx, |ui| {
                ui.add_space(5.0);
                ui.label(egui::RichText::new("TRACK CONTENT").size(16.0).strong());
                ui.label(
                    egui::RichText::new("Desktop · production locale")
                        .size(12.5)
                        .color(ui.visuals().weak_text_color()),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.label(
                    egui::RichText::new("MODULES · /TOOLS")
                        .size(10.5)
                        .strong()
                        .color(ui.visuals().weak_text_color()),
                );
                let mut clear_module_search = false;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.shell.module_search)
                            .desired_width(ui.available_width() - 30.0)
                            .hint_text("Rechercher un module ou une ressource…"),
                    );
                    if !self.shell.module_search.is_empty() && ui.small_button("×").clicked() {
                        clear_module_search = true;
                    }
                });
                if clear_module_search {
                    self.shell.module_search.clear();
                }
                let module_matches = crate::tool_catalog::search_modules(&self.shell.module_search);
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
                                    new_tab_navigation = Some(WorkspaceTab::module(module.id));
                                }
                                if ui
                                    .selectable_label(selected, module.title)
                                    .on_hover_text("Ouvrir ce module dans l’onglet courant")
                                    .clicked()
                                {
                                    current_tab_navigation = Some(WorkspaceTab::module(module.id));
                                }
                            });
                        }
                        if module_matches.is_empty() {
                            ui.small("Aucun module correspondant.");
                        }
                        if !reference_matches.is_empty() {
                            ui.separator();
                            ui.small("RESSOURCES STICKMAN");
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
                                    new_tab_navigation = Some(WorkspaceTab::reference(page.id));
                                }
                                if ui
                                    .selectable_label(selected, page.title)
                                    .on_hover_text("Ouvrir cette ressource dans l’onglet courant")
                                    .clicked()
                                {
                                    current_tab_navigation = Some(WorkspaceTab::reference(page.id));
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
        let actual_width = output.response.rect.width();
        ((actual_width - self.shell.layout_preferences.navigation_width).abs() > 1.0)
            .then_some(actual_width)
    }

    fn render_context_panel(&self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("workbench-context-panel")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("CONTEXTE ACTIF")
                        .size(10.5)
                        .strong()
                        .color(egui::Color32::from_rgb(100, 116, 139)),
                );
                ui.heading(self.screen_context_title());
                ui.add_space(8.0);

                if self.shell.screen == Screen::Module {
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
                    ui.separator();
                }

                ui.label(egui::RichText::new("Projet actif").strong());
                if let Some(project) = self
                    .project_catalog
                    .projects
                    .iter()
                    .find(|project| project.project_id == self.shell.project_id)
                {
                    ui.label(&project.title);
                    ui.small(if project.draft_id.is_some() {
                        "Un projet CapCut est associé."
                    } else {
                        "Aucun projet CapCut associé."
                    });
                } else {
                    ui.label("Aucun projet actif.");
                }
            });
    }

    fn screen_context_title(&self) -> &'static str {
        match self.shell.screen {
            Screen::Home => "Accueil agents",
            Screen::Settings => "Paramètres",
            Screen::Tools => "Outils web",
            Screen::Sites => "Sites et médias",
            Screen::Production => "Nouvelle production",
            Screen::History => "Opérations et résultats",
            Screen::Projects => "Projets",
            Screen::Module => "Module de production",
            Screen::Reference => "Ressource Stickman",
            Screen::Import => "Importer les projets",
        }
    }

    pub(super) fn render_right_panel(
        &mut self,
        ctx: &egui::Context,
        effective: crate::layout::EffectiveLayout,
        sites_browser_rect: &mut Option<egui::Rect>,
    ) -> Option<f32> {
        let show_context = effective.context_visible;
        let show_terminal = self.workspaces.terminal_workspace.is_open()
            && self.workspaces.terminal_workspace.position() == crate::layout::DockPosition::Right;
        let show_browser = self.shell.right_panel_browser_open
            && self.shell.right_panel_tab == RightPanelTab::Browser
            && self.shell.screen != Screen::Tools;
        let show_artifact_preview = self.shell.right_panel_tab == RightPanelTab::ArtifactPreview
            && self.artifact_video_preview_available();
        let pending_browser = self.shell.pending_right_panel_tab == Some(RightPanelTab::Browser);
        if !effective.right_panel_visible
            || (!show_context
                && !show_terminal
                && !show_browser
                && !show_artifact_preview
                && !pending_browser)
        {
            return None;
        }

        let width = effective.right_panel_width;
        let terminal_tab_selected =
            show_terminal && self.shell.right_panel_tab == RightPanelTab::Terminal;
        let browser_tab_selected = show_browser;
        let tab_text = |selected: bool| {
            if terminal_tab_selected {
                if selected {
                    egui::Color32::from_rgb(226, 232, 240)
                } else {
                    egui::Color32::from_rgb(148, 163, 184)
                }
            } else if selected {
                egui::Color32::from_rgb(37, 99, 235)
            } else {
                ctx.style().visuals.weak_text_color()
            }
        };
        let panel_id = if self.shell.right_panel_focused {
            "workbench-right-panel-focused"
        } else {
            "workbench-right-panel"
        };
        let output = egui::SidePanel::right(panel_id)
            .default_width(width)
            .min_width(if self.shell.right_panel_focused {
                width
            } else if terminal_tab_selected {
                330.0
            } else {
                260.0
            })
            .max_width(if self.shell.right_panel_focused {
                width
            } else if terminal_tab_selected || browser_tab_selected {
                840.0
            } else {
                420.0
            })
            .resizable(!self.shell.right_panel_focused)
            .frame(egui::Frame::new().fill(if terminal_tab_selected {
                egui::Color32::from_rgb(15, 23, 42)
            } else {
                ctx.style().visuals.panel_fill
            }))
            .show(ctx, |ui| {
                let mut requested_tab = None;
                let mut add_terminal = false;
                let mut add_browser = false;
                let mut close_browser = false;
                let mut expand_requested = false;
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(
                            self.shell.right_panel_tab == RightPanelTab::Context,
                            egui::RichText::new("Infos projet")
                                .color(tab_text(self.shell.right_panel_tab == RightPanelTab::Context)),
                        )
                        .on_hover_text("Afficher les informations du projet actif")
                        .clicked()
                    {
                        requested_tab = Some(RightPanelTab::Context);
                    }
                    if self.workspaces.terminal_workspace.has_sessions()
                        && ui
                            .selectable_label(
                                self.shell.right_panel_tab == RightPanelTab::Terminal,
                                egui::RichText::new("Terminal")
                                    .color(tab_text(self.shell.right_panel_tab == RightPanelTab::Terminal)),
                            )
                            .clicked()
                    {
                        requested_tab = Some(RightPanelTab::Terminal);
                    }
                    if self.shell.right_panel_browser_open {
                        if ui
                            .selectable_label(
                                self.shell.right_panel_tab == RightPanelTab::Browser,
                                egui::RichText::new("Navigateur")
                                    .color(tab_text(self.shell.right_panel_tab == RightPanelTab::Browser)),
                            )
                            .clicked()
                        {
                            requested_tab = Some(RightPanelTab::Browser);
                        }
                        if ui
                            .small_button(egui::RichText::new("×").color(tab_text(false)))
                            .on_hover_text("Fermer l’onglet du navigateur intégré")
                            .clicked()
                        {
                            close_browser = true;
                        }
                    }
                    if self.artifact_video_preview_available()
                        && ui
                            .selectable_label(
                                self.shell.right_panel_tab == RightPanelTab::ArtifactPreview,
                                egui::RichText::new("Aperçu vidéo")
                                    .color(tab_text(
                                        self.shell.right_panel_tab == RightPanelTab::ArtifactPreview,
                                    )),
                            )
                            .on_hover_text("Prévisualiser le résultat vidéo dans ce panneau")
                            .clicked()
                    {
                        requested_tab = Some(RightPanelTab::ArtifactPreview);
                    }
                    ui.menu_button(egui::RichText::new("+").color(tab_text(false)), |ui| {
                        if ui.button("Nouveau terminal").clicked() {
                            add_terminal = true;
                            ui.close();
                        }
                        if ui.button("Navigateur intégré").clicked() {
                            add_browser = true;
                            ui.close();
                        }
                    });
                    if self.right_panel_focus_control_enabled() {
                        expand_requested = crate::shell_icons::icon_button(
                            ui,
                            if self.shell.right_panel_focused {
                                crate::shell_icons::Icon::RestorePanel
                            } else {
                                crate::shell_icons::Icon::FocusPanel
                            },
                            self.shell.right_panel_focused,
                            true,
                            if self.shell.right_panel_focused {
                                "Restaurer la disposition côte à côte et réafficher les panneaux inférieurs; les sessions restent ouvertes."
                            } else {
                                "Agrandir le panneau droit sur la zone de travail; la navigation reste visible. Les panneaux inférieurs sont temporairement masqués, sans fermer leurs sessions."
                            },
                            egui::vec2(28.0, 26.0),
                            None,
                        )
                        .clicked();
                    }
                });
                ui.separator();

                if pending_browser && self.shell.screen == Screen::Tools {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Préparation de /tools avant l’ouverture du navigateur…");
                    });
                    self.render_context_panel(ui);
                } else if terminal_tab_selected {
                    self.workspaces.terminal_workspace.show_in_ui(ui, ctx);
                } else if browser_tab_selected {
                    ui.heading("Navigateur intégré");
                    ui.small("Choisis un fournisseur autorisé. Les adresses restent limitées à son domaine.");
                    *sites_browser_rect = self.workspaces.sites_workspace
                        .compact_browser_ui(ui, &mut self.workspaces.webview_host);
                } else if show_artifact_preview {
                    egui::ScrollArea::vertical()
                        .id_salt("right-panel-artifact-video-preview")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.render_artifact_video_preview(ui));
                } else if show_context || effective.context_visible {
                    self.render_context_panel(ui);
                } else {
                    ui.label("Choisis un onglet ou utilise + pour ouvrir un terminal ou le navigateur.");
                }

                if let Some(tab) = requested_tab {
                    self.activate_right_panel_tab(tab, ctx);
                }
                if expand_requested {
                    self.toggle_right_panel_focus(ctx);
                }
                if close_browser {
                    self.shell.right_panel_browser_open = false;
                    if self.shell.right_panel_tab == RightPanelTab::Browser {
                        self.shell.right_panel_tab = RightPanelTab::Context;
                    }
                    ctx.request_repaint();
                }
                if add_terminal {
                    self.workspaces.terminal_workspace
                        .set_position(crate::layout::DockPosition::Right);
                    self.workspaces.terminal_workspace.create_tab(ctx);
                    self.shell.right_panel_tab = RightPanelTab::Terminal;
                    self.sync_terminal_layout_preferences();
                    ctx.request_repaint();
                }
                if add_browser {
                    self.activate_right_panel_tab(RightPanelTab::Browser, ctx);
                }
            });
        let actual_width = output.response.rect.width();
        ((actual_width - width).abs() > 1.0).then_some(actual_width)
    }

    pub(super) fn render_bottom_terminal(
        &mut self,
        ctx: &egui::Context,
        effective: crate::layout::EffectiveLayout,
        terminal_dock_at_frame_start: crate::layout::DockPosition,
    ) -> Option<f32> {
        if !effective.terminal_visible
            || terminal_dock_at_frame_start != crate::layout::DockPosition::Bottom
        {
            return None;
        }
        let max_height = (ctx.available_rect().height() * 0.45).clamp(170.0, 660.0);
        let output = egui::TopBottomPanel::bottom("workbench-bottom-terminal")
            .default_height(
                self.shell
                    .layout_preferences
                    .terminal_height
                    .min(max_height),
            )
            .min_height(170.0)
            .max_height(max_height)
            .resizable(true)
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(15, 23, 42)))
            .show(ctx, |ui| {
                self.workspaces.terminal_workspace.show_in_ui(ui, ctx)
            });
        let actual_height = output.response.rect.height();
        ((actual_height - self.shell.layout_preferences.terminal_height).abs() > 1.0)
            .then_some(actual_height)
    }

    pub(super) fn render_bottom_utility_panel(
        &mut self,
        ctx: &egui::Context,
    ) -> Option<(f32, f32, bool)> {
        if !self.workspaces.bottom_panel.is_open() {
            return None;
        }
        let max_height = (ctx.available_rect().height() * 0.45).clamp(145.0, 380.0);
        let show_tools_status = self.shell.screen == Screen::Tools;
        let panel = &mut self.workspaces.bottom_panel;
        let tools = &mut self.workspaces.tools_web_workspace;
        let selected_script_run = self.scripts.run.as_ref();
        let output = egui::TopBottomPanel::bottom("workbench-bottom-utility-panel")
            .default_height(
                self.shell
                    .layout_preferences
                    .utility_panel_height
                    .min(max_height),
            )
            .min_height(135.0)
            .max_height(max_height)
            .resizable(true)
            .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
            .show(ctx, |ui| {
                ui.take_available_space();
                panel.show(ui, ctx, tools, selected_script_run, show_tools_status)
            });
        Some((output.response.rect.height(), max_height, output.inner))
    }

    pub(super) fn home_screen(&mut self, ui: &mut egui::Ui) {
        const PROJECT_CARD_INLINE_MIN_WIDTH: f32 = 720.0;

        self.refresh_home_snapshot_if_needed();
        ui.label(
            egui::RichText::new("Espace de production des agents")
                .size(28.0)
                .strong()
                .color(ui.visuals().text_color()),
        );
        ui.label(
            egui::RichText::new(
                "Prépare les plans, garde le contexte projet visible et retrouve chaque module de production.",
            )
            .size(15.0)
            .color(ui.visuals().weak_text_color()),
        );
        ui.add_space(14.0);
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let is_diagnostic_fixture = active_project.as_ref().is_some_and(|active| {
            active.project_id == "gui-fixture"
                && active.draft_id.as_deref() == Some("GUI-FIXTURE-DRAFT")
        });
        crate::ui_theme::surface_card(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let show_project_summary = |ui: &mut egui::Ui| {
                ui.label(
                    egui::RichText::new(if is_diagnostic_fixture {
                        "DÉMONSTRATION"
                    } else if active_project.is_some() {
                        "PROJET ACTIF"
                    } else {
                        "PROJET REQUIS"
                    })
                    .size(10.5)
                    .strong()
                    .color(egui::Color32::from_rgb(37, 99, 235)),
                );
                if let Some(active) = &active_project {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&active.title)
                                .size(20.0)
                                .strong()
                                .color(ui.visuals().text_color()),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("projectId · {}", active.project_id))
                                .size(12.5)
                                .color(ui.visuals().weak_text_color()),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!(
                                "draftId CapCut · {}",
                                active.draft_id.as_deref().unwrap_or("aucune liaison")
                            ))
                            .size(12.5)
                            .color(ui.visuals().weak_text_color()),
                        )
                        .wrap(),
                    );
                } else {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("Aucun projet importé ou sélectionné.")
                                .size(17.0)
                                .strong(),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(
                                "Sélectionne un projet pour associer les plans et les résultats à son projectId.",
                            )
                            .size(13.0)
                            .color(ui.visuals().weak_text_color()),
                        )
                        .wrap(),
                    );
                }
            };
            let mut create_plan_clicked = false;
            let mut show_project_action = |ui: &mut egui::Ui| {
                let primary = egui::Button::new(
                    egui::RichText::new("＋  Créer un plan agent")
                        .size(14.0)
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(egui::Color32::from_rgb(37, 99, 235))
                .stroke(egui::Stroke::NONE)
                .min_size(egui::vec2(190.0, 42.0));
                if ui.add_enabled(active_project.is_some(), primary).clicked() {
                    create_plan_clicked = true;
                }
                if active_project.is_none() {
                    ui.label(
                        egui::RichText::new("Choisis d’abord un projet")
                            .size(11.5)
                            .color(ui.visuals().weak_text_color()),
                    );
                }
            };

            if ui.available_width() >= PROJECT_CARD_INLINE_MIN_WIDTH {
                ui.columns(2, |columns| {
                    show_project_summary(&mut columns[0]);
                    columns[1].with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                        show_project_action(ui)
                    });
                });
            } else {
                ui.vertical(|ui| {
                    show_project_summary(ui);
                    ui.add_space(8.0);
                    show_project_action(ui);
                });
            }
            if create_plan_clicked {
                self.navigate_to_primary(Screen::Production);
            }
        });
        ui.add_space(9.0);
        ui.horizontal_wrapped(|ui| {
            let secondary = |label: &str| {
                egui::Button::new(egui::RichText::new(label).size(13.0))
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(egui::Stroke::NONE)
            };
            if ui.add(secondary("▱  Projets")).clicked() {
                self.navigate_to_primary(Screen::Projects);
            }
            if ui.add(secondary("▶  Voir les exécutions")).clicked() {
                self.shell.screen = Screen::History;
                self.refresh_operations();
            }
            if ui
                .add(secondary("▣  Consulter les ressources stickman"))
                .clicked()
            {
                self.shell.screen = Screen::Reference;
            }
            if ui.add(secondary("↻  Actualiser le suivi")).clicked() {
                self.refresh_home_snapshot();
            }
        });
        ui.add_space(9.0);
        ui.label(
            egui::RichText::new("Pilotage agent")
                .size(21.0)
                .strong()
                .color(egui::Color32::from_rgb(17, 24, 39)),
        );
        let dashboard_plan = self
            .shell
            .current_plan
            .as_ref()
            .filter(|plan| self.plan_matches_active_project(plan))
            .cloned()
            .or_else(|| {
                self.shell
                    .home_latest_plan
                    .as_ref()
                    .filter(|plan| self.plan_matches_active_project(plan))
                    .cloned()
            });
        ui.columns(2, |columns| {
            crate::ui_theme::surface_card(&mut columns[0], |ui| {
                ui.label(
                    egui::RichText::new("Plan et tâches")
                        .size(17.0)
                        .strong(),
                );
                ui.add_space(5.0);
                if let Some(plan) = &dashboard_plan {
                    let progress = summarize_task_statuses(plan.tasks.iter().map(|task| task.status.as_str()));
                    ui.strong(format!("{} · {} · {}", plan.project_title, plan.recipe_id, plan.status));
                    ui.small(format!("{} · {} tâche(s)", plan.run_id, progress.total));
                    let fraction = if progress.total == 0 { 0.0 } else { progress.completed as f32 / progress.total as f32 };
                    ui.add(egui::ProgressBar::new(fraction).text(format!(
                        "{} terminée(s) · {} active(s) · {} à valider · {} à reprendre · {} en attente",
                        progress.completed, progress.running, progress.awaiting_review, progress.needs_attention, progress.waiting
                    )));
                    if self.shell.worker_active || plan.status == "running_checks" {
                        ui.colored_label(egui::Color32::LIGHT_BLUE, "Contrôles locaux en cours…");
                    }
                    let mut visible_tasks = plan.tasks.iter().filter(|task| task.status != "completed").take(4).collect::<Vec<_>>();
                    if visible_tasks.is_empty() { visible_tasks.extend(plan.tasks.iter().take(4)); }
                    for task in visible_tasks {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{}. {} · {}", task.sequence, task.title, task.status));
                            if let Some(error) = task.error.as_deref() {
                                ui.colored_label(crate::ui_theme::error(ui), error);
                            }
                        });
                    }
                    if ui.button("Ouvrir ce plan >").clicked() { self.open_run(&plan.run_id); }
                } else {
                    if active_project.is_none() {
                        ui.label("Choisis un projet actif pour afficher ses plans et tâches.");
                        if ui.small_button("Ouvrir les projets  ›").clicked() {
                            self.navigate_to_primary(Screen::Projects);
                        }
                    } else if let Some(run) = self.shell.history
                        .iter()
                        .find(|run| run.project_id.as_deref() == Some(self.shell.project_id.as_str()))
                        .cloned()
                    {
                        ui.label(format!("{} · {} · {}", run.recipe_id, run.project_title, run.status));
                        ui.small("Le détail des tâches n’a pas pu être chargé.");
                        if ui.button("Ouvrir le dernier plan >").clicked() { self.open_run(&run.run_id); }
                    } else {
                        ui.label("Aucun plan enregistré pour ce projet.");
                        ui.small("Les tâches apparaîtront ici après la création d’un plan.");
                    }
                }
            });
            crate::ui_theme::surface_card(&mut columns[1], |ui| {
                ui.label(
                    egui::RichText::new("Exécutions récentes")
                        .size(17.0)
                        .strong(),
                );
                ui.add_space(5.0);
                let mut shown = 0;
                let recent_runs = self.shell.history
                    .iter()
                    .filter(|run| run.project_id.as_deref() == Some(self.shell.project_id.as_str()))
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>();
                for run in &recent_runs {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} · {} · {}", run.recipe_id, run.status, run.project_title));
                        if ui.small_button("Ouvrir").clicked() { self.open_run(&run.run_id); }
                    });
                    shown += 1;
                }
                let active_scripts = self.scripts.history.iter().filter(|run| {
                    run.get("status").and_then(Value::as_str).is_some_and(|status| matches!(status, "queued" | "running"))
                }).count();
                ui.small(format!("{} exécution(s) de scripts · {} active(s)", self.scripts.history.len(), active_scripts));
                if self.scripts.bridge.is_none() {
                    ui.colored_label(crate::ui_theme::warning(ui), "Le registre de scripts agents n’est pas disponible.");
                } else if self.scripts.history.is_empty() {
                    ui.small("Aucune exécution de script récente dans le périmètre actif.");
                } else {
                    let recent_scripts = self.scripts.history.iter().take(3).cloned().collect::<Vec<_>>();
                    for run in &recent_scripts {
                        let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or("script inconnu");
                        let status = run.get("status").and_then(Value::as_str).unwrap_or("état inconnu");
                        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or("");
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{script_id} · {status}"));
                            if !run_id.is_empty() && ui.small_button("Détails").clicked() {
                                self.scripts.run = Some(run.clone());
                                self.shell.screen = Screen::History;
                            }
                        });
                    }
                }
                if shown == 0 {
                    ui.small(if self.shell.project_id.trim().is_empty() {
                        "Choisis un projet pour afficher ses plans récents."
                    } else {
                        "Aucun plan récent lié à ce projectId."
                    });
                }
            });
        });
        ui.add_space(12.0);
        crate::ui_theme::surface_card(ui, |ui| {
            ui.label(
                egui::RichText::new("Échecs et validations à reprendre")
                    .size(17.0)
                    .strong(),
            );
            ui.add_space(5.0);
            let mut issues = 0usize;
            if let Some(plan) = &dashboard_plan {
                for task in plan
                    .tasks
                    .iter()
                    .filter(|task| {
                        matches!(
                            task.status.as_str(),
                            "failed" | "blocked_dependency" | "interrupted"
                        )
                    })
                    .take(5)
                {
                    ui.colored_label(
                        crate::ui_theme::error(ui),
                        format!(
                            "{} · {}{}",
                            task.title,
                            task.status,
                            task.error
                                .as_deref()
                                .map(|error| format!(" · {error}"))
                                .unwrap_or_default()
                        ),
                    );
                    issues += 1;
                }
            }
            for operation in self
                .shell
                .operations
                .iter()
                .filter(|operation| {
                    matches!(
                        operation.status.as_str(),
                        "failed" | "blocked" | "interrupted"
                    )
                })
                .take(5usize.saturating_sub(issues))
            {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    format!(
                        "{} · {} · {}",
                        operation.tool_id,
                        operation.status,
                        operation
                            .error
                            .as_deref()
                            .unwrap_or("consulter l’opération")
                    ),
                );
                issues += 1;
            }
            for run in self
                .scripts
                .history
                .iter()
                .filter(|run| {
                    let is_failed = run
                        .get("status")
                        .and_then(Value::as_str)
                        .is_some_and(|status| matches!(status, "failed" | "blocked"));
                    if !is_failed {
                        return false;
                    }
                    if run.get("scriptId").and_then(Value::as_str) != Some("project.registry-sync")
                    {
                        return true;
                    }
                    let (Some(project_id), Some(failed_started_at)) = (
                        run.get("projectId").and_then(Value::as_str),
                        run.get("startedAt").and_then(Value::as_str),
                    ) else {
                        return true;
                    };
                    !self.scripts.history.iter().any(|candidate| {
                        candidate.get("scriptId").and_then(Value::as_str)
                            == Some("project.registry-sync")
                            && candidate.get("projectId").and_then(Value::as_str)
                                == Some(project_id)
                            && candidate.get("status").and_then(Value::as_str) == Some("completed")
                            && candidate
                                .get("completedAt")
                                .and_then(Value::as_str)
                                .is_some_and(|completed_at| completed_at > failed_started_at)
                    })
                })
                .take(5usize.saturating_sub(issues))
            {
                let script_id = run
                    .get("scriptId")
                    .and_then(Value::as_str)
                    .unwrap_or("script inconnu");
                let error = run
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("validation en échec");
                ui.colored_label(crate::ui_theme::error(ui), format!("{script_id} · {error}"));
                issues += 1;
            }
            if issues == 0 {
                ui.label(
                    egui::RichText::new(
                        "Aucun échec non résolu. Les anciennes tentatives restent dans l’historique.",
                    )
                    .color(egui::Color32::from_rgb(75, 85, 99)),
                );
            }
            if ui.small_button("Consulter tous les résultats  ›").clicked() {
                self.shell.screen = Screen::History;
                self.refresh_operations();
            }
        });
    }
}
