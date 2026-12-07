//! Win32 sibling compositor between the UI v2 WebView2 host child and CEF viewports.
//!
//! In `--ui=v2`, WebView2 (`wry`) covers 100% of the main `eframe` HWND as a child window,
//! while CEF (`track-content-browser.exe`) attaches its `TrackContent.CefNativeViewport`
//! as a sibling child of the same parent HWND. Without an explicit GDI cutout region on
//! the WebView2 host HWND and Z-order coordination, WebView2's DirectComposition surface
//! paints over and intercepts input meant for CEF.

#[cfg(windows)]
use eframe::Frame;
#[cfg(windows)]
use std::collections::HashSet;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, MapWindowPoints, RGN_DIFF, SetWindowRgn,
    },
    UI::WindowsAndMessaging::{
        GW_CHILD, GW_HWNDNEXT, GWL_STYLE, GetClassNameW, GetClientRect, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOP, IsIconic, IsWindow,
        IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
        SetWindowLongPtrW, SetWindowPos, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    },
};
#[cfg(windows)]
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    pub(crate) fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub(crate) fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub(crate) fn is_non_empty(self) -> bool {
        self.width() > 0 && self.height() > 0
    }
}

/// Clamps a CEF cutout rectangle (in WebView2 client pixel coordinates) to the
/// WebView2 host client bounds. Returns `None` when the overlap is empty.
pub(crate) fn clamp_cutout_to_host(
    host_width: i32,
    host_height: i32,
    cutout: PixelRect,
) -> Option<PixelRect> {
    if host_width <= 0 || host_height <= 0 {
        return None;
    }
    let clamped = PixelRect {
        left: cutout.left.clamp(0, host_width),
        top: cutout.top.clamp(0, host_height),
        right: cutout.right.clamp(0, host_width),
        bottom: cutout.bottom.clamp(0, host_height),
    };
    clamped.is_non_empty().then_some(clamped)
}

#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AppliedCutout {
    host_width: i32,
    host_height: i32,
    cutout: PixelRect,
}

#[cfg(windows)]
#[derive(Default)]
pub(crate) struct CefWebViewCompositor {
    webview_hwnd: Option<usize>,
    applied_cutout: Option<AppliedCutout>,
    style_patched: bool,
}

#[cfg(windows)]
impl CefWebViewCompositor {
    pub(crate) fn snapshot_direct_children(frame: &Frame) -> HashSet<usize> {
        let Some(parent) = parent_hwnd(frame) else {
            return HashSet::new();
        };
        direct_children(parent).into_iter().collect()
    }

    pub(crate) fn register_webview_child(&mut self, frame: &Frame, before: &HashSet<usize>) {
        let Some(parent) = parent_hwnd(frame) else {
            return;
        };
        let current_pid = std::process::id();
        let created = direct_children(parent).into_iter().find(|hwnd| {
            !before.contains(hwnd)
                && child_belongs_to_pid(*hwnd as HWND, current_pid)
                && !is_cef_viewport_hwnd(*hwnd as HWND)
        });
        if let Some(hwnd) = created {
            self.webview_hwnd = Some(hwnd);
            self.style_patched = false;
            self.ensure_sibling_clip_style(hwnd as HWND);
        }
    }

    /// Synchronizes the WebView2 GDI cutout region and Win32 Z-order with the
    /// currently visible `TrackContent.CefNativeViewport` sibling, if any.
    pub(crate) fn sync(&mut self, frame: &Frame, cef_expected_visible: bool) {
        let Some(parent) = parent_hwnd(frame) else {
            return;
        };
        let Some(webview_hwnd) = self.resolve_webview_hwnd(parent) else {
            return;
        };
        self.ensure_sibling_clip_style(webview_hwnd);

        // SAFETY: Read-only Win32 queries on the verified parent HWND.
        let parent_exposed =
            unsafe { IsWindow(parent) != 0 && IsWindowVisible(parent) != 0 && IsIconic(parent) == 0 };

        let visible_cef = if cef_expected_visible && parent_exposed {
            find_visible_cef_viewport(parent)
        } else {
            None
        };

        let Some((cef_hwnd, cef_rect_in_parent)) = visible_cef else {
            self.clear_cutout(webview_hwnd);
            ensure_hwnd_on_top(parent, webview_hwnd);
            return;
        };

        let Some((host_w, host_h, cutout_in_host)) =
            compute_cutout_in_webview_client(parent, webview_hwnd, cef_rect_in_parent)
        else {
            self.clear_cutout(webview_hwnd);
            return;
        };

        let desired = AppliedCutout {
            host_width: host_w,
            host_height: host_h,
            cutout: cutout_in_host,
        };
        if self.applied_cutout != Some(desired) && apply_cutout_region(webview_hwnd, desired) {
            self.applied_cutout = Some(desired);
        }
        ensure_hwnd_on_top(parent, cef_hwnd);
    }

    fn resolve_webview_hwnd(&mut self, parent: HWND) -> Option<HWND> {
        if let Some(cached) = self.webview_hwnd {
            let hwnd = cached as HWND;
            // SAFETY: Validating cached child handle.
            if unsafe { IsWindow(hwnd) != 0 } {
                return Some(hwnd);
            }
            self.webview_hwnd = None;
            self.applied_cutout = None;
            self.style_patched = false;
        }
        let current_pid = std::process::id();
        let found = direct_children(parent).into_iter().find(|hwnd| {
            child_belongs_to_pid(*hwnd as HWND, current_pid) && !is_cef_viewport_hwnd(*hwnd as HWND)
        })?;
        self.webview_hwnd = Some(found);
        self.style_patched = false;
        Some(found as HWND)
    }

    fn ensure_sibling_clip_style(&mut self, webview_hwnd: HWND) {
        if self.style_patched {
            return;
        }
        // SAFETY: Mutating WS_CLIPSIBLINGS/WS_CLIPCHILDREN on our own WebView2 child HWND.
        unsafe {
            let style = GetWindowLongPtrW(webview_hwnd, GWL_STYLE) as u32;
            let desired = style | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
            if desired != style {
                SetWindowLongPtrW(webview_hwnd, GWL_STYLE, desired as isize);
            }
        }
        self.style_patched = true;
    }

    fn clear_cutout(&mut self, webview_hwnd: HWND) {
        if self.applied_cutout.is_none() {
            return;
        }
        // SAFETY: Passing NULL restores the default rectangular region of our child HWND.
        unsafe {
            let _ = SetWindowRgn(webview_hwnd, std::ptr::null_mut(), 1);
        }
        self.applied_cutout = None;
    }
}

#[cfg(windows)]
fn parent_hwnd(frame: &Frame) -> Option<HWND> {
    let handle = frame.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as HWND),
        _ => None,
    }
}

#[cfg(windows)]
fn direct_children(parent: HWND) -> Vec<usize> {
    let mut children = Vec::new();
    // SAFETY: Iterating direct children of the verified parent HWND on the UI thread.
    unsafe {
        let mut child = GetWindow(parent, GW_CHILD);
        while !child.is_null() {
            children.push(child as usize);
            child = GetWindow(child, GW_HWNDNEXT);
        }
    }
    children
}

#[cfg(windows)]
fn child_belongs_to_pid(hwnd: HWND, expected_pid: u32) -> bool {
    let mut pid = 0;
    // SAFETY: Read-only PID query on a child HWND.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) != 0 && pid == expected_pid }
}

#[cfg(windows)]
fn is_cef_viewport_hwnd(hwnd: HWND) -> bool {
    let mut class = [0u16; 64];
    // SAFETY: Bounded UTF-16 buffer for Win32 class name query.
    let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    len > 0 && String::from_utf16_lossy(&class[..len as usize]) == "TrackContent.CefNativeViewport"
}

#[cfg(windows)]
fn find_visible_cef_viewport(parent: HWND) -> Option<(HWND, PixelRect)> {
    for raw in direct_children(parent) {
        let child = raw as HWND;
        if !is_cef_viewport_hwnd(child) {
            continue;
        }
        // SAFETY: Read-only visibility and geometry queries on the verified CEF child viewport.
        unsafe {
            if IsWindowVisible(child) == 0 {
                continue;
            }
            let mut screen_rect = RECT::default();
            if GetWindowRect(child, &mut screen_rect) == 0 {
                continue;
            }
            let mut points = [
                POINT {
                    x: screen_rect.left,
                    y: screen_rect.top,
                },
                POINT {
                    x: screen_rect.right,
                    y: screen_rect.bottom,
                },
            ];
            MapWindowPoints(
                std::ptr::null_mut(),
                parent,
                points.as_mut_ptr(),
                points.len() as u32,
            );
            let rect = PixelRect {
                left: points[0].x,
                top: points[0].y,
                right: points[1].x,
                bottom: points[1].y,
            };
            if rect.width() > 1 && rect.height() > 1 {
                return Some((child, rect));
            }
        }
    }
    None
}

#[cfg(windows)]
fn compute_cutout_in_webview_client(
    parent: HWND,
    webview_hwnd: HWND,
    cef_rect_in_parent: PixelRect,
) -> Option<(i32, i32, PixelRect)> {
    // SAFETY: Read-only client rect and coordinate mapping on verified HWNDs.
    unsafe {
        let mut client = RECT::default();
        if GetClientRect(webview_hwnd, &mut client) == 0 {
            return None;
        }
        let host_w = client.right - client.left;
        let host_h = client.bottom - client.top;
        let mut points = [
            POINT {
                x: cef_rect_in_parent.left,
                y: cef_rect_in_parent.top,
            },
            POINT {
                x: cef_rect_in_parent.right,
                y: cef_rect_in_parent.bottom,
            },
        ];
        MapWindowPoints(parent, webview_hwnd, points.as_mut_ptr(), points.len() as u32);
        let mapped = PixelRect {
            left: points[0].x,
            top: points[0].y,
            right: points[1].x,
            bottom: points[1].y,
        };
        let clamped = clamp_cutout_to_host(host_w, host_h, mapped)?;
        Some((host_w, host_h, clamped))
    }
}

#[cfg(windows)]
fn apply_cutout_region(webview_hwnd: HWND, spec: AppliedCutout) -> bool {
    // SAFETY: GDI regions are owned locally until SetWindowRgn succeeds (which transfers
    // ownership of `full` to Windows). Temporary regions are always deleted.
    unsafe {
        let full = CreateRectRgn(0, 0, spec.host_width, spec.host_height);
        if full.is_null() {
            return false;
        }
        let hole = CreateRectRgn(
            spec.cutout.left,
            spec.cutout.top,
            spec.cutout.right,
            spec.cutout.bottom,
        );
        if hole.is_null() {
            DeleteObject(full as _);
            return false;
        }
        let combined = CombineRgn(full, full, hole, RGN_DIFF);
        DeleteObject(hole as _);
        if combined == 0 {
            DeleteObject(full as _);
            return false;
        }
        if SetWindowRgn(webview_hwnd, full, 1) == 0 {
            DeleteObject(full as _);
            return false;
        }
        true
    }
}

#[cfg(windows)]
fn ensure_hwnd_on_top(parent: HWND, target: HWND) {
    // SAFETY: Checking top child and raising sibling Z-order without activation or resize.
    unsafe {
        if GetWindow(parent, GW_CHILD) == target {
            return;
        }
        let _ = SetWindowPos(
            target,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{PixelRect, clamp_cutout_to_host};

    #[test]
    fn clamp_cutout_clips_partial_overlap_and_rejects_empty() {
        let clipped = clamp_cutout_to_host(
            1360,
            860,
            PixelRect {
                left: 220,
                top: 104,
                right: 1500,
                bottom: 900,
            },
        );
        assert_eq!(
            clipped,
            Some(PixelRect {
                left: 220,
                top: 104,
                right: 1360,
                bottom: 860,
            })
        );
        assert_eq!(
            clamp_cutout_to_host(
                1360,
                860,
                PixelRect {
                    left: 1400,
                    top: 100,
                    right: 1600,
                    bottom: 400,
                }
            ),
            None
        );
        assert_eq!(
            clamp_cutout_to_host(
                0,
                860,
                PixelRect {
                    left: 0,
                    top: 0,
                    right: 100,
                    bottom: 100,
                }
            ),
            None
        );
    }
}
