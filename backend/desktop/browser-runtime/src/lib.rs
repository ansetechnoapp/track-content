//! Dedicated sandboxed Chromium component. Entry points are called by CEF's bootstrap.
#![cfg(windows)]
mod creation_guard;
mod favicons;
mod host;
mod ipc;
mod keyboard_relay;
mod native_chrome;
mod native_commands;
mod native_metrics;
mod native_viewport;
mod native_window_guard;
mod offscreen_capture;
mod offscreen_renderer;
mod orphan_watchdog;
mod page_lifecycle;
mod page_targets;
mod placement;
mod protocol;
mod session_contexts;

#[unsafe(no_mangle)]
unsafe extern "C" fn RunWinMain(
    instance: cef::sys::HINSTANCE,
    _command_line: *const u16,
    _command_show: i32,
    sandbox_info: *mut u8,
    _version_info: *mut std::ffi::c_void,
) -> i32 {
    match std::panic::catch_unwind(|| host::run(instance, sandbox_info)) {
        Ok(Ok(code)) => code,
        Ok(Err(error)) => {
            eprintln!("Track Content browser: {error}");
            2
        }
        Err(_) => 3,
    }
}
