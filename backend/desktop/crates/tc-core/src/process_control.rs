//! Contrôle natif de cycle de vie des processus (Win32 Job Object + POSIX pgid)
//! et sonde `is_pid_alive` sans sous-processus externe.

use std::process::Child;

#[cfg(windows)]
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
#[cfg(windows)]
const ERROR_ACCESS_DENIED: u32 = 5;
#[cfg(windows)]
const STILL_ACTIVE: u32 = 259;

/// Vérifie nativement si un PID est toujours en vie (zéro `tasklist.exe` / `ps`).
#[cfg(windows)]
pub fn is_pid_alive(pid: u32) -> bool {
    use std::ffi::{c_int, c_void};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: c_int, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(handle: *mut c_void, exit_code: *mut u32) -> c_int;
        fn CloseHandle(handle: *mut c_void) -> c_int;
        fn GetLastError() -> u32;
    }

    if pid == 0 {
        return false;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut exit_code: u32 = 0;
        let queried = GetExitCodeProcess(handle, &mut exit_code);
        CloseHandle(handle);
        queried != 0 && exit_code == STILL_ACTIVE
    }
}

#[cfg(unix)]
pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    // SAFETY: `kill(pid, 0)` sonde l'existence du processus sans envoyer de signal.
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if rc == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(not(any(windows, unix)))]
pub fn is_pid_alive(pid: u32) -> bool {
    pid != 0
}

#[cfg(windows)]
mod imp {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    pub struct ProcessGroup(HANDLE);

    // SAFETY: Un handle Win32 Job Object est thread-safe pour Assign/Terminate/Close.
    unsafe impl Send for ProcessGroup {}
    // SAFETY: Les appels noyau sur le handle Job Object sont synchronisés par Windows.
    unsafe impl Sync for ProcessGroup {}

    impl ProcessGroup {
        pub fn create() -> Result<Self, String> {
            // SAFETY: Attributs et nom nuls créent un Job Object anonyme non héritable.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(format!(
                    "Création Job Object impossible : {}",
                    std::io::Error::last_os_error()
                ));
            }
            let group = Self(handle);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: `limits` correspond exactement à `JobObjectExtendedLimitInformation`.
            let ok = unsafe {
                SetInformationJobObject(
                    group.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if ok == 0 {
                return Err(format!(
                    "Configuration Job Object impossible : {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(group)
        }

        pub fn add(&self, child: &Child) -> Result<(), String> {
            // SAFETY: Les deux handles sont valides pendant l'appel.
            let ok = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle() as HANDLE) };
            if ok == 0 {
                Err(format!(
                    "Attachement Job Object impossible : {}",
                    std::io::Error::last_os_error()
                ))
            } else {
                Ok(())
            }
        }

        pub fn terminate(&self) {
            // SAFETY: Handle possédé par ce `ProcessGroup`.
            unsafe {
                TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for ProcessGroup {
        fn drop(&mut self) {
            // SAFETY: Handle possédé, fermé une seule fois.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(unix)]
mod imp {
    use std::process::Child;
    use std::sync::Mutex;

    pub struct ProcessGroup {
        pids: Mutex<Vec<i32>>,
    }

    impl ProcessGroup {
        pub fn create() -> Result<Self, String> {
            Ok(Self {
                pids: Mutex::new(Vec::new()),
            })
        }

        pub fn add(&self, child: &Child) -> Result<(), String> {
            let pid = child.id();
            if pid > 0 && pid <= i32::MAX as u32 {
                if let Ok(mut list) = self.pids.lock() {
                    list.push(pid as i32);
                }
            }
            Ok(())
        }

        pub fn terminate(&self) {
            if let Ok(pids) = self.pids.lock() {
                for &pid in pids.iter() {
                    // SAFETY: envoie SIGKILL au groupe de processus puis au PID direct.
                    unsafe {
                        let _ = libc::kill(-pid, libc::SIGKILL);
                        let _ = libc::kill(pid, libc::SIGKILL);
                    }
                }
            }
        }
    }

    impl Drop for ProcessGroup {
        fn drop(&mut self) {
            self.terminate();
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod imp {
    use std::process::Child;

    pub struct ProcessGroup;

    impl ProcessGroup {
        pub fn create() -> Result<Self, String> {
            Ok(Self)
        }

        pub fn add(&self, _child: &Child) -> Result<(), String> {
            Ok(())
        }

        pub fn terminate(&self) {}
    }
}

/// Groupe de processus commun garantissant la terminaison atomique de tout l'arbre enfant.
pub struct ProcessGroup(imp::ProcessGroup);

impl ProcessGroup {
    pub fn create() -> Result<Self, String> {
        Ok(Self(imp::ProcessGroup::create()?))
    }

    pub fn add(&self, child: &Child) -> Result<(), String> {
        self.0.add(child)
    }

    pub fn terminate(&self) {
        self.0.terminate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_process_is_reported_alive_and_zero_is_dead() {
        assert!(!is_pid_alive(0));
        assert!(is_pid_alive(std::process::id()));
    }

    #[test]
    fn process_group_creates_and_terminates_cleanly() {
        let group = ProcessGroup::create().expect("create process group");
        group.terminate();
    }
}
