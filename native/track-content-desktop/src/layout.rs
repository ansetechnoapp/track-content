use serde::{Deserialize, Serialize};

pub const LAYOUT_SETTING_KEY: &str = "desktop_layout_v1";
pub const DEFAULT_NAVIGATION_WIDTH: f32 = 270.0;
pub const DEFAULT_CONTEXT_WIDTH: f32 = 300.0;
pub const DEFAULT_TERMINAL_RIGHT_WIDTH: f32 = 500.0;
pub const DEFAULT_TERMINAL_HEIGHT: f32 = 300.0;
pub const DEFAULT_UTILITY_PANEL_HEIGHT: f32 = 228.0;
pub const MIN_CENTER_WIDTH: f32 = 420.0;
pub const MIN_CONTEXT_WIDTH: f32 = 260.0;
pub const MIN_TERMINAL_RIGHT_WIDTH: f32 = 330.0;
pub const MAX_RIGHT_PANEL_WIDTH: f32 = 840.0;
pub const MAX_INSPECTOR_WIDTH: f32 = 420.0;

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
    pub right_panel_visible: bool,
    pub terminal_visible: bool,
    pub terminal_dock: DockPosition,
    pub navigation_width: f32,
    pub context_width: f32,
    pub terminal_right_width: f32,
    pub terminal_height: f32,
    pub utility_panel_height: f32,
}

impl Default for LayoutPreferences {
    fn default() -> Self {
        Self {
            schema_version: 2,
            navigation_visible: false,
            context_visible: false,
            right_panel_visible: true,
            terminal_visible: false,
            terminal_dock: DockPosition::Bottom,
            navigation_width: DEFAULT_NAVIGATION_WIDTH,
            context_width: DEFAULT_CONTEXT_WIDTH,
            terminal_right_width: DEFAULT_TERMINAL_RIGHT_WIDTH,
            terminal_height: DEFAULT_TERMINAL_HEIGHT,
            utility_panel_height: DEFAULT_UTILITY_PANEL_HEIGHT,
        }
    }
}

impl LayoutPreferences {
    pub fn normalized(mut self) -> Self {
        match self.schema_version {
            1 => {
                // The old persistent sidebar becomes an on-demand library drawer.
                // Keep the user's dock and inspector choices, but start with the
                // new canvas unobstructed.
                self.schema_version = 2;
                self.navigation_visible = false;
            }
            2 => {}
            _ => return Self::default(),
        }
        self.navigation_width = finite_clamp(
            self.navigation_width,
            DEFAULT_NAVIGATION_WIDTH,
            220.0,
            340.0,
        );
        self.context_width = finite_clamp(
            self.context_width,
            DEFAULT_CONTEXT_WIDTH,
            MIN_CONTEXT_WIDTH,
            MAX_RIGHT_PANEL_WIDTH,
        );
        self.terminal_right_width = finite_clamp(
            self.terminal_right_width,
            DEFAULT_TERMINAL_RIGHT_WIDTH,
            MIN_TERMINAL_RIGHT_WIDTH,
            MAX_RIGHT_PANEL_WIDTH,
        );
        self.terminal_height =
            finite_clamp(self.terminal_height, DEFAULT_TERMINAL_HEIGHT, 170.0, 660.0);
        self.utility_panel_height = finite_clamp(
            self.utility_panel_height,
            DEFAULT_UTILITY_PANEL_HEIGHT,
            135.0,
            380.0,
        );
        self
    }

    pub fn set_right_panel_width(&mut self, width: f32, terminal_right: bool) {
        if terminal_right {
            self.terminal_right_width = finite_clamp(
                width,
                DEFAULT_TERMINAL_RIGHT_WIDTH,
                MIN_TERMINAL_RIGHT_WIDTH,
                MAX_RIGHT_PANEL_WIDTH,
            );
        } else {
            self.context_width = finite_clamp(
                width,
                DEFAULT_CONTEXT_WIDTH,
                MIN_CONTEXT_WIDTH,
                MAX_RIGHT_PANEL_WIDTH,
            );
        }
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
        let navigation = surface != LayoutSurface::Tools && self.navigation_visible;
        let auxiliary_right_panel = auxiliary_right_panel && self.right_panel_visible;
        let mut context = matches!(surface, LayoutSurface::Workspace | LayoutSurface::Tools)
            && self.right_panel_visible
            && self.context_visible;
        let rail_width = if surface == LayoutSurface::Tools {
            0.0
        } else {
            76.0
        };
        let terminal = self.terminal_visible;
        let terminal_right =
            self.right_panel_visible && terminal && self.terminal_dock == DockPosition::Right;
        let requested_right_width = right_host_width(
            context || auxiliary_right_panel,
            terminal_right,
            self.context_width,
            self.terminal_right_width,
        );
        let max_right_width = (available_width.max(0.0) - rail_width - MIN_CENTER_WIDTH)
            .max(if terminal_right { 330.0 } else { 260.0 });
        let mut right_panel_width = requested_right_width.min(max_right_width);
        let mut compacted_context = false;

        let center_width = available_width.max(0.0) - rail_width - right_panel_width;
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
        }

        EffectiveLayout {
            navigation_visible: navigation,
            context_visible: context,
            right_panel_visible: self.right_panel_visible,
            terminal_visible: terminal,
            terminal_dock: self.terminal_dock,
            right_panel_width,
            navigation_compacted: false,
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
    pub right_panel_visible: bool,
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
    use super::{
        DEFAULT_CONTEXT_WIDTH, DEFAULT_UTILITY_PANEL_HEIGHT, DockPosition, LayoutPreferences,
        LayoutSurface,
    };
    use eframe::egui;

    #[test]
    fn browser_dock_width_survives_serialization_and_normalization() {
        let mut preferences = LayoutPreferences::default();
        for width in [260.0, 500.0, 720.0, 840.0] {
            preferences.set_right_panel_width(width, false);
            let restored: LayoutPreferences =
                serde_json::from_str(&serde_json::to_string(&preferences).unwrap()).unwrap();
            assert_eq!(restored.normalized().context_width, width);
        }
        preferences.set_right_panel_width(950.0, false);
        assert_eq!(preferences.context_width, super::MAX_RIGHT_PANEL_WIDTH);
        preferences.set_right_panel_width(f32::NAN, false);
        assert_eq!(preferences.context_width, DEFAULT_CONTEXT_WIDTH);
    }

    #[test]
    fn resizing_shared_right_host_updates_only_its_owner() {
        let mut preferences = LayoutPreferences::default();
        preferences.set_right_panel_width(720.0, false);
        preferences.set_right_panel_width(600.0, true);
        let restored = preferences.normalized();
        assert_eq!(restored.context_width, 720.0);
        assert_eq!(restored.terminal_right_width, 600.0);
    }

    fn show_resizable_utility_panel(
        ctx: &egui::Context,
        default_height: f32,
        events: Vec<egui::Event>,
    ) -> egui::Rect {
        let mut panel_rect = egui::Rect::NOTHING;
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
                let output = egui::TopBottomPanel::bottom("utility-panel-resize-test")
                    .default_height(default_height)
                    .min_height(135.0)
                    .max_height(380.0)
                    .resizable(true)
                    .show(ctx, |ui| {
                        ui.take_available_space();
                        ui.label("Contenu du panneau");
                    });
                panel_rect = output.response.rect;
            },
        );
        panel_rect
    }

    fn pointer_move(pos: egui::Pos2) -> egui::Event {
        egui::Event::PointerMoved(pos)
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
    fn library_drawer_does_not_consume_width_before_context_is_compacted() {
        let preferences = LayoutPreferences {
            context_visible: true,
            ..LayoutPreferences::default()
        };

        let effective = preferences.effective(LayoutSurface::Workspace, 1000.0);

        assert!(!effective.navigation_visible);
        assert!(effective.context_visible);
        assert!(!effective.context_compacted);
        assert_eq!(effective.right_panel_width, DEFAULT_CONTEXT_WIDTH);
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
        assert!(!effective.navigation_compacted);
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

        assert!(!effective.navigation_compacted);
        assert!(center_width >= super::MIN_CENTER_WIDTH);
    }

    #[test]
    fn hiding_right_panel_releases_its_width_and_preserves_bottom_terminal_state() {
        let preferences = LayoutPreferences {
            context_visible: true,
            right_panel_visible: false,
            terminal_visible: true,
            terminal_dock: DockPosition::Bottom,
            ..LayoutPreferences::default()
        };

        let effective = preferences.effective(LayoutSurface::Workspace, 1280.0);
        let with_browser = preferences.effective_with_auxiliary_right_panel(
            LayoutSurface::Workspace,
            1280.0,
            true,
        );

        assert!(!effective.context_visible);
        assert!(!effective.right_panel_visible);
        assert!(effective.terminal_visible);
        assert_eq!(effective.right_panel_width, 0.0);
        assert_eq!(with_browser.right_panel_width, 0.0);
    }

    #[test]
    fn tools_surface_can_show_project_context_in_the_right_panel() {
        let preferences = LayoutPreferences {
            context_visible: true,
            ..LayoutPreferences::default()
        };

        let effective = preferences.effective(LayoutSurface::Tools, 1280.0);

        assert!(effective.context_visible);
        assert_eq!(effective.right_panel_width, preferences.context_width);
    }

    #[test]
    fn old_layout_preferences_default_the_new_utility_panel_height() {
        let preferences: LayoutPreferences =
            serde_json::from_value(serde_json::json!({ "schema_version": 1 })).unwrap();

        assert_eq!(
            preferences.utility_panel_height,
            DEFAULT_UTILITY_PANEL_HEIGHT
        );
        assert!(preferences.right_panel_visible);
    }

    #[test]
    fn utility_panel_height_is_bounded_and_non_finite_values_use_the_default() {
        let too_small = LayoutPreferences {
            utility_panel_height: 80.0,
            ..LayoutPreferences::default()
        }
        .normalized();
        let too_large = LayoutPreferences {
            utility_panel_height: 500.0,
            ..LayoutPreferences::default()
        }
        .normalized();
        let not_finite = LayoutPreferences {
            utility_panel_height: f32::NAN,
            ..LayoutPreferences::default()
        }
        .normalized();

        assert_eq!(too_small.utility_panel_height, 135.0);
        assert_eq!(too_large.utility_panel_height, 380.0);
        assert_eq!(
            not_finite.utility_panel_height,
            DEFAULT_UTILITY_PANEL_HEIGHT
        );
    }

    #[test]
    fn utility_panel_keeps_dragged_height_when_growing_and_shrinking() {
        let ctx = egui::Context::default();
        let mut saved_height = DEFAULT_UTILITY_PANEL_HEIGHT;
        let initial_rect = show_resizable_utility_panel(&ctx, saved_height, Vec::new());
        let start = egui::pos2(400.0, initial_rect.top());
        let higher = egui::pos2(start.x, start.y - 60.0);

        let _ = show_resizable_utility_panel(&ctx, saved_height, vec![pointer_move(start)]);
        let _ = show_resizable_utility_panel(
            &ctx,
            saved_height,
            vec![pointer_move(start), pointer_button(start, true)],
        );
        let during_grow =
            show_resizable_utility_panel(&ctx, saved_height, vec![pointer_move(higher)]);
        saved_height = during_grow.height().clamp(135.0, 380.0);
        let after_preference_update =
            show_resizable_utility_panel(&ctx, saved_height, vec![pointer_move(higher)]);
        let grown_rect =
            show_resizable_utility_panel(&ctx, saved_height, vec![pointer_button(higher, false)]);

        assert!(during_grow.height() > initial_rect.height() + 40.0);
        assert!((after_preference_update.height() - during_grow.height()).abs() < 1.0);
        assert!((grown_rect.height() - during_grow.height()).abs() < 1.0);

        let restored_context = egui::Context::default();
        let restored_after_growth =
            show_resizable_utility_panel(&restored_context, saved_height, Vec::new());
        assert!((restored_after_growth.height() - grown_rect.height()).abs() < 1.0);

        let start = egui::pos2(400.0, grown_rect.top());
        let lower = egui::pos2(start.x, start.y + 60.0);
        let _ = show_resizable_utility_panel(&ctx, saved_height, vec![pointer_move(start)]);
        let _ = show_resizable_utility_panel(
            &ctx,
            saved_height,
            vec![pointer_move(start), pointer_button(start, true)],
        );
        let during_reduction =
            show_resizable_utility_panel(&ctx, saved_height, vec![pointer_move(lower)]);
        saved_height = during_reduction.height().clamp(135.0, 380.0);
        let after_reduction_preference_update =
            show_resizable_utility_panel(&ctx, saved_height, vec![pointer_move(lower)]);
        let reduced_rect =
            show_resizable_utility_panel(&ctx, saved_height, vec![pointer_button(lower, false)]);

        assert!(during_reduction.height() < grown_rect.height() - 40.0);
        assert!(
            (after_reduction_preference_update.height() - during_reduction.height()).abs() < 1.0
        );
        assert!((reduced_rect.height() - during_reduction.height()).abs() < 1.0);
        assert!(reduced_rect.height() > 135.0);

        let restored_context = egui::Context::default();
        let restored_after_reduction =
            show_resizable_utility_panel(&restored_context, saved_height, Vec::new());
        assert!((restored_after_reduction.height() - reduced_rect.height()).abs() < 1.0);
    }
}
