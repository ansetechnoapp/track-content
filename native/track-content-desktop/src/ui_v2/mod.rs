//! Native WebView2 host (`wry`) for Track Content Desktop UI v2 (opt-in via `--ui=v2`; `egui` remains default).

mod cef_compositor;
mod window_drag;

use crate::ui_bridge::{UiBridgeServer, protocol::WindowCommand};
use eframe::egui;

/// Enforces strict screen ownership for the Sites CEF browser viewport across
/// all 9 screens so a stale `screen` rect can never leak outside `browser` and
/// a stale `dock` rect can never leak into `browser` or `hyperframes_studio`.
fn browser_screen_allows_mode(active_screen: &str, mode: &str) -> bool {
    match mode {
        "screen" => active_screen == "browser",
        "dock" => active_screen != "browser" && active_screen != "hyperframes_studio",
        _ => false,
    }
}

pub fn run(dev_url: Option<String>) -> eframe::Result {
    let bridge = match UiBridgeServer::start() {
        Ok(server) => server,
        Err(error) => {
            eprintln!("Démarrage du serveur UI v2 impossible : {error}");
            std::process::exit(1);
        }
    };
    let entry_url = bridge.entry_url(dev_url.as_deref());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Track Content Desktop")
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([980.0, 680.0]);
    #[cfg(windows)]
    {
        viewport = viewport.with_decorations(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Track Content Desktop",
        options,
        Box::new(move |_creation_context| {
            Ok(Box::new(UiV2HostApp::new(bridge, entry_url)))
        }),
    )
}

struct UiV2HostApp {
    bridge: UiBridgeServer,
    entry_url: String,
    sites_workspace: crate::sites::Workspace,
    hyperframes_workspace: crate::hyperframes_studio::Workspace,
    terminal_workspace: crate::terminal::Workspace,
    webview_host: crate::webview_host::EmbeddedWebViewHost,
    hyperframes_state: crate::ui_bridge::hyperframes::SharedHyperframesHostState,
    last_active_project_id: String,
    last_active_screen: String,
    #[cfg(windows)]
    web_context: Option<wry::WebContext>,
    #[cfg(windows)]
    webview: Option<wry::WebView>,
    #[cfg(windows)]
    last_rect: Option<egui::Rect>,
    #[cfg(windows)]
    init_error: Option<String>,
    #[cfg(windows)]
    cef_compositor: cef_compositor::CefWebViewCompositor,
}

impl UiV2HostApp {
    fn new(bridge: UiBridgeServer, entry_url: String) -> Self {
        #[cfg(windows)]
        let web_context = crate::desktop_data::root()
            .ok()
            .map(|root| wry::WebContext::new(Some(root.join("ui-v2-webview"))));
        let hyperframes_state = bridge.hyperframes_state();
        Self {
            bridge,
            entry_url,
            sites_workspace: crate::sites::Workspace::default(),
            hyperframes_workspace: crate::hyperframes_studio::Workspace::default(),
            terminal_workspace: crate::terminal::Workspace::default(),
            webview_host: crate::webview_host::EmbeddedWebViewHost::default(),
            hyperframes_state,
            last_active_project_id: String::new(),
            last_active_screen: String::new(),
            #[cfg(windows)]
            web_context,
            #[cfg(windows)]
            webview: None,
            #[cfg(windows)]
            last_rect: None,
            #[cfg(windows)]
            init_error: None,
            #[cfg(windows)]
            cef_compositor: cef_compositor::CefWebViewCompositor::default(),
        }
    }

    #[cfg(windows)]
    fn ensure_webview(&mut self, frame: &eframe::Frame, rect: egui::Rect) {
        if self.webview.is_some() || self.init_error.is_some() {
            return;
        }
        let children_before = cef_compositor::CefWebViewCompositor::snapshot_direct_children(frame);
        let bounds = crate::webview_host::browser_bounds(rect);
        let builder = if let Some(context) = self.web_context.as_mut() {
            wry::WebViewBuilder::new_with_web_context(context)
        } else {
            wry::WebViewBuilder::new()
        };
        match builder
            .with_url(&self.entry_url)
            .with_bounds(bounds)
            .with_background_color((20, 20, 20, 255))
            .with_hotkeys_zoom(true)
            .with_devtools(cfg!(debug_assertions))
            .build_as_child(frame)
        {
            Ok(view) => {
                self.webview = Some(view);
                self.last_rect = Some(rect);
                self.cef_compositor
                    .register_webview_child(frame, &children_before);
            }
            Err(error) => {
                self.init_error = Some(format!(
                    "Impossible d’initialiser la surface WebView2 UI v2 : {error}"
                ));
            }
        }
    }
}

impl eframe::App for UiV2HostApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [20.0 / 255.0, 20.0 / 255.0, 20.0 / 255.0, 1.0]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        for command in self.bridge.drain_window_commands() {
            match command {
                WindowCommand::Minimize => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                WindowCommand::ToggleMaximize => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                WindowCommand::SetFullscreen(fullscreen) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen));
                }
                WindowCommand::Close => {
                    self.hyperframes_workspace.stop_owned_previews();
                    self.webview_host
                        .close_cef(crate::webview_host::Surface::HyperframesStudio);
                    self.webview_host
                        .close_cef(crate::webview_host::Surface::Sites);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                WindowCommand::StartDrag => {
                    #[cfg(windows)]
                    window_drag::start_native_drag(frame);
                    #[cfg(not(windows))]
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }
        }

        // Read in-memory session state instead of opening SQLite 30x/sec on the UI thread.
        let active_project_id = self.bridge.active_project_id();
        let active_screen = self.bridge.active_screen();
        if active_screen != self.last_active_screen {
            self.last_active_screen = active_screen.clone();
            #[cfg(windows)]
            if self.webview.is_some() {
                // Immediately clear cutouts and hide any foreign CEF child on
                // the very first frame of a screen transition before polling.
                self.cef_compositor
                    .sync(frame, cef_compositor::CefCompositorTarget::None);
            }
        }
        if active_project_id != self.last_active_project_id {
            self.last_active_project_id = active_project_id.clone();
            self.hyperframes_workspace
                .set_active_project(&active_project_id, &mut self.webview_host);
        }

        {
            let mut state = self
                .hyperframes_state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.hyperframes_workspace
                .set_overlay_open(state.viewport.overlay_occluding);
            let commands = std::mem::take(&mut state.pending_commands);
            drop(state);
            for command in commands {
                match command {
                    crate::ui_bridge::hyperframes::HyperframesCommand::Start(project_id) => {
                        self.hyperframes_workspace.execute_start(&project_id);
                    }
                    crate::ui_bridge::hyperframes::HyperframesCommand::Reload => {
                        self.hyperframes_workspace.execute_reload();
                    }
                    crate::ui_bridge::hyperframes::HyperframesCommand::Back => {
                        self.hyperframes_workspace.execute_back();
                    }
                    crate::ui_bridge::hyperframes::HyperframesCommand::Forward => {
                        self.hyperframes_workspace.execute_forward();
                    }
                }
            }
        }

        // Pump all embedded CEF surfaces (HyperFrames Studio, CanvasRenderer, closing views)
        // every frame so IPC events, navigation states, and clean shutdowns never stall.
        #[cfg(windows)]
        self.webview_host.poll_all_cef(ctx);

        let _ = self.sites_workspace.poll(ctx, &active_project_id);
        for command in self.bridge.drain_browser_commands() {
            self.sites_workspace.execute_browser_ui_command(ctx, command);
        }
        let viewport_request = self.bridge.browser_viewport_request();
        let browser_screen_allows =
            browser_screen_allows_mode(&active_screen, &viewport_request.mode);
        let viewport_visible = browser_screen_allows
            && viewport_request.visible
            && !viewport_request.overlay_occluding;
        let viewport_rect = viewport_request.rect.as_ref().map(|rect| {
            egui::Rect::from_min_size(
                egui::pos2(rect.x as f32, rect.y as f32),
                egui::vec2(rect.width as f32, rect.height as f32),
            )
        });
        #[cfg(windows)]
        self.sites_workspace.sync_browser(
            ctx,
            frame,
            viewport_visible,
            viewport_rect,
            viewport_request.overlay_occluding,
            &mut self.webview_host,
        );
        #[cfg(not(windows))]
        let _ = (&viewport_rect, viewport_visible);

        let hyperframes_request = self
            .hyperframes_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .viewport
            .clone();
        // Enforce strict screen ownership so the native HyperFrames CEF surface never bleeds over other tabs.
        let hyperframes_visible = active_screen == "hyperframes_studio"
            && hyperframes_request.visible
            && !hyperframes_request.overlay_occluding;
        let hyperframes_rect = hyperframes_request.rect.as_ref().map(|rect| {
            egui::Rect::from_min_size(
                egui::pos2(rect.x as f32, rect.y as f32),
                egui::vec2(rect.width as f32, rect.height as f32),
            )
        });
        #[cfg(windows)]
        self.hyperframes_workspace.sync_browser(
            ctx,
            frame,
            hyperframes_visible,
            hyperframes_rect,
            &mut self.terminal_workspace,
            &mut self.webview_host,
        );
        #[cfg(not(windows))]
        let _ = (&hyperframes_rect, hyperframes_visible);

        if viewport_visible || active_screen == "browser" || browser_screen_allows {
            let snapshot = self.sites_workspace.browser_snapshot();
            self.bridge.update_browser_snapshot(snapshot);
        }
        // Keep HyperFrames snapshot continuously current in memory so entering
        // HyperFrames Studio never flashes a stale "EN ATTENTE" badge.
        {
            let hyperframes_snapshot = self.hyperframes_workspace.snapshot();
            let mut state = self
                .hyperframes_state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.snapshot != hyperframes_snapshot {
                state.snapshot = hyperframes_snapshot;
            }
        }

        let host_rect = ctx.content_rect();
        #[cfg(windows)]
        {
            self.ensure_webview(frame, host_rect);
            if let Some(view) = self.webview.as_ref()
                && self.last_rect != Some(host_rect)
            {
                let _ = view.set_bounds(crate::webview_host::browser_bounds(host_rect));
                self.last_rect = Some(host_rect);
            }
            // Carve a Win32 GDI cutout strictly for the single authorized CEF surface
            // and demote any other visible CEF sibling below WebView2.
            let hf_identity = self
                .webview_host
                .cef_window_identity(crate::webview_host::Surface::HyperframesStudio);
            let cef_target = if hyperframes_visible
                && self.hyperframes_workspace.is_ready_for_viewport()
            {
                match hf_identity {
                    Some((hwnd, pid)) => {
                        cef_compositor::CefCompositorTarget::ExactChild { hwnd, pid }
                    }
                    None => cef_compositor::CefCompositorTarget::None,
                }
            } else if viewport_visible {
                cef_compositor::CefCompositorTarget::SitesViewport {
                    exclude_pid: hf_identity.map(|(_, pid)| pid),
                }
            } else {
                cef_compositor::CefCompositorTarget::None
            };
            self.cef_compositor.sync(frame, cef_target);
            if let Some(error) = &self.init_error {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading("Track Content Desktop — UI v2");
                    ui.colored_label(crate::ui_theme::error(ui), error);
                    ui.monospace(&self.entry_url);
                });
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (frame, host_rect);
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("Track Content Desktop — UI v2");
                ui.label("La surface WebView2 est active sous Windows.");
                ui.monospace(&self.entry_url);
            });
        }

        // Keep window commands (StartDrag, Minimize, Maximize) ultra-responsive (~12ms) even when CEF is hidden.
        let repaint_ms = if viewport_visible || hyperframes_visible {
            16
        } else {
            12
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(repaint_ms));
    }
}

#[cfg(test)]
mod tests {
    use super::browser_screen_allows_mode;

    #[test]
    fn browser_viewport_mode_is_strictly_scoped_across_all_screens() {
        let non_cef_screens = [
            "editing_studio",
            "home",
            "agent_scripts",
            "production",
            "settings",
            "motion",
            "import",
        ];

        assert!(browser_screen_allows_mode("browser", "screen"));
        assert!(!browser_screen_allows_mode("browser", "dock"));
        assert!(!browser_screen_allows_mode("browser", "hidden"));

        assert!(!browser_screen_allows_mode("hyperframes_studio", "screen"));
        assert!(!browser_screen_allows_mode("hyperframes_studio", "dock"));
        assert!(!browser_screen_allows_mode("hyperframes_studio", "hidden"));

        for screen in non_cef_screens {
            assert!(
                !browser_screen_allows_mode(screen, "screen"),
                "stale full-screen browser rect must not leak onto {screen}"
            );
            assert!(
                browser_screen_allows_mode(screen, "dock"),
                "docked WorkPanel browser must remain allowed on {screen}"
            );
            assert!(!browser_screen_allows_mode(screen, "hidden"));
        }
    }
}
