use serde::{Deserialize, Serialize};

pub const LAYOUT_SETTING_KEY: &str = "desktop_layout_v1";
pub const DEFAULT_NAVIGATION_WIDTH: f32 = 270.0;
pub const DEFAULT_CONTEXT_WIDTH: f32 = 300.0;
pub const DEFAULT_TERMINAL_RIGHT_WIDTH: f32 = 500.0;
pub const DEFAULT_TERMINAL_HEIGHT: f32 = 300.0;
pub const MIN_CENTER_WIDTH: f32 = 420.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockPosition {
    #[default]
    Bottom,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutSurface {
    Workspace,
    Sites,
    Tools,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPreferences {
    pub schema_version: u8,
    pub navigation_visible: bool,
    pub context_visible: bool,
    pub terminal_visible: bool,
    pub terminal_dock: DockPosition,
    pub navigation_width: f32,
    pub context_width: f32,
    pub terminal_right_width: f32,
    pub terminal_height: f32,
}

impl Default for LayoutPreferences {
    fn default() -> Self {
        Self {
            schema_version: 1,
            navigation_visible: true,
            context_visible: false,
            terminal_visible: false,
            terminal_dock: DockPosition::Bottom,
            navigation_width: DEFAULT_NAVIGATION_WIDTH,
            context_width: DEFAULT_CONTEXT_WIDTH,
            terminal_right_width: DEFAULT_TERMINAL_RIGHT_WIDTH,
            terminal_height: DEFAULT_TERMINAL_HEIGHT,
        }
    }
}

impl LayoutPreferences {
    pub fn normalized(mut self) -> Self {
        if self.schema_version != 1 {
            return Self::default();
        }
        self.navigation_width = finite_clamp(
            self.navigation_width,
            DEFAULT_NAVIGATION_WIDTH,
            220.0,
            340.0,
        );
        self.context_width = finite_clamp(self.context_width, DEFAULT_CONTEXT_WIDTH, 260.0, 420.0);
        self.terminal_right_width = finite_clamp(
            self.terminal_right_width,
            DEFAULT_TERMINAL_RIGHT_WIDTH,
            330.0,
            840.0,
        );
        self.terminal_height =
            finite_clamp(self.terminal_height, DEFAULT_TERMINAL_HEIGHT, 170.0, 660.0);
        self
    }

    pub fn effective(&self, surface: LayoutSurface, available_width: f32) -> EffectiveLayout {
        self.effective_with_auxiliary_right_panel(surface, available_width, false)
    }

    pub fn effective_with_auxiliary_right_panel(
        &self,
        surface: LayoutSurface,
        available_width: f32,
        auxiliary_right_panel: bool,
    ) -> EffectiveLayout {
        let mut navigation = surface != LayoutSurface::Tools && self.navigation_visible;
        let mut context = surface == LayoutSurface::Workspace && self.context_visible;
        let rail_width = if surface == LayoutSurface::Tools {
            0.0
        } else {
            76.0
        };
        let terminal = self.terminal_visible;
        let terminal_right = terminal && self.terminal_dock == DockPosition::Right;
        let requested_right_width = right_host_width(
            context || auxiliary_right_panel,
            terminal_right,
            self.context_width,
            self.terminal_right_width,
        );
        let max_right_width = (available_width.max(0.0) - rail_width - MIN_CENTER_WIDTH)
            .max(if terminal_right { 330.0 } else { 260.0 });
        let mut right_panel_width = requested_right_width.min(max_right_width);
        let mut compacted_navigation = false;
        let mut compacted_context = false;

        let center_width = available_width.max(0.0)
            - rail_width
            - if navigation {
                self.navigation_width
            } else {
                0.0
            }
            - right_panel_width;

        if center_width < MIN_CENTER_WIDTH && terminal_right && navigation {
            navigation = false;
            compacted_navigation = true;
        }

        let mut center_width = available_width.max(0.0)
            - rail_width
            - if navigation {
                self.navigation_width
            } else {
                0.0
            }
            - right_panel_width;
        if center_width < MIN_CENTER_WIDTH && context {
            context = false;
            compacted_context = true;
            right_panel_width = right_host_width(
                context || auxiliary_right_panel,
                terminal_right,
                self.context_width,
                self.terminal_right_width,
            )
            .min(max_right_width);
            center_width = available_width.max(0.0)
                - rail_width
                - if navigation {
                    self.navigation_width
                } else {
                    0.0
                }
                - right_panel_width;
        }
        if center_width < MIN_CENTER_WIDTH && navigation {
            navigation = false;
            compacted_navigation = true;
        }

        EffectiveLayout {
            navigation_visible: navigation,
            context_visible: context,
            terminal_visible: terminal,
            terminal_dock: self.terminal_dock,
            right_panel_width,
            navigation_compacted: compacted_navigation,
            context_compacted: compacted_context,
        }
    }
}

fn right_host_width(
    context: bool,
    terminal_right: bool,
    context_width: f32,
    terminal_right_width: f32,
) -> f32 {
    match (context, terminal_right) {
        // When both contents share one right host, that host follows the
        // terminal's right-dock preference. The context width is used again
        // when the context is shown without a right-docked terminal.
        (true, true) => terminal_right_width,
        (true, false) => context_width,
        (false, true) => terminal_right_width,
        (false, false) => 0.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectiveLayout {
    pub navigation_visible: bool,
    pub context_visible: bool,
    pub terminal_visible: bool,
    pub terminal_dock: DockPosition,
    pub right_panel_width: f32,
    pub navigation_compacted: bool,
    pub context_compacted: bool,
}

fn finite_clamp(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::{DockPosition, LayoutPreferences, LayoutSurface};

    #[test]
    fn compacting_context_releases_its_width_before_hiding_navigation() {
        let preferences = LayoutPreferences {
            context_visible: true,
            ..LayoutPreferences::default()
        };

        let effective = preferences.effective(LayoutSurface::Workspace, 1000.0);

        assert!(effective.navigation_visible);
        assert!(!effective.context_visible);
        assert!(effective.context_compacted);
        assert_eq!(effective.right_panel_width, 0.0);
    }

    #[test]
    fn shared_right_host_uses_terminal_width_when_context_width_is_larger() {
        let preferences = LayoutPreferences {
            navigation_visible: false,
            context_visible: true,
            terminal_visible: true,
            terminal_dock: DockPosition::Right,
            context_width: 420.0,
            terminal_right_width: 330.0,
            ..LayoutPreferences::default()
        };

        let effective = preferences.effective(LayoutSurface::Workspace, 1280.0);

        assert!(effective.context_visible);
        assert!(effective.terminal_visible);
        assert_eq!(effective.right_panel_width, 330.0);
    }

    #[test]
    fn tools_does_not_reserve_a_navigation_rail_that_is_not_rendered() {
        let preferences = LayoutPreferences {
            terminal_visible: true,
            terminal_dock: DockPosition::Right,
            terminal_right_width: 500.0,
            ..LayoutPreferences::default()
        };

        let effective = preferences.effective(LayoutSurface::Tools, 950.0);

        assert!(!effective.navigation_visible);
        assert_eq!(effective.right_panel_width, 500.0);
    }

    #[test]
    fn minimum_window_width_preserves_the_central_area_with_right_terminal() {
        let preferences = LayoutPreferences {
            navigation_width: 340.0,
            context_visible: true,
            terminal_visible: true,
            terminal_dock: DockPosition::Right,
            terminal_right_width: 840.0,
            ..LayoutPreferences::default()
        };

        let effective = preferences.effective(LayoutSurface::Workspace, 980.0);
        let central_width = 980.0 - 76.0 - effective.right_panel_width;

        assert!(!effective.navigation_visible);
        assert!(effective.context_visible);
        assert!(effective.navigation_compacted);
        assert!(central_width >= super::MIN_CENTER_WIDTH);
    }

    #[test]
    fn browser_right_panel_reserves_width_without_showing_project_context() {
        let preferences = LayoutPreferences::default();

        let effective = preferences.effective_with_auxiliary_right_panel(
            LayoutSurface::Workspace,
            1280.0,
            true,
        );

        assert!(!effective.context_visible);
        assert_eq!(effective.right_panel_width, preferences.context_width);
    }

    #[test]
    fn browser_right_panel_preserves_center_width_on_a_narrow_window() {
        let preferences = LayoutPreferences::default();

        let effective =
            preferences.effective_with_auxiliary_right_panel(LayoutSurface::Workspace, 980.0, true);
        let center_width = 980.0
            - 76.0
            - if effective.navigation_visible {
                preferences.navigation_width
            } else {
                0.0
            }
            - effective.right_panel_width;

        assert!(effective.navigation_compacted);
        assert!(center_width >= super::MIN_CENTER_WIDTH);
    }
}
