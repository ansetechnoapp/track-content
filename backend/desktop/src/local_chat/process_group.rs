//! Groupe de processus Win32 (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) pour le Chat local.
//!
//! Garantit qu'un clic sur Stop (`chat.cancel`) ou la fermeture de Track Content Desktop
//! termine 100 % de l'arbre de processus enfant (`codex.exe`, `claude.exe`, `agy.exe`,
//! `node.exe`, `pwsh.exe`, etc.) sans jamais laisser de processus orphelin.

use std::process::Child;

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

    pub struct ChatProcessGroup(HANDLE);

    // SAFETY: Un handle Win32 Job Object est thread-safe pour Assign/Terminate/Close.
    unsafe impl Send for ChatProcessGroup {}
    // SAFETY: Les appels noyau sur le handle Job Object sont synchronisés par Windows.
    unsafe impl Sync for ChatProcessGroup {}

    impl ChatProcessGroup {
        pub fn create() -> Result<Self, String> {
            // SAFETY: Attributs et nom nuls créent un Job Object anonyme non héritable.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(format!(
                    "Création Job Object chat impossible : {}",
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
                    "Configuration Job Object chat impossible : {}",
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
                    "Attachement Job Object chat impossible : {}",
                    std::io::Error::last_os_error()
                ))
            } else {
                Ok(())
            }
        }

        pub fn terminate(&self) {
            // SAFETY: Handle possédé par ce `ChatProcessGroup`.
            unsafe {
                TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for ChatProcessGroup {
        fn drop(&mut self) {
            // SAFETY: Handle possédé, fermé une seule fois.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::process::Child;

    pub struct ChatProcessGroup;

    impl ChatProcessGroup {
        pub fn create() -> Result<Self, String> {
            Ok(Self)
        }

        pub fn add(&self, _child: &Child) -> Result<(), String> {
            Ok(())
        }

        pub fn terminate(&self) {}
    }
}

pub struct ChatProcessGroup(imp::ChatProcessGroup);

impl ChatProcessGroup {
    pub fn create() -> Result<Self, String> {
        Ok(Self(imp::ChatProcessGroup::create()?))
    }

    pub fn add(&self, child: &Child) -> Result<(), String> {
        self.0.add(child)
    }

    pub fn terminate(&self) {
        self.0.terminate();
    }
}
