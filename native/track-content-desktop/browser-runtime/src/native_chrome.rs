//! The CEF Chrome UI owns navigation, bookmarks and their visibility choice.
use crate::protocol::Bounds;
use windows_sys::Win32::Foundation::HWND;

pub fn enabled() -> bool {
    std::env::var_os("TRACK_CONTENT_CEF_LEGACY_CHILD").is_none_or(|value| value != "1")
}

pub fn configure_startup(line: &mut cef::CommandLine) {
    use cef::*;
    // CEF owns the run loop rather than Chrome's first-idle/session-restore
    // milestones. Bound M154's native startup fence so its BEST_EFFORT bookmark
    // writer can run while the component is alive. Keep Chromium's own writer.
    let name = CefString::from("enable-features");
    let current = CefString::from(&line.switch_value(Some(&name))).to_string();
    let mut features: Vec<&str> = current
        .split(',')
        .filter(|value| !value.is_empty() && !value.starts_with("ImprovedStartupBestEffortDelay"))
        .collect();
    features.push("ImprovedStartupBestEffortDelay:StartupDelayFailsafeTimeout/5s/StartupDelayVisibleTabTimeout/0s/StartupDelayIncludesSessionRestore/false");
    line.append_switch_with_value(
        Some(&name),
        Some(&CefString::from(features.join(",").as_str())),
    );
}

pub fn initialize_bookmark_bar(
    profile: &std::path::Path,
    host: &cef::BrowserHost,
) -> Result<(), String> {
    use cef::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.load(Ordering::Relaxed) {
        return Ok(());
    }
    let marker = profile.join("native-bookmark-bar-initialized-v1");
    if marker.try_exists().map_err(|error| error.to_string())? {
        DONE.store(true, Ordering::Relaxed);
        return Ok(());
    }
    let Some(insets) = crate::native_metrics::get(host.window_handle().0 as _) else {
        return Ok(());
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
    }
    std::fs::write(
        marker,
        b"CEF owns bookmark bar visibility after this first initialization.\n",
    )
    .map_err(|error| error.to_string())?;
    DONE.store(true, Ordering::Relaxed);
    Ok(())
}

pub fn display(
    parent: HWND,
    parent_pid: u32,
    chrome: HWND,
    bounds: Bounds,
    visible: bool,
) -> Result<(), String> {
    crate::native_viewport::display(parent, parent_pid, chrome, bounds, visible).map(|_| ())
}

pub fn viewport(chrome: HWND) -> Option<HWND> {
    crate::native_viewport::window(chrome)
}
