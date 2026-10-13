#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Tools,
    Sites,
    HyperframesStudio,
}

#[cfg(windows)]
pub(crate) fn browser_bounds(rect: eframe::egui::Rect) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(rect.left().max(0.0), rect.top().max(0.0)).into(),
        size: wry::dpi::LogicalSize::new(rect.width().max(1.0), rect.height().max(1.0)).into(),
    }
}

/// Owns the one live WebView2 child shared by the desktop's embedded surfaces.
/// Profile contexts remain with their surface so each profile keeps its own data.
#[cfg(windows)]
#[derive(Default)]
pub struct EmbeddedWebViewHost {
    active: Option<Surface>,
    view: Option<wry::WebView>,
}

#[cfg(windows)]
impl EmbeddedWebViewHost {
    pub fn has_view(&self, surface: Surface) -> bool {
        self.active == Some(surface) && self.view.is_some()
    }

    pub fn view(&self, surface: Surface) -> Option<&wry::WebView> {
        (self.active == Some(surface))
            .then_some(self.view.as_ref())
            .flatten()
    }

    pub fn install(&mut self, surface: Surface, view: wry::WebView) -> Option<Surface> {
        let replaced = self.active.filter(|active| *active != surface);
        self.view.take();
        self.active = Some(surface);
        self.view = Some(view);
        replaced
    }

    pub fn suspend(&mut self, surface: Surface) -> bool {
        if self.active != Some(surface) {
            return false;
        }
        self.view.take();
        self.active = None;
        true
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
