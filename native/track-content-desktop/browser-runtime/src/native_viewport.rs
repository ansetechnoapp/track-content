//! Clips the CEF-owned normal Chrome window inside a CEF-owned child viewport.
//! Chromium retains its native toolbar, bookmark bar, menus and bookmark model.
use crate::{native_metrics, protocol::Bounds};
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};
use windows::core::w;
use windows_sys::Win32::{
    Foundation::{GetLastError, HWND, LPARAM, LRESULT, SetLastError, WPARAM},
    Graphics::Gdi::SetWindowRgn,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{AreDpiAwarenessContextsEqual, GetDpiForWindow, GetWindowDpiAwarenessContext},
        WindowsAndMessaging::*,
    },
};

thread_local! { static VIEWPORTS: RefCell<HashMap<usize, usize>> = RefCell::new(HashMap::new()); }
static CLASS: OnceLock<Result<(), String>> = OnceLock::new();
unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_ERASEBKGND {
        return 1;
    }
    // SAFETY: All unhandled messages use the standard child-window procedure.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

pub fn window(chrome: HWND) -> Option<HWND> {
    VIEWPORTS.with(|viewports| {
        viewports
            .borrow()
            .get(&(chrome as usize))
            .copied()
            .map(|window| window as HWND)
    })
}

pub fn display(
    parent: HWND,
    parent_pid: u32,
    chrome: HWND,
    bounds: Bounds,
    visible: bool,
) -> Result<HWND, String> {
    let result = display_inner(parent, parent_pid, chrome, bounds, visible);
    if result.is_err() {
        crate::native_window_guard::suspend(chrome);
        if let Some(viewport) = window(chrome) {
            // SAFETY: This is the CEF-owned viewport, on its owning UI thread.
            unsafe {
                ShowWindow(viewport, SW_HIDE);
            }
        }
    }
    result
}

fn display_inner(
    parent: HWND,
    parent_pid: u32,
    chrome: HWND,
    bounds: Bounds,
    visible: bool,
) -> Result<HWND, String> {
    // SAFETY: Only windows created by this component are mutated. The supplied
    // host's process identity and both DPI contexts are checked before attachment.
    unsafe {
        let mut actual_parent_pid = 0;
        let mut chrome_pid = 0;
        if IsWindow(parent) == 0
            || IsWindow(chrome) == 0
            || GetWindowThreadProcessId(parent, &mut actual_parent_pid) == 0
            || actual_parent_pid != parent_pid
            || GetWindowThreadProcessId(chrome, &mut chrome_pid) == 0
            || chrome_pid != std::process::id()
        {
            return Err("La fenêtre native CEF ou son hôte n’est plus disponible.".into());
        }
        CLASS
            .get_or_init(|| {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(window_proc),
                    hInstance: GetModuleHandleW(std::ptr::null()),
                    lpszClassName: w!("TrackContent.CefNativeViewport").as_ptr(),
                    ..Default::default()
                };
                if RegisterClassW(&class) == 0 {
                    Err(std::io::Error::last_os_error().to_string())
                } else {
                    Ok(())
                }
            })
            .clone()?;
        // Destroy only orphaned viewport HWNDs owned by this UI thread.
        VIEWPORTS.with(|viewports| {
            viewports.borrow_mut().retain(|chrome, viewport| {
                if IsWindow(*chrome as HWND) == 0 {
                    DestroyWindow(*viewport as HWND);
                    false
                } else {
                    true
                }
            })
        });
        let viewport = if let Some(viewport) = window(chrome) {
            viewport
        } else {
            if AreDpiAwarenessContextsEqual(
                GetWindowDpiAwarenessContext(parent),
                GetWindowDpiAwarenessContext(chrome),
            ) == 0
            {
                return Err("Les contextes DPI du logiciel et de CEF diffèrent.".into());
            }
            let viewport = CreateWindowExW(
                0,
                w!("TrackContent.CefNativeViewport").as_ptr(),
                w!("").as_ptr(),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                1,
                1,
                parent,
                std::ptr::null_mut(),
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            );
            if viewport.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let original = GetWindowLongPtrW(chrome, GWL_STYLE);
            let mut original_rect = windows_sys::Win32::Foundation::RECT::default();
            GetWindowRect(chrome, &mut original_rect);
            let style = (original as u32
                & !(WS_VISIBLE
                    | WS_POPUP
                    | WS_CAPTION
                    | WS_THICKFRAME
                    | WS_SYSMENU
                    | WS_MINIMIZEBOX
                    | WS_MAXIMIZEBOX))
                | WS_CHILD
                | WS_CLIPSIBLINGS;
            SetLastError(0);
            if SetWindowLongPtrW(chrome, GWL_STYLE, style as isize) == 0 && GetLastError() != 0 {
                DestroyWindow(viewport);
                return Err(std::io::Error::last_os_error().to_string());
            }
            SetLastError(0);
            let previous = SetParent(chrome, viewport);
            if previous.is_null() && GetLastError() != 0 {
                let error = std::io::Error::last_os_error().to_string();
                SetWindowLongPtrW(chrome, GWL_STYLE, original);
                DestroyWindow(viewport);
                return Err(error);
            }
            SetWindowRgn(chrome, std::ptr::null_mut(), 1);
            SetWindowPos(
                chrome,
                std::ptr::null_mut(),
                0,
                0,
                (original_rect.right - original_rect.left).max(1),
                (original_rect.bottom - original_rect.top).max(1),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_FRAMECHANGED,
            );
            VIEWPORTS.with(|viewports| {
                viewports
                    .borrow_mut()
                    .insert(chrome as usize, viewport as usize)
            });
            native_metrics::invalidate(chrome);
            viewport
        };
        if GetParent(viewport) != parent || GetParent(chrome) != viewport {
            return Err("L’hébergement natif CEF a changé de parent.".into());
        }
        let dpi = GetDpiForWindow(parent);
        if dpi == 0 {
            return Err("Échelle de la vue native CEF indisponible.".into());
        }
        let [x, y, width, height] = [bounds.x, bounds.y, bounds.width, bounds.height]
            .map(|value| (value as f64 * dpi as f64 / 96.0).round() as i32);
        let visible = visible && IsWindowVisible(parent) != 0 && IsIconic(parent) == 0;
        place(viewport, x, y, width.max(1), height.max(1))?;
        crate::native_window_guard::bind(chrome, viewport, parent, parent_pid, visible)?;
        // Chrome's creation style is hidden. It may become visible only as a
        // verified child, after the viewport has received its current bounds.
        let chrome_visible = GetWindowLongPtrW(chrome, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        if chrome_visible != visible {
            ShowWindow(chrome, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        if (IsWindowVisible(viewport) != 0) != visible {
            ShowWindow(viewport, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        if let Some(insets) = native_metrics::get(chrome) {
            place(
                chrome,
                -insets.left,
                -insets.top,
                width.max(1) + insets.left + insets.right,
                height.max(1) + insets.top + insets.bottom,
            )?;
            if (IsWindowVisible(viewport) != 0) != visible {
                ShowWindow(viewport, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        } else if native_metrics::timed_out(chrome) {
            return Err("Les dimensions des commandes natives CEF sont indisponibles via l’accessibilité Windows.".into());
        }
        if visible {
            crate::native_window_guard::resume_transients(chrome);
        }
        Ok(viewport)
    }
}

unsafe fn place(window: HWND, x: i32, y: i32, width: i32, height: i32) -> Result<(), String> {
    // SAFETY: Called only for this thread's validated viewport and Chrome HWND.
    unsafe {
        let mut rect = windows_sys::Win32::Foundation::RECT::default();
        if GetWindowRect(window, &mut rect) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut point = windows_sys::Win32::Foundation::POINT {
            x: rect.left,
            y: rect.top,
        };
        windows_sys::Win32::Graphics::Gdi::ScreenToClient(GetParent(window), &mut point);
        if point.x != x
            || point.y != y
            || rect.right - rect.left != width
            || rect.bottom - rect.top != height
        {
            if SetWindowPos(
                window,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
            ) == 0
            {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
    }
    Ok(())
}
