//! Native Win32 window drag initiation for frameless UI v2 WebView2 windows.
//!
//! When the user drags the custom titlebar inside the WebView2 child surface
//! (`msedgewebview2.exe`), mouse capture belongs to the child browser thread.
//! Calling `egui::ViewportCommand::StartDrag` alone cannot release cross-thread
//! capture and fails silently on maximized frameless windows. This module
//! cancels capture on both the foreground thread and the WebView2 child window
//! directly under the cursor, unmaximizes proportionally under the cursor if
//! needed (DPI-safe), and posts `WM_NCLBUTTONDOWN(HTCAPTION)` to the top-level
//! `eframe` HWND.

#[cfg(windows)]
use eframe::Frame;
#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[cfg(windows)]
type Hwnd = *mut c_void;

#[cfg(windows)]
const WM_CANCELMODE: u32 = 0x001F;
#[cfg(windows)]
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
#[cfg(windows)]
const HTCAPTION: usize = 2;
#[cfg(windows)]
const SMTO_ABORTIFHUNG: u32 = 0x0002;
#[cfg(windows)]
const CANCEL_CAPTURE_TIMEOUT_MS: u32 = 35;
#[cfg(windows)]
const VK_LBUTTON: i32 = 0x01;
#[cfg(windows)]
const VK_RBUTTON: i32 = 0x02;
#[cfg(windows)]
const SM_SWAPBUTTON: i32 = 23;
#[cfg(windows)]
const SW_RESTORE: i32 = 9;
#[cfg(windows)]
const SWP_NOSIZE: u32 = 0x0001;
#[cfg(windows)]
const SWP_NOZORDER: u32 = 0x0004;
#[cfg(windows)]
const SWP_NOACTIVATE: u32 = 0x0010;

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[cfg(windows)]
#[repr(C)]
struct GuiThreadInfo {
    cb_size: u32,
    flags: u32,
    hwnd_active: Hwnd,
    hwnd_focus: Hwnd,
    hwnd_capture: Hwnd,
    hwnd_menu_owner: Hwnd,
    hwnd_move_size: Hwnd,
    hwnd_caret: Hwnd,
    rc_caret: Rect,
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn AttachThreadInput(id_attach: u32, id_attach_to: u32, attach: i32) -> i32;
    fn GetAsyncKeyState(vkey: i32) -> i16;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn GetGUIThreadInfo(id_thread: u32, lpgui: *mut GuiThreadInfo) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn GetWindowThreadProcessId(hwnd: Hwnd, process_id: *mut u32) -> u32;
    fn IsZoomed(hwnd: Hwnd) -> i32;
    fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> i32;
    fn ReleaseCapture() -> i32;
    fn SendMessageTimeoutW(
        hwnd: Hwnd,
        msg: u32,
        wparam: usize,
        lparam: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    fn SetWindowPos(
        hwnd: Hwnd,
        insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd_show: i32) -> i32;
    fn WindowFromPoint(point: Point) -> Hwnd;
}

/// Packs signed screen coordinates into a Win32 `LPARAM` (`MAKELPARAM(x, y)`),
/// preserving negative coordinates on secondary monitors.
pub(crate) fn pack_screen_lparam(x: i32, y: i32) -> isize {
    let low = (x as i16 as u16) as usize;
    let high = ((y as i16 as u16) as usize) << 16;
    (high | low) as isize
}

/// Computes a DPI-safe vertical drag anchor inside the restored titlebar from the
/// cursor's offset relative to the maximized window top edge.
pub(crate) fn compute_titlebar_anchor_y(cursor_y: i32, maximized_top: i32) -> i32 {
    (cursor_y - maximized_top).clamp(8, 56)
}

/// Computes the top-left origin of a restored window so the titlebar stays anchored
/// proportionally under the cursor when dragging out of a maximized state.
pub(crate) fn compute_restored_drag_origin(
    cursor_x: i32,
    cursor_y: i32,
    maximized_left: i32,
    maximized_width: i32,
    restored_width: i32,
    titlebar_anchor_y: i32,
) -> (i32, i32) {
    let safe_max_w = maximized_width.max(1) as f64;
    let ratio = ((cursor_x - maximized_left) as f64 / safe_max_w).clamp(0.1, 0.9);
    let offset_x = (restored_width.max(1) as f64 * ratio).round() as i32;
    (cursor_x - offset_x, cursor_y - titlebar_anchor_y)
}

#[cfg(windows)]
pub(crate) fn start_native_drag(frame: &Frame) {
    let Some(hwnd) = parent_hwnd(frame) else {
        return;
    };

    // SAFETY: Win32 user32 calls on the verified top-level HWND on the UI thread.
    unsafe {
        let primary_vk = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
            VK_RBUTTON
        } else {
            VK_LBUTTON
        };
        if (GetAsyncKeyState(primary_vk) as u16 & 0x8000) == 0 {
            return;
        }

        let mut cursor = Point::default();
        if GetCursorPos(&mut cursor) == 0 {
            return;
        }

        release_cross_thread_capture(hwnd, cursor);

        if IsZoomed(hwnd) != 0 {
            restore_maximized_under_cursor(hwnd, cursor);
        }

        let lparam = pack_screen_lparam(cursor.x, cursor.y);
        let _ = PostMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, lparam);
    }
}

#[cfg(windows)]
unsafe fn release_thread_capture(our_tid: u32, target_tid: u32) {
    let mut info = GuiThreadInfo {
        cb_size: std::mem::size_of::<GuiThreadInfo>() as u32,
        flags: 0,
        hwnd_active: std::ptr::null_mut(),
        hwnd_focus: std::ptr::null_mut(),
        hwnd_capture: std::ptr::null_mut(),
        hwnd_menu_owner: std::ptr::null_mut(),
        hwnd_move_size: std::ptr::null_mut(),
        hwnd_caret: std::ptr::null_mut(),
        rc_caret: Rect::default(),
    };

    // SAFETY: Caller guarantees UI thread execution and valid `our_tid`.
    unsafe {
        if GetGUIThreadInfo(target_tid, &mut info) != 0 && !info.hwnd_capture.is_null() {
            let mut result: usize = 0;
            let _ = SendMessageTimeoutW(
                info.hwnd_capture,
                WM_CANCELMODE,
                0,
                0,
                SMTO_ABORTIFHUNG,
                CANCEL_CAPTURE_TIMEOUT_MS,
                &mut result,
            );
            let capture_tid = GetWindowThreadProcessId(info.hwnd_capture, std::ptr::null_mut());
            if our_tid != 0 && capture_tid != 0 && our_tid != capture_tid {
                let attached = AttachThreadInput(our_tid, capture_tid, 1) != 0;
                let _ = ReleaseCapture();
                if attached {
                    let _ = AttachThreadInput(our_tid, capture_tid, 0);
                }
            }
        }
    }
}

#[cfg(windows)]
unsafe fn release_cross_thread_capture(parent_hwnd: Hwnd, cursor: Point) {
    // SAFETY: Caller guarantees UI thread execution and valid `parent_hwnd`.
    unsafe {
        let our_tid = GetWindowThreadProcessId(parent_hwnd, std::ptr::null_mut());

        // 1. Release capture on the foreground GUI thread (if any).
        release_thread_capture(our_tid, 0);

        // 2. Also inspect the child window directly under the cursor (typically
        // `Chrome_RenderWidgetHostHWND` in `msedgewebview2.exe`), whose thread can
        // hold mouse capture separately from our top-level `eframe` UI thread.
        let cursor_hwnd = WindowFromPoint(cursor);
        if !cursor_hwnd.is_null() {
            let cursor_tid = GetWindowThreadProcessId(cursor_hwnd, std::ptr::null_mut());
            if cursor_tid != 0 {
                release_thread_capture(our_tid, cursor_tid);
            }
            if cursor_hwnd != parent_hwnd {
                let mut result: usize = 0;
                let _ = SendMessageTimeoutW(
                    cursor_hwnd,
                    WM_CANCELMODE,
                    0,
                    0,
                    SMTO_ABORTIFHUNG,
                    CANCEL_CAPTURE_TIMEOUT_MS,
                    &mut result,
                );
            }
        }

        let _ = ReleaseCapture();
    }
}

#[cfg(windows)]
unsafe fn restore_maximized_under_cursor(hwnd: Hwnd, cursor: Point) {
    let mut max_rect = Rect::default();
    let mut restored_rect = Rect::default();

    // SAFETY: Caller guarantees valid top-level HWND.
    unsafe {
        let had_max = GetWindowRect(hwnd, &mut max_rect) != 0;
        let _ = ShowWindow(hwnd, SW_RESTORE);
        if had_max && GetWindowRect(hwnd, &mut restored_rect) != 0 {
            let anchor_y = compute_titlebar_anchor_y(cursor.y, max_rect.top);
            let (new_x, new_y) = compute_restored_drag_origin(
                cursor.x,
                cursor.y,
                max_rect.left,
                max_rect.right - max_rect.left,
                restored_rect.right - restored_rect.left,
                anchor_y,
            );
            let _ = SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                new_x,
                new_y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(windows)]
fn parent_hwnd(frame: &Frame) -> Option<Hwnd> {
    let handle = frame.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as Hwnd),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{compute_restored_drag_origin, compute_titlebar_anchor_y, pack_screen_lparam};

    #[test]
    fn pack_screen_lparam_preserves_negative_monitor_coordinates() {
        let packed = pack_screen_lparam(-320, 40) as u32;
        let low = (packed & 0xFFFF) as u16 as i16;
        let high = ((packed >> 16) & 0xFFFF) as u16 as i16;
        assert_eq!(low, -320);
        assert_eq!(high, 40);
    }

    #[test]
    fn compute_restored_drag_origin_keeps_cursor_proportional() {
        let (x, y) = compute_restored_drag_origin(960, 20, 0, 1920, 1360, 19);
        assert_eq!(x, 280);
        assert_eq!(y, 1);
    }

    #[test]
    fn compute_titlebar_anchor_y_clamps_for_any_dpi() {
        assert_eq!(compute_titlebar_anchor_y(2, 0), 8);
        assert_eq!(compute_titlebar_anchor_y(24, 0), 24);
        assert_eq!(compute_titlebar_anchor_y(36, -8), 44);
        assert_eq!(compute_titlebar_anchor_y(120, 0), 56);
    }
}
