//! Identifies our browser component process and the native host window.
use super::{
    SessionRecord,
    profile_recovery::{
        RecoveryBackend, TerminationOutcome, WaitOutcome, legacy_parent_predates_helper,
        saved_parent_identity_matches,
    },
};
use eframe::Frame;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, FILETIME, GetLastError, HANDLE,
    HWND, INVALID_HANDLE_VALUE, POINT, RECT, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::{
    UI::HiDpi::GetDpiForWindow,
    UI::WindowsAndMessaging::{
        GetClassNameW, GetClientRect, GetParent, GetWindowRect, GetWindowThreadProcessId, IsWindow,
        IsWindowVisible, PostMessageW, WM_CLOSE,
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

const PROFILE_IDENTITY_RETRY_ATTEMPTS: usize = 21;
const PROFILE_IDENTITY_RETRY_DELAY: Duration = Duration::from_millis(250);

pub(super) enum ProfileIdentityOutcome {
    Matching(BrowserProcess),
    PidInvalid,
    AlreadyExited,
    DifferentProcess,
    Canceled,
}

enum IdentityReadFailure {
    AccessDenied(String),
    Fatal(String),
}

enum RetryOutcome<T> {
    Value(T),
    Canceled,
}

fn retry_identity_read_with<T>(
    pid: u32,
    max_attempts: usize,
    delay: Duration,
    mut read: impl FnMut() -> Result<T, IdentityReadFailure>,
    canceled: &dyn Fn() -> bool,
    mut sleep: impl FnMut(Duration),
) -> Result<RetryOutcome<T>, String> {
    let max_attempts = max_attempts.max(1);
    let mut retries = 0;
    loop {
        if canceled() {
            eprintln!("[cef-profile-identity] pid={pid} result=canceled retries={retries}");
            return Ok(RetryOutcome::Canceled);
        }
        match read() {
            Ok(value) => {
                if retries > 0 {
                    eprintln!(
                        "[cef-profile-identity] pid={pid} result=verified_after_retry retries={retries}"
                    );
                }
                return Ok(RetryOutcome::Value(value));
            }
            Err(IdentityReadFailure::Fatal(error)) => return Err(error),
            Err(IdentityReadFailure::AccessDenied(error)) if retries + 1 >= max_attempts => {
                eprintln!(
                    "[cef-profile-identity] pid={pid} result=access_denied retries={retries} exhausted=true"
                );
                return Err(error);
            }
            Err(IdentityReadFailure::AccessDenied(_)) => {
                retries += 1;
                eprintln!(
                    "[cef-profile-identity] pid={pid} result=access_denied retry={retries}/{}",
                    max_attempts - 1
                );
                if canceled() {
                    eprintln!("[cef-profile-identity] pid={pid} result=canceled retries={retries}");
                    return Ok(RetryOutcome::Canceled);
                }
                sleep(delay);
            }
        }
    }
}

impl BrowserProcess {
    pub fn open(pid: u32, executable: &Path) -> Result<Option<Self>, String> {
        Self::open_inner(pid, executable)
    }

    /// Reads the prior helper identity while the caller holds the profile lock.
    /// Access denied is retried briefly because Windows can report it while the
    /// recorded process is closing; it is never treated as proof of exit.
    pub fn open_after_profile_lock(
        pid: u32,
        executable: &Path,
        canceled: &dyn Fn() -> bool,
    ) -> Result<ProfileIdentityOutcome, String> {
        match retry_identity_read_with(
            pid,
            PROFILE_IDENTITY_RETRY_ATTEMPTS,
            PROFILE_IDENTITY_RETRY_DELAY,
            || Self::open_profile_identity_once(pid, executable, false),
            canceled,
            thread::sleep,
        )? {
            RetryOutcome::Value(outcome) => Ok(outcome),
            RetryOutcome::Canceled => Ok(ProfileIdentityOutcome::Canceled),
        }
    }

    fn open_profile_identity_once(
        pid: u32,
        executable: &Path,
        allow_termination: bool,
    ) -> Result<ProfileIdentityOutcome, IdentityReadFailure> {
        // SAFETY: OpenProcess receives the recorded OS PID and only the needed rights.
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION
                    | PROCESS_SYNCHRONIZE
                    | if allow_termination {
                        PROCESS_TERMINATE
                    } else {
                        0
                    },
                0,
                pid,
            )
        };
        if handle.is_null() {
            // SAFETY: Read this thread's error immediately after OpenProcess.
            let error = unsafe { GetLastError() };
            if open_failure_means_process_exited(error) {
                return Ok(ProfileIdentityOutcome::PidInvalid);
            }
            return Err(identity_read_failure(
                "Impossible de vérifier le processus du navigateur Flow",
                error,
            ));
        }
        let mut process = Self {
            handle,
            pid,
            created_at: 0,
        };
        if !process.is_alive().map_err(IdentityReadFailure::Fatal)? {
            return Ok(ProfileIdentityOutcome::AlreadyExited);
        }

        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: The process handle is owned and all four buffers remain live.
        if unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) }
            == 0
        {
            // SAFETY: Read the error immediately after the failed Win32 call.
            let error = unsafe { GetLastError() };
            if process.exited_after_failed_query() {
                return Ok(ProfileIdentityOutcome::AlreadyExited);
            }
            return Err(identity_read_failure(
                "Impossible de vérifier l’identité du processus Flow",
                error,
            ));
        }
        process.created_at =
            (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);

        let mut image = vec![0u16; 32768];
        let mut length = image.len() as u32;
        // SAFETY: The writable UTF-16 buffer has the capacity declared by length.
        if unsafe { QueryFullProcessImageNameW(handle, 0, image.as_mut_ptr(), &mut length) } == 0 {
            // SAFETY: Read the error immediately after the failed Win32 call.
            let error = unsafe { GetLastError() };
            if process.exited_after_failed_query() {
                return Ok(ProfileIdentityOutcome::AlreadyExited);
            }
            return Err(identity_read_failure(
                "Impossible de vérifier l’exécutable Flow",
                error,
            ));
        }
        let image = PathBuf::from(OsString::from_wide(&image[..length as usize]));
        if !same_executable(&image, executable).map_err(IdentityReadFailure::Fatal)? {
            return Ok(ProfileIdentityOutcome::DifferentProcess);
        }
        Ok(ProfileIdentityOutcome::Matching(process))
    }

    fn open_inner(pid: u32, executable: &Path) -> Result<Option<Self>, String> {
        // SAFETY: OpenProcess receives an OS PID and only the required rights.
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
            if open_failure_means_process_exited(error) {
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
            let error = last_error("Impossible de vérifier l’identité du processus Flow");
            if process.exited_after_failed_query() {
                return Ok(None);
            }
            return Err(error);
        }
        process.created_at =
            (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
        let mut image = vec![0u16; 32768];
        let mut length = image.len() as u32;
        // SAFETY: The writable UTF-16 buffer has the capacity declared by length.
        if unsafe { QueryFullProcessImageNameW(handle, 0, image.as_mut_ptr(), &mut length) } == 0 {
            let error = last_error("Impossible de vérifier l’exécutable Flow");
            if process.exited_after_failed_query() {
                return Ok(None);
            }
            return Err(error);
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

    fn exited_after_failed_query(&self) -> bool {
        // Windows can deny image/time queries while a process is terminating,
        // before its process object becomes signaled. Access denied alone is
        // never evidence of exit: inspect the exact handle without blocking.
        let exited = unsafe { WaitForSingleObject(self.handle, 0) } == WAIT_OBJECT_0;
        if exited {
            eprintln!(
                "[cef-process-identity] pid={} query_failed_during_exit=true verified_exit=true",
                self.pid
            );
        }
        exited
    }

    fn terminate(&self) -> Result<(), String> {
        // SAFETY: The handle was opened for termination only after the exact
        // PID, creation time, executable, and orphaned parent were revalidated.
        if unsafe { TerminateProcess(self.handle, 1) } == 0 {
            return Err(last_error("Arrêt du composant CEF orphelin impossible"));
        }
        Ok(())
    }

    fn post_close_to_window(&self, window: Option<u64>) -> bool {
        let Some(window) = window else { return false };
        let window = window as HWND;
        if unsafe { IsWindow(window) } == 0 {
            return false;
        }
        let mut owner = 0;
        if unsafe { GetWindowThreadProcessId(window, &mut owner) } == 0 || owner != self.pid {
            return false;
        }
        unsafe { PostMessageW(window, WM_CLOSE, 0, 0) != 0 }
    }
}

impl Drop for BrowserProcess {
    fn drop(&mut self) {
        // SAFETY: This is the non-null handle acquired by OpenProcess, closed once.
        unsafe { CloseHandle(self.handle) };
    }
}

pub(super) fn current_process_created_at() -> Result<u64, String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("Exécutable Desktop inaccessible : {error}"))?;
    BrowserProcess::open(std::process::id(), &executable)?
        .map(|process| process.created_at)
        .ok_or_else(|| "Identité du processus Desktop indisponible.".into())
}

fn open_failure_means_process_exited(error: u32) -> bool {
    error == ERROR_INVALID_PARAMETER
}

fn identity_read_failure(context: &str, code: u32) -> IdentityReadFailure {
    let message = format!(
        "{context} : {}",
        std::io::Error::from_raw_os_error(code as i32)
    );
    if code == ERROR_ACCESS_DENIED {
        IdentityReadFailure::AccessDenied(message)
    } else {
        IdentityReadFailure::Fatal(message)
    }
}

fn open_process_identity(pid: u32) -> Result<Option<BrowserProcess>, String> {
    // SAFETY: Only query/synchronize access is requested for the HWND owner.
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if handle.is_null() {
        // SAFETY: Read the calling thread's last error immediately.
        let error = unsafe { GetLastError() };
        if open_failure_means_process_exited(error) {
            return Ok(None);
        }
        return Err(last_error(
            "Impossible de vérifier le propriétaire de la fenêtre CEF",
        ));
    }
    let mut process = BrowserProcess {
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
    // SAFETY: The owned handle and all four buffers remain valid for the call.
    if unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) } == 0 {
        return Err(last_error(
            "Identité du propriétaire de la fenêtre CEF indisponible",
        ));
    }
    process.created_at =
        (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    Ok(Some(process))
}

fn parent_absence_reason(record: &SessionRecord) -> Result<Option<&'static str>, String> {
    // New records identify the parent process directly. This remains valid
    // when the parent's HWND has already been destroyed during shutdown.
    if (record.parent_process_id == 0) != (record.parent_process_created_at == 0) {
        return Err("Identité du parent CEF partielle; récupération refusée.".into());
    }
    if record.parent_process_id != 0 && record.parent_process_created_at != 0 {
        let parent = open_process_identity(record.parent_process_id)?;
        let observed = parent
            .as_ref()
            .map(|process| (process.pid, process.created_at));
        return Ok(
            if saved_parent_identity_matches(
                record.parent_process_id,
                record.parent_process_created_at,
                observed,
            ) {
                None
            } else {
                Some("saved_parent_exited_or_pid_reused")
            },
        );
    }

    // Legacy records lack the parent identity. ToolHelp provides the exact
    // parent PID attached to this helper; its creation time distinguishes the
    // original parent from a later process that reused that PID.
    let parent_pid = snapshot_parent_pid(record.process_id)?;
    if parent_pid == 0 {
        return Err("PID parent du composant CEF historique indisponible.".into());
    }
    let Some(parent) = open_process_identity(parent_pid)? else {
        return Ok(Some("legacy_parent_exited"));
    };
    if legacy_parent_predates_helper(parent.created_at, record.process_created_at) {
        Ok(None)
    } else {
        Ok(Some("legacy_parent_pid_reused_after_helper_birth"))
    }
}

fn snapshot_parent_pid(child_pid: u32) -> Result<u32, String> {
    // SAFETY: A process snapshot is read-only and uses no caller-owned buffer.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot.is_null() || snapshot == INVALID_HANDLE_VALUE {
        return Err(last_error("Snapshot des processus Windows indisponible"));
    }
    let result = (|| {
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        // SAFETY: entry is correctly sized and writable for ToolHelp.
        if unsafe { Process32FirstW(snapshot, &mut entry) } == 0 {
            return Err(last_error("Lecture du snapshot des processus impossible"));
        }
        loop {
            if entry.th32ProcessID == child_pid {
                return Ok(entry.th32ParentProcessID);
            }
            // SAFETY: entry remains initialized and writable for ToolHelp.
            if unsafe { Process32NextW(snapshot, &mut entry) } == 0 {
                break;
            }
        }
        Err(format!(
            "Le PID CEF {child_pid} est absent du snapshot des processus."
        ))
    })();
    // SAFETY: snapshot is a valid handle returned by CreateToolhelp32Snapshot.
    unsafe { CloseHandle(snapshot) };
    result
}

pub(super) struct ProfileRecoveryBackend {
    process: BrowserProcess,
}

impl ProfileRecoveryBackend {
    pub fn new(process: BrowserProcess) -> Self {
        Self { process }
    }
}

impl RecoveryBackend for ProfileRecoveryBackend {
    fn parent_absence_reason(
        &mut self,
        record: &SessionRecord,
    ) -> Result<Option<&'static str>, String> {
        if !self.process.is_alive()? {
            return Ok(Some("helper_already_exited"));
        }
        let result = parent_absence_reason(record);
        // A graceful exit can race the legacy ToolHelp snapshot. A signaled
        // exact process handle proves the helper is gone even if that query
        // failed; do not turn successful shutdown into a failed startup.
        if result.is_err() && !self.process.is_alive()? {
            return Ok(Some("helper_exited_during_owner_inspection"));
        }
        result
    }

    fn request_graceful_close(&mut self, record: &SessionRecord) -> Result<bool, String> {
        Ok(self.process.is_alive()? && self.process.post_close_to_window(record.window))
    }

    fn wait_for_exit(
        &mut self,
        timeout: Duration,
        canceled: &dyn Fn() -> bool,
    ) -> Result<WaitOutcome, String> {
        let deadline = Instant::now() + timeout;
        loop {
            if !self.process.is_alive()? {
                return Ok(WaitOutcome::Exited);
            }
            if canceled() {
                return Ok(WaitOutcome::Canceled);
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(WaitOutcome::TimedOut);
            }
            thread::sleep((deadline - now).min(Duration::from_millis(120)));
        }
    }

    fn terminate_exact_orphan(
        &mut self,
        record: &SessionRecord,
        canceled: &dyn Fn() -> bool,
    ) -> Result<TerminationOutcome, String> {
        if canceled() {
            return Ok(TerminationOutcome::Canceled);
        }
        if parent_absence_reason(record)?.is_none() {
            return Err(format!(
                "Le parent Desktop du composant CEF (PID {}) est toujours actif; arrêt annulé.",
                record.process_id
            ));
        }
        let process = match retry_identity_read_with(
            record.process_id,
            PROFILE_IDENTITY_RETRY_ATTEMPTS,
            PROFILE_IDENTITY_RETRY_DELAY,
            || {
                BrowserProcess::open_profile_identity_once(
                    record.process_id,
                    &record.executable,
                    true,
                )
            },
            canceled,
            thread::sleep,
        )? {
            RetryOutcome::Canceled => return Ok(TerminationOutcome::Canceled),
            RetryOutcome::Value(ProfileIdentityOutcome::PidInvalid)
            | RetryOutcome::Value(ProfileIdentityOutcome::AlreadyExited) => {
                return Ok(TerminationOutcome::AlreadyExited);
            }
            RetryOutcome::Value(ProfileIdentityOutcome::DifferentProcess) => {
                return Ok(TerminationOutcome::IdentityChanged);
            }
            RetryOutcome::Value(ProfileIdentityOutcome::Canceled) => {
                return Ok(TerminationOutcome::Canceled);
            }
            RetryOutcome::Value(ProfileIdentityOutcome::Matching(process)) => process,
        };
        if process.created_at != record.process_created_at {
            return Ok(TerminationOutcome::IdentityChanged);
        }
        if !process.is_alive()? {
            return Ok(TerminationOutcome::AlreadyExited);
        }
        if parent_absence_reason(record)?.is_none() {
            return Err(format!(
                "Le parent Desktop du composant CEF (PID {}) est toujours actif; arrêt annulé.",
                record.process_id
            ));
        }
        // Recheck cancellation as the last policy check before TerminateProcess.
        if canceled() {
            return Ok(TerminationOutcome::Canceled);
        }
        if let Err(error) = process.terminate() {
            if !process.is_alive()? {
                return Ok(TerminationOutcome::AlreadyExited);
            }
            return Err(error);
        }
        Ok(TerminationOutcome::Requested)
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

#[cfg(test)]
mod process_open_tests {
    use super::{
        IdentityReadFailure, RetryOutcome, identity_read_failure,
        open_failure_means_process_exited, retry_identity_read_with,
    };
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER};

    #[test]
    fn access_denied_is_not_mistaken_for_a_dead_process_even_with_profile_lock() {
        assert!(open_failure_means_process_exited(ERROR_INVALID_PARAMETER));
        assert!(!open_failure_means_process_exited(ERROR_ACCESS_DENIED));
    }

    #[test]
    fn retries_access_denied_and_accepts_a_later_verified_identity() {
        let mut attempts = 0;
        let result = retry_identity_read_with(
            47364,
            4,
            Duration::from_millis(250),
            || {
                attempts += 1;
                if attempts == 1 {
                    Err(IdentityReadFailure::AccessDenied("access denied".into()))
                } else {
                    Ok("verified")
                }
            },
            &|| false,
            |_| {},
        )
        .unwrap();

        assert!(matches!(result, RetryOutcome::Value("verified")));
        assert_eq!(attempts, 2);
    }

    #[test]
    fn exhausted_access_denied_never_becomes_an_exited_process_result() {
        let mut attempts = 0;
        let result = retry_identity_read_with(
            47364,
            3,
            Duration::from_millis(250),
            || {
                attempts += 1;
                Err::<(), _>(IdentityReadFailure::AccessDenied("access denied".into()))
            },
            &|| false,
            |_| {},
        );

        assert!(result.is_err());
        assert_eq!(attempts, 3);
    }

    #[test]
    fn cancellation_stops_identity_retries_before_another_read() {
        let canceled_checks = std::cell::Cell::new(0);
        let mut attempts = 0;
        let result = retry_identity_read_with(
            47364,
            21,
            Duration::from_millis(250),
            || {
                attempts += 1;
                Err::<(), _>(IdentityReadFailure::AccessDenied("access denied".into()))
            },
            &|| {
                canceled_checks.set(canceled_checks.get() + 1);
                canceled_checks.get() >= 2
            },
            |_| {},
        )
        .unwrap();

        assert!(matches!(result, RetryOutcome::Canceled));
        assert_eq!(attempts, 1);
    }

    #[test]
    fn only_access_denied_is_retryable() {
        assert!(matches!(
            identity_read_failure("query", ERROR_ACCESS_DENIED),
            IdentityReadFailure::AccessDenied(_)
        ));
        assert!(matches!(
            identity_read_failure("query", ERROR_INVALID_PARAMETER),
            IdentityReadFailure::Fatal(_)
        ));
    }
}
