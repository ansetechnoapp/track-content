pub(crate) mod agent_live;
pub(crate) mod agent_live_osr;
pub(crate) mod agent_live_studio;
pub(crate) mod appearance;
mod browser_occlusion;
mod cef_compositor;
pub mod screenshot;
pub mod cef_idle_reaper;
pub mod webview_memory_guard;
mod host_cef_slot;
pub(crate) mod native_audio_host;
mod window_drag;

#[cfg(windows)]
use cef_compositor::{CefCompositorTarget, PixelRect};
use crate::host_window::{HostRect, HostUserEvent, HostWakeup};
use crate::ui_bridge::{
    UiBridgeServer,
    protocol::{PushEvent, WindowCommand},
};
use std::time::{Duration, Instant};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Fullscreen, Window, WindowBuilder};

const HOST_SNAPSHOT_SYNC_INTERVAL: Duration = Duration::from_millis(250);
/// Filet de secours en régime permanent (`visible`) : les changements CEF et UI
/// poussent à 0 ms via `HostWakeup` + `browser_state_dirty`, tandis que la lecture
/// disque des favoris (`READ_INTERVAL = 3 s`) reste couverte sans coût 4 Hz.
const HOST_SNAPSHOT_STEADY_FALLBACK_INTERVAL: Duration = Duration::from_secs(3);

/// Réglage enregistré, transmis tel quel à la page : elle résout « auto » avec le
/// même thème Windows que la fenêtre.
#[cfg(windows)]
fn stored_appearance() -> &'static str {
    let preference = crate::storage::Database::open()
        .ok()
        .and_then(|db| db.setting_value("ui_appearance").ok().flatten())
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    appearance::remember_preference(&preference);
    match preference.trim() {
        "light" => "light",
        "auto" => "auto",
        _ => "dark",
    }
}

pub(crate) fn should_refresh_host_snapshot(
    last_refresh: Option<Instant>,
    force: bool,
    now: Instant,
    interval: Duration,
) -> bool {
    force || last_refresh.is_none_or(|previous| now.saturating_duration_since(previous) >= interval)
}

/// Filtre les raccourcis relayés par CEF avant de transférer le focus à WebView2 :
/// en mode dock (`active_screen != "browser"`), `toggle_rail` et `toggle_sessions`
/// sont ignorés par `shellShortcuts.ts` et ne doivent donc jamais voler le focus.
pub(crate) fn should_relay_shell_shortcut_for_screen(
    shortcut: &str,
    active_screen: &str,
) -> bool {
    match shortcut {
        "command_palette" | "toggle_browser" => true,
        "toggle_rail" | "toggle_sessions" => active_screen == "browser",
        _ => false,
    }
}

fn browser_screen_allows_mode(active_screen: &str, mode: &str) -> bool {
    // La Toile de planification est un écran plein cadre : le navigateur CEF
    // reste masqué, même en mode dock, pour ne jamais recouvrir la toile.
    (mode == "screen" && active_screen == "browser")
        || (mode == "dock"
            && active_screen != "browser"
            && active_screen != "planner_canvas")
}

/// Un Navigateur seulement masqué garde ses onglets : l’utilisateur peut y
/// revenir aussitôt, et la mise en veille complète a son propre délai.
fn live_tabs_are_constrained(viewport_mode: &str, playing: bool, exporting: bool) -> bool {
    viewport_mode == "dock" || playing || exporting
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SitesSlotMode {
    Hidden,
    MaskedBehindWebview,
    VisibleClipped,
}

pub(crate) fn resolve_sites_slot_mode(
    browser_surface_active: bool,
    overlay_occluding: bool,
    presentation_visible: bool,
    parent_exposed: bool,
    has_cutout: bool,
) -> SitesSlotMode {
    if !browser_surface_active || !parent_exposed {
        SitesSlotMode::Hidden
    } else if overlay_occluding || !presentation_visible || !has_cutout {
        SitesSlotMode::MaskedBehindWebview
    } else {
        SitesSlotMode::VisibleClipped
    }
}

#[cfg(windows)]
fn host_rect_to_cutout(rect: Option<HostRect>, scale: f32) -> Option<PixelRect> {
    rect.and_then(|rect| {
        let (left, top, right, bottom) = (
            (rect.left * scale).round() as i32,
            (rect.top * scale).round() as i32,
            ((rect.left + rect.width) * scale).round() as i32,
            ((rect.top + rect.height) * scale).round() as i32,
        );
        (right > left && bottom > top)
            .then_some(PixelRect { left, top, right, bottom })
    })
}

fn current_host_metrics(window: &Window) -> (HostRect, f32) {
    let scale = window.scale_factor().max(0.5) as f32;
    let logical = window.inner_size().to_logical::<f32>(f64::from(scale));
    (
        HostRect::from_min_size(0.0, 0.0, logical.width.max(1.0), logical.height.max(1.0)),
        scale,
    )
}

/// Calcule la cadence de secours de la boucle hôte `tao`.
///
/// Depuis la séparation lecture/écriture + `HostWakeup` du transport IPC CEF
/// (`flow_browser/transport.rs`), chaque événement CEF, commande RPC ou resize
/// réveille `tao` à 0 ms : le navigateur en régime permanent `visible` n’a plus
/// besoin de forcer 62,5 Hz (16 ms) et descend au rythme de garde (250 / 500 ms).
pub(crate) fn compute_host_repaint_ms(
    cef_preparing: bool,
    audio_playing: bool,
    agent_fast_tick: bool,
    window_focused: bool,
) -> u64 {
    if audio_playing {
        16
    } else if agent_fast_tick {
        32
    } else if cef_preparing {
        100
    } else if window_focused {
        250
    } else {
        500
    }
}

pub fn run(dev_url: Option<String>) -> Result<(), String> {
    let bridge = UiBridgeServer::start()
        .map_err(|error| format!("Démarrage du serveur UI v2 impossible : {error}"))?;
    let entry_url = bridge.entry_url(dev_url.as_deref());

    let event_loop = EventLoopBuilder::<HostUserEvent>::with_user_event().build();
    let wakeup = crate::host_window::wakeup_from_proxy(event_loop.create_proxy());
    bridge.attach_host_wakeup(wakeup.clone());

    let mut builder = WindowBuilder::new()
        .with_title("Track Content Desktop")
        .with_inner_size(tao::dpi::LogicalSize::new(1360.0_f64, 860.0_f64))
        .with_min_inner_size(tao::dpi::LogicalSize::new(980.0_f64, 680.0_f64));
    #[cfg(windows)]
    {
        // Masquée jusqu'à l'attachement de WebView2 thématisé pour éviter l'écran blanc au boot.
        builder = builder.with_decorations(false).with_visible(false);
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
            event:
                WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::ThemeChanged(_),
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
        Event::WindowEvent {
            event: WindowEvent::Focused(focused),
            ..
        } => {
            app.set_window_focused(focused);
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
    webview_host: crate::webview_host::EmbeddedWebViewHost,
    agent_live: agent_live::AgentLiveBridge,
    last_active_project_id: String,
    last_active_screen: String,
    last_browser_presentation_phase: &'static str,
    last_browser_snapshot_at: Option<Instant>,
    window_focused: bool,
    cef_idle_reaper: cef_idle_reaper::CefIdleReaper,
    webview_memory_guard: webview_memory_guard::WebViewMemoryGuard,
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
    sites_slot: host_cef_slot::HostCefSlot,
    /// Réglage au lancement, puis thème natif réellement appliqué.
    #[cfg(windows)]
    boot_appearance: &'static str,
    #[cfg(windows)]
    native_theme: Option<appearance::NativeTheme>,
    #[cfg(windows)]
    window_revealed: bool,
}

impl UiV2HostApp {
    fn new(bridge: UiBridgeServer, entry_url: String) -> Self {
        #[cfg(windows)]
        crate::sites::prewarm_cef_runtime_validation();
        #[cfg(windows)]
        let web_context = crate::desktop_data::root()
            .ok()
            .map(|root| wry::WebContext::new(Some(root.join("ui-v2-webview"))));
        let mut sites_workspace = crate::sites::Workspace::default();
        sites_workspace.restore_rail_preference();
        Self {
            bridge,
            entry_url,
            sites_workspace,
            webview_host: crate::webview_host::EmbeddedWebViewHost::default(),
            agent_live: agent_live::AgentLiveBridge::new(),
            last_active_project_id: String::new(),
            last_active_screen: String::new(),
            last_browser_presentation_phase: "hidden",
            last_browser_snapshot_at: None,
            window_focused: true,
            cef_idle_reaper: cef_idle_reaper::CefIdleReaper::default(),
            webview_memory_guard: webview_memory_guard::WebViewMemoryGuard::default(),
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
            sites_slot: host_cef_slot::HostCefSlot::default(),
            #[cfg(windows)]
            boot_appearance: stored_appearance(),
            #[cfg(windows)]
            native_theme: None,
            #[cfg(windows)]
            window_revealed: false,
        }
    }

    /// Fenêtre, cadre CEF et pages prennent la même couleur, y compris quand
    /// Windows change de thème pendant que le réglage est sur « auto ».
    #[cfg(windows)]
    fn sync_native_theme(&mut self, window: &Window) {
        let theme = appearance::NativeTheme::current(window.theme());
        if self.native_theme == Some(theme) {
            return;
        }
        self.native_theme = Some(theme);
        self.sites_workspace.set_browser_appearance(theme.token());
        self.sites_slot.set_background(theme.colorref());
        if let Some(view) = self.webview.as_ref() {
            let _ = view.set_background_color(theme.rgba());
        }
    }

    /// Raccourcis frappés dans une page : le clavier revient à l’interface
    /// uniquement si le raccourci est actif sur l’écran courant (aucun vol de
    /// focus en mode dock sur `toggle_rail` / `toggle_sessions`).
    #[cfg(windows)]
    fn relay_shell_shortcuts(&mut self, active_screen: &str) {
        for shortcut in self.sites_workspace.take_shell_shortcuts() {
            if !should_relay_shell_shortcut_for_screen(shortcut, active_screen) {
                continue;
            }
            if let Some(view) = self.webview.as_ref()
                && let Err(error) = view.focus()
            {
                eprintln!("Retour du clavier à l’interface impossible : {error}");
            }
            self.bridge.hub().broadcast(&PushEvent::new(
                "browser.shell_shortcut",
                serde_json::json!({ "shortcut": shortcut }),
            ));
        }
    }

    fn set_window_focused(&mut self, focused: bool) {
        self.window_focused = focused;
    }

    fn shutdown_surfaces(&mut self) {
        self.agent_live.shutdown();
        self.webview_host
            .close_cef(crate::webview_host::Surface::Sites);
    }

    #[cfg(windows)]
    fn reveal_window_once(&mut self, window: &Window) {
        if !self.window_revealed {
            window.set_visible(true);
            self.window_revealed = true;
        }
    }

    #[cfg(windows)]
    fn ensure_webview(&mut self, window: &Window, rect: HostRect) {
        if self.webview.is_some() || self.init_error.is_some() {
            self.reveal_window_once(window);
            return;
        }
        let children_before = cef_compositor::CefWebViewCompositor::snapshot_direct_children(window);
        let bounds = crate::webview_host::browser_bounds(rect);
        let theme_name = self.boot_appearance;
        let theme = appearance::NativeTheme::current(window.theme());
        let boot_url = if self.entry_url.contains('?') {
            format!("{}&theme={theme_name}", self.entry_url)
        } else {
            format!("{}?theme={theme_name}", self.entry_url)
        };
        let builder = if let Some(context) = self.web_context.as_mut() {
            wry::WebViewBuilder::new_with_web_context(context)
        } else {
            wry::WebViewBuilder::new()
        };
        match builder
            .with_url(&boot_url)
            .with_bounds(bounds)
            .with_background_color(theme.rgba())
            .with_hotkeys_zoom(true)
            .with_devtools(cfg!(debug_assertions))
            .build_as_child(window)
        {
            Ok(view) => {
                self.webview = Some(view);
                self.last_rect = Some(rect);
                self.cef_compositor
                    .register_webview_child(window, &children_before);
                self.reveal_window_once(window);
            }
            Err(error) => {
                self.init_error = Some(format!(
                    "Impossible d’initialiser la surface WebView2 UI v2 : {error}"
                ));
                self.reveal_window_once(window);
            }
        }
    }

    fn tick(&mut self, window: &Window, wakeup: &HostWakeup) -> (bool, u64) {
        for req in self.bridge.context().drain_screenshot_requests() {
            let scale = window.scale_factor();
            let ctx = self.bridge.context();
            let (live_state, session_screen, session_view) = {
                let ui_state = ctx
                    .ui_live_state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                let sess = ctx
                    .session
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                (ui_state, sess.active_screen.clone(), sess.active_studio_view.clone())
            };
            let mut zone_fallback = false;
            let crop_px = if req.zone == "full" {
                None
            } else if let Some(zr) = live_state
                .get("zoneRects")
                .and_then(|m| m.get(&req.zone))
                .and_then(|v| serde_json::from_value::<screenshot::ZoneRect>(v.clone()).ok())
            {
                let size = window.inner_size();
                let clamped = screenshot::clamp_zone_rect(zr, scale, size.width, size.height);
                if clamped.is_none() {
                    zone_fallback = true;
                }
                clamped
            } else {
                zone_fallback = true;
                None
            };
            let res = screenshot::capture_window_to_png(window, crop_px, &req.output_path).map(
                |meta| {
                    serde_json::json!({
                        "path": req.output_path.to_string_lossy(),
                        "zone": req.zone,
                        "zoneFallback": zone_fallback,
                        "width": meta.width,
                        "height": meta.height,
                        "byteLen": meta.byte_len,
                        "sha256": meta.sha256,
                        "activeScreen": session_screen,
                        "activeStudioView": session_view,
                    })
                },
            );
            let _ = req.reply.send(res);
        }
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
        #[cfg(windows)]
        self.sync_native_theme(window);

        let (host_rect, pixels_per_point) = current_host_metrics(window);

        let active_project_id = self.bridge.active_project_id();
        let active_screen = self.bridge.active_screen();
        let screen_changed = active_screen != self.last_active_screen;
        let project_changed = active_project_id != self.last_active_project_id;
        if screen_changed {
            self.last_active_screen = active_screen.clone();
            #[cfg(windows)]
            if self.webview.is_some() {
                self.cef_compositor
                    .sync(window, CefCompositorTarget::None, &[]);
            }
        }
        if project_changed {
            self.last_active_project_id = active_project_id.clone();
        }

        #[cfg(windows)]
        self.webview_host.poll_all_cef(wakeup);

        self.agent_live.poll(
            &self.bridge,
            &mut self.sites_workspace,
            #[cfg(windows)]
            &mut self.webview_host,
            #[cfg(windows)]
            window,
            host_rect,
            pixels_per_point,
            wakeup,
        );
        let audio_playing = self
            .bridge
            .native_audio()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .tick(wakeup, &active_project_id);

        let _ = self.sites_workspace.poll(wakeup, &active_project_id);
        let browser_commands = self.bridge.drain_browser_commands();
        let had_browser_commands = !browser_commands.is_empty();
        for (seq, command) in browser_commands {
            let error = self
                .sites_workspace
                .execute_browser_ui_command(wakeup, command)
                .err();
            self.bridge.record_browser_command(seq, error);
        }
        let now = Instant::now();
        let viewport_request = self.bridge.browser_viewport_request();
        let browser_screen_allows =
            browser_screen_allows_mode(&active_screen, &viewport_request.mode);
        #[cfg(windows)]
        if screen_changed && !browser_screen_allows {
            self.sites_slot.hide_sync();
        }
        let browser_surface_active = browser_screen_allows && viewport_request.visible;
        let viewport_rect = viewport_request.rect.as_ref().map(|rect| {
            HostRect::from_min_size(
                rect.x as f32,
                rect.y as f32,
                rect.width as f32,
                rect.height as f32,
            )
        });
        // Création paresseuse du conteneur Win32 `HostCefSlot` : 0 HWND créé au boot
        // tant que le Navigateur n'est ni ouvert, ni sollicité par un agent/RPC.
        #[cfg(windows)]
        let need_sites_slot = browser_surface_active
            || active_screen == "browser"
            || had_browser_commands
            || self.sites_workspace.is_cef_running()
            || self.sites_workspace.is_busy_for_idle_reaper()
            || self
                .webview_host
                .has_view(crate::webview_host::Surface::Sites)
            || self.sites_slot.is_created();
        #[cfg(windows)]
        let sites_slot_hwnd = if need_sites_slot {
            let hwnd = self.sites_slot.ensure_created(window);
            self.sites_slot.sync_host_client_size(window);
            hwnd
        } else {
            None
        };
        #[cfg(windows)]
        let sites_slot_handle = self.sites_slot.window_handle();
        #[cfg(windows)]
        let sites_parent = host_cef_slot::handle_or_parent(&sites_slot_handle, window);
        // Les menus flottants découpent la page; seuls une fenêtre modale ou un
        // recouvrement quasi total masquent le navigateur entier.
        #[cfg(windows)]
        let sites_cutout = host_rect_to_cutout(viewport_rect, pixels_per_point);
        #[cfg(windows)]
        let occlusions = match sites_cutout.map(|cutout| {
            browser_occlusion::plan_viewport_occlusion(
                cutout,
                &viewport_request.occlusion_rects,
                pixels_per_point,
            )
        }) {
            Some(browser_occlusion::OcclusionPlan::Partial(rects)) => Some(rects),
            Some(browser_occlusion::OcclusionPlan::FullMask) => None,
            None => Some(Vec::new()),
        };
        #[cfg(windows)]
        let overlay_occluding = viewport_request.overlay_occluding || occlusions.is_none();
        #[cfg(windows)]
        let occlusions = occlusions.unwrap_or_default();
        let exporting = self.bridge.context().render_controller.is_running();
        #[cfg(windows)]
        self.sites_workspace.constrain_live_tabs(live_tabs_are_constrained(
            &viewport_request.mode,
            audio_playing,
            exporting,
        ));
        #[cfg(windows)]
        self.sites_workspace.sync_browser(
            wakeup,
            sites_parent,
            pixels_per_point,
            browser_surface_active,
            viewport_rect,
            overlay_occluding,
            &mut self.webview_host,
        );
        #[cfg(windows)]
        self.relay_shell_shortcuts(&active_screen);
        #[cfg(not(windows))]
        let _ = (&viewport_rect, pixels_per_point);
        let sites_phase = self.sites_workspace.browser_presentation_phase();
        let sites_phase_changed = sites_phase != self.last_browser_presentation_phase;
        self.last_browser_presentation_phase = sites_phase;

        let sites_running = self.sites_workspace.is_cef_running()
            || self
                .webview_host
                .has_view(crate::webview_host::Surface::Sites);
        let sites_busy = self.sites_workspace.is_busy_for_idle_reaper();
        let idle_timeout_override = self
            .cef_idle_reaper
            .timeout_during_export(self.sites_workspace.idle_timeout_override(), exporting);
        if self.cef_idle_reaper.evaluate_surface_with_timeout(
            "sites",
            now,
            sites_running,
            browser_surface_active,
            sites_busy,
            idle_timeout_override,
        ) && self
            .sites_workspace
            .sleep_idle_browser(&mut self.webview_host)
        {
            #[cfg(windows)]
            self.sites_slot.hide_sync();
        }
        if let Some(cef_lifecycle) = self.cef_idle_reaper.take_snapshot_if_due(now) {
            *self
                .bridge
                .context()
                .cef_lifecycle
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = cef_lifecycle;
        }

        let browser_state_dirty = self.sites_workspace.take_browser_state_push_pending();
        let browser_surface_in_view = browser_surface_active || active_screen == "browser";
        let browser_push_needed = had_browser_commands || sites_phase_changed || browser_state_dirty;
        let browser_force_refresh = browser_push_needed
            || self.last_browser_snapshot_at.is_none()
            || (browser_surface_in_view && (screen_changed || project_changed));
        let browser_fallback_interval = if sites_phase == "preparing" {
            HOST_SNAPSHOT_SYNC_INTERVAL
        } else {
            HOST_SNAPSHOT_STEADY_FALLBACK_INTERVAL
        };
        if browser_force_refresh
            || (browser_surface_in_view
                && should_refresh_host_snapshot(
                    self.last_browser_snapshot_at,
                    false,
                    now,
                    browser_fallback_interval,
                ))
        {
            let snapshot = self.sites_workspace.browser_snapshot();
            self.bridge
                .update_browser_snapshot(snapshot.clone(), self.sites_workspace.browser_favicons());
            if browser_push_needed {
                self.bridge
                    .hub()
                    .broadcast(&PushEvent::new("browser.state.updated", snapshot));
            }
            self.last_browser_snapshot_at = Some(now);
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
            let sites_mode = resolve_sites_slot_mode(
                browser_surface_active,
                overlay_occluding,
                sites_phase == "visible",
                host_cef_slot::parent_is_exposed(window),
                sites_cutout.is_some(),
            );
            let cef_target = match sites_mode {
                SitesSlotMode::VisibleClipped => {
                    if let (Some(slot_hwnd), Some(cutout)) = (sites_slot_hwnd, sites_cutout) {
                        self.sites_slot.show_clipped_sync(cutout, &occlusions);
                        CefCompositorTarget::HostSlot {
                            slot_hwnd,
                            cutout_in_parent: cutout,
                        }
                    } else if sites_slot_hwnd.is_none() {
                        CefCompositorTarget::SitesViewport
                    } else {
                        self.sites_slot.hide_sync();
                        CefCompositorTarget::None
                    }
                }
                SitesSlotMode::MaskedBehindWebview => {
                    self.sites_slot.mask_behind_webview_sync();
                    CefCompositorTarget::None
                }
                SitesSlotMode::Hidden => {
                    self.sites_slot.hide_sync();
                    CefCompositorTarget::None
                }
            };
            self.cef_compositor.sync(window, cef_target, &occlusions);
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

        #[cfg(windows)]
        let parent_exposed = host_cef_slot::parent_is_exposed(window);
        #[cfg(not(windows))]
        let parent_exposed = true;
        let mem_busy = audio_playing || self.agent_live.needs_fast_tick() || browser_surface_active;
        let mem_action = self.webview_memory_guard.evaluate(
            now,
            self.window_focused,
            parent_exposed,
            mem_busy,
        );
        #[cfg(windows)]
        if let Some(view) = self.webview.as_ref() {
            webview_memory_guard::apply_webview2_memory_action(view, mem_action);
        }
        #[cfg(not(windows))]
        let _ = mem_action;

        let effectively_focused = self.window_focused && parent_exposed;
        let repaint_ms = compute_host_repaint_ms(
            browser_surface_active && sites_phase == "preparing",
            audio_playing,
            self.agent_live.needs_fast_tick(),
            effectively_focused,
        );
        (false, repaint_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        HOST_SNAPSHOT_SYNC_INTERVAL, SitesSlotMode, browser_screen_allows_mode,
        compute_host_repaint_ms, live_tabs_are_constrained, resolve_sites_slot_mode,
        should_refresh_host_snapshot, should_relay_shell_shortcut_for_screen,
    };
    use crate::host_window::HostWakeup;
    use crate::ui_bridge::{handlers, protocol::RpcRequest};
    use serde_json::{Value, json};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};

    fn slot_mode(args: (bool, bool, bool, bool, bool)) -> SitesSlotMode {
        resolve_sites_slot_mode(args.0, args.1, args.2, args.3, args.4)
    }

    #[test]
    fn host_snapshot_refresh_throttles_periodic_ticks_but_allows_forced_updates() {
        let now = Instant::now();
        for (last, force, elapsed, expected) in [
            (None, false, 0, true),
            (Some(now), false, 16, false),
            (Some(now), true, 16, true),
            (Some(now), false, 250, true),
        ] {
            assert_eq!(
                should_refresh_host_snapshot(
                    last,
                    force,
                    now + Duration::from_millis(elapsed),
                    HOST_SNAPSHOT_SYNC_INTERVAL
                ),
                expected
            );
        }
    }

    #[test]
    fn shell_shortcut_relay_does_not_steal_focus_in_dock_mode() {
        assert!(should_relay_shell_shortcut_for_screen("command_palette", "editing_studio"));
        assert!(should_relay_shell_shortcut_for_screen("toggle_browser", "editing_studio"));
        assert!(!should_relay_shell_shortcut_for_screen("toggle_rail", "editing_studio"));
        assert!(!should_relay_shell_shortcut_for_screen("toggle_sessions", "editing_studio"));
        assert!(should_relay_shell_shortcut_for_screen("toggle_rail", "browser"));
        assert!(should_relay_shell_shortcut_for_screen("toggle_sessions", "browser"));
        assert!(!should_relay_shell_shortcut_for_screen("unknown_shortcut", "browser"));
    }

    #[test]
    fn browser_viewport_mode_is_strictly_scoped_across_all_screens() {
        for (screen, allows_screen, allows_dock) in [
            ("browser", true, false),
            ("editing_studio", false, true),
            ("home", false, true),
            ("agent_scripts", false, true),
            ("production", false, true),
            ("settings", false, true),
            ("motion", false, true),
            ("import", false, true),
            ("planner_canvas", false, false),
            ("governance", false, true),
            ("skills_hub", false, true),
        ] {
            assert_eq!(browser_screen_allows_mode(screen, "screen"), allows_screen);
            assert_eq!(browser_screen_allows_mode(screen, "dock"), allows_dock);
            assert!(!browser_screen_allows_mode(screen, "hidden"));
        }
    }

    #[test]
    fn only_dock_playback_and_export_shrink_the_live_tab_budget() {
        for (mode, playing, exporting, expected) in [
            ("screen", false, false, false),
            ("hidden", false, false, false),
            ("dock", false, false, true),
            ("screen", true, false, true),
            ("hidden", false, true, true),
        ] {
            assert_eq!(
                live_tabs_are_constrained(mode, playing, exporting),
                expected,
                "{mode} lecture={playing} export={exporting}"
            );
        }
    }

    #[test]
    fn host_repaint_interval_drops_to_idle_when_no_cef_or_audio_active() {
        assert_eq!(compute_host_repaint_ms(false, false, false, true), 250);
        assert_eq!(compute_host_repaint_ms(false, false, false, false), 500);
        assert_eq!(compute_host_repaint_ms(false, false, true, true), 32);
    }

    #[test]
    fn host_repaint_interval_uses_60hz_for_audio_and_100ms_for_cef_preparing() {
        assert_eq!(compute_host_repaint_ms(false, true, false, false), 16);
        assert_eq!(compute_host_repaint_ms(true, false, false, false), 100);
        assert_eq!(compute_host_repaint_ms(true, false, true, true), 32);
    }

    #[test]
    fn sites_slot_mode_hides_synchronously_when_leaving_browser_or_minimized() {
        for (active, exposed) in [(false, true), (true, false)] {
            assert_eq!(
                slot_mode((active, false, true, exposed, true)),
                SitesSlotMode::Hidden
            );
        }
    }

    #[test]
    fn sites_slot_mode_masks_behind_webview_for_menus_and_preparing() {
        for (overlay, visible, cutout) in [
            (true, true, true),
            (false, false, true),
            (false, true, false),
        ] {
            assert_eq!(
                slot_mode((true, overlay, visible, true, cutout)),
                SitesSlotMode::MaskedBehindWebview
            );
        }
    }

    #[test]
    fn sites_slot_mode_shows_clipped_only_when_visible_and_unoccluded() {
        assert_eq!(
            slot_mode((true, false, true, true, true)),
            SitesSlotMode::VisibleClipped
        );
        for args in [
            (false, false, true, true, true),
            (true, true, true, true, true),
            (true, false, false, true, true),
            (true, false, true, false, true),
            (true, false, true, true, false),
        ] {
            assert_ne!(slot_mode(args), SitesSlotMode::VisibleClipped);
        }
    }

    #[test]
    fn bridge_commands_trigger_host_wakeup_immediately() {
        let (window_tx, _window_rx) = mpsc::channel();
        let context = handlers::BridgeContext::new(window_tx, 54323);
        let count = Arc::new(AtomicUsize::new(0));
        let observed = Arc::clone(&count);
        context.set_host_wakeup(HostWakeup::from_callback(move || {
            observed.fetch_add(1, Ordering::SeqCst);
        }));
        let dispatch = |method: &str, params: Value| {
            handlers::dispatch(
                &RpcRequest {
                    id: "host-wakeup-test".to_owned(),
                    method: method.to_owned(),
                    params,
                },
                &context,
            )
            .0
        };

        assert!(dispatch("window.command", json!({"action": "start_drag"})).ok);
        assert!(dispatch("navigation.set_screen", json!({"screen": "settings"})).ok);
        assert!(dispatch("browser.rail.toggle", json!({})).ok);
        assert!(
            dispatch(
                "agent.live.ack",
                json!({"requestId": "host-wakeup-ack", "ok": true})
            )
            .ok
        );
        assert_eq!(count.load(Ordering::SeqCst), 4);

        assert!(dispatch("browser.state", json!({})).ok);
        assert_eq!(count.load(Ordering::SeqCst), 4);
    }
}
