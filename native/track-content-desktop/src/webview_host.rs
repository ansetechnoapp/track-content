#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Tools,
    Sites,
    HyperframesStudio,
    /// Dedicated CEF process/profile kept warm for Canvas/WebCodecs and Studio renders.
    CanvasRenderer,
}

#[cfg(windows)]
fn offscreen_renderer_preview_enabled(surface: Surface) -> bool {
    surface == Surface::CanvasRenderer
}

#[cfg(windows)]
pub(crate) fn browser_bounds(rect: eframe::egui::Rect) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(rect.left().max(0.0), rect.top().max(0.0)).into(),
        size: wry::dpi::LogicalSize::new(rect.width().max(1.0), rect.height().max(1.0)).into(),
    }
}

/// Owns native WebView2 and CEF children for embedded desktop surfaces.
/// Tools and HyperFrames use isolated CEF profiles; CEF never borrows Sites sessions.
#[cfg(windows)]
#[derive(Default)]
pub struct EmbeddedWebViewHost {
    active: Option<Surface>,
    view: Option<wry::WebView>,
    cef_views: std::collections::HashMap<Surface, crate::sites::CefLocalSurface>,
}

#[cfg(windows)]
impl EmbeddedWebViewHost {
    pub fn has_view(&self, surface: Surface) -> bool {
        self.wry_view(surface).is_some()
            || self
                .cef_views
                .get(&surface)
                .is_some_and(crate::sites::CefLocalSurface::has_view)
    }

    pub fn view(&self, surface: Surface) -> Option<&wry::WebView> {
        self.wry_view(surface)
    }

    fn wry_view(&self, surface: Surface) -> Option<&wry::WebView> {
        (self.active == Some(surface))
            .then_some(self.view.as_ref())
            .flatten()
    }

    pub fn install(&mut self, surface: Surface, view: wry::WebView) -> Option<Surface> {
        let replaced = self.active.filter(|active| *active != surface);
        self.hide_active();
        self.view.take();
        self.active = Some(surface);
        self.view = Some(view);
        replaced
    }

    pub fn install_cef(
        &mut self,
        ctx: &eframe::egui::Context,
        frame: &eframe::Frame,
        surface: Surface,
        rect: eframe::egui::Rect,
        pixels_per_point: f32,
        profile_name: &'static str,
        url: String,
        policy: crate::sites::CefSurfacePolicy,
    ) -> Result<Option<Surface>, String> {
        let replaced = self.active.filter(|active| *active != surface);
        self.hide_active();
        self.view.take();
        self.active = Some(surface);
        let local = self.cef_views.entry(surface).or_default();
        local.open(
            ctx,
            frame,
            rect,
            pixels_per_point,
            profile_name,
            offscreen_renderer_preview_enabled(surface),
            url,
            policy,
        )?;
        self.sync_cef(surface, ctx, true, Some(rect), pixels_per_point)?;
        Ok(replaced)
    }

    pub fn prepare_cef(
        &mut self,
        ctx: &eframe::egui::Context,
        frame: &eframe::Frame,
        surface: Surface,
        rect: eframe::egui::Rect,
        pixels_per_point: f32,
        profile_name: &'static str,
        url: String,
        policy: crate::sites::CefSurfacePolicy,
    ) -> Result<Option<Surface>, String> {
        let local = self.cef_views.entry(surface).or_default();
        local.open(
            ctx,
            frame,
            rect,
            pixels_per_point,
            profile_name,
            offscreen_renderer_preview_enabled(surface),
            url,
            policy,
        )?;

        // A prepared background surface stays masked. If it is already active,
        // preserve its current presentation; preparation must not switch or hide it.
        if self.active != Some(surface) {
            local.sync(ctx, false, None, pixels_per_point)?;
        }
        Ok(None)
    }

    /// Starts the dedicated OSR browser worker without opening or activating
    /// the Tools surface. Repeated calls are idempotent while the CEF surface
    /// is starting or ready.
    pub fn prepare_canvas_renderer(
        &mut self,
        ctx: &eframe::egui::Context,
        frame: &eframe::Frame,
        data_root: &std::path::Path,
    ) -> Result<(), String> {
        let policy = crate::sites::CefSurfacePolicy {
            navigation_origins: Some(Vec::new()),
            download_directory: data_root.join("canvas-renderer-downloads"),
            allowed_download_extensions: Vec::new(),
            filename_prefix: "canvas-render".to_owned(),
            allow_data_downloads: false,
            allow_blob_downloads: false,
            download_origins: Some(Vec::new()),
        };
        self.prepare_cef(
            ctx,
            frame,
            Surface::CanvasRenderer,
            ctx.content_rect(),
            ctx.pixels_per_point(),
            "canvas-renderer-cef-profile",
            "about:blank".to_owned(),
            policy,
        )?;
        Ok(())
    }

    pub fn activate_cef(&mut self, surface: Surface) -> Result<Option<Surface>, String> {
        if !self
            .cef_views
            .get(&surface)
            .is_some_and(crate::sites::CefLocalSurface::has_view)
        {
            return Err("La surface CEF n’est pas disponible.".into());
        }

        let replaced = self.active.filter(|active| *active != surface);
        if replaced.is_some() {
            self.hide_active();
        }
        self.view.take();
        self.active = Some(surface);
        Ok(replaced)
    }

    pub fn sync_cef(
        &mut self,
        surface: Surface,
        ctx: &eframe::egui::Context,
        visible: bool,
        rect: Option<eframe::egui::Rect>,
        pixels_per_point: f32,
    ) -> Result<(), String> {
        let active = self.active == Some(surface) && visible;
        if let Some(local) = self.cef_views.get_mut(&surface) {
            local.sync(ctx, active, rect, pixels_per_point)?;
        }
        Ok(())
    }

    pub fn poll_all_cef(&mut self, ctx: &eframe::egui::Context) {
        for local in self.cef_views.values_mut() {
            let _ = local.poll(ctx);
        }
    }

    pub fn cef_failure(&self, surface: Surface) -> Option<&str> {
        self.cef_views.get(&surface)?.failure()
    }

    pub fn take_cef_events(&mut self, surface: Surface) -> Vec<crate::sites::CefSurfaceEvent> {
        self.cef_views
            .get_mut(&surface)
            .map(crate::sites::CefLocalSurface::take_events)
            .unwrap_or_default()
    }

    pub fn set_offscreen_renderer_authorization(
        &mut self,
        surface: Surface,
        request_id: &str,
        lease_id: &str,
        owner_run_id: &str,
        url: Option<String>,
    ) -> Result<(), String> {
        self.cef_views
            .get(&surface)
            .ok_or("La surface CanvasRenderer n’est pas disponible.")?
            .set_offscreen_renderer_authorization(request_id, lease_id, owner_run_id, url)
    }

    pub fn url(&self, surface: Surface) -> Option<String> {
        self.wry_view(surface)
            .and_then(|view| view.url().ok())
            .or_else(|| {
                self.cef_views
                    .get(&surface)
                    .and_then(crate::sites::CefLocalSurface::url)
                    .map(str::to_owned)
            })
    }

    pub fn cdp_target_id(&self, surface: Surface) -> Option<String> {
        self.cef_views.get(&surface)?.target_id().map(str::to_owned)
    }

    pub fn cdp_profile(&self, surface: Surface) -> Option<std::path::PathBuf> {
        self.cef_views
            .get(&surface)?
            .profile()
            .map(std::path::Path::to_path_buf)
    }

    pub fn ensure_ipc_bridge(
        &mut self,
        surface: Surface,
        origin: &str,
        script: &str,
    ) -> Result<(), String> {
        self.cef_views
            .get_mut(&surface)
            .ok_or("La surface CEF n’est pas disponible.")?
            .ensure_ipc_bridge(origin, script)
    }

    pub fn take_bridge_events(&mut self, surface: Surface) -> Vec<crate::sites::CefBridgeEvent> {
        self.cef_views
            .get_mut(&surface)
            .map(crate::sites::CefLocalSurface::take_bridge_events)
            .unwrap_or_default()
    }

    pub fn evaluate_script(&mut self, surface: Surface, script: &str) -> Result<(), String> {
        if let Some(view) = self.wry_view(surface) {
            return view
                .evaluate_script(script)
                .map_err(|error| error.to_string());
        }
        self.cef_views
            .get_mut(&surface)
            .ok_or("La surface CEF n’est pas disponible.")?
            .execute_javascript(script)
    }

    pub fn reload(&mut self, surface: Surface) -> Result<(), String> {
        if let Some(view) = self.wry_view(surface) {
            return view.reload().map_err(|error| error.to_string());
        }
        self.cef_views
            .get_mut(&surface)
            .ok_or("La surface CEF n’est pas disponible.")?
            .reload()
    }

    pub fn navigate_back(&mut self, surface: Surface) -> Result<(), String> {
        if let Some(view) = self.wry_view(surface) {
            if view.can_go_back().unwrap_or(false) {
                view.go_back().map_err(|error| error.to_string())?;
            }
            return Ok(());
        }
        let local = self
            .cef_views
            .get_mut(&surface)
            .ok_or("La surface CEF n’est pas disponible.")?;
        if local.can_go_back() {
            local.back()?;
        }
        Ok(())
    }

    pub fn navigate_forward(&mut self, surface: Surface) -> Result<(), String> {
        if let Some(view) = self.wry_view(surface) {
            if view.can_go_forward().unwrap_or(false) {
                view.go_forward().map_err(|error| error.to_string())?;
            }
            return Ok(());
        }
        let local = self
            .cef_views
            .get_mut(&surface)
            .ok_or("La surface CEF n’est pas disponible.")?;
        if local.can_go_forward() {
            local.forward()?;
        }
        Ok(())
    }

    pub fn can_go_back(&self, surface: Surface) -> bool {
        self.wry_view(surface)
            .and_then(|view| view.can_go_back().ok())
            .unwrap_or_else(|| {
                self.cef_views
                    .get(&surface)
                    .is_some_and(crate::sites::CefLocalSurface::can_go_back)
            })
    }

    pub fn can_go_forward(&self, surface: Surface) -> bool {
        self.wry_view(surface)
            .and_then(|view| view.can_go_forward().ok())
            .unwrap_or_else(|| {
                self.cef_views
                    .get(&surface)
                    .is_some_and(crate::sites::CefLocalSurface::can_go_forward)
            })
    }

    fn hide_active(&mut self) {
        if let Some(surface) = self.active
            && let Some(local) = self.cef_views.get_mut(&surface)
        {
            local.hide();
        }
    }

    pub fn suspend(&mut self, surface: Surface) -> bool {
        let was_active = self.active == Some(surface);
        if was_active {
            self.view.take();
            self.active = None;
        }
        let had_cef_view = if let Some(local) = self.cef_views.get_mut(&surface) {
            local.hide();
            local.has_view()
        } else {
            false
        };
        was_active || had_cef_view
    }

    pub fn close_cef(&mut self, surface: Surface) -> bool {
        let was_active = self.active == Some(surface);
        if was_active {
            self.active = None;
        }
        if let Some(local) = self.cef_views.get_mut(&surface) {
            local.close();
            return true;
        }
        was_active
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{EmbeddedWebViewHost, Surface};

    #[test]
    fn activating_an_unprepared_cef_surface_preserves_the_current_surface() {
        let mut host = EmbeddedWebViewHost {
            active: Some(Surface::Tools),
            ..Default::default()
        };

        assert!(host.activate_cef(Surface::HyperframesStudio).is_err());
        assert_eq!(host.active, Some(Surface::Tools));
    }
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct EmbeddedWebViewHost;

#[cfg(not(windows))]
impl EmbeddedWebViewHost {
    pub fn suspend(&mut self, _surface: Surface) -> bool {
        false
    }
}
