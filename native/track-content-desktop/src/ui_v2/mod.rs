//! Native WebView2 host (`wry` + `tao`) for Track Content Desktop UI v2.

pub(crate) mod agent_live;
pub(crate) mod agent_live_osr;
pub(crate) mod agent_live_studio;
mod cef_compositor;
mod host_cef_slot;
pub(crate) mod native_audio_host;
mod window_drag;

use crate::host_window::{HostRect, HostUserEvent, HostWakeup};
use crate::ui_bridge::{UiBridgeServer, protocol::WindowCommand};
use std::time::{Duration, Instant};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Fullscreen, Window, WindowBuilder};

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

fn current_host_metrics(window: &Window) -> (HostRect, f32) {
    let scale = window.scale_factor().max(0.5) as f32;
    let logical = window.inner_size().to_logical::<f32>(f64::from(scale));
    (
        HostRect::from_min_size(0.0, 0.0, logical.width.max(1.0), logical.height.max(1.0)),
        scale,
    )
}

pub fn run(dev_url: Option<String>) -> Result<(), String> {
    let bridge = UiBridgeServer::start()
        .map_err(|error| format!("Démarrage du serveur UI v2 impossible : {error}"))?;
    let entry_url = bridge.entry_url(dev_url.as_deref());

    let event_loop = EventLoopBuilder::<HostUserEvent>::with_user_event().build();
    let wakeup = HostWakeup::from_proxy(event_loop.create_proxy());

    let mut builder = WindowBuilder::new()
        .with_title("Track Content Desktop")
        .with_inner_size(tao::dpi::LogicalSize::new(1360.0_f64, 860.0_f64))
        .with_min_inner_size(tao::dpi::LogicalSize::new(980.0_f64, 680.0_f64));
    #[cfg(windows)]
    {
        builder = builder.with_decorations(false);
    }
    let window = builder
        .build(&event_loop)
        .map_err(|error| format!("Impossible de créer la fenêtre principale : {error}"))?;

    let mut app = UiV2HostApp::new(bridge, entry_url);

    event_loop.run(move |event, _, control_flow| match event {
        Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } => {
            app.shutdown_surfaces();
            *control_flow = ControlFlow::Exit;
        }
        Event::WindowEvent {
            event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
            ..
        } => {
            let (should_close, repaint_ms) = app.tick(&window, &wakeup);
            if should_close {
                *control_flow = ControlFlow::Exit;
            } else {
                *control_flow =
                    ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(repaint_ms));
            }
        }
        Event::NewEvents(StartCause::Init | StartCause::ResumeTimeReached { .. })
        | Event::UserEvent(HostUserEvent::Wakeup) => {
            let (should_close, repaint_ms) = app.tick(&window, &wakeup);
            if should_close {
                *control_flow = ControlFlow::Exit;
            } else {
                *control_flow =
                    ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(repaint_ms));
            }
        }
        _ => {}
    });
}

struct UiV2HostApp {
    bridge: UiBridgeServer,
    entry_url: String,
    sites_workspace: crate::sites::Workspace,
    hyperframes_workspace: crate::hyperframes_studio::Workspace,
    terminal_workspace: crate::terminal::Workspace,
    webview_host: crate::webview_host::EmbeddedWebViewHost,
    agent_live: agent_live::AgentLiveBridge,
    hyperframes_state: crate::ui_bridge::hyperframes::SharedHyperframesHostState,
    last_active_project_id: String,
    last_active_screen: String,
    #[cfg(windows)]
    web_context: Option<wry::WebContext>,
    #[cfg(windows)]
    webview: Option<wry::WebView>,
    #[cfg(windows)]
    last_rect: Option<HostRect>,
    #[cfg(windows)]
    init_error: Option<String>,
    #[cfg(windows)]
    init_error_reported: bool,
    #[cfg(windows)]
    cef_compositor: cef_compositor::CefWebViewCompositor,
    #[cfg(windows)]
    hyperframes_slot: host_cef_slot::HostCefSlot,
}

impl UiV2HostApp {
    fn new(bridge: UiBridgeServer, entry_url: String) -> Self {
        #[cfg(windows)]
        crate::sites::prewarm_cef_runtime_validation();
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
            agent_live: agent_live::AgentLiveBridge::new(),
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
            init_error_reported: false,
            #[cfg(windows)]
            cef_compositor: cef_compositor::CefWebViewCompositor::default(),
            #[cfg(windows)]
            hyperframes_slot: host_cef_slot::HostCefSlot::default(),
        }
    }

    fn shutdown_surfaces(&mut self) {
        self.agent_live.shutdown();
        self.hyperframes_workspace.stop_owned_previews();
        self.webview_host
            .close_cef(crate::webview_host::Surface::HyperframesStudio);
        self.webview_host
            .close_cef(crate::webview_host::Surface::Sites);
    }

    #[cfg(windows)]
    fn ensure_webview(&mut self, window: &Window, rect: HostRect) {
        if self.webview.is_some() || self.init_error.is_some() {
            return;
        }
        let children_before = cef_compositor::CefWebViewCompositor::snapshot_direct_children(window);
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
            .build_as_child(window)
        {
            Ok(view) => {
                self.webview = Some(view);
                self.last_rect = Some(rect);
                self.cef_compositor
                    .register_webview_child(window, &children_before);
            }
            Err(error) => {
                self.init_error = Some(format!(
                    "Impossible d’initialiser la surface WebView2 UI v2 : {error}"
                ));
            }
        }
    }

    fn tick(&mut self, window: &Window, wakeup: &HostWakeup) -> (bool, u64) {
        let mut should_close = false;
        for command in self.bridge.drain_window_commands() {
            match command {
                WindowCommand::Minimize => {
                    window.set_minimized(true);
                }
                WindowCommand::ToggleMaximize => {
                    window.set_maximized(!window.is_maximized());
                }
                WindowCommand::SetFullscreen(fullscreen) => {
                    window.set_fullscreen(if fullscreen {
                        Some(Fullscreen::Borderless(None))
                    } else {
                        None
                    });
                }
                WindowCommand::Close => {
                    self.shutdown_surfaces();
                    should_close = true;
                }
                WindowCommand::StartDrag => {
                    #[cfg(windows)]
                    window_drag::start_native_drag(window);
                    #[cfg(not(windows))]
                    let _ = window.drag_window();
                }
            }
        }

        if should_close {
            return (true, 12);
        }

        let (host_rect, pixels_per_point) = current_host_metrics(window);

        // Read in-memory session state instead of opening SQLite 30x/sec on the UI thread.
        let active_project_id = self.bridge.active_project_id();
        let active_screen = self.bridge.active_screen();
        #[cfg(windows)]
        if active_screen != self.last_active_screen && active_screen != "hyperframes_studio" {
            self.hyperframes_slot.hide_sync();
        }
        if active_screen != self.last_active_screen {
            self.last_active_screen = active_screen.clone();
            #[cfg(windows)]
            if self.webview.is_some() {
                // Immediately clear cutouts and hide any foreign CEF child on
                // the very first frame of a screen transition before polling.
                self.cef_compositor
                    .sync(window, cef_compositor::CefCompositorTarget::None);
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
        self.webview_host.poll_all_cef(wakeup);

        self.agent_live.poll(
            &self.bridge,
            &mut self.sites_workspace,
            &mut self.hyperframes_workspace,
            #[cfg(windows)]
            &mut self.webview_host,
            #[cfg(windows)]
            window,
            host_rect,
            pixels_per_point,
            wakeup,
        );
        self.bridge
            .native_audio()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .tick(wakeup, &active_project_id);

        let _ = self.sites_workspace.poll(wakeup, &active_project_id);
        for command in self.bridge.drain_browser_commands() {
            self.sites_workspace
                .execute_browser_ui_command(wakeup, command);
        }
        let viewport_request = self.bridge.browser_viewport_request();
        let browser_screen_allows =
            browser_screen_allows_mode(&active_screen, &viewport_request.mode);
        let viewport_visible = browser_screen_allows
            && viewport_request.visible
            && !viewport_request.overlay_occluding;
        let viewport_rect = viewport_request.rect.as_ref().map(|rect| {
            HostRect::from_min_size(
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32,
            )
        });
        #[cfg(windows)]
        self.sites_workspace.sync_browser(
            wakeup,
            window,
            pixels_per_point,
            viewport_visible,
            viewport_rect,
            viewport_request.overlay_occluding,
            &mut self.webview_host,
        );
        #[cfg(not(windows))]
        let _ = (&viewport_rect, viewport_visible, pixels_per_point);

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
            HostRect::from_min_size(
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32,
            )
        });
        #[cfg(windows)]
        let slot_hwnd = {
            let hwnd = self.hyperframes_slot.ensure_created(window);
            self.hyperframes_slot.sync_host_client_size(window);
            hwnd
        };
        #[cfg(windows)]
        if let Some(slot_handle) = self.hyperframes_slot.window_handle() {
            self.hyperframes_workspace.sync_browser(
                wakeup,
                &slot_handle,
                pixels_per_point,
                hyperframes_visible,
                hyperframes_rect,
                &mut self.terminal_workspace,
                &mut self.webview_host,
            );
        } else {
            self.hyperframes_workspace.sync_browser(
                wakeup,
                window,
                pixels_per_point,
                hyperframes_visible,
                hyperframes_rect,
                &mut self.terminal_workspace,
                &mut self.webview_host,
            );
        }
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

        #[cfg(windows)]
        {
            self.ensure_webview(window, host_rect);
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
            let hyperframes_cutout = hyperframes_rect.and_then(|rect| {
                let left = (rect.left * pixels_per_point).round() as i32;
                let top = (rect.top * pixels_per_point).round() as i32;
                let right = ((rect.left + rect.width) * pixels_per_point).round() as i32;
                let bottom = ((rect.top + rect.height) * pixels_per_point).round() as i32;
                (right > left && bottom > top).then_some(cef_compositor::PixelRect {
                    left,
                    top,
                    right,
                    bottom,
                })
            });
            let cef_target = if hyperframes_visible
                && self.hyperframes_workspace.is_ready_for_viewport()
                && hf_identity.is_some()
                && host_cef_slot::parent_is_exposed(window)
                && let (Some(slot_hwnd), Some(cutout)) = (slot_hwnd, hyperframes_cutout)
            {
                self.hyperframes_slot.show_clipped_sync(cutout);
                cef_compositor::CefCompositorTarget::HostSlot {
                    slot_hwnd,
                    cutout_in_parent: cutout,
                }
            } else {
                self.hyperframes_slot.hide_sync();
                if viewport_visible {
                    cef_compositor::CefCompositorTarget::SitesViewport {
                        exclude_pid: hf_identity.map(|(_, pid)| pid),
                    }
                } else {
                    cef_compositor::CefCompositorTarget::None
                }
            };
            self.cef_compositor.sync(window, cef_target);
            if let Some(error) = &self.init_error
                && !self.init_error_reported
            {
                self.init_error_reported = true;
                eprintln!("{error} ({})", self.entry_url);
                let _ = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("Track Content Desktop — UI v2")
                    .set_description(format!("{error}\n\n{}", self.entry_url))
                    .set_buttons(rfd::MessageButtons::Ok)
                    .show();
                self.shutdown_surfaces();
                return (true, 12);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (window, host_rect);
        }

        // Keep window commands (StartDrag, Minimize, Maximize) ultra-responsive (~12ms) even when CEF is hidden.
        let repaint_ms = if viewport_visible || hyperframes_visible {
            16
        } else {
            12
        };
        (false, repaint_ms)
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
