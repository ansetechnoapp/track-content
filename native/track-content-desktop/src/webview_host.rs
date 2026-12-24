#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Sites,
    /// Dedicated CEF process/profile kept warm for Canvas/WebCodecs and Studio renders.
    CanvasRenderer,
}

#[cfg(windows)]
fn offscreen_renderer_preview_enabled(surface: Surface) -> bool {
    surface == Surface::CanvasRenderer
}

#[cfg(windows)]
pub(crate) fn browser_bounds(rect: crate::host_window::HostRect) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(rect.left.max(0.0), rect.top.max(0.0)).into(),
        size: wry::dpi::LogicalSize::new(rect.width.max(1.0), rect.height.max(1.0)).into(),
    }
}

/// Owns native WebView2 and CEF children for embedded desktop surfaces.
/// CEF never borrows Sites sessions.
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

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_cef(
        &mut self,
        wakeup: &crate::host_window::HostWakeup,
        window: &dyn wry::raw_window_handle::HasWindowHandle,
        surface: Surface,
        rect: crate::host_window::HostRect,
        pixels_per_point: f32,
        profile_name: &'static str,
        url: String,
        policy: crate::sites::CefSurfacePolicy,
    ) -> Result<Option<Surface>, String> {
        let local = self.cef_views.entry(surface).or_default();
        local.open(
            wakeup,
            window,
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
            local.sync(wakeup, false, None, pixels_per_point)?;
        }
        Ok(None)
    }

    #[cfg(test)]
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

    pub fn poll_all_cef(&mut self, wakeup: &crate::host_window::HostWakeup) {
        for local in self.cef_views.values_mut() {
            let _ = local.poll(wakeup);
        }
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

    /// État publié dans la session live : le moteur de rendu y lit sa cible hôte.
    pub fn canvas_renderer_state(&self) -> serde_json::Value {
        let local = self.cef_views.get(&Surface::CanvasRenderer);
        serde_json::json!({
            "canvas_renderer_target_id": local.and_then(crate::sites::CefLocalSurface::target_id),
            "canvas_renderer_error": local.and_then(crate::sites::CefLocalSurface::failure),
        })
    }

    pub fn canvas_renderer_failed(&self) -> bool {
        self.cef_views
            .get(&Surface::CanvasRenderer)
            .is_some_and(|local| local.failure().is_some())
    }

    pub fn take_canvas_renderer_acks(&mut self) -> Vec<(String, Result<(), String>)> {
        self.cef_views
            .get_mut(&Surface::CanvasRenderer)
            .map(crate::sites::CefLocalSurface::take_authorization_acks)
            .unwrap_or_default()
    }

    pub fn set_offscreen_renderer_authorization(
        &self,
        request_id: String,
        lease_id: String,
        owner_run_id: String,
        url: Option<String>,
    ) -> Result<(), String> {
        let local = self
            .cef_views
            .get(&Surface::CanvasRenderer)
            .ok_or_else(|| "La surface CanvasRenderer n'est pas initialisée.".to_owned())?;
        local.set_offscreen_renderer_authorization(request_id, lease_id, owner_run_id, url)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{EmbeddedWebViewHost, Surface};

    #[test]
    fn activating_an_unprepared_cef_surface_preserves_the_current_surface() {
        let mut host = EmbeddedWebViewHost {
            active: Some(Surface::Sites),
            ..Default::default()
        };

        assert!(host.activate_cef(Surface::CanvasRenderer).is_err());
        assert_eq!(host.active, Some(Surface::Sites));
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
