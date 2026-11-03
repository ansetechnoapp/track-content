//! Owns the Job Object that bounds one CEF browser process tree.
use std::{
    os::windows::io::AsRawHandle,
    process::Child,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, ERROR_NO_MORE_FILES, GetLastError,
        HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
        },
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        },
        Threading::{
            GetCurrentProcess, GetProcessIdOfThread, OpenThread, ResumeThread,
            THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME, WaitForSingleObject,
        },
    },
};

#[cfg(test)]
use windows_sys::Win32::System::JobObjects::IsProcessInJob;

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: The handle is non-null and owned by this guard.
        unsafe { CloseHandle(self.0) };
    }
}

pub(super) struct BrowserJob(OwnedHandle);

impl BrowserJob {
    pub(super) fn create() -> Result<Self, String> {
        // A null security descriptor creates a non-inheritable handle. The job
        // has no breakaway or UI limits; descendants inherit membership.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(last_error("Création du Job Object CEF impossible"));
        }
        let job = Self(OwnedHandle(handle));
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: `limits` has the exact layout and size required by the class.
        if unsafe {
            SetInformationJobObject(
                job.0.0,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } == 0
        {
            return Err(last_error("Configuration du Job Object CEF impossible"));
        }
        Ok(job)
    }

    pub(super) fn assign_child(&self, child: &Child) -> Result<(), String> {
        let process = child.as_raw_handle() as HANDLE;
        // SAFETY: `process` is the exact process handle returned for the
        // suspended child, and the job handle grants assignment rights.
        if unsafe { AssignProcessToJobObject(self.0.0, process) } == 0 {
            return Err(last_error(
                "Assignation du processus CEF au Job Object impossible",
            ));
        }
        Ok(())
    }

    pub(super) fn duplicate_into_child(&self, child: &Child) -> Result<(), String> {
        let mut duplicate = std::ptr::null_mut();
        // Keep the job alive through normal Desktop shutdown until the root
        // helper exits. This handle is explicitly non-inheritable, so CEF
        // renderers and other descendants do not receive their own reference.
        // SAFETY: Both process handles are valid and belong to this exact
        // launched child. DuplicateHandle writes into its handle table.
        if unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                self.0.0,
                child.as_raw_handle() as HANDLE,
                &mut duplicate,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        } == 0
        {
            return Err(last_error(
                "Duplication du handle Job Object dans le processus CEF impossible",
            ));
        }
        if duplicate.is_null() {
            return Err("Le handle Job Object du processus CEF est nul.".into());
        }
        Ok(())
    }

    #[cfg(test)]
    fn contains_process(&self, process: HANDLE) -> Result<bool, String> {
        let mut is_member = 0;
        // SAFETY: Both process and job handles remain valid during this query.
        if unsafe { IsProcessInJob(process, self.0.0, &mut is_member) } == 0 {
            return Err(last_error(
                "Vérification d’appartenance au Job Object impossible",
            ));
        }
        Ok(is_member != 0)
    }

    pub(super) fn resume_initial_thread(&self, child: &Child) -> Result<(), String> {
        let process_id = child.id();
        let process = child.as_raw_handle() as HANDLE;
        if unsafe { WaitForSingleObject(process, 0) } != WAIT_TIMEOUT {
            return Err("Le processus CEF a quitté avant la reprise du thread initial.".into());
        }
        let thread_id = initial_thread_id(process_id)?;
        // SAFETY: The thread id came from a ToolHelp snapshot filtered to this
        // suspended process and is revalidated through GetProcessIdOfThread.
        let thread = unsafe {
            OpenThread(
                THREAD_SUSPEND_RESUME | THREAD_QUERY_LIMITED_INFORMATION,
                0,
                thread_id,
            )
        };
        if thread.is_null() {
            return Err(last_error("Ouverture du thread initial CEF impossible"));
        }
        let thread = OwnedHandle(thread);
        if unsafe { GetProcessIdOfThread(thread.0) } != process_id {
            return Err("Le thread initial CEF ne correspond plus au processus lancé.".into());
        }
        // The PID snapshot alone is vulnerable to reuse if the suspended child
        // exited while ToolHelp was enumerating. Recheck the exact Child handle.
        if unsafe { WaitForSingleObject(process, 0) } != WAIT_TIMEOUT {
            return Err("Le processus CEF a quitté avant la reprise du thread initial.".into());
        }
        // CREATE_SUSPENDED adds exactly one suspend count. Any other value
        // means that the launch state changed unexpectedly; the caller will
        // terminate and wait for only the Child it created.
        let previous_suspend_count = unsafe { ResumeThread(thread.0) };
        if previous_suspend_count == u32::MAX {
            return Err(last_error("Reprise du thread initial CEF impossible"));
        }
        if previous_suspend_count != 1 {
            return Err(format!(
                "Compteur de suspension initial CEF inattendu : {previous_suspend_count}."
            ));
        }
        Ok(())
    }
}

pub(super) fn terminate_spawned_child(
    child: &mut Child,
    alive: &AtomicBool,
    cause: String,
) -> String {
    alive.store(false, Ordering::Release);
    let kill_error = child.kill().err();
    let process = child.as_raw_handle() as HANDLE;
    match unsafe { WaitForSingleObject(process, 5_000) } {
        WAIT_OBJECT_0 => match child.wait() {
            Ok(_) => cause,
            Err(wait_error) => {
                format!("{cause}; le Child CEF est signalé, mais wait a échoué : {wait_error}")
            }
        },
        WAIT_TIMEOUT => format!(
            "{cause}; l’arrêt du Child CEF lancé n’a pas été confirmé après 5 s{}",
            kill_error
                .map(|error| format!(" (TerminateProcess : {error})"))
                .unwrap_or_default()
        ),
        _ => format!(
            "{cause}; l’attente bornée du Child CEF lancé a échoué : {}{}",
            std::io::Error::last_os_error(),
            kill_error
                .map(|error| format!(" (TerminateProcess : {error})"))
                .unwrap_or_default()
        ),
    }
}

fn initial_thread_id(process_id: u32) -> Result<u32, String> {
    // SAFETY: The snapshot is read-only and does not mutate process state.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot.is_null() || snapshot == INVALID_HANDLE_VALUE {
        return Err(last_error("Snapshot des threads CEF indisponible"));
    }
    let snapshot = OwnedHandle(snapshot);
    let mut entry = THREADENTRY32::default();
    entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
    // SAFETY: `entry` is initialized and writable for ToolHelp.
    if unsafe { Thread32First(snapshot.0, &mut entry) } == 0 {
        return Err(last_error("Lecture des threads CEF impossible"));
    }

    let mut initial_thread = None;
    loop {
        if entry.th32OwnerProcessID == process_id {
            if initial_thread.replace(entry.th32ThreadID).is_some() {
                return Err("Plusieurs threads existent avant la reprise du CEF.".into());
            }
        }
        // SAFETY: `entry` remains initialized and writable for ToolHelp.
        if unsafe { Thread32Next(snapshot.0, &mut entry) } == 0 {
            let error = unsafe { GetLastError() };
            if error != ERROR_NO_MORE_FILES {
                return Err(format!(
                    "Énumération des threads CEF interrompue : {}",
                    std::io::Error::from_raw_os_error(error as i32)
                ));
            }
            break;
        }
    }

    initial_thread.ok_or_else(|| "Thread initial du processus CEF introuvable.".into())
}

fn last_error(context: &str) -> String {
    format!("{context} : {}", std::io::Error::last_os_error())
}

#[cfg(test)]
mod tests {
    use super::{BrowserJob, OwnedHandle, terminate_spawned_child};
    use std::{
        fs,
        io::ErrorKind,
        os::windows::io::AsRawHandle,
        os::windows::process::CommandExt,
        process::{Child, Command, Stdio},
        sync::atomic::{AtomicBool, AtomicU64, Ordering},
        thread,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };
    use windows_sys::Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
            TerminateProcess, WaitForSingleObject,
        },
    };

    const TEST_ROLE: &str = "TRACK_CONTENT_BROWSER_JOB_TEST_ROLE";
    const TEST_MARKER: &str = "TRACK_CONTENT_BROWSER_JOB_TEST_MARKER";
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    const CREATE_SUSPENDED: u32 = 0x00000004;
    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn __browser_job_probe() {
        match std::env::var(TEST_ROLE).as_deref() {
            Ok("leaf") => loop {
                thread::sleep(Duration::from_secs(1));
            },
            Ok("root") => {
                let marker = std::path::PathBuf::from(
                    std::env::var_os(TEST_MARKER).expect("marker path"),
                );
                let temporary_marker = marker.with_extension("pid.tmp");
                let executable = std::env::current_exe().expect("test executable");
                let child = Command::new(executable)
                    .args(["--nocapture", "__browser_job_probe"])
                    .env(TEST_ROLE, "leaf")
                    .env(TEST_MARKER, &marker)
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .expect("spawn descendant probe");
                fs::write(&temporary_marker, child.id().to_string())
                    .expect("write descendant pid");
                fs::rename(&temporary_marker, marker).expect("publish descendant pid");
                loop {
                    thread::sleep(Duration::from_secs(1));
                }
            }
            _ => {}
        }
    }

    #[test]
    fn closing_job_terminates_root_and_same_executable_descendant() {
        let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let marker = std::env::temp_dir().join(format!(
            "track-cef-job-{}-{}-{}.pid",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos(),
            sequence
        ));
        let temporary_marker = marker.with_extension("pid.tmp");
        let _ = fs::remove_file(&marker);
        let _ = fs::remove_file(&temporary_marker);

        let job = BrowserJob::create().expect("create kill-on-close job");
        let executable = std::env::current_exe().expect("test executable");
        let mut root = TestChildGuard(
            Command::new(executable)
                .args(["--nocapture", "__browser_job_probe"])
                .env(TEST_ROLE, "root")
                .env(TEST_MARKER, &marker)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
                .spawn()
                .expect("spawn suspended root probe"),
        );
        let root_pid = root.0.id();
        if let Err(error) = job.assign_child(&root.0) {
            panic!(
                "assign root to job: {}",
                terminate_spawned_child_for_test(&mut root.0, error)
            );
        }
        if let Err(error) = job.resume_initial_thread(&root.0) {
            panic!(
                "resume root initial thread: {}",
                terminate_spawned_child_for_test(&mut root.0, error)
            );
        }
        if let Err(error) = job.duplicate_into_child(&root.0) {
            panic!(
                "duplicate job into root: {}",
                terminate_spawned_child_for_test(&mut root.0, error)
            );
        }

        let deadline = Instant::now() + Duration::from_secs(10);
        let leaf_pid = loop {
            match fs::read_to_string(&marker) {
                Ok(pid) => match pid.trim().parse::<u32>() {
                    Ok(pid) if pid != 0 => break pid,
                    _ => {}
                },
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => panic!("read leaf marker: {error}"),
            }
            assert!(
                Instant::now() < deadline,
                "leaf probe did not publish a valid pid"
            );
            thread::sleep(Duration::from_millis(20));
        };
        let root_handle = OwnedHandle(open_process_handle(root_pid));
        let leaf_handle = OwnedHandle(open_process_handle(leaf_pid));
        assert!(
            job.contains_process(root_handle.0)
                .expect("query root membership")
        );
        assert!(
            job.contains_process(leaf_handle.0)
                .expect("query leaf membership")
        );
        drop(job);

        let root_survived_desktop_handle =
            unsafe { WaitForSingleObject(root_handle.0, 0) } == WAIT_TIMEOUT;
        let leaf_survived_desktop_handle =
            unsafe { WaitForSingleObject(leaf_handle.0, 0) } == WAIT_TIMEOUT;
        if root_survived_desktop_handle {
            let _ = root.0.kill();
        }
        let root_exited_after_shutdown =
            unsafe { WaitForSingleObject(root_handle.0, 5_000) } == WAIT_OBJECT_0;
        let leaf_exited_with_job =
            unsafe { WaitForSingleObject(leaf_handle.0, 5_000) } == WAIT_OBJECT_0;
        if !root_exited_after_shutdown {
            let _ = unsafe { TerminateProcess(root_handle.0, 1) };
            let _ = unsafe { WaitForSingleObject(root_handle.0, 5_000) };
        }
        if !leaf_exited_with_job {
            let _ = unsafe { TerminateProcess(leaf_handle.0, 1) };
            let _ = unsafe { WaitForSingleObject(leaf_handle.0, 5_000) };
        }
        assert!(
            root_survived_desktop_handle,
            "Desktop dropping its Job handle must preserve the running helper"
        );
        assert!(
            leaf_survived_desktop_handle,
            "Desktop dropping its Job handle must preserve the helper descendant"
        );
        assert!(
            root_exited_after_shutdown,
            "the explicitly closed root helper must exit"
        );
        assert!(
            leaf_exited_with_job,
            "closing the root helper's Job handle must terminate its descendant"
        );
        let _ = fs::remove_file(marker);
        let _ = fs::remove_file(temporary_marker);
    }

    fn open_process_handle(process_id: u32) -> HANDLE {
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE,
                0,
                process_id,
            )
        };
        assert!(
            !handle.is_null(),
            "open process {process_id}: {}",
            std::io::Error::last_os_error()
        );
        handle
    }

    fn terminate_spawned_child_for_test(child: &mut Child, cause: String) -> String {
        let alive = AtomicBool::new(true);
        terminate_spawned_child(child, &alive, cause)
    }

    struct TestChildGuard(Child);

    impl Drop for TestChildGuard {
        fn drop(&mut self) {
            if self.0.try_wait().ok().flatten().is_none() {
                let _ = self.0.kill();
                let _ = unsafe { WaitForSingleObject(self.0.as_raw_handle() as HANDLE, 5_000) };
            }
            let _ = self.0.try_wait();
        }
    }
}
