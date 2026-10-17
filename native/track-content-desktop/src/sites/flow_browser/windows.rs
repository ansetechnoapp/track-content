//! Identifies our browser component process and the native host window.
use eframe::Frame;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME, GetLastError, HANDLE,
    HWND, POINT, RECT, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows_sys::Win32::{
    UI::HiDpi::GetDpiForWindow,
    UI::WindowsAndMessaging::{
        GetClassNameW, GetClientRect, GetParent, GetWindowRect, IsWindow, IsWindowVisible,
    },
};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub(super) fn last_error(context: &str) -> String {
    format!("{context} : {}", std::io::Error::last_os_error())
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ChildPlacement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub parent_width: i32,
    pub parent_height: i32,
    pub dpi: u32,
    pub visible: bool,
}

/// Measures the actual child HWND in its parent client coordinates.
pub(super) fn belongs_to(window: HWND, parent: HWND) -> bool {
    // SAFETY: A read-only query tolerates a stale handle.
    unsafe { GetParent(window) == parent }
}

pub(super) fn native_chrome_viewport(window: HWND) -> bool {
    let mut class = [0u16; 64];
    // SAFETY: The bounded buffer remains writable throughout this query.
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
    length > 0
        && String::from_utf16_lossy(&class[..length as usize]) == "TrackContent.CefNativeViewport"
}

/// Measures the actual CEF HWND in the host's client coordinates.
pub(super) fn child_placement(parent: HWND, child: HWND) -> Result<ChildPlacement, String> {
    if unsafe { IsWindow(parent) } == 0 || unsafe { IsWindow(child) } == 0 {
        return Err("La fenêtre du navigateur ou son parent n’existe plus.".into());
    }
    if !belongs_to(child, parent) {
        return Err(
            "La fenêtre du navigateur n’est plus enfant de la fenêtre Track Content.".into(),
        );
    }

    let mut parent_client = RECT::default();
    let mut child_screen = RECT::default();
    if unsafe { GetClientRect(parent, &mut parent_client) } == 0
        || unsafe { GetWindowRect(child, &mut child_screen) } == 0
    {
        return Err(last_error("Dimensions réelles du navigateur indisponibles"));
    }

    let mut points = [
        POINT {
            x: child_screen.left,
            y: child_screen.top,
        },
        POINT {
            x: child_screen.right,
            y: child_screen.bottom,
        },
    ];
    // SAFETY: Both points are initialized, writable, and describe the HWND's
    // screen-space bounds; mapping them returns the child bounds in parent space.
    unsafe {
        MapWindowPoints(
            std::ptr::null_mut(),
            parent,
            points.as_mut_ptr(),
            points.len() as u32,
        );
    }
    let dpi = unsafe { GetDpiForWindow(parent) };
    if dpi == 0 {
        return Err(last_error("DPI de la fenêtre Track Content indisponible"));
    }

    Ok(ChildPlacement {
        x: points[0].x,
        y: points[0].y,
        width: points[1].x - points[0].x,
        height: points[1].y - points[0].y,
        parent_width: parent_client.right - parent_client.left,
        parent_height: parent_client.bottom - parent_client.top,
        dpi,
        visible: unsafe { IsWindowVisible(child) } != 0,
    })
}

pub(super) struct BrowserProcess {
    handle: HANDLE,
    pub pid: u32,
    pub created_at: u64,
}

impl BrowserProcess {
    pub fn open(pid: u32, executable: &Path) -> Result<Option<Self>, String> {
        Self::open_inner(pid, executable, false)
    }

    /// The caller holds the profile's exclusive startup lock. If Windows
    /// denies inspection of a stale PID, the lock proves that it cannot be an
    /// older component still using this browser profile.
    pub fn open_after_profile_lock(pid: u32, executable: &Path) -> Result<Option<Self>, String> {
        Self::open_inner(pid, executable, true)
    }

    fn open_inner(
        pid: u32,
        executable: &Path,
        profile_lock_held: bool,
    ) -> Result<Option<Self>, String> {
        // SAFETY: OpenProcess receives an OS PID and only query/synchronize rights.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            )
        };
        if handle.is_null() {
            // SAFETY: Read this thread's error immediately after OpenProcess.
            let error = unsafe { GetLastError() };
            if error == ERROR_INVALID_PARAMETER
                || (profile_lock_held && error == ERROR_ACCESS_DENIED)
            {
                return Ok(None);
            }
            return Err(last_error(
                "Impossible de vérifier le processus du navigateur Flow",
            ));
        }
        let mut process = Self {
            handle,
            pid,
            created_at: 0,
        };
        if !process.is_alive()? {
            return Ok(None);
        }
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: The process handle is owned and all four buffers remain live.
        if unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) }
            == 0
        {
            // SAFETY: Read this thread's error immediately after GetProcessTimes.
            if profile_lock_held && unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
                return Ok(None);
            }
            return Err(last_error(
                "Impossible de vérifier l’identité du processus Flow",
            ));
        }
        process.created_at =
            (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
        let mut image = vec![0u16; 32768];
        let mut length = image.len() as u32;
        // SAFETY: The writable UTF-16 buffer has the capacity declared by length.
        if unsafe { QueryFullProcessImageNameW(handle, 0, image.as_mut_ptr(), &mut length) } == 0 {
            // SAFETY: Read this thread's error immediately after QueryFullProcessImageNameW.
            if profile_lock_held && unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
                return Ok(None);
            }
            return Err(last_error("Impossible de vérifier l’exécutable Flow"));
        }
        let image = PathBuf::from(OsString::from_wide(&image[..length as usize]));
        if !same_executable(&image, executable)? {
            return Ok(None);
        }
        Ok(Some(process))
    }

    pub fn is_alive(&self) -> Result<bool, String> {
        // SAFETY: This handle remains owned until Drop; a zero timeout never blocks.
        match unsafe { WaitForSingleObject(self.handle, 0) } {
            WAIT_TIMEOUT => Ok(true),
            WAIT_OBJECT_0 => Ok(false),
            _ => Err(last_error("État du navigateur Flow indisponible")),
        }
    }
}

impl Drop for BrowserProcess {
    fn drop(&mut self) {
        // SAFETY: This is the non-null handle acquired by OpenProcess, closed once.
        unsafe { CloseHandle(self.handle) };
    }
}

fn same_executable(first: &Path, second: &Path) -> Result<bool, String> {
    let first = first
        .canonicalize()
        .map_err(|error| format!("Exécutable Flow inaccessible : {error}"))?;
    let second = second
        .canonicalize()
        .map_err(|error| format!("Navigateur installé inaccessible : {error}"))?;
    Ok(first
        .to_string_lossy()
        .eq_ignore_ascii_case(&second.to_string_lossy()))
}

pub(super) fn owner_window(frame: &Frame) -> Result<HWND, String> {
    let handle = frame
        .window_handle()
        .map_err(|error| format!("Fenêtre Track Content inaccessible : {error}"))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get() as HWND),
        _ => Err("Le composant navigateur exige une fenêtre Windows.".to_owned()),
    }
}
