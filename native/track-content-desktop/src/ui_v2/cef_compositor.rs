//! Win32 sibling compositor between the UI v2 WebView2 host child and CEF viewports.
//!
//! In UI v2, WebView2 (`wry`) covers 100% of the main `tao` HWND as a child window,
//! while CEF (`track-content-browser.exe`) attaches either a `TrackContent.CefNativeViewport`
//! (for the Sites navigator) or a child hosted inside `TrackContent.HostCefSlot` (for
//! HyperFrames Studio) to the same parent HWND. Without a surface-aware GDI cutout region
//! on the WebView2 host HWND, non-blocking cross-process Win32 Z-order coordination
//! (`SWP_ASYNCWINDOWPOS`), and throttled asynchronous hiding of foreign CEF children,
//! WebView2 either paints over CEF, stalls `UiV2HostApp::tick()` during screen transitions,
//! or lets a visible cross-process DirectComposition surface punch through another screen.

#[cfg(windows)]
use std::collections::{HashMap, HashSet};
#[cfg(any(windows, test))]
use std::time::Duration;
#[cfg(windows)]
use std::time::Instant;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, HRGN, MapWindowPoints, RGN_DIFF, SetWindowRgn,
    },
    UI::WindowsAndMessaging::{
        GW_CHILD, GW_HWNDNEXT, GWL_STYLE, GetClassNameW, GetClientRect, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOP, IsIconic, IsWindow,
        IsWindowVisible, SW_HIDE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync,
        WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    },
};
#[cfg(windows)]
use wry::raw_window_handle::HasWindowHandle;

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
    /// A synchronous host-owned Win32 container (`TrackContent.HostCefSlot`).
    HostSlot { slot_hwnd: usize, cutout_in_parent: PixelRect },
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
        CefCompositorTarget::None | CefCompositorTarget::HostSlot { .. } => {
            UnauthorizedCefHideMode::AllForeign
        }
        CefCompositorTarget::SitesViewport {
            exclude_pid: Some(pid),
        } => UnauthorizedCefHideMode::OnlyPid(pid),
        CefCompositorTarget::SitesViewport { exclude_pid: None } => UnauthorizedCefHideMode::None,
    }
}

#[cfg(any(windows, test))]
pub(crate) const ASYNC_CEF_WINDOW_OP_THROTTLE: Duration = Duration::from_millis(250);

#[cfg(any(windows, test))]
pub(crate) fn should_throttle_async_window_op(
    last_sent: Option<Duration>,
    min_interval: Duration,
) -> bool {
    matches!(last_sent, Some(elapsed) if elapsed < min_interval)
}

/// Cross-process `SetWindowPos` calls must set `SWP_ASYNCWINDOWPOS` so the
/// host `tao` UI thread never blocks waiting on a foreign CEF process message loop.
#[cfg(any(windows, test))]
pub(crate) fn uses_async_window_pos(belongs_to_host_pid: bool) -> bool {
    !belongs_to_host_pid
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
#[derive(Clone, Debug, PartialEq, Eq)]
struct AppliedCutout {
    host_width: i32,
    host_height: i32,
    cutout: PixelRect,
    /// Floating WebView2 surfaces kept opaque inside `cutout`.
    occlusions: Vec<PixelRect>,
}

/// Owned GDI region, deleted unless its ownership moves to a window.
#[cfg(windows)]
struct Region(HRGN);

#[cfg(windows)]
impl Region {
    fn rect(rect: PixelRect) -> Option<Self> {
        // SAFETY: Plain GDI allocation; a null handle is rejected below.
        let region = unsafe { CreateRectRgn(rect.left, rect.top, rect.right, rect.bottom) };
        (!region.is_null()).then_some(Self(region))
    }

    fn subtract(&mut self, other: &Self) -> Option<()> {
        // SAFETY: Both handles are live regions owned by `Region` values.
        (unsafe { CombineRgn(self.0, self.0, other.0, RGN_DIFF) } != 0).then_some(())
    }

    /// `clip` minus every floating surface: the part CEF really shows.
    fn visible_part(clip: PixelRect, occlusions: &[PixelRect]) -> Option<Self> {
        let mut region = Self::rect(clip)?;
        for occlusion in occlusions {
            region.subtract(&Self::rect(*occlusion)?)?;
        }
        Some(region)
    }

    fn apply_to(self, hwnd: HWND) -> bool {
        // SAFETY: SetWindowRgn takes ownership only when it returns non-zero;
        // otherwise `self` is dropped and deletes the handle.
        let applied = unsafe { SetWindowRgn(hwnd, self.0, 1) } != 0;
        if applied {
            std::mem::forget(self);
        }
        applied
    }
}

#[cfg(windows)]
impl Drop for Region {
    fn drop(&mut self) {
        // SAFETY: The handle is still owned here (see `apply_to`).
        unsafe {
            let _ = DeleteObject(self.0 as _);
        }
    }
}

/// Clips `hwnd` to `clip` without the floating surfaces.
#[cfg(windows)]
pub(super) fn apply_visible_region(hwnd: HWND, clip: PixelRect, occlusions: &[PixelRect]) -> bool {
    Region::visible_part(clip, occlusions).is_some_and(|region| region.apply_to(hwnd))
}

#[cfg(windows)]
#[derive(Default)]
pub(crate) struct CefWebViewCompositor {
    webview_hwnd: Option<usize>,
    applied_cutout: Option<AppliedCutout>,
    style_patched: bool,
    hidden_by_compositor: HashSet<usize>,
    last_async_hide: HashMap<usize, Instant>,
}

#[cfg(windows)]
impl CefWebViewCompositor {
    pub(crate) fn snapshot_direct_children(window: &dyn HasWindowHandle) -> HashSet<usize> {
        let Some(parent) = parent_hwnd(window) else {
            return HashSet::new();
        };
        direct_children(parent).into_iter().collect()
    }

    pub(crate) fn register_webview_child(&mut self, window: &dyn HasWindowHandle, before: &HashSet<usize>) {
        let Some(parent) = parent_hwnd(window) else {
            return;
        };
        let current_pid = std::process::id();
        let created = direct_children(parent).into_iter().find(|hwnd| {
            !before.contains(hwnd)
                && child_belongs_to_pid(*hwnd as HWND, current_pid)
                && !is_cef_viewport_hwnd(*hwnd as HWND)
                && !is_host_cef_slot_hwnd(*hwnd as HWND)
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
    ///
    /// `occlusions` are floating WebView2 surfaces (parent pixels) that must stay
    /// visible above the `HostSlot` page.
    pub(crate) fn sync(
        &mut self,
        window: &dyn HasWindowHandle,
        target: CefCompositorTarget,
        occlusions: &[PixelRect],
    ) {
        let Some(parent) = parent_hwnd(window) else {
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
        self.last_async_hide
            .retain(|&raw, _| unsafe { IsWindow(raw as HWND) != 0 });

        // SAFETY: Read-only Win32 queries on the verified parent HWND.
        let parent_exposed =
            unsafe { IsWindow(parent) != 0 && IsWindowVisible(parent) != 0 && IsIconic(parent) == 0 };

        if let CefCompositorTarget::HostSlot {
            slot_hwnd,
            cutout_in_parent,
        } = target
            && parent_exposed
        {
            let target_hwnd = slot_hwnd as HWND;
            if !target_hwnd.is_null()
                && unsafe { IsWindow(target_hwnd) != 0 }
                && let Some((host_width, host_height, clamped_cutout)) =
                    compute_cutout_in_webview_client(parent, webview_hwnd, cutout_in_parent)
            {
                let spec = AppliedCutout {
                    host_width,
                    host_height,
                    cutout: clamped_cutout,
                    occlusions: occlusions
                        .iter()
                        .filter_map(|rect| {
                            compute_cutout_in_webview_client(parent, webview_hwnd, *rect)
                        })
                        .map(|(_, _, rect)| rect)
                        .collect(),
                };
                self.apply_cutout(webview_hwnd, spec);
                demote_other_cef_siblings(
                    parent,
                    webview_hwnd,
                    Some(target_hwnd),
                    hide_mode_for_target(target),
                    &mut self.hidden_by_compositor,
                    &mut self.last_async_hide,
                );
                ensure_hwnd_on_top(parent, target_hwnd);
                return;
            }
        }

        let hide_mode = if parent_exposed {
            hide_mode_for_target(target)
        } else {
            UnauthorizedCefHideMode::AllForeign
        };
        let protected_target_hwnd: Option<HWND> = None;

        let visible_cef = if parent_exposed {
            match target {
                CefCompositorTarget::None | CefCompositorTarget::HostSlot { .. } => None,
                CefCompositorTarget::SitesViewport { exclude_pid } => {
                    find_visible_sites_cef_viewport(parent, exclude_pid)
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
                &mut self.last_async_hide,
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
                &mut self.last_async_hide,
            );
            return;
        };

        let desired = AppliedCutout {
            host_width: host_w,
            host_height: host_h,
            cutout: cutout_in_host,
            occlusions: Vec::new(),
        };
        self.apply_cutout(webview_hwnd, desired);
        demote_other_cef_siblings(
            parent,
            webview_hwnd,
            Some(cef_hwnd),
            hide_mode,
            &mut self.hidden_by_compositor,
            &mut self.last_async_hide,
        );
        ensure_hwnd_on_top(parent, cef_hwnd);
    }

    fn apply_cutout(&mut self, webview_hwnd: HWND, spec: AppliedCutout) {
        if self.applied_cutout.as_ref() != Some(&spec) && apply_cutout_region(webview_hwnd, &spec) {
            self.applied_cutout = Some(spec);
        }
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
            child_belongs_to_pid(*hwnd as HWND, current_pid)
                && !is_cef_viewport_hwnd(*hwnd as HWND)
                && !is_host_cef_slot_hwnd(*hwnd as HWND)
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
fn parent_hwnd(window: &dyn HasWindowHandle) -> Option<HWND> {
    crate::host_window::win32_hwnd(window).ok()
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
fn is_host_cef_slot_hwnd(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return false;
    }
    String::from_utf16_lossy(&buf[..len as usize]) == "TrackContent.HostCefSlot"
}

#[cfg(windows)]
fn demote_other_cef_siblings(
    parent: HWND,
    webview_hwnd: HWND,
    active_cef: Option<HWND>,
    hide_mode: UnauthorizedCefHideMode,
    hidden_by_compositor: &mut HashSet<usize>,
    last_async_hide: &mut HashMap<usize, Instant>,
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
        let demote_child = hide_child
            || should_demote_sibling_above_webview(
                index,
                webview_index,
                is_target_cef,
                belongs_to_host,
                is_visible,
            );
        if hide_child {
            hidden_by_compositor.insert(raw);
        }
        if demote_child {
            let now = Instant::now();
            let elapsed = last_async_hide.get(&raw).map(|t| now.duration_since(*t));
            let throttled = !belongs_to_host
                && should_throttle_async_window_op(elapsed, ASYNC_CEF_WINDOW_OP_THROTTLE);
            if !throttled {
                if !belongs_to_host {
                    last_async_hide.insert(raw, now);
                }
                if hide_child {
                    // SAFETY: ShowWindowAsync posts SW_HIDE without blocking on the foreign CEF UI thread,
                    // preventing cross-process DirectComposition surfaces from punching through WebView2.
                    unsafe {
                        let _ = ShowWindowAsync(child, SW_HIDE);
                    }
                }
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
fn apply_cutout_region(webview_hwnd: HWND, spec: &AppliedCutout) -> bool {
    let build = || {
        let mut host = Region::rect(PixelRect {
            left: 0,
            top: 0,
            right: spec.host_width,
            bottom: spec.host_height,
        })?;
        host.subtract(&Region::visible_part(spec.cutout, &spec.occlusions)?)?;
        Some(host)
    };
    build().is_some_and(|region| region.apply_to(webview_hwnd))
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
        should_hide_unauthorized_cef_sibling, uses_async_window_pos,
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

    #[cfg(windows)]
    #[test]
    fn floating_surface_stays_opaque_inside_the_page_hole() {
        use windows_sys::Win32::Graphics::Gdi::PtInRegion;
        let rect = |left, top, right, bottom| PixelRect { left, top, right, bottom };
        let page = super::Region::visible_part(
            rect(100, 50, 500, 400),
            &[rect(100, 50, 200, 150), rect(480, 380, 600, 600)],
        )
        .expect("region");
        let mut host = super::Region::rect(rect(0, 0, 500, 400)).expect("host");
        host.subtract(&page).expect("hole");
        for (x, y, page_visible) in [
            (300, 200, true),
            (150, 100, false),
            (490, 390, false),
            (50, 200, false),
        ] {
            // SAFETY: Hit tests on live regions owned by this test.
            let hit = |region: &super::Region| unsafe { PtInRegion(region.0, x, y) } != 0;
            assert_eq!(hit(&page), page_visible, "page à {x},{y}");
            assert_eq!(hit(&host), !page_visible, "interface à {x},{y}");
        }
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
            CefCompositorTarget::HostSlot {
                slot_hwnd: 1,
                cutout_in_parent: PixelRect {
                    left: 0,
                    top: 0,
                    right: 10,
                    bottom: 10,
                },
            }
        );
    }

    #[test]
    fn unauthorized_foreign_cef_siblings_are_hidden_strictly_by_surface_mode() {
        assert_eq!(
            hide_mode_for_target(CefCompositorTarget::None),
            UnauthorizedCefHideMode::AllForeign
        );
        assert_eq!(
            hide_mode_for_target(CefCompositorTarget::HostSlot {
                slot_hwnd: 1,
                cutout_in_parent: PixelRect {
                    left: 0,
                    top: 0,
                    right: 10,
                    bottom: 10,
                },
            }),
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
    fn foreign_zorder_is_always_async() {
        assert!(uses_async_window_pos(false));
        assert!(!uses_async_window_pos(true));
    }

    #[test]
    fn async_window_op_throttle_prevents_83hz_cross_process_flood() {
        use super::{ASYNC_CEF_WINDOW_OP_THROTTLE, should_throttle_async_window_op};
        use std::time::Duration;
        assert!(!should_throttle_async_window_op(
            None,
            ASYNC_CEF_WINDOW_OP_THROTTLE
        ));
        assert!(should_throttle_async_window_op(
            Some(Duration::from_millis(12)),
            ASYNC_CEF_WINDOW_OP_THROTTLE
        ));
        assert!(!should_throttle_async_window_op(
            Some(Duration::from_millis(250)),
            ASYNC_CEF_WINDOW_OP_THROTTLE
        ));
    }

    #[test]
    fn host_slot_target_hides_all_foreign_cef_siblings() {
        assert_eq!(
            hide_mode_for_target(CefCompositorTarget::HostSlot {
                slot_hwnd: 0x1234,
                cutout_in_parent: PixelRect {
                    left: 0,
                    top: 0,
                    right: 100,
                    bottom: 100,
                },
            }),
            UnauthorizedCefHideMode::AllForeign
        );
    }
}
