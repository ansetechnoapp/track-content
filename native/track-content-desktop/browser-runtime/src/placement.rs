//! One geometry owner: move and resize the native child on CEF's UI thread.
use crate::protocol::Bounds;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{
            GetParent, GetWindowThreadProcessId, IsWindow, SWP_NOACTIVATE, SWP_NOZORDER,
            SetWindowPos,
        },
    },
};

pub fn apply(parent: HWND, child: HWND, bounds: Bounds) -> Result<(), String> {
    let mut pid = 0;
    // SAFETY: Queries validate the handle supplied by our CEF browser. This runs
    // on its UI thread, so placement and WM_SIZE finish before the next command.
    unsafe {
        if IsWindow(child) == 0
            || GetParent(child) != parent
            || GetWindowThreadProcessId(child, &mut pid) == 0
            || pid != std::process::id()
        {
            return Err("La vue Chromium n’est plus l’enfant attendu.".into());
        }
        let dpi = GetDpiForWindow(parent);
        if dpi == 0 {
            return Err("Échelle du parent Chromium indisponible.".into());
        }
        let pixels = [bounds.x, bounds.y, bounds.width, bounds.height]
            .map(|n| (n as f64 * dpi as f64 / 96.0).round() as i32);
        if SetWindowPos(
            child,
            std::ptr::null_mut(),
            pixels[0],
            pixels[1],
            pixels[2].max(1),
            pixels[3].max(1),
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) == 0
        {
            return Err(format!(
                "Placement Chromium impossible : {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}
