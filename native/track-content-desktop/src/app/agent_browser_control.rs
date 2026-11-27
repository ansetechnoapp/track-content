//! Live control of the embedded CEF browser: tabs, navigation and sessions.
//!
//! Every operation delegates to the same `sites` workspace methods the visible
//! toolbar uses; the handler never starts a second browser nor moves cookies.
use super::{Screen, TrackContentApp, WorkspaceTab};
use crate::agent_runtime::contract::BrowserControlOperation;
use eframe::egui;

pub(super) fn apply(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
    operation: &BrowserControlOperation,
) -> Result<(), String> {
    app.workspaces
        .sites_workspace
        .agent_browser_control(ctx, operation)?;
    app.open_or_focus_tab(WorkspaceTab::for_screen(Screen::Browser));
    Ok(())
}
