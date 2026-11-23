//! Shared terminal and utility panel state for both dock positions.

use crate::layout::DockPosition;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    Home,
    Agents,
    Terminal,
    Journal,
    Ports,
    Output,
    #[default]
    Browser,
    ArtifactPreview,
    MediaViewer,
    Dossier,
}

pub struct Workspace {
    pub(super) open_tabs: Vec<Tab>,
    pub(super) active_tab: Tab,
    pub(super) expanded: bool,
    pub(super) browser_open: bool,
    pub(super) pending_tab: Option<Tab>,
    pub(super) terminal: crate::terminal::Workspace,
    pub(super) utility_views: crate::bottom_panel::UtilityViews,
    pub(super) agents: crate::agent_runtime::Workspace,
    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub(super) diagnostic_content_min_size: [f32; 2],
    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub(super) diagnostic_content_max_size: [f32; 2],
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            open_tabs: vec![Tab::Browser],
            active_tab: Tab::Browser,
            expanded: false,
            browser_open: false,
            pending_tab: None,
            terminal: crate::terminal::Workspace::default(),
            utility_views: crate::bottom_panel::UtilityViews::default(),
            agents: crate::agent_runtime::Workspace::default(),
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            diagnostic_content_min_size: [0.0; 2],
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            diagnostic_content_max_size: [0.0; 2],
        }
    }
}

impl Tab {
    /// Stable first-use order for views that can accumulate local usage.
    pub const USAGE_ORDER: [Self; crate::layout::PANEL_VIEW_USAGE_COUNT] = [
        Self::Journal,
        Self::Output,
        Self::Ports,
        Self::Terminal,
        Self::Browser,
        Self::ArtifactPreview,
        Self::MediaViewer,
        Self::Dossier,
    ];

    pub fn usage_index(self) -> Option<usize> {
        Self::USAGE_ORDER.iter().position(|tab| *tab == self)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => "Accueil",
            Self::Agents => "Accueil",
            Self::Terminal => "Terminal",
            Self::Journal => "Journal",
            Self::Ports => "Ports",
            Self::Output => "Sortie",
            Self::Browser => "Navigateur",
            Self::ArtifactPreview => "Aperçu vidéo",
            Self::MediaViewer => "Média",
            Self::Dossier => "Dossier & Prompts",
        }
    }
}

impl Workspace {
    pub fn set_visible(&mut self, visible: bool) {
        if visible && self.active_tab == Tab::Browser && self.is_tab_open(Tab::Browser) {
            self.browser_open = true;
        }
        self.terminal
            .set_visible(visible && self.active_tab == Tab::Terminal);
        if !visible {
            self.expanded = false;
        }
    }

    pub fn select(&mut self, tab: Tab) {
        let tab = if tab == Tab::Agents { Tab::Home } else { tab };
        if !self.open_tabs.contains(&tab) {
            self.open_tabs.push(tab);
        }
        self.active_tab = tab;
        self.terminal.set_visible(tab == Tab::Terminal);
    }

    pub fn open_tabs(&self) -> &[Tab] {
        &self.open_tabs
    }

    pub fn is_tab_open(&self, tab: Tab) -> bool {
        self.open_tabs.contains(&tab)
    }

    /// Closes a panel view without stopping background work owned by that view.
    pub fn close_tab(&mut self, tab: Tab) -> bool {
        if tab == Tab::Home {
            return false;
        }
        let Some(index) = self.open_tabs.iter().position(|open| *open == tab) else {
            return false;
        };
        self.open_tabs.remove(index);
        if tab == Tab::Browser {
            self.browser_open = false;
            if self.pending_tab == Some(Tab::Browser) {
                self.pending_tab = None;
            }
        }
        if self.active_tab == tab {
            self.active_tab = self
                .open_tabs
                .get(index.saturating_sub(1))
                .copied()
                .unwrap_or(Tab::Browser);
            self.terminal.set_visible(self.active_tab == Tab::Terminal);
        }
        true
    }

    pub fn set_dock(
        &mut self,
        preferences: &mut crate::layout::LayoutPreferences,
        dock: DockPosition,
    ) {
        if preferences.panel_dock != dock {
            preferences.panel_dock = dock;
            self.expanded = false;
        }
    }

    /// Applies the behavior of an orientation button in the shared panel toolbar.
    pub fn toggle_dock(
        &mut self,
        preferences: &mut crate::layout::LayoutPreferences,
        dock: DockPosition,
    ) {
        let visible = if preferences.panel_dock == dock {
            !preferences.panel_visible
        } else {
            self.set_dock(preferences, dock);
            true
        };
        preferences.panel_visible = visible;
        self.set_visible(visible);
    }

    pub fn activate(&mut self, tab: Tab) {
        self.utility_views.activate(tab);
        self.select(tab);
    }

    #[cfg(any(test, feature = "gui-diagnostics"))]
    pub fn close_browser(&mut self) {
        self.close_tab(Tab::Browser);
    }

    pub fn record_explicit_choice(&self, preferences: &mut crate::layout::LayoutPreferences) {
        let Some(index) = self.active_tab.usage_index() else {
            return;
        };
        preferences.panel_view_usage[index] = preferences.panel_view_usage[index].saturating_add(1);
    }

    pub fn ranked_views(
        usage: &[u64; crate::layout::PANEL_VIEW_USAGE_COUNT],
        available: impl IntoIterator<Item = Tab>,
    ) -> Vec<Tab> {
        let mut tabs = available.into_iter().collect::<Vec<_>>();
        tabs.sort_by_key(|tab| {
            let index = tab.usage_index();
            let count = index.map(|index| usage[index]).unwrap_or(0);
            let primary_view_priority = usize::from(*tab != Tab::Browser);
            (
                primary_view_priority,
                std::cmp::Reverse(count),
                index.unwrap_or(usize::MAX),
            )
        });
        tabs
    }
}

#[cfg(test)]
mod tests {
    use super::{DockPosition, Tab, Workspace};
    use crate::layout::LayoutPreferences;

    #[test]
    fn first_panel_view_is_browser_without_starting_a_terminal() {
        let mut panel = Workspace::default();

        assert_eq!(panel.active_tab, Tab::Browser);
        assert_eq!(panel.open_tabs(), &[Tab::Browser]);
        assert!(!panel.browser_open);
        assert!(panel.terminal.session_ids().is_empty());
        panel.set_visible(true);
        assert!(panel.browser_open);
        assert!(!panel.terminal.is_open());
        assert!(!panel.terminal.has_running_sessions());
    }

    #[test]
    fn legacy_agents_tab_selection_routes_to_the_panel_home() {
        let mut panel = Workspace::default();

        panel.select(Tab::Agents);

        assert_eq!(panel.active_tab, Tab::Home);
        assert!(panel.is_tab_open(Tab::Home));
        assert_eq!(Tab::Agents.label(), Tab::Home.label());
    }

    #[test]
    fn moving_and_hiding_the_panel_preserves_tab_and_terminal_session_ids() {
        let mut panel = Workspace::default();
        let mut preferences = LayoutPreferences {
            panel_visible: true,
            panel_width: 640.0,
            panel_height: 360.0,
            ..LayoutPreferences::default()
        };
        panel.set_visible(true);
        let session_ids = panel.terminal.session_ids();

        panel.expanded = true;
        panel.set_dock(&mut preferences, DockPosition::Right);
        assert!(!panel.expanded);
        assert_eq!(panel.active_tab, Tab::Browser);
        assert_eq!(panel.terminal.session_ids(), session_ids);
        assert_eq!(preferences.panel_width, 640.0);
        assert_eq!(preferences.panel_height, 360.0);

        panel.activate(Tab::Journal);
        panel.set_dock(&mut preferences, DockPosition::Bottom);
        assert_eq!(panel.active_tab, Tab::Journal);
        assert_eq!(panel.terminal.session_ids(), session_ids);

        panel.set_visible(false);
        panel.set_visible(true);
        assert_eq!(panel.active_tab, Tab::Journal);
        assert_eq!(panel.open_tabs(), &[Tab::Browser, Tab::Journal]);
        assert_eq!(panel.terminal.session_ids(), session_ids);
    }

    #[test]
    fn dock_shortcuts_toggle_visibility_and_move_the_shared_panel_without_losing_state() {
        let mut panel = Workspace::default();
        let mut preferences = LayoutPreferences {
            panel_visible: true,
            panel_dock: DockPosition::Bottom,
            panel_width: 640.0,
            panel_height: 360.0,
            ..LayoutPreferences::default()
        };
        panel.select(Tab::Terminal);
        panel.set_visible(true);
        let session_ids = panel.terminal.session_ids();

        panel.expanded = true;
        panel.toggle_dock(&mut preferences, DockPosition::Bottom);
        assert!(!preferences.panel_visible);
        assert!(!panel.expanded);
        assert_eq!(preferences.panel_dock, DockPosition::Bottom);

        panel.toggle_dock(&mut preferences, DockPosition::Bottom);
        assert!(preferences.panel_visible);
        assert_eq!(panel.active_tab, Tab::Terminal);
        assert_eq!(panel.terminal.session_ids(), session_ids);

        panel.expanded = true;
        panel.toggle_dock(&mut preferences, DockPosition::Right);
        assert!(preferences.panel_visible);
        assert_eq!(preferences.panel_dock, DockPosition::Right);
        assert!(!panel.expanded);
        assert_eq!(panel.active_tab, Tab::Terminal);
        assert_eq!(panel.terminal.session_ids(), session_ids);
        assert_eq!(preferences.panel_width, 640.0);
        assert_eq!(preferences.panel_height, 360.0);

        panel.toggle_dock(&mut preferences, DockPosition::Right);
        assert!(!preferences.panel_visible);
        panel.toggle_dock(&mut preferences, DockPosition::Bottom);
        assert!(preferences.panel_visible);
        assert_eq!(preferences.panel_dock, DockPosition::Bottom);
        assert_eq!(panel.active_tab, Tab::Terminal);
        assert_eq!(panel.terminal.session_ids(), session_ids);
    }

    #[test]
    fn closing_the_last_terminal_keeps_the_shared_panel_on_an_empty_terminal_tab() {
        let mut panel = Workspace::default();
        panel.set_visible(true);
        panel.select(Tab::Terminal);
        let session_id = panel.terminal.insert_stopped_session_for_test();

        panel.terminal.close_tab(session_id);

        assert!(panel.terminal.session_ids().is_empty());
        assert!(!panel.terminal.is_open());
        assert_eq!(panel.active_tab, Tab::Terminal);
    }

    #[test]
    fn closing_browser_clears_its_pending_activation() {
        let mut panel = Workspace::default();
        panel.browser_open = true;
        panel.pending_tab = Some(Tab::Browser);
        panel.select(Tab::Browser);

        panel.close_browser();

        assert!(!panel.browser_open);
        assert_eq!(panel.pending_tab, None);
        assert_eq!(panel.active_tab, Tab::Browser);
        assert!(!panel.is_tab_open(Tab::Browser));
    }

    #[test]
    fn opened_views_stay_open_in_the_background_until_closed() {
        let mut panel = Workspace::default();

        panel.select(Tab::Journal);
        panel.select(Tab::Browser);
        panel.select(Tab::Browser);
        panel.select(Tab::Journal);

        assert_eq!(panel.active_tab, Tab::Journal);
        assert_eq!(panel.open_tabs(), &[Tab::Browser, Tab::Journal]);
        assert!(panel.close_tab(Tab::Browser));
        assert_eq!(panel.active_tab, Tab::Journal);
        assert_eq!(panel.open_tabs(), &[Tab::Journal]);
        assert!(!panel.close_tab(Tab::Browser));
        assert!(!panel.close_tab(Tab::Home));
    }

    #[test]
    fn closing_the_active_tab_selects_the_previous_open_view() {
        let mut panel = Workspace::default();
        let terminal_session_ids = panel.terminal.session_ids();
        panel.select(Tab::Terminal);
        panel.select(Tab::Ports);
        panel.select(Tab::Output);

        assert!(panel.close_tab(Tab::Output));
        assert_eq!(panel.active_tab, Tab::Ports);
        assert_eq!(
            panel.open_tabs(),
            &[Tab::Browser, Tab::Terminal, Tab::Ports]
        );
        assert!(panel.is_tab_open(Tab::Terminal));
        assert_eq!(panel.terminal.session_ids(), terminal_session_ids);
        assert!(!panel.terminal.has_running_sessions());

        assert!(panel.close_tab(Tab::Ports));
        assert_eq!(panel.active_tab, Tab::Terminal);
        assert_eq!(panel.open_tabs(), &[Tab::Browser, Tab::Terminal]);
        assert!(panel.is_tab_open(Tab::Terminal));
        assert_eq!(panel.terminal.session_ids(), terminal_session_ids);
        assert!(!panel.terminal.has_running_sessions());

        assert!(panel.close_tab(Tab::Terminal));
        assert_eq!(panel.active_tab, Tab::Browser);
        assert_eq!(panel.open_tabs(), &[Tab::Browser]);
    }

    #[test]
    fn first_use_order_is_stable_and_explicit_choices_rank_by_saturating_counts() {
        let mut preferences = LayoutPreferences::default();
        assert_eq!(Tab::USAGE_ORDER[0], Tab::Journal);
        assert_eq!(Tab::USAGE_ORDER[1], Tab::Output);
        assert_eq!(Tab::USAGE_ORDER[2], Tab::Ports);
        assert_eq!(Tab::USAGE_ORDER[3], Tab::Terminal);
        assert_eq!(Tab::USAGE_ORDER[7], Tab::Dossier);
        assert_eq!(
            Workspace::ranked_views(
                &[0; 8],
                [
                    Tab::Terminal,
                    Tab::Ports,
                    Tab::Journal,
                    Tab::Browser,
                    Tab::Output
                ],
            ),
            [
                Tab::Browser,
                Tab::Journal,
                Tab::Output,
                Tab::Ports,
                Tab::Terminal
            ]
        );
        let mut browser_usage = [0; 8];
        browser_usage[0] = 10;
        browser_usage[4] = 1;
        assert_eq!(
            Workspace::ranked_views(&browser_usage, [Tab::Browser, Tab::Journal, Tab::Output],),
            [Tab::Browser, Tab::Journal, Tab::Output]
        );

        let mut panel = Workspace::default();
        assert_eq!(panel.active_tab, Tab::Browser);
        assert_eq!(preferences.panel_view_usage, [0; 8]);
        panel.select(Tab::Journal);
        panel.record_explicit_choice(&mut preferences);
        panel.select(Tab::Terminal);
        panel.record_explicit_choice(&mut preferences);
        assert_eq!(preferences.panel_view_usage[0], 1);
        assert_eq!(preferences.panel_view_usage[3], 1);

        preferences.panel_view_usage[0] = u64::MAX;
        panel.select(Tab::Journal);
        panel.record_explicit_choice(&mut preferences);
        assert_eq!(preferences.panel_view_usage[0], u64::MAX);

        let serialized = serde_json::to_string(&preferences).unwrap();
        let restored: LayoutPreferences = serde_json::from_str(&serialized).unwrap();
        let ranked = Workspace::ranked_views(
            &restored.normalized().panel_view_usage,
            [Tab::Terminal, Tab::Ports, Tab::Journal, Tab::Output],
        );
        assert_eq!(
            ranked,
            [Tab::Journal, Tab::Terminal, Tab::Output, Tab::Ports]
        );
    }
}
