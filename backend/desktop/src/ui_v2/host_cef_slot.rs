//! Conteneur Win32 léger appartenant au thread UI hôte (`tao`) pour isoler
//! et masquer/afficher le Navigateur CEF intégré de manière 100 % synchrone (< 0,1 ms).

#[cfg(windows)]
use std::num::NonZeroIsize;
#[cfg(windows)]
use std::sync::{
    OnceLock,
    atomic::{AtomicU32, Ordering},
};

#[cfg(windows)]
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{
    DC_BRUSH, FillRect, GetStockObject, HDC, HRGN, RDW_ERASE, RDW_INVALIDATE, RedrawWindow,
    SetDCBrushColor,
};
#[cfg(windows)]
use wry::raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};

#[cfg(windows)]
use super::cef_compositor::{PixelRect, apply_visible_region};

#[cfg(windows)]
const HOST_CEF_SLOT_CLASS: &str = "TrackContent.HostCefSlot";

#[cfg(windows)]
const WS_CHILD: u32 = 0x4000_0000;
#[cfg(windows)]
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
#[cfg(windows)]
const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
#[cfg(windows)]
const SW_HIDE: i32 = 0;
#[cfg(windows)]
const SW_SHOWNOACTIVATE: i32 = 4;
#[cfg(windows)]
const SWP_NOSIZE: u32 = 0x0001;
#[cfg(windows)]
const SWP_NOMOVE: u32 = 0x0002;
#[cfg(windows)]
const SWP_NOZORDER: u32 = 0x0004;
#[cfg(windows)]
const SWP_NOACTIVATE: u32 = 0x0010;
#[cfg(windows)]
const SWP_NOOWNERZORDER: u32 = 0x0200;
#[cfg(windows)]
const WM_ERASEBKGND: u32 = 0x0014;
#[cfg(windows)]
const HWND_TOP: HWND = std::ptr::null_mut();
#[cfg(windows)]
const HWND_BOTTOM: HWND = 1isize as HWND;

#[cfg(windows)]
fn was_masked(last_clip: Option<PixelRect>) -> bool {
    last_clip.is_none_or(|clip| !clip.is_non_empty())
}

#[cfg(windows)]
fn should_apply_mask_behind_webview(already_masked: bool, window_visible: bool) -> bool {
    !already_masked || !window_visible
}

#[cfg(windows)]
#[repr(C)]
struct WndClassW {
    style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: *mut core::ffi::c_void,
    h_icon: *mut core::ffi::c_void,
    h_cursor: *mut core::ffi::c_void,
    hbr_background: *mut core::ffi::c_void,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(lp_wnd_class: *const WndClassW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: HWND,
        h_menu: *mut core::ffi::c_void,
        h_instance: *mut core::ffi::c_void,
        lp_param: *const core::ffi::c_void,
    ) -> HWND;
    fn DefWindowProcW(h_wnd: HWND, msg: u32, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
    fn DestroyWindow(h_wnd: HWND) -> i32;
    fn IsWindow(h_wnd: HWND) -> i32;
    fn IsWindowVisible(h_wnd: HWND) -> i32;
    fn IsIconic(h_wnd: HWND) -> i32;
    fn ShowWindow(h_wnd: HWND, n_cmd_show: i32) -> i32;
    fn SetWindowPos(
        h_wnd: HWND,
        h_wnd_insert_after: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
    fn SetWindowRgn(h_wnd: HWND, h_rgn: HRGN, b_redraw: i32) -> i32;
    fn GetClientRect(h_wnd: HWND, lp_rect: *mut RECT) -> i32;
}

#[cfg(windows)]
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> HRGN;
    fn DeleteObject(h_obj: HRGN) -> i32;
}

/// `COLORREF` du Shell, visible là où CEF n’a encore rien peint.
#[cfg(windows)]
static BACKGROUND: AtomicU32 =
    AtomicU32::new(super::appearance::NativeTheme::Dark.colorref());

#[cfg(windows)]
unsafe extern "system" fn host_cef_slot_wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        // SAFETY: Windows passes this HWND's device context in `w_param`; the
        // stock DC brush is shared and is never deleted.
        unsafe {
            let mut area = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let context = w_param as HDC;
            if GetClientRect(hwnd, &mut area) != 0 {
                SetDCBrushColor(context, BACKGROUND.load(Ordering::Acquire));
                FillRect(context, &area, GetStockObject(DC_BRUSH));
            }
        }
        return 1;
    }
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn ensure_slot_class_registered() {
    static REGISTERED: OnceLock<()> = OnceLock::new();
    REGISTERED.get_or_init(|| {
        let class_name = to_wide_null(HOST_CEF_SLOT_CLASS);
        let wc = WndClassW {
            style: 0,
            lpfn_wnd_proc: Some(host_cef_slot_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: std::ptr::null_mut(),
            h_icon: std::ptr::null_mut(),
            h_cursor: std::ptr::null_mut(),
            hbr_background: std::ptr::null_mut(),
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: class_name.as_ptr(),
        };
        unsafe {
            let _ = RegisterClassW(&wc);
        }
    });
}

#[cfg(windows)]
fn extract_parent_hwnd(parent: &dyn HasWindowHandle) -> Option<HWND> {
    let handle = parent.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as HWND),
        _ => None,
    }
}

#[cfg(windows)]
pub(crate) fn parent_is_exposed(parent: &dyn HasWindowHandle) -> bool {
    let Some(hwnd) = extract_parent_hwnd(parent) else {
        return false;
    };
    // SAFETY: Read-only visibility/minimized state queries on the host HWND.
    unsafe { IsWindow(hwnd) != 0 && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 }
}

#[cfg(windows)]
#[derive(Clone, Copy)]
pub(crate) struct HostSlotWindowHandle(pub(crate) usize);

#[cfg(windows)]
impl HasWindowHandle for HostSlotWindowHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let nz = NonZeroIsize::new(self.0 as isize).ok_or(HandleError::Unavailable)?;
        let handle = Win32WindowHandle::new(nz);
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

#[cfg(windows)]
pub(crate) fn handle_or_parent<'a>(
    slot: &'a Option<HostSlotWindowHandle>,
    parent: &'a dyn HasWindowHandle,
) -> &'a dyn HasWindowHandle {
    slot.as_ref()
        .map(|handle| handle as &dyn HasWindowHandle)
        .unwrap_or(parent)
}

#[cfg(windows)]
#[derive(Default)]
pub(crate) struct HostCefSlot {
    hwnd: usize,
    visible: bool,
    masked_behind_webview: bool,
    last_client_size: (i32, i32),
    last_clip: Option<PixelRect>,
    last_occlusions: Vec<PixelRect>,
}

#[cfg(windows)]
impl HostCefSlot {
    pub(crate) fn is_created(&self) -> bool {
        self.hwnd != 0
    }

    pub(crate) fn ensure_created(&mut self, parent: &dyn HasWindowHandle) -> Option<usize> {
        if self.hwnd != 0 {
            let hwnd = self.hwnd as HWND;
            if unsafe { IsWindow(hwnd) } != 0 {
                return Some(self.hwnd);
            }
            self.hwnd = 0;
            self.visible = false;
            self.masked_behind_webview = false;
            self.last_client_size = (0, 0);
            self.last_clip = None;
        }

        let parent_hwnd = extract_parent_hwnd(parent)?;
        ensure_slot_class_registered();

        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            let _ = GetClientRect(parent_hwnd, &mut rect);
        }
        let w = (rect.right - rect.left).max(1);
        let h = (rect.bottom - rect.top).max(1);

        let class_name = to_wide_null(HOST_CEF_SLOT_CLASS);
        let empty = [0u16; 1];
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                empty.as_ptr(),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                w,
                h,
                parent_hwnd,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return None;
        }

        self.hwnd = hwnd as usize;
        self.visible = false;
        self.masked_behind_webview = false;
        self.last_client_size = (w, h);
        self.last_clip = None;
        Some(self.hwnd)
    }

    /// Change la couleur d’attente et repeint un cadre déjà affiché.
    pub(crate) fn set_background(&self, colorref: u32) {
        if BACKGROUND.swap(colorref, Ordering::AcqRel) == colorref || self.hwnd == 0 {
            return;
        }
        // SAFETY: A stale handle only makes this repaint request fail.
        unsafe {
            RedrawWindow(
                self.hwnd as HWND,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ERASE,
            );
        }
    }

    pub(crate) fn window_handle(&self) -> Option<HostSlotWindowHandle> {
        if self.hwnd == 0 {
            None
        } else {
            Some(HostSlotWindowHandle(self.hwnd))
        }
    }

    pub(crate) fn sync_host_client_size(&mut self, parent: &dyn HasWindowHandle) {
        if self.hwnd == 0 {
            return;
        }
        let Some(parent_hwnd) = extract_parent_hwnd(parent) else {
            return;
        };
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetClientRect(parent_hwnd, &mut rect) } == 0 {
            return;
        }
        let w = (rect.right - rect.left).max(1);
        let h = (rect.bottom - rect.top).max(1);
        if self.last_client_size == (w, h) {
            return;
        }
        unsafe {
            let _ = SetWindowPos(
                self.hwnd as HWND,
                std::ptr::null_mut(),
                0,
                0,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.last_client_size = (w, h);
    }

    pub(crate) fn hide_sync(&mut self) {
        if self.hwnd == 0 {
            self.visible = false;
            self.masked_behind_webview = false;
            return;
        }
        let hwnd = self.hwnd as HWND;
        if self.visible || unsafe { IsWindowVisible(hwnd) } != 0 {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        self.visible = false;
        self.masked_behind_webview = false;
    }

    /// Keeps the slot WS_VISIBLE so CEF's `IsWindowVisible(parent)` stays true
    /// during `Preparing` or transient UI menus, while clipping its surface to
    /// an empty 0x0 region behind WebView2. Memoized to avoid redundant Win32
    /// `SetWindowPos(..., HWND_BOTTOM)` calls on steady ticks.
    pub(crate) fn mask_behind_webview_sync(&mut self) {
        if self.hwnd == 0 {
            return;
        }
        let hwnd = self.hwnd as HWND;
        let empty_clip = PixelRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if self.last_clip != Some(empty_clip) {
            let rgn = unsafe { CreateRectRgn(0, 0, 0, 0) };
            if !rgn.is_null() {
                // SAFETY: SetWindowRgn takes ownership of `rgn` only on success.
                if unsafe { SetWindowRgn(hwnd, rgn, 1) } != 0 {
                    self.last_clip = Some(empty_clip);
                } else {
                    unsafe {
                        let _ = DeleteObject(rgn);
                    }
                }
            }
        }
        let window_visible = unsafe { IsWindowVisible(hwnd) != 0 };
        if should_apply_mask_behind_webview(self.masked_behind_webview, window_visible) {
            unsafe {
                if !window_visible {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
            self.masked_behind_webview = true;
        }
        self.visible = true;
    }

    /// Shows the slot inside `clip`, minus the floating WebView2 `occlusions`.
    pub(crate) fn show_clipped_sync(&mut self, clip: PixelRect, occlusions: &[PixelRect]) {
        if self.hwnd == 0 {
            return;
        }
        let hwnd = self.hwnd as HWND;
        let was_masked = was_masked(self.last_clip);
        if (self.last_clip != Some(clip) || self.last_occlusions != occlusions)
            && apply_visible_region(hwnd, clip, occlusions)
        {
            self.last_clip = Some(clip);
            self.last_occlusions = occlusions.to_vec();
        }
        let was_visible = self.visible && unsafe { IsWindowVisible(hwnd) } != 0;
        if !was_visible || was_masked {
            unsafe {
                if !was_visible {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                }
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
        }
        self.masked_behind_webview = false;
        self.visible = true;
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::{should_apply_mask_behind_webview, was_masked};
    use crate::ui_v2::cef_compositor::PixelRect;

    #[test]
    fn empty_or_unset_clip_requires_topmost_restore() {
        assert!(was_masked(None));
        assert!(was_masked(Some(PixelRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        })));
        assert!(!was_masked(Some(PixelRect {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        })));
    }

    #[test]
    fn mask_behind_webview_is_memoized_when_already_masked_and_visible() {
        assert!(should_apply_mask_behind_webview(false, false));
        assert!(should_apply_mask_behind_webview(false, true));
        assert!(should_apply_mask_behind_webview(true, false));
        assert!(!should_apply_mask_behind_webview(true, true));
    }
}

#[cfg(windows)]
impl Drop for HostCefSlot {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            let hwnd = self.hwnd as HWND;
            if unsafe { IsWindow(hwnd) } != 0 {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            self.hwnd = 0;
        }
    }
}

#[cfg(not(windows))]
#[derive(Default)]
pub(crate) struct HostCefSlot;
