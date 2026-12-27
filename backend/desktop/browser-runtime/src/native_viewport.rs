//! Clips the CEF-owned normal Chrome window inside a CEF-owned child viewport.
//! Chromium retains its native toolbar, bookmark bar, menus and bookmark model.
use crate::{
    native_metrics,
    protocol::{Bounds, DipRect, PresentationPhase},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::{
        OnceLock,
        atomic::{AtomicU32, Ordering},
    },
};
use windows::core::w;
use windows_sys::Win32::{
    Foundation::{GetLastError, HWND, LPARAM, LRESULT, RECT, SetLastError, WPARAM},
    Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DC_BRUSH, DeleteObject, FillRect, GetStockObject, HDC, RGN_DIFF,
        RDW_ERASE, RDW_INVALIDATE, RedrawWindow, SetDCBrushColor, SetWindowRgn,
    },
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{
        HiDpi::{AreDpiAwarenessContextsEqual, GetDpiForWindow, GetWindowDpiAwarenessContext},
        WindowsAndMessaging::*,
    },
};

thread_local! { static VIEWPORTS: RefCell<HashMap<usize, usize>> = RefCell::new(HashMap::new()); }
thread_local! { static MASKED: RefCell<HashSet<usize>> = RefCell::new(HashSet::new()); }
thread_local! { static OCCLUDED: RefCell<HashSet<usize>> = RefCell::new(HashSet::new()); }
static CLASS: OnceLock<Result<(), String>> = OnceLock::new();
/// `COLORREF` visible tant que Chromium n’a encore rien peint. Sans thème imposé
/// (surfaces de rendu locales), le fond n’est pas peint du tout.
static BACKGROUND: AtomicU32 = AtomicU32::new(NO_BACKGROUND);
const NO_BACKGROUND: u32 = u32::MAX;

/// Change la couleur d’attente et repeint les vues déjà créées sur ce thread.
pub fn set_background(colorref: u32) {
    if BACKGROUND.swap(colorref, Ordering::AcqRel) == colorref {
        return;
    }
    let viewports = VIEWPORTS.with(|viewports| {
        viewports.borrow().values().copied().collect::<Vec<_>>()
    });
    for viewport in viewports {
        // SAFETY: A stale handle only makes this repaint request fail.
        unsafe {
            RedrawWindow(
                viewport as HWND,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_ERASE,
            );
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_ERASEBKGND {
        let background = BACKGROUND.load(Ordering::Acquire);
        // SAFETY: Windows supplies this HWND's device context in wparam; the
        // stock DC brush is shared and must not be deleted.
        unsafe {
            let mut area = RECT::default();
            let context = wparam as HDC;
            if background != NO_BACKGROUND && GetClientRect(window, &mut area) != 0 {
                SetDCBrushColor(context, background);
                FillRect(context, &area, GetStockObject(DC_BRUSH));
            }
        }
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
    requested_phase: PresentationPhase,
) -> Result<PresentationPhase, String> {
    let result = display_inner(parent, parent_pid, chrome, bounds, requested_phase);
    if result.is_err() {
        crate::native_window_guard::suspend(chrome);
        if let Some(viewport) = window(chrome) {
            let _ = mask(viewport);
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
    requested_phase: PresentationPhase,
) -> Result<PresentationPhase, String> {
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
        // Destroy only orphaned viewport HWNDs owned by this UI thread. HWND
        // values can be reused while CEF is still alive, so a live Chrome HWND
        // whose parent no longer matches must also invalidate its old mapping.
        let orphaned = VIEWPORTS.with(|viewports| {
            let mut orphaned = Vec::new();
            viewports.borrow_mut().retain(|chrome, viewport| {
                let chrome_window = *chrome as HWND;
                let viewport_window = *viewport as HWND;
                let current = mapping_is_current(
                    IsWindow(chrome_window) != 0,
                    IsWindow(viewport_window) != 0,
                    GetParent(chrome_window) == viewport_window,
                    GetParent(viewport_window) == parent,
                    is_owned_viewport(viewport_window),
                );
                if !current {
                    orphaned.push((*chrome, *viewport));
                    false
                } else {
                    true
                }
            });
            orphaned
        });
        for (chrome, viewport) in orphaned {
            let viewport_window = viewport as HWND;
            let still_mapped = VIEWPORTS.with(|viewports| {
                viewports
                    .borrow()
                    .values()
                    .any(|mapped| *mapped == viewport)
            });
            if !still_mapped && is_owned_viewport(viewport_window) {
                ShowWindow(viewport_window, SW_HIDE);
                DestroyWindow(viewport_window);
            }
            MASKED.with(|masked| {
                masked.borrow_mut().remove(&chrome);
                masked.borrow_mut().remove(&viewport);
            });
            OCCLUDED.with(|occluded| {
                occluded.borrow_mut().remove(&chrome);
                occluded.borrow_mut().remove(&viewport);
            });
            native_metrics::invalidate(chrome as HWND);
        }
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
            // Keep the verified host mapping before any later operation can
            // fail. A retry can then finish this same attachment in place.
            VIEWPORTS.with(|viewports| {
                viewports
                    .borrow_mut()
                    .insert(chrome as usize, viewport as usize)
            });
            mask(viewport)?;
            SetWindowPos(
                chrome,
                std::ptr::null_mut(),
                0,
                0,
                (original_rect.right - original_rect.left).max(1),
                (original_rect.bottom - original_rect.top).max(1),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING | SWP_FRAMECHANGED,
            );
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
        let parent_visible = IsWindowVisible(parent) != 0 && IsIconic(parent) == 0;
        place(viewport, x, y, width.max(1), height.max(1))?;
        let insets = native_metrics::get(chrome);
        if requested_phase == PresentationPhase::Hidden {
            if let Some(insets) = insets {
                place(
                    chrome,
                    -insets.left,
                    -insets.top,
                    width.max(1) + insets.left + insets.right,
                    height.max(1) + insets.top + insets.bottom,
                )?;
            }
            // The host viewport owns clipping. An empty drawing region on
            // Chrome's own HWND can suppress its compositor after restoration.
            mask(viewport)?;
            ShowWindow(viewport, SW_HIDE);
            crate::native_window_guard::bind(
                chrome,
                viewport,
                parent,
                parent_pid,
                PresentationPhase::Hidden,
            )?;
            ShowWindow(chrome, SW_HIDE);
            return Ok(PresentationPhase::Hidden);
        }
        if !parent_visible {
            // Hide the viewport ancestor synchronously. Keeping the Chrome
            // child itself untouched avoids invalidating its compositor across
            // minimize/restore, while the hidden ancestor prevents any pixels
            // or transient window from escaping during the owner's restore.
            mask(viewport)?;
            ShowWindow(viewport, SW_HIDE);
            crate::native_window_guard::bind(
                chrome,
                viewport,
                parent,
                parent_pid,
                PresentationPhase::Hidden,
            )?;
            return Ok(PresentationPhase::Hidden);
        }

        if let Some(insets) = insets.filter(|_| requested_phase == PresentationPhase::Visible) {
            apply_occlusion(
                viewport,
                width.max(1),
                height.max(1),
                bounds
                    .occlusion
                    .and_then(|rect| rect.clipped_to(bounds.width, bounds.height)),
                dpi,
            )?;
            crate::native_window_guard::bind(
                chrome,
                viewport,
                parent,
                parent_pid,
                PresentationPhase::Visible,
            )?;
            if IsWindowVisible(chrome) == 0 {
                ShowWindow(chrome, SW_SHOWNOACTIVATE);
            }
            // Place Chrome after ensuring it is visible inside the (still
            // possibly hidden) viewport so Chromium's initial show cannot
            // revert it to its creation bounds.
            place(
                chrome,
                -insets.left,
                -insets.top,
                width.max(1) + insets.left + insets.right,
                height.max(1) + insets.top + insets.bottom,
            )?;
            if IsWindowVisible(viewport) == 0 {
                ShowWindow(viewport, SW_SHOWNOACTIVATE);
            }
            crate::native_window_guard::resume_transients(chrome);
            return Ok(PresentationPhase::Visible);
        }

        // Keep the entire native tree hidden while CEF loads and the real
        // Chrome metrics are measured. The egui owner draws its own loader.
        mask(viewport)?;
        crate::native_window_guard::bind(
            chrome,
            viewport,
            parent,
            parent_pid,
            PresentationPhase::Preparing,
        )?;
        ShowWindow(viewport, SW_HIDE);
        // Hide Chrome's own WS_VISIBLE state as well. A hidden viewport
        // ancestor prevents pixels from reaching the Desktop, but the child
        // HWND can still report visible while Chromium is loading. The guard
        // keeps later Chrome show requests blocked until the Visible phase.
        ShowWindow(chrome, SW_HIDE);
        let _ = native_metrics::get(chrome);
        if requested_phase == PresentationPhase::Visible && native_metrics::timed_out(chrome) {
            return Err("Les dimensions des commandes natives CEF n’ont pas été mesurées dans les 10 secondes; la surface reste masquée.".into());
        }
        Ok(PresentationPhase::Preparing)
    }
}

fn mapping_is_current(
    chrome_is_window: bool,
    viewport_is_window: bool,
    chrome_parent_matches: bool,
    viewport_parent_matches: bool,
    viewport_class_matches: bool,
) -> bool {
    chrome_is_window
        && viewport_is_window
        && chrome_parent_matches
        && viewport_parent_matches
        && viewport_class_matches
}

fn is_owned_viewport(viewport: HWND) -> bool {
    // SAFETY: HWND class and owner queries are read-only and tolerate stale handles.
    unsafe {
        if IsWindow(viewport) == 0 {
            return false;
        }
        let mut pid = 0;
        let thread_id = GetWindowThreadProcessId(viewport, &mut pid);
        if thread_id == 0 || pid != std::process::id() || thread_id != GetCurrentThreadId() {
            return false;
        }
        let mut class_name = [0u16; 64];
        let length = GetClassNameW(viewport, class_name.as_mut_ptr(), class_name.len() as i32);
        length > 0
            && String::from_utf16_lossy(&class_name[..length as usize])
                == "TrackContent.CefNativeViewport"
    }
}

fn mask(chrome: HWND) -> Result<(), String> {
    if MASKED.with(|masked| masked.borrow().contains(&(chrome as usize))) {
        return Ok(());
    }
    // SAFETY: SetWindowRgn takes ownership of a successfully assigned HRGN.
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        if region.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        if SetWindowRgn(chrome, region, 1) == 0 {
            DeleteObject(region as _);
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    MASKED.with(|masked| {
        masked.borrow_mut().insert(chrome as usize);
    });
    OCCLUDED.with(|occluded| {
        occluded.borrow_mut().remove(&(chrome as usize));
    });
    Ok(())
}

fn clear_mask(chrome: HWND) -> Result<(), String> {
    let has_region = MASKED.with(|masked| masked.borrow().contains(&(chrome as usize)))
        || OCCLUDED.with(|occluded| occluded.borrow().contains(&(chrome as usize)));
    if !has_region {
        return Ok(());
    }
    // SAFETY: A null region restores the HWND's default drawing region.
    unsafe {
        if SetWindowRgn(chrome, std::ptr::null_mut(), 1) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    MASKED.with(|masked| {
        masked.borrow_mut().remove(&(chrome as usize));
    });
    OCCLUDED.with(|occluded| {
        occluded.borrow_mut().remove(&(chrome as usize));
    });
    Ok(())
}

fn apply_occlusion(
    viewport: HWND,
    width: i32,
    height: i32,
    occlusion: Option<DipRect>,
    dpi: u32,
) -> Result<(), String> {
    let Some(occlusion) = occlusion else {
        return clear_mask(viewport);
    };
    let to_pixels = |value: i32| (value as f64 * dpi as f64 / 96.0).round() as i32;
    let left = to_pixels(occlusion.x).clamp(0, width);
    let top = to_pixels(occlusion.y).clamp(0, height);
    let right = to_pixels(occlusion.x.saturating_add(occlusion.width)).clamp(left, width);
    let bottom = to_pixels(occlusion.y.saturating_add(occlusion.height)).clamp(top, height);
    if right <= left || bottom <= top {
        return clear_mask(viewport);
    }
    // SAFETY: This procedure and its child viewport run on CEF's UI thread.
    // `SetWindowRgn` takes ownership of the final region on success; temporary
    // regions are always released locally.
    unsafe {
        let region = CreateRectRgn(0, 0, width, height);
        if region.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let exclusion = CreateRectRgn(left, top, right, bottom);
        if exclusion.is_null() {
            DeleteObject(region as _);
            return Err(std::io::Error::last_os_error().to_string());
        }
        let combine = CombineRgn(region, region, exclusion, RGN_DIFF);
        DeleteObject(exclusion as _);
        if combine == 0 {
            DeleteObject(region as _);
            return Err(std::io::Error::last_os_error().to_string());
        }
        if SetWindowRgn(viewport, region, 1) == 0 {
            DeleteObject(region as _);
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    MASKED.with(|masked| {
        masked.borrow_mut().remove(&(viewport as usize));
    });
    OCCLUDED.with(|occluded| {
        occluded.borrow_mut().insert(viewport as usize);
    });
    Ok(())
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
        if (point.x != x
            || point.y != y
            || rect.right - rect.left != width
            || rect.bottom - rect.top != height)
            && SetWindowPos(
                window,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            ) == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::mapping_is_current;

    #[test]
    fn viewport_mapping_is_discarded_after_hwnd_reuse_or_reparenting() {
        assert!(mapping_is_current(true, true, true, true, true));
        assert!(!mapping_is_current(false, true, false, false, true));
        assert!(!mapping_is_current(true, false, false, false, false));
        assert!(!mapping_is_current(true, true, false, true, true));
        assert!(!mapping_is_current(true, true, true, false, true));
        assert!(!mapping_is_current(true, true, true, true, false));
    }
}
