//! Win32 sibling compositor between the UI v2 WebView2 host child and CEF viewports.
//!
//! In `--ui=v2`, WebView2 (`wry`) covers 100% of the main `eframe` HWND as a child window,
//! while CEF (`track-content-browser.exe`) attaches either a `TrackContent.CefNativeViewport`
//! (for the Sites navigator) or a direct `CefBrowserWindow` child (for HyperFrames Studio)
//! to the same parent HWND. Without a surface-aware GDI cutout region on the WebView2 host
//! HWND, non-blocking cross-process Win32 Z-order coordination (`SWP_ASYNCWINDOWPOS`), and
//! asynchronous hiding/restoring of foreign CEF children, WebView2 either paints over
//! HyperFrames Studio, stalls `UiV2HostApp::update()` during screen transitions, or lets a
//! visible cross-process DirectComposition surface punch through another screen.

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
        GW_CHILD, GW_HWNDNEXT, GWL_STYLE, GetClassNameW, GetClientRect, GetParent, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOP, IsIconic, IsWindow,
        IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos,
        ShowWindowAsync, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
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

/// Identifies which single CEF sibling child, if any, is authorized to appear
/// above the WebView2 UI v2 host on the current frame.
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CefCompositorTarget {
    /// No CEF surface may be exposed above WebView2.
    None,
    /// The Sites integrated navigator (`TrackContent.CefNativeViewport`).
    SitesViewport { exclude_pid: Option<u32> },
    /// An exact CEF child HWND+PID (e.g. HyperFrames Studio `CefBrowserWindow`).
    ExactChild { hwnd: usize, pid: u32 },
}

#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnauthorizedCefHideMode {
    None,
    AllForeign,
    OnlyPid(u32),
}

#[cfg(any(windows, test))]
pub(crate) fn hide_mode_for_target(target: CefCompositorTarget) -> UnauthorizedCefHideMode {
    match target {
        CefCompositorTarget::None | CefCompositorTarget::ExactChild { .. } => {
            UnauthorizedCefHideMode::AllForeign
        }
        CefCompositorTarget::SitesViewport {
            exclude_pid: Some(pid),
        } => UnauthorizedCefHideMode::OnlyPid(pid),
        CefCompositorTarget::SitesViewport { exclude_pid: None } => UnauthorizedCefHideMode::None,
    }
}

/// Cross-process `SetWindowPos` calls must set `SWP_ASYNCWINDOWPOS` so the
/// eframe UI thread never blocks waiting on a foreign CEF process message loop.
#[cfg(any(windows, test))]
pub(crate) fn uses_async_window_pos(belongs_to_host_pid: bool) -> bool {
    !belongs_to_host_pid
}

/// Determines whether an authorized `ExactChild` (e.g. HyperFrames Studio) that
/// was previously hidden asynchronously by this compositor during a screen or
/// overlay transition should be restored immediately via `ShowWindowAsync`.
#[cfg(any(windows, test))]
pub(crate) fn should_restore_compositor_hidden_exact_child(
    parent_exposed: bool,
    is_valid_owned_child: bool,
    is_visible: bool,
    was_hidden_by_compositor: bool,
) -> bool {
    parent_exposed && is_valid_owned_child && !is_visible && was_hidden_by_compositor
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

#[cfg(any(windows, test))]
pub(crate) fn should_demote_sibling_above_webview(
    child_index: usize,
    webview_index: usize,
    is_target_cef: bool,
    belongs_to_host_pid: bool,
    is_visible: bool,
) -> bool {
    is_visible && !belongs_to_host_pid && !is_target_cef && child_index < webview_index
}

#[cfg(any(windows, test))]
pub(crate) fn should_hide_unauthorized_cef_sibling(
    hide_mode: UnauthorizedCefHideMode,
    is_target_cef: bool,
    belongs_to_host_pid: bool,
    is_visible: bool,
    matches_excluded_pid: bool,
) -> bool {
    if !is_visible || belongs_to_host_pid || is_target_cef {
        return false;
    }
    match hide_mode {
        UnauthorizedCefHideMode::None => false,
        UnauthorizedCefHideMode::AllForeign => true,
        UnauthorizedCefHideMode::OnlyPid(_) => matches_excluded_pid,
    }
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
    hidden_by_compositor: HashSet<usize>,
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

    /// Synchronizes the WebView2 GDI cutout region and Win32 Z-order strictly
    /// for the single authorized `CefCompositorTarget`. Any unauthorized visible
    /// foreign CEF sibling (e.g. Sites while switching to HyperFrames Studio,
    /// Settings, or Editing Studio) is asynchronously hidden and demoted below
    /// WebView2 without blocking the host UI thread.
    pub(crate) fn sync(&mut self, frame: &Frame, target: CefCompositorTarget) {
        let Some(parent) = parent_hwnd(frame) else {
            return;
        };
        let Some(webview_hwnd) = self.resolve_webview_hwnd(parent) else {
            return;
        };
        self.ensure_sibling_clip_style(webview_hwnd);
        if !self.hidden_by_compositor.is_empty() {
            // SAFETY: Read-only window validity check to prune closed child HWNDs.
            self.hidden_by_compositor
                .retain(|&raw| unsafe { IsWindow(raw as HWND) != 0 });
        }

        // SAFETY: Read-only Win32 queries on the verified parent HWND.
        let parent_exposed =
            unsafe { IsWindow(parent) != 0 && IsWindowVisible(parent) != 0 && IsIconic(parent) == 0 };

        if let CefCompositorTarget::ExactChild { hwnd, pid } = target
            && parent_exposed
        {
            let target_hwnd = hwnd as HWND;
            // SAFETY: Read-only validation of parentage, PID ownership and Win32 visibility.
            let is_valid_owned = !target_hwnd.is_null()
                && unsafe {
                    IsWindow(target_hwnd) != 0
                        && GetParent(target_hwnd) == parent
                        && child_belongs_to_pid(target_hwnd, pid)
                };
            let is_visible = is_valid_owned && unsafe { IsWindowVisible(target_hwnd) != 0 };
            if is_visible {
                self.hidden_by_compositor.remove(&hwnd);
            } else if should_restore_compositor_hidden_exact_child(
                parent_exposed,
                is_valid_owned,
                is_visible,
                self.hidden_by_compositor.contains(&hwnd),
            ) {
                // SAFETY: Non-blocking Win32 visibility restore for an authorized
                // ExactChild previously hidden by this compositor on screen/overlay switch.
                unsafe {
                    let _ = ShowWindowAsync(target_hwnd, SW_SHOWNOACTIVATE);
                }
            }
        }

        let hide_mode = if parent_exposed {
            hide_mode_for_target(target)
        } else {
            UnauthorizedCefHideMode::AllForeign
        };
        let protected_target_hwnd = match target {
            CefCompositorTarget::ExactChild { hwnd, .. } if parent_exposed => Some(hwnd as HWND),
            _ => None,
        };

        let visible_cef = if parent_exposed {
            match target {
                CefCompositorTarget::None => None,
                CefCompositorTarget::SitesViewport { exclude_pid } => {
                    find_visible_sites_cef_viewport(parent, exclude_pid)
                }
                CefCompositorTarget::ExactChild { hwnd, pid } => {
                    find_exact_cef_child(parent, hwnd as HWND, pid)
                }
            }
        } else {
            None
        };

        let Some((cef_hwnd, cef_rect_in_parent)) = visible_cef else {
            self.clear_cutout(webview_hwnd);
            ensure_hwnd_on_top(parent, webview_hwnd);
            demote_other_cef_siblings(
                parent,
                webview_hwnd,
                protected_target_hwnd,
                hide_mode,
                &mut self.hidden_by_compositor,
            );
            return;
        };

        self.hidden_by_compositor.remove(&(cef_hwnd as usize));

        let Some((host_w, host_h, cutout_in_host)) =
            compute_cutout_in_webview_client(parent, webview_hwnd, cef_rect_in_parent)
        else {
            self.clear_cutout(webview_hwnd);
            ensure_hwnd_on_top(parent, webview_hwnd);
            demote_other_cef_siblings(
                parent,
                webview_hwnd,
                protected_target_hwnd,
                hide_mode,
                &mut self.hidden_by_compositor,
            );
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
        demote_other_cef_siblings(
            parent,
            webview_hwnd,
            Some(cef_hwnd),
            hide_mode,
            &mut self.hidden_by_compositor,
        );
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
fn map_child_rect_in_parent(parent: HWND, child: HWND) -> Option<PixelRect> {
    // SAFETY: Read-only geometry query and screen-to-parent coordinate mapping.
    unsafe {
        let mut screen_rect = RECT::default();
        if GetWindowRect(child, &mut screen_rect) == 0 {
            return None;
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
        (rect.width() > 1 && rect.height() > 1).then_some(rect)
    }
}

#[cfg(windows)]
fn find_exact_cef_child(
    parent: HWND,
    target_hwnd: HWND,
    target_pid: u32,
) -> Option<(HWND, PixelRect)> {
    // SAFETY: Read-only validity, parentage, ownership, and visibility checks.
    unsafe {
        if target_hwnd.is_null()
            || IsWindow(target_hwnd) == 0
            || IsWindowVisible(target_hwnd) == 0
            || GetParent(target_hwnd) != parent
            || !child_belongs_to_pid(target_hwnd, target_pid)
        {
            return None;
        }
    }
    let rect = map_child_rect_in_parent(parent, target_hwnd)?;
    Some((target_hwnd, rect))
}

#[cfg(windows)]
fn find_visible_sites_cef_viewport(
    parent: HWND,
    exclude_pid: Option<u32>,
) -> Option<(HWND, PixelRect)> {
    let current_pid = std::process::id();
    for raw in direct_children(parent) {
        let child = raw as HWND;
        if !is_cef_viewport_hwnd(child) || child_belongs_to_pid(child, current_pid) {
            continue;
        }
        if let Some(excluded) = exclude_pid
            && child_belongs_to_pid(child, excluded)
        {
            continue;
        }
        // SAFETY: Read-only visibility query on the verified CEF child viewport.
        if unsafe { IsWindowVisible(child) } == 0 {
            continue;
        }
        if let Some(rect) = map_child_rect_in_parent(parent, child) {
            return Some((child, rect));
        }
    }
    None
}

#[cfg(windows)]
fn demote_other_cef_siblings(
    parent: HWND,
    webview_hwnd: HWND,
    active_cef: Option<HWND>,
    hide_mode: UnauthorizedCefHideMode,
    hidden_by_compositor: &mut HashSet<usize>,
) {
    let children = direct_children(parent);
    let Some(webview_index) = children.iter().position(|&raw| raw == webview_hwnd as usize) else {
        return;
    };
    let current_pid = std::process::id();
    let active_raw = active_cef.map(|h| h as usize);
    for (index, raw) in children.into_iter().enumerate() {
        let child = raw as HWND;
        // SAFETY: Read-only visibility check and non-blocking hide/Z-order adjustment.
        let is_visible = unsafe { IsWindowVisible(child) != 0 };
        let belongs_to_host = child_belongs_to_pid(child, current_pid);
        let is_target_cef = active_raw == Some(raw);
        let matches_excluded_pid = match hide_mode {
            UnauthorizedCefHideMode::OnlyPid(pid) => child_belongs_to_pid(child, pid),
            UnauthorizedCefHideMode::None | UnauthorizedCefHideMode::AllForeign => false,
        };
        let hide_child = should_hide_unauthorized_cef_sibling(
            hide_mode,
            is_target_cef,
            belongs_to_host,
            is_visible,
            matches_excluded_pid,
        );
        if hide_child {
            hidden_by_compositor.insert(raw);
            // SAFETY: ShowWindowAsync posts SW_HIDE without blocking on the foreign CEF UI thread,
            // preventing cross-process DirectComposition surfaces from punching through WebView2.
            unsafe {
                let _ = ShowWindowAsync(child, SW_HIDE);
            }
        }
        if hide_child
            || should_demote_sibling_above_webview(
                index,
                webview_index,
                is_target_cef,
                belongs_to_host,
                is_visible,
            )
        {
            let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
            if uses_async_window_pos(belongs_to_host) {
                flags |= SWP_ASYNCWINDOWPOS;
            }
            unsafe {
                let _ = SetWindowPos(child, webview_hwnd, 0, 0, 0, 0, flags);
            }
        }
    }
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
    let belongs_to_host = child_belongs_to_pid(target, std::process::id());
    // SAFETY: Checking top child and raising sibling Z-order without activation or resize.
    // Foreign CEF HWNDs always use SWP_ASYNCWINDOWPOS so the UI thread never stalls.
    unsafe {
        if GetWindow(parent, GW_CHILD) == target {
            return;
        }
        let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if uses_async_window_pos(belongs_to_host) {
            flags |= SWP_ASYNCWINDOWPOS;
        }
        let _ = SetWindowPos(target, HWND_TOP, 0, 0, 0, 0, flags);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CefCompositorTarget, PixelRect, UnauthorizedCefHideMode, clamp_cutout_to_host,
        hide_mode_for_target, should_demote_sibling_above_webview,
        should_hide_unauthorized_cef_sibling, should_restore_compositor_hidden_exact_child,
        uses_async_window_pos,
    };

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

    #[test]
    fn inactive_cef_sibling_above_webview_is_demoted_but_target_and_host_are_kept() {
        assert!(should_demote_sibling_above_webview(0, 1, false, false, true));
        assert!(!should_demote_sibling_above_webview(0, 1, true, false, true));
        assert!(!should_demote_sibling_above_webview(0, 1, false, true, true));
        assert!(!should_demote_sibling_above_webview(2, 1, false, false, true));
        assert!(!should_demote_sibling_above_webview(0, 1, false, false, false));
        assert_ne!(
            CefCompositorTarget::None,
            CefCompositorTarget::ExactChild { hwnd: 1, pid: 2 }
        );
    }

    #[test]
    fn unauthorized_foreign_cef_siblings_are_hidden_strictly_by_surface_mode() {
        assert_eq!(
            hide_mode_for_target(CefCompositorTarget::None),
            UnauthorizedCefHideMode::AllForeign
        );
        assert_eq!(
            hide_mode_for_target(CefCompositorTarget::ExactChild { hwnd: 1, pid: 2 }),
            UnauthorizedCefHideMode::AllForeign
        );
        assert_eq!(
            hide_mode_for_target(CefCompositorTarget::SitesViewport {
                exclude_pid: Some(42),
            }),
            UnauthorizedCefHideMode::OnlyPid(42)
        );
        assert_eq!(
            hide_mode_for_target(CefCompositorTarget::SitesViewport { exclude_pid: None }),
            UnauthorizedCefHideMode::None
        );

        // Switching to HyperFrames or any non-browser screen hides any stray Sites CEF child.
        assert!(should_hide_unauthorized_cef_sibling(
            UnauthorizedCefHideMode::AllForeign,
            false,
            false,
            true,
            false
        ));
        // Never hide the active target or the host's own WebView2 child.
        assert!(!should_hide_unauthorized_cef_sibling(
            UnauthorizedCefHideMode::AllForeign,
            true,
            false,
            true,
            false
        ));
        assert!(!should_hide_unauthorized_cef_sibling(
            UnauthorizedCefHideMode::AllForeign,
            false,
            true,
            true,
            false
        ));
        // In Sites mode, hide only the excluded HyperFrames PID, never Sites viewports.
        assert!(should_hide_unauthorized_cef_sibling(
            UnauthorizedCefHideMode::OnlyPid(42),
            false,
            false,
            true,
            true
        ));
        assert!(!should_hide_unauthorized_cef_sibling(
            UnauthorizedCefHideMode::OnlyPid(42),
            false,
            false,
            true,
            false
        ));
    }

    #[test]
    fn foreign_zorder_is_always_async_and_compositor_hidden_exact_child_restores_immediately() {
        assert!(uses_async_window_pos(false));
        assert!(!uses_async_window_pos(true));

        assert!(should_restore_compositor_hidden_exact_child(
            true, true, false, true
        ));
        assert!(!should_restore_compositor_hidden_exact_child(
            false, true, false, true
        ));
        assert!(!should_restore_compositor_hidden_exact_child(
            true, false, false, true
        ));
        assert!(!should_restore_compositor_hidden_exact_child(
            true, true, true, true
        ));
        assert!(!should_restore_compositor_hidden_exact_child(
            true, true, false, false
        ));
    }
}
