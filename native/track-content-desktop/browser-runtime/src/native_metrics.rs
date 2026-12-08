//! Read Chromium's real toolbar geometry on a separate COM thread.
//! No bookmark controls, labels or data are reconstructed here.
use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, OnceLock, mpsc},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::HWND,
    System::{
        Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        Variant::VARIANT,
    },
    UI::Accessibility::{
        CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ClassNamePropertyId,
    },
};
use windows_sys::Win32::{
    Foundation::RECT,
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{GetWindowRect, IsWindow},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Insets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub bookmark_bar_visible: bool,
    dpi: u32,
}
struct Reading {
    insets: Option<Insets>,
    requested: Instant,
    started: Instant,
    popup: bool,
    fullscreen: bool,
}
struct Reader {
    readings: std::sync::Arc<Mutex<HashMap<usize, Reading>>>,
    verified_fallbacks: std::sync::Arc<Mutex<HashMap<(u32, bool), Insets>>>,
    requests: mpsc::SyncSender<usize>,
}
static READER: OnceLock<Reader> = OnceLock::new();
static POPUPS: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

fn rescale_insets(mut value: Insets, current_dpi: u32) -> Insets {
    if current_dpi > 0 && value.dpi > 0 && current_dpi != value.dpi {
        let scale = |n: i32| (n as f64 * current_dpi as f64 / value.dpi as f64).round() as i32;
        value.left = scale(value.left);
        value.right = scale(value.right);
        value.top = scale(value.top);
        value.bottom = scale(value.bottom);
        value.dpi = current_dpi;
    }
    value
}

fn lookup_verified_fallback(
    fallbacks: &HashMap<(u32, bool), Insets>,
    current_dpi: u32,
    page_only: bool,
) -> Option<Insets> {
    if let Some(&exact) = fallbacks.get(&(current_dpi, page_only)) {
        return Some(rescale_insets(exact, current_dpi));
    }
    fallbacks
        .iter()
        .find(|((_, cached_page_only), _)| *cached_page_only == page_only)
        .map(|(_, &insets)| rescale_insets(insets, current_dpi))
}

pub fn get(window: windows_sys::Win32::Foundation::HWND) -> Option<Insets> {
    let reader = READER.get_or_init(|| {
        let readings = std::sync::Arc::new(Mutex::new(HashMap::<usize, Reading>::new()));
        let verified_fallbacks =
            std::sync::Arc::new(Mutex::new(HashMap::<(u32, bool), Insets>::new()));
        let cache = readings.clone();
        let fallback_cache = verified_fallbacks.clone();
        let (requests, receiver) = mpsc::sync_channel::<usize>(32);
        std::thread::spawn(move || {
            // SAFETY: This thread owns all its COM interfaces and never blocks
            // Chromium's UI thread while querying its accessibility provider.
            unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
                let automation: windows::core::Result<IUIAutomation> =
                    CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER);
                if let Ok(automation) = automation {
                    for window in receiver {
                        let page_only = cache
                            .lock()
                            .ok()
                            .and_then(|cache| {
                                cache
                                    .get(&window)
                                    .map(|reading| reading.popup || reading.fullscreen)
                            })
                            .unwrap_or(false);
                        let value = read(&automation, window, page_only);
                        if let Ok(mut cache) = cache.lock() {
                            if IsWindow(window as _) == 0 {
                                cache.remove(&window);
                            } else if let (Some(reading), Some(value)) =
                                (cache.get_mut(&window), value)
                            {
                                reading.insets = Some(value);
                                if value.dpi > 0
                                    && let Ok(mut fallbacks) = fallback_cache.lock()
                                {
                                    fallbacks.insert((value.dpi, page_only), value);
                                }
                            }
                        }
                    }
                }
                CoUninitialize();
            }
        });
        Reader {
            readings,
            verified_fallbacks,
            requests,
        }
    });
    let mut readings = reader.readings.lock().ok()?;
    if readings.len() > 64 {
        readings.retain(|window, _| unsafe { IsWindow(*window as _) != 0 });
    }
    let window = window as usize;
    let popup = POPUPS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .ok()
        .is_some_and(|popups| popups.contains(&window));
    let reading = readings.entry(window).or_insert(Reading {
        insets: None,
        requested: Instant::now() - Duration::from_secs(1),
        started: Instant::now(),
        popup,
        fullscreen: false,
    });
    if reading.requested.elapsed() >= Duration::from_millis(500) {
        reading.requested = Instant::now();
        let _ = reader.requests.try_send(window);
    }
    let page_only = reading.popup || reading.fullscreen;
    let current_dpi = unsafe { GetDpiForWindow(window as _) };
    if let Some(value) = reading.insets {
        return Some(rescale_insets(value, current_dpi));
    }
    // Warm fallback: once any Chrome window in this process has measured its real
    // toolbar insets at this DPI, reuse those verified metrics immediately on new
    // tabs/sessions while the per-HWND UIA probe completes asynchronously.
    reader
        .verified_fallbacks
        .lock()
        .ok()
        .and_then(|fallbacks| lookup_verified_fallback(&fallbacks, current_dpi, page_only))
}

pub fn timed_out(window: windows_sys::Win32::Foundation::HWND) -> bool {
    READER
        .get()
        .and_then(|reader| reader.readings.lock().ok())
        .and_then(|readings| {
            readings.get(&(window as usize)).map(|reading| {
                reading.insets.is_none() && reading.started.elapsed() > Duration::from_secs(10)
            })
        })
        .unwrap_or(false)
}

pub fn invalidate(window: windows_sys::Win32::Foundation::HWND) {
    if let Some(reader) = READER.get()
        && let Ok(mut readings) = reader.readings.lock()
    {
        readings.remove(&(window as usize));
    }
}

pub fn register_popup(window: windows_sys::Win32::Foundation::HWND) {
    if let Ok(mut popups) = POPUPS.get_or_init(|| Mutex::new(HashSet::new())).lock() {
        popups.insert(window as usize);
    }
    if let Some(reader) = READER.get()
        && let Ok(mut readings) = reader.readings.lock()
        && let Some(reading) = readings.get_mut(&(window as usize))
    {
        reading.popup = true;
    }
}

pub fn fullscreen(window: windows_sys::Win32::Foundation::HWND, fullscreen: bool) {
    let _ = get(window);
    if let Some(reader) = READER.get()
        && let Ok(mut readings) = reader.readings.lock()
        && let Some(reading) = readings.get_mut(&(window as usize))
    {
        reading.fullscreen = fullscreen;
        reading.insets = None;
        reading.started = Instant::now();
        reading.requested = Instant::now() - Duration::from_secs(1);
    }
}

unsafe fn read(automation: &IUIAutomation, window: usize, page_only: bool) -> Option<Insets> {
    let mut before = RECT::default();
    let mut after = RECT::default();
    // SAFETY: Both Win32 and UIA query the same CEF-owned HWND; no pointer to
    // page memory or COM interface leaves this worker.
    unsafe {
        if GetWindowRect(window as _, &mut before) == 0 {
            return None;
        }
        let root = automation.ElementFromHandle(HWND(window as _)).ok()?;
        let condition = automation
            .CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("ToolbarView"))
            .ok()?;
        let toolbar = root
            .FindFirst(TreeScope_Descendants, &condition)
            .ok()
            .and_then(|toolbar| toolbar.CurrentBoundingRectangle().ok())
            .map(|rect| RECT {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            });
        let toolbar = match toolbar {
            Some(toolbar) if toolbar.right > toolbar.left && toolbar.bottom > toolbar.top => {
                toolbar
            }
            _ if page_only => renderer_rect(window as _)?,
            _ => return None,
        };
        if GetWindowRect(window as _, &mut after) == 0
            || before.left != after.left
            || before.top != after.top
            || before.right != after.right
            || before.bottom != after.bottom
        {
            return None;
        }
        let value = Insets {
            dpi: GetDpiForWindow(window as _),
            left: toolbar.left - before.left,
            top: toolbar.top - before.top,
            right: before.right - toolbar.right,
            bottom: if page_only {
                renderer_rect(window as _)
                    .map(|renderer| before.bottom - renderer.bottom)
                    .unwrap_or(0)
                    .max(0)
            } else {
                toolbar.left - before.left
            },
            bookmark_bar_visible: automation
                .CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from("BookmarkBarView"))
                .ok()
                .and_then(|condition| root.FindFirst(TreeScope_Descendants, &condition).ok())
                .and_then(|bar| bar.CurrentBoundingRectangle().ok())
                .is_some_and(|rect| rect.bottom > rect.top),
        };
        if value.left < 0
            || value.left > 64
            || value.right < 0
            || value.right > 64
            || value.top < 0
            || value.top > 240
            || toolbar.bottom <= toolbar.top
        {
            return None;
        }
        Some(value)
    }
}

unsafe fn renderer_rect(window: windows_sys::Win32::Foundation::HWND) -> Option<RECT> {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{EnumChildWindows, GetClassNameW, IsWindowVisible},
    };
    unsafe extern "system" fn find(window: HWND, data: LPARAM) -> i32 {
        // SAFETY: EnumChildWindows invokes this synchronously with one live,
        // writable Option<RECT>; only a visible descendant renderer is queried.
        unsafe {
            let mut class = [0u16; 64];
            let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
            if length > 0
                && IsWindowVisible(window) != 0
                && String::from_utf16_lossy(&class[..length as usize])
                    == "Chrome_RenderWidgetHostHWND"
            {
                let mut rect = RECT::default();
                if GetWindowRect(window, &mut rect) != 0
                    && rect.right > rect.left
                    && rect.bottom > rect.top
                {
                    *(data as *mut Option<RECT>) = Some(rect);
                    return 0;
                }
            }
        }
        1
    }
    let mut rect = None;
    unsafe {
        EnumChildWindows(
            window,
            Some(find),
            (&mut rect as *mut Option<RECT>) as LPARAM,
        );
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::{Insets, lookup_verified_fallback, rescale_insets};
    use std::collections::HashMap;

    #[test]
    fn fallback_reuses_same_mode_insets_and_rescales_for_dpi() {
        let base = Insets {
            left: 8,
            top: 40,
            right: 8,
            bottom: 8,
            bookmark_bar_visible: true,
            dpi: 96,
        };
        let mut fallbacks = HashMap::new();
        fallbacks.insert((96, false), base);

        assert_eq!(lookup_verified_fallback(&fallbacks, 96, false), Some(base));
        assert_eq!(lookup_verified_fallback(&fallbacks, 96, true), None);

        let scaled = lookup_verified_fallback(&fallbacks, 144, false).unwrap();
        assert_eq!(scaled.left, 12);
        assert_eq!(scaled.top, 60);
        assert_eq!(scaled.dpi, 144);
        assert_eq!(rescale_insets(base, 144), scaled);
    }
}
