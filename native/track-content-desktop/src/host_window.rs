//! Primitives neutres de géométrie, réveil de boucle d'événements et handle fenêtre natif (`tao` + `wry`).

use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HostRect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl HostRect {
    pub(crate) fn from_min_size(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub(crate) fn from_min_max(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Self {
        Self {
            left: min_x,
            top: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }

    pub(crate) fn right(self) -> f32 {
        self.left + self.width
    }

    pub(crate) fn bottom(self) -> f32 {
        self.top + self.height
    }

    pub(crate) fn is_positive(self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }

    pub(crate) fn intersect(self, other: Self) -> Self {
        let min_x = self.left.max(other.left);
        let min_y = self.top.max(other.top);
        let max_x = self.right().min(other.right());
        let max_y = self.bottom().min(other.bottom());
        Self::from_min_max(min_x, min_y, max_x, max_y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostUserEvent {
    Wakeup,
}

#[derive(Clone, Default)]
pub(crate) struct HostWakeup {
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl HostWakeup {
    pub(crate) fn noop() -> Self {
        Self { notify: None }
    }

    pub(crate) fn from_proxy(proxy: tao::event_loop::EventLoopProxy<HostUserEvent>) -> Self {
        Self {
            notify: Some(Arc::new(move || {
                let _ = proxy.send_event(HostUserEvent::Wakeup);
            })),
        }
    }

    pub(crate) fn request_repaint(&self) {
        if let Some(notify) = &self.notify {
            notify();
        }
    }

    pub(crate) fn request_repaint_after(&self, delay: Duration) {
        if delay.is_zero() {
            self.request_repaint();
        }
        // La boucle hôte `tao` exécute un tick borné (12-16 ms) en continu tant que la fenêtre est active ;
        // les réveils différés (100-250 ms) n'ont donc pas besoin de créer de thread timer.
    }
}

#[cfg(windows)]
pub(crate) fn win32_hwnd(
    window: &dyn wry::raw_window_handle::HasWindowHandle,
) -> Result<windows_sys::Win32::Foundation::HWND, String> {
    let handle = window
        .window_handle()
        .map_err(|error| format!("Fenêtre Track Content inaccessible : {error}"))?;
    match handle.as_raw() {
        wry::raw_window_handle::RawWindowHandle::Win32(win32) => {
            Ok(win32.hwnd.get() as windows_sys::Win32::Foundation::HWND)
        }
        _ => Err("Le composant desktop exige une fenêtre Windows.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{HostRect, HostWakeup};
    use std::time::Duration;

    #[test]
    fn host_rect_min_max_and_edges() {
        let rect = HostRect::from_min_max(10.0, 20.0, 110.0, 220.0);
        assert_eq!(rect.left, 10.0);
        assert_eq!(rect.top, 20.0);
        assert_eq!(rect.width, 100.0);
        assert_eq!(rect.height, 200.0);
        assert_eq!(rect.right(), 110.0);
        assert_eq!(rect.bottom(), 220.0);
        assert!(rect.is_positive());

        let empty = HostRect::from_min_size(0.0, 0.0, 0.0, 50.0);
        assert!(!empty.is_positive());
    }

    #[test]
    fn host_rect_intersect_partial_and_disjoint() {
        let a = HostRect::from_min_size(0.0, 0.0, 100.0, 100.0);
        let b = HostRect::from_min_size(50.0, 60.0, 100.0, 100.0);
        let overlap = a.intersect(b);
        assert_eq!(overlap, HostRect::from_min_size(50.0, 60.0, 50.0, 40.0));
        assert!(overlap.is_positive());

        let c = HostRect::from_min_size(200.0, 200.0, 50.0, 50.0);
        let disjoint = a.intersect(c);
        assert!(!disjoint.is_positive());
    }

    #[test]
    fn host_wakeup_noop_is_safe() {
        let wakeup = HostWakeup::noop();
        wakeup.request_repaint();
        wakeup.request_repaint_after(Duration::ZERO);
        wakeup.request_repaint_after(Duration::from_millis(120));
    }
}
