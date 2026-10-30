//! Bounded recovery for a CEF helper orphaned by a vanished Desktop parent.
use super::SessionRecord;
use std::time::{Duration, Instant};

const GRACEFUL_CLOSE_WAIT: Duration = Duration::from_secs(5);
const TERMINATION_WAIT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum WaitOutcome {
    Exited,
    TimedOut,
    Canceled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RecoveryOutcome {
    Recovered,
    Canceled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TerminationOutcome {
    AlreadyExited,
    IdentityChanged,
    Requested,
    Canceled,
}

pub(super) fn saved_parent_identity_matches(
    expected_pid: u32,
    expected_created_at: u64,
    observed: Option<(u32, u64)>,
) -> bool {
    expected_pid != 0
        && expected_created_at != 0
        && observed == Some((expected_pid, expected_created_at))
}

pub(super) fn legacy_parent_predates_helper(
    parent_created_at: u64,
    helper_created_at: u64,
) -> bool {
    parent_created_at != 0 && helper_created_at != 0 && parent_created_at <= helper_created_at
}

/// Injectable process/window operations keep the orphan policy testable without
/// starting CEF or terminating a real process.
pub(super) trait RecoveryBackend {
    fn parent_absence_reason(
        &mut self,
        record: &SessionRecord,
    ) -> Result<Option<&'static str>, String>;
    fn request_graceful_close(&mut self, record: &SessionRecord) -> Result<bool, String>;
    fn wait_for_exit(
        &mut self,
        timeout: Duration,
        canceled: &dyn Fn() -> bool,
    ) -> Result<WaitOutcome, String>;
    fn terminate_exact_orphan(
        &mut self,
        record: &SessionRecord,
        canceled: &dyn Fn() -> bool,
    ) -> Result<TerminationOutcome, String>;
}

pub(super) fn recover_orphan<B: RecoveryBackend>(
    record: &SessionRecord,
    backend: &mut B,
    canceled: &dyn Fn() -> bool,
) -> Result<RecoveryOutcome, String> {
    let started = Instant::now();
    if canceled() {
        eprintln!(
            "[cef-profile-recovery] orphan pid={} result=canceled phase=before_recovery",
            record.process_id
        );
        return Ok(RecoveryOutcome::Canceled);
    }
    let Some(parent_reason) = backend.parent_absence_reason(record)? else {
        return Err(format!(
            "Le composant CEF précédent (PID {}) reste associé à sa fenêtre hôte; récupération annulée.",
            record.process_id
        ));
    };
    if matches!(
        parent_reason,
        "helper_already_exited" | "helper_exited_during_owner_inspection"
    ) {
        eprintln!(
            "[cef-profile-recovery] orphan pid={} result=already_exited proof={parent_reason} elapsed_ms={}",
            record.process_id,
            started.elapsed().as_millis()
        );
        return Ok(RecoveryOutcome::Recovered);
    }
    if canceled() {
        eprintln!(
            "[cef-profile-recovery] orphan pid={} result=canceled phase=before_close_request",
            record.process_id
        );
        return Ok(RecoveryOutcome::Canceled);
    }

    let graceful_close_posted = backend.request_graceful_close(record)?;
    eprintln!(
        "[cef-profile-recovery] orphan pid={} parent={} graceful_close_posted={} action=wait_graceful",
        record.process_id, parent_reason, graceful_close_posted
    );
    match backend.wait_for_exit(GRACEFUL_CLOSE_WAIT, canceled)? {
        WaitOutcome::Exited => {
            eprintln!(
                "[cef-profile-recovery] orphan pid={} result=already_exited phase=graceful_wait elapsed_ms={}",
                record.process_id,
                started.elapsed().as_millis()
            );
            return Ok(RecoveryOutcome::Recovered);
        }
        WaitOutcome::Canceled => {
            eprintln!(
                "[cef-profile-recovery] orphan pid={} result=canceled phase=graceful_wait elapsed_ms={}",
                record.process_id,
                started.elapsed().as_millis()
            );
            return Ok(RecoveryOutcome::Canceled);
        }
        WaitOutcome::TimedOut => {}
    }
    if canceled() {
        eprintln!(
            "[cef-profile-recovery] orphan pid={} result=canceled phase=before_termination_check",
            record.process_id
        );
        return Ok(RecoveryOutcome::Canceled);
    }
    // The exact helper identity was verified before entry and the parent is
    // rechecked immediately before the only forceful action.
    let Some(parent_reason) = backend.parent_absence_reason(record)? else {
        return Err(format!(
            "Le parent Desktop du composant CEF (PID {}) est redevenu actif; récupération annulée.",
            record.process_id
        ));
    };
    match backend.terminate_exact_orphan(record, canceled)? {
        TerminationOutcome::AlreadyExited => {
            eprintln!(
                "[cef-profile-recovery] orphan pid={} result=already_exited phase=before_termination elapsed_ms={}",
                record.process_id,
                started.elapsed().as_millis()
            );
            return Ok(RecoveryOutcome::Recovered);
        }
        TerminationOutcome::IdentityChanged => {
            eprintln!(
                "[cef-profile-recovery] orphan pid={} result=identity_changed phase=before_termination elapsed_ms={}",
                record.process_id,
                started.elapsed().as_millis()
            );
            return Ok(RecoveryOutcome::Recovered);
        }
        TerminationOutcome::Canceled => {
            eprintln!(
                "[cef-profile-recovery] orphan pid={} result=canceled phase=before_termination elapsed_ms={}",
                record.process_id,
                started.elapsed().as_millis()
            );
            return Ok(RecoveryOutcome::Canceled);
        }
        TerminationOutcome::Requested => eprintln!(
            "[cef-profile-recovery] orphan pid={} parent={} action=termination_requested elapsed_ms={}",
            record.process_id,
            parent_reason,
            started.elapsed().as_millis()
        ),
    }
    match backend.wait_for_exit(TERMINATION_WAIT, canceled)? {
        WaitOutcome::Exited => {
            eprintln!(
                "[cef-profile-recovery] orphan pid={} result=terminated elapsed_ms={}",
                record.process_id,
                started.elapsed().as_millis()
            );
            Ok(RecoveryOutcome::Recovered)
        }
        WaitOutcome::Canceled => {
            eprintln!(
                "[cef-profile-recovery] orphan pid={} result=canceled phase=termination_wait elapsed_ms={}",
                record.process_id,
                started.elapsed().as_millis()
            );
            Ok(RecoveryOutcome::Canceled)
        }
        WaitOutcome::TimedOut => Err(format!(
            "Le composant CEF orphelin (PID {}) n’a pas quitté après sa fermeture gracieuse et la récupération bornée.",
            record.process_id
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::path::PathBuf;

    struct FakeRecovery {
        parent_absence: VecDeque<Result<Option<&'static str>, String>>,
        close_posted: bool,
        waits: VecDeque<WaitOutcome>,
        wait_timeouts: Vec<Duration>,
        terminated: bool,
    }

    impl RecoveryBackend for FakeRecovery {
        fn parent_absence_reason(
            &mut self,
            _record: &SessionRecord,
        ) -> Result<Option<&'static str>, String> {
            self.parent_absence
                .pop_front()
                .unwrap_or(Ok(Some("hwnd_invalid")))
        }

        fn request_graceful_close(&mut self, _record: &SessionRecord) -> Result<bool, String> {
            Ok(self.close_posted)
        }

        fn wait_for_exit(
            &mut self,
            timeout: Duration,
            canceled: &dyn Fn() -> bool,
        ) -> Result<WaitOutcome, String> {
            self.wait_timeouts.push(timeout);
            if canceled() {
                return Ok(WaitOutcome::Canceled);
            }
            Ok(self.waits.pop_front().unwrap_or(WaitOutcome::TimedOut))
        }

        fn terminate_exact_orphan(
            &mut self,
            _record: &SessionRecord,
            canceled: &dyn Fn() -> bool,
        ) -> Result<TerminationOutcome, String> {
            if canceled() {
                return Ok(TerminationOutcome::Canceled);
            }
            self.terminated = true;
            Ok(TerminationOutcome::Requested)
        }
    }

    fn record() -> SessionRecord {
        SessionRecord {
            schema_version: 5,
            executable: PathBuf::from("track-content-browser.exe"),
            runtime_identity: None,
            process_id: 47364,
            process_created_at: 42,
            window: Some(11477966),
            parent_window: 14418512,
            parent_process_id: 27608,
            parent_process_created_at: 7,
            controlled: true,
            requested_bounds: None,
        }
    }

    #[test]
    fn graceful_close_recovers_orphan_without_termination() {
        let mut fake = FakeRecovery {
            parent_absence: VecDeque::from([Ok(Some("hwnd_invalid"))]),
            close_posted: true,
            waits: VecDeque::from([WaitOutcome::Exited]),
            wait_timeouts: Vec::new(),
            terminated: false,
        };

        let result = recover_orphan(&record(), &mut fake, &|| false).unwrap();

        assert_eq!(result, RecoveryOutcome::Recovered);
        assert!(!fake.terminated);
    }

    #[test]
    fn only_verified_orphan_after_graceful_timeout_is_terminated() {
        let mut fake = FakeRecovery {
            parent_absence: VecDeque::from([Ok(Some("hwnd_invalid")), Ok(Some("hwnd_invalid"))]),
            close_posted: true,
            waits: VecDeque::from([WaitOutcome::TimedOut, WaitOutcome::Exited]),
            wait_timeouts: Vec::new(),
            terminated: false,
        };

        let result = recover_orphan(&record(), &mut fake, &|| false).unwrap();

        assert_eq!(result, RecoveryOutcome::Recovered);
        assert!(fake.terminated);
        assert_eq!(
            fake.wait_timeouts,
            vec![Duration::from_secs(5), Duration::from_secs(30)]
        );
    }

    #[test]
    fn an_already_exited_helper_is_not_reported_as_terminated() {
        let mut fake = FakeRecovery {
            parent_absence: VecDeque::from([Ok(Some("helper_already_exited"))]),
            close_posted: false,
            waits: VecDeque::new(),
            wait_timeouts: Vec::new(),
            terminated: false,
        };

        assert_eq!(
            recover_orphan(&record(), &mut fake, &|| false).unwrap(),
            RecoveryOutcome::Recovered
        );
        assert!(!fake.terminated);
        assert!(fake.wait_timeouts.is_empty());
    }

    #[test]
    fn active_parent_or_cancellation_never_terminates() {
        let mut active_parent = FakeRecovery {
            parent_absence: VecDeque::from([Ok(None)]),
            close_posted: true,
            waits: VecDeque::new(),
            wait_timeouts: Vec::new(),
            terminated: false,
        };
        assert!(recover_orphan(&record(), &mut active_parent, &|| false).is_err());
        assert!(!active_parent.terminated);

        let mut canceled = FakeRecovery {
            parent_absence: VecDeque::from([Ok(Some("hwnd_invalid"))]),
            close_posted: true,
            waits: VecDeque::from([WaitOutcome::TimedOut]),
            wait_timeouts: Vec::new(),
            terminated: false,
        };
        assert_eq!(
            recover_orphan(&record(), &mut canceled, &|| true).unwrap(),
            RecoveryOutcome::Canceled
        );
        assert!(!canceled.terminated);
    }

    #[test]
    fn parent_verification_error_never_reaches_termination() {
        let mut fake = FakeRecovery {
            parent_absence: VecDeque::from([Err("owner PID could not be queried".into())]),
            close_posted: true,
            waits: VecDeque::new(),
            wait_timeouts: Vec::new(),
            terminated: false,
        };

        assert!(recover_orphan(&record(), &mut fake, &|| false).is_err());
        assert!(!fake.terminated);
    }

    #[test]
    fn a_parent_that_returns_during_graceful_wait_prevents_termination() {
        let mut fake = FakeRecovery {
            parent_absence: VecDeque::from([Ok(Some("hwnd_invalid")), Ok(None)]),
            close_posted: true,
            waits: VecDeque::from([WaitOutcome::TimedOut]),
            wait_timeouts: Vec::new(),
            terminated: false,
        };

        assert!(recover_orphan(&record(), &mut fake, &|| false).is_err());
        assert!(!fake.terminated);
    }

    #[test]
    fn saved_parent_identity_is_checked_without_an_hwnd() {
        assert!(saved_parent_identity_matches(27608, 7, Some((27608, 7))));
        assert!(!saved_parent_identity_matches(27608, 7, Some((27608, 8))));
        assert!(!saved_parent_identity_matches(27608, 7, None));
    }

    #[test]
    fn legacy_parent_pid_reuse_after_the_helper_birth_is_not_live() {
        assert!(legacy_parent_predates_helper(7, 42));
        assert!(legacy_parent_predates_helper(42, 42));
        assert!(!legacy_parent_predates_helper(43, 42));
        assert!(!legacy_parent_predates_helper(0, 42));
    }

    #[test]
    fn cancellation_is_rechecked_before_the_termination_operation() {
        use std::cell::Cell;

        let mut fake = FakeRecovery {
            parent_absence: VecDeque::from([Ok(Some("hwnd_invalid")), Ok(Some("hwnd_invalid"))]),
            close_posted: true,
            waits: VecDeque::from([WaitOutcome::TimedOut]),
            wait_timeouts: Vec::new(),
            terminated: false,
        };
        let calls = Cell::new(0);
        let canceled = || {
            let next = calls.get() + 1;
            calls.set(next);
            next >= 4
        };

        assert_eq!(
            recover_orphan(&record(), &mut fake, &canceled).unwrap(),
            RecoveryOutcome::Canceled
        );
        assert!(!fake.terminated);
    }
}
