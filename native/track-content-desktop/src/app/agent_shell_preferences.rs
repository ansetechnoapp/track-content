//! Agent-facing shell preferences applied through the Settings and layout helpers.

use super::TrackContentApp;
use crate::agent_runtime::contract::{
    ShellPanelDock, ShellPreferences,
};
use crate::layout::DockPosition;
use eframe::egui;

pub(super) fn apply(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
    preferences: &ShellPreferences,
) -> Result<&'static str, String> {
    let visible = preferences
        .panel_visible
        .unwrap_or(app.shell.layout_preferences.panel_visible);
    if preferences.panel_expanded == Some(true) && !visible {
        return Err("panel_expanded=true exige un panneau visible.".into());
    }
    let profile_change_requested = preferences.ui_appearance.is_some()
        || preferences.ui_density.is_some()
        || preferences.browser_restore_tabs.is_some();
    if profile_change_requested && app.settings_write_in_flight() {
        return Err("Une autre préférence est en cours d’enregistrement.".into());
    }

    if let Some(appearance) = preferences.ui_appearance {
        let appearance = match appearance {
            crate::agent_runtime::contract::ShellAppearance::Light => {
                crate::ui_theme::Appearance::Light
            }
            crate::agent_runtime::contract::ShellAppearance::Dark => {
                crate::ui_theme::Appearance::Dark
            }
            crate::agent_runtime::contract::ShellAppearance::Auto => {
                crate::ui_theme::Appearance::Auto
            }
        };
        app.try_save_ui_appearance(appearance, ctx)?;
    }
    if let Some(density) = preferences.ui_density {
        let density = match density {
            crate::agent_runtime::contract::ShellDensity::Standard => {
                crate::ui_theme::Density::Standard
            }
            crate::agent_runtime::contract::ShellDensity::Compact => {
                crate::ui_theme::Density::Compact
            }
        };
        app.try_save_ui_density(density)?;
    }
    if let Some(enabled) = preferences.browser_restore_tabs {
        app.try_save_browser_restore_tabs(enabled)?;
    }

    if preferences.reset_layout {
        app.reset_layout_preferences(ctx);
        ctx.request_repaint();
        return Ok("applied");
    }

    let mut layout_changed = false;
    if let Some(dock) = preferences.panel_dock {
        let dock = match dock {
            ShellPanelDock::Right => DockPosition::Right,
            ShellPanelDock::Bottom => DockPosition::Bottom,
        };
        app.workspaces
            .panel
            .set_dock(&mut app.shell.layout_preferences, dock);
        layout_changed = true;
    }
    if let Some(visible) = preferences.panel_visible {
        app.set_work_panel_visible(visible, ctx);
        layout_changed = true;
    }
    if let Some(expanded) = preferences.panel_expanded {
        app.workspaces.panel.expanded = expanded && visible;
        app.shell.layout_preferences.panel_expanded = app.workspaces.panel.expanded;
        layout_changed = true;
    }
    if let Some(compact) = preferences.editing_studio_compact_layout {
        app.shell.layout_preferences.editing_studio_compact_layout = Some(compact);
        #[cfg(windows)]
        app.update_project_panel_responsive_state(ctx);
        #[cfg(not(windows))]
        {
            app.shell.editing_studio_compact_layout = compact;
        }
        layout_changed = true;
    }
    if layout_changed {
        app.mark_layout_preferences_dirty();
        ctx.request_repaint();
    }
    Ok("applied")
}
