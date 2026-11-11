//! Application close barriers that must finish before the viewport exits.

use super::{TrackContentApp, egui};
use std::time::Duration;

impl TrackContentApp {
    pub(super) fn request_application_close(
        &mut self,
        ctx: &egui::Context,
        tools_close_ready: bool,
    ) {
        if !tools_close_ready
            && !self
                .workspaces
                .tools_web_workspace
                .request_safe_close(&mut self.workspaces.webview_host)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }

        let actor_running = self.workspaces.panel.agents.actor.is_some();
        if !self
            .workspaces
            .panel
            .agents
            .actor_shutdown_state
            .prepare_close(actor_running)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }

        self.begin_video_shutdown();
        if self.video_shutdown_complete() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.request_repaint_after(Duration::from_millis(20));
        }
    }
}
