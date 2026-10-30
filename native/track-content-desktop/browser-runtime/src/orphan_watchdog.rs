//! Keeps this CEF process from outliving its exact Desktop owner.
//!
//! The watchdog asks the CEF UI loop to close first. If the parent process or
//! its IPC peer has gone away and CEF does not finish within the grace period,
//! the watchdog terminates only this process through its current-process handle.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, WAIT_TIMEOUT},
    System::Threading::{
        GetCurrentProcess, OpenProcess, PROCESS_SYNCHRONIZE, TerminateProcess, WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow},
};

const POLL_INTERVAL: Duration = Duration::from_millis(100);
const CLOSE_GRACE_PERIOD: Duration = Duration::from_secs(15);
const ORPHAN_EXIT_CODE: u32 = 0xE1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PolicyAction {
    KeepAlive,
    RequestClose,
    WaitForShutdown,
    TerminateSelf,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OrphanReason {
    ParentProcessExited,
    IpcDisconnected,
    ParentAndIpcLost,
}

impl OrphanReason {
    fn as_str(self) -> &'static str {
        match self {
            Self::ParentProcessExited => "parent_process_exited",
            Self::IpcDisconnected => "ipc_disconnected",
            Self::ParentAndIpcLost => "parent_and_ipc_disconnected",
        }
    }
}

/// Pure lifecycle policy. `now` and all health inputs are supplied by the
/// caller so the grace boundary can be checked without sleeping or Win32.
struct LifecyclePolicy {
    grace_period: Duration,
    close_deadline: Option<Instant>,
    reason: Option<OrphanReason>,
}

impl LifecyclePolicy {
    fn new(grace_period: Duration) -> Self {
        Self {
            grace_period,
            close_deadline: None,
            reason: None,
        }
    }

    fn poll(
        &mut self,
        now: Instant,
        parent_process_alive: bool,
        ipc_connected: bool,
        shutdown_complete: bool,
    ) -> PolicyAction {
        if shutdown_complete {
            return PolicyAction::Finished;
        }

        let Some(deadline) = self.close_deadline else {
            if parent_process_alive && ipc_connected {
                return PolicyAction::KeepAlive;
            }
            self.reason = Some(match (parent_process_alive, ipc_connected) {
                (false, false) => OrphanReason::ParentAndIpcLost,
                (false, true) => OrphanReason::ParentProcessExited,
                (true, false) => OrphanReason::IpcDisconnected,
                (true, true) => unreachable!("healthy owner and IPC were handled above"),
            });
            self.close_deadline = Some(now + self.grace_period);
            return PolicyAction::RequestClose;
        };

        if now >= deadline {
            PolicyAction::TerminateSelf
        } else {
            PolicyAction::WaitForShutdown
        }
    }
}

struct ParentProcess {
    // Store the opaque handles as integers so the owner record is Send on
    // Windows and can be moved into the dedicated watchdog thread.
    process: usize,
    window: usize,
    process_id: u32,
}

impl ParentProcess {
    fn process_alive(&self) -> bool {
        // SAFETY: `process` is an owned process handle opened with
        // PROCESS_SYNCHRONIZE and remains valid for the watchdog's lifetime.
        unsafe { WaitForSingleObject(self.process as HANDLE, 0) == WAIT_TIMEOUT }
    }

    fn owner_window_matches(&self) -> bool {
        let mut process_id = 0;
        let window = self.window as HWND;
        // SAFETY: These Win32 queries do not take ownership of the HWND and
        // only write the process id into this local variable.
        unsafe {
            IsWindow(window) != 0
                && GetWindowThreadProcessId(window, &mut process_id) != 0
                && process_id == self.process_id
        }
    }
}

impl Drop for ParentProcess {
    fn drop(&mut self) {
        // SAFETY: This is the one owned process handle opened in `start`.
        unsafe {
            CloseHandle(self.process as HANDLE);
        }
    }
}

struct SharedState {
    stop: AtomicBool,
    shutdown_complete: AtomicBool,
}

pub(crate) struct Watchdog {
    shared: Arc<SharedState>,
    thread: Option<JoinHandle<()>>,
}

impl Watchdog {
    pub(crate) fn start(window: u64, process_id: u32) -> Result<Self, String> {
        // Revalidate the HWND/PID after opening the process handle. This
        // prevents a stale HWND or reused PID from becoming the watched owner.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, process_id) };
        if process.is_null() {
            return Err(format!(
                "Handle de synchronisation du parent CEF indisponible : {}",
                std::io::Error::last_os_error()
            ));
        }
        let parent = ParentProcess {
            process: process as usize,
            window: window as usize,
            process_id,
        };
        if !parent.owner_window_matches() || !parent.process_alive() {
            return Err("Fenêtre propriétaire CEF devenue indisponible.".into());
        }

        let shared = Arc::new(SharedState {
            stop: AtomicBool::new(false),
            shutdown_complete: AtomicBool::new(false),
        });
        let thread_state = Arc::clone(&shared);
        let watcher = thread::Builder::new()
            .name("track-cef-parent-watchdog".into())
            .spawn(move || watch_parent(parent, thread_state))
            .map_err(|error| format!("Démarrage du watchdog CEF impossible : {error}"))?;

        Ok(Self {
            shared,
            thread: Some(watcher),
        })
    }

    pub(crate) fn shutdown_complete(&self) {
        self.shared.shutdown_complete.store(true, Ordering::Release);
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn watch_parent(parent: ParentProcess, shared: Arc<SharedState>) {
    let mut policy = LifecyclePolicy::new(CLOSE_GRACE_PERIOD);
    loop {
        if shared.stop.load(Ordering::Acquire) {
            return;
        }

        let action = policy.poll(
            Instant::now(),
            parent.process_alive(),
            crate::host::ipc_connected(),
            shared.shutdown_complete.load(Ordering::Acquire),
        );
        match action {
            PolicyAction::KeepAlive | PolicyAction::WaitForShutdown => {}
            PolicyAction::RequestClose => {
                let reason = policy
                    .reason
                    .expect("orphan reason is set with the first close request");
                let deadline = policy
                    .close_deadline
                    .expect("close deadline is set with the first close request");
                eprintln!(
                    "CEF watchdog: reason={} close_requested=true grace={:?} deadline={deadline:?}",
                    reason.as_str(),
                    CLOSE_GRACE_PERIOD
                );
                crate::host::request_orphan_close();
            }
            PolicyAction::TerminateSelf => {
                let reason = policy
                    .reason
                    .expect("orphan reason is set before forced termination");
                let deadline = policy
                    .close_deadline
                    .expect("close deadline is set before forced termination");
                eprintln!(
                    "CEF watchdog: reason={} grace_expired={:?} deadline={deadline:?}; terminating own process",
                    reason.as_str(),
                    CLOSE_GRACE_PERIOD
                );
                // SAFETY: GetCurrentProcess returns this browser process's
                // pseudo-handle. No parent, sibling helper, or other process
                // handle is ever passed to TerminateProcess.
                unsafe {
                    if TerminateProcess(GetCurrentProcess(), ORPHAN_EXIT_CODE) == 0 {
                        eprintln!("Le watchdog CEF n’a pas pu arrêter son propre processus.");
                        std::process::abort();
                    }
                }
                return;
            }
            PolicyAction::Finished => return,
        }
        thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::{LifecyclePolicy, PolicyAction};
    use std::time::{Duration, Instant};

    const GRACE: Duration = Duration::from_secs(15);

    #[test]
    fn active_parent_and_ipc_never_start_a_shutdown_deadline() {
        let start = Instant::now();
        let mut policy = LifecyclePolicy::new(GRACE);

        for seconds in [0, 15, 60, 60 * 60] {
            assert_eq!(
                policy.poll(start + Duration::from_secs(seconds), true, true, false),
                PolicyAction::KeepAlive
            );
        }
    }

    #[test]
    fn ipc_loss_requests_close_then_terminates_only_after_grace() {
        let start = Instant::now();
        let mut policy = LifecyclePolicy::new(GRACE);

        assert_eq!(
            policy.poll(start, true, false, false),
            PolicyAction::RequestClose
        );
        assert_eq!(
            policy.poll(start + GRACE - Duration::from_millis(1), true, false, false),
            PolicyAction::WaitForShutdown
        );
        assert_eq!(
            policy.poll(start + GRACE, true, false, false),
            PolicyAction::TerminateSelf
        );
    }

    #[test]
    fn parent_exit_requests_close_even_if_the_ipc_socket_is_still_open() {
        let start = Instant::now();
        let mut policy = LifecyclePolicy::new(GRACE);

        assert_eq!(
            policy.poll(start, false, true, false),
            PolicyAction::RequestClose
        );
        assert_eq!(
            policy.poll(start + GRACE, false, true, false),
            PolicyAction::TerminateSelf
        );
    }

    #[test]
    fn completed_shutdown_suppresses_the_force_termination_fallback() {
        let start = Instant::now();
        let mut policy = LifecyclePolicy::new(GRACE);
        assert_eq!(
            policy.poll(start, false, false, false),
            PolicyAction::RequestClose
        );

        assert_eq!(
            policy.poll(start + GRACE, false, false, true),
            PolicyAction::Finished
        );
    }
}
