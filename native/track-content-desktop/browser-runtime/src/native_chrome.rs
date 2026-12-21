//! The CEF Chrome UI owns navigation, bookmarks and their visibility choice.
use crate::protocol::{Bounds, PresentationPhase};
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::HWND;

static HIDE_CHROME: AtomicBool = AtomicBool::new(false);

pub fn set_hidden(hidden: bool) {
    HIDE_CHROME.store(hidden, Ordering::Release);
}

pub fn enabled() -> bool {
    !HIDE_CHROME.load(Ordering::Acquire)
        && std::env::var_os("TRACK_CONTENT_CEF_LEGACY_CHILD").is_none_or(|value| value != "1")
}

pub fn window_info(bounds: Bounds) -> cef::WindowInfo {
    use cef::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{WS_EX_TOOLWINDOW, WS_VISIBLE};
    let mut info = WindowInfo {
        runtime_style: RuntimeStyle::CHROME,
        ..Default::default()
    }
    .set_as_popup(sys::HWND(std::ptr::null_mut()), "Track Content");
    // A null CEF parent preserves normal Chrome UI (including bookmarks). Its
    // actual HWND is hidden and owned before first show by native_window_guard.
    info.style &= !WS_VISIBLE;
    info.ex_style = WS_EX_TOOLWINDOW;
    info.bounds = Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width,
        height: bounds.height,
    };
    info
}

pub fn detached_window_info(bounds: Bounds) -> cef::WindowInfo {
    let mut info = window_info(bounds);
    info.style = windows_sys::Win32::UI::WindowsAndMessaging::WS_OVERLAPPEDWINDOW;
    info
}

pub fn configure_startup(line: &mut cef::CommandLine) {
    use cef::*;
    // Chrome otherwise restores profile.last_used from Local State, including a
    // non-default RequestContext profile. CefSettings.cache_path does not select
    // that startup profile in Chrome runtime. Keep the global context bound to
    // Personnel; other sessions retain their explicit RequestContext paths.
    line.append_switch_with_value(
        Some(&CefString::from("profile-directory")),
        Some(&CefString::from("Default")),
    );
    // The Desktop shell owns tab restoration; suppress Chrome's crash-restore
    // bubble and first-run prompts so unsolicited restore windows do not fight
    // our explicit startup restore plan.
    line.append_switch(Some(&CefString::from("disable-session-crashed-bubble")));
    line.append_switch(Some(&CefString::from("hide-crash-restore-bubble")));
    line.append_switch(Some(&CefString::from("no-first-run")));
    // CEF owns the run loop rather than Chrome's first-idle/session-restore
    // milestones. Bound M154's native startup fence so its BEST_EFFORT bookmark
    // writer can run while the component is alive. Keep Chromium's own writer.
    // Chrome runtime's native occlusion tracker can leave a hosted browser
    // permanently blank after a workspace visibility change on Windows.
    let name = CefString::from("enable-features");
    let current = CefString::from(&line.switch_value(Some(&name))).to_string();
    let mut features: Vec<&str> = current
        .split(',')
        .filter(|value| !value.is_empty() && !value.starts_with("ImprovedStartupBestEffortDelay"))
        .collect();
    for feature in ["BackForwardCache", "IntensiveWakeUpThrottling"] {
        if !features.contains(&feature) {
            features.push(feature);
        }
    }
    features.push("ImprovedStartupBestEffortDelay:StartupDelayFailsafeTimeout/5s/StartupDelayVisibleTabTimeout/0s/StartupDelayIncludesSessionRestore/false");
    line.append_switch_with_value(
        Some(&name),
        Some(&CefString::from(features.join(",").as_str())),
    );

    let name = CefString::from("disable-features");
    let current = CefString::from(&line.switch_value(Some(&name))).to_string();
    let mut features: Vec<&str> = current
        .split(',')
        .filter(|value| !value.is_empty() && *value != "CalculateNativeWinOcclusion")
        .collect();
    features.push("CalculateNativeWinOcclusion");
    line.append_switch_with_value(
        Some(&name),
        Some(&CefString::from(features.join(",").as_str())),
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookmarkBarPreparation {
    Pending,
    Changed,
    Ready,
}

pub fn initialize_bookmark_bar(
    profile: &std::path::Path,
    host: &cef::BrowserHost,
) -> Result<BookmarkBarPreparation, String> {
    use cef::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {
        return Ok(BookmarkBarPreparation::Ready);
    }
    let marker = profile.join("native-bookmark-bar-initialized-v1");
    if marker.try_exists().map_err(|error| error.to_string())? {
        DONE.store(true, Ordering::Relaxed);
        return Ok(BookmarkBarPreparation::Ready);
    }
    let Some(insets) = crate::native_metrics::get(host.window_handle().0 as _) else {
        return Ok(BookmarkBarPreparation::Pending);
    };
    if !insets.bookmark_bar_visible {
        // Resolve and execute Chromium's actual command after its UI exists.
        let command = unsafe { sys::cef_id_for_command_id_name(c"IDC_SHOW_BOOKMARK_BAR".as_ptr()) };
        if command < 0 || host.can_execute_chrome_command(command) == 0 {
            return Err(
                "La commande native d’affichage des favoris CEF n’est pas disponible.".into(),
            );
        }
        host.execute_chrome_command(command, WindowOpenDisposition::CURRENT_TAB);
        crate::native_metrics::invalidate(host.window_handle().0 as _);
        return Ok(BookmarkBarPreparation::Changed);
    }
    std::fs::write(
        marker,
        b"CEF owns bookmark bar visibility after this first initialization.\n",
    )
    .map_err(|error| error.to_string())?;
    DONE.store(true, Ordering::Relaxed);
    Ok(BookmarkBarPreparation::Ready)
}

pub fn display(
    parent: HWND,
    parent_pid: u32,
    chrome: HWND,
    bounds: Bounds,
    phase: PresentationPhase,
) -> Result<PresentationPhase, String> {
    crate::native_viewport::display(parent, parent_pid, chrome, bounds, phase)
}

pub fn viewport(chrome: HWND) -> Option<HWND> {
    crate::native_viewport::window(chrome)
}
