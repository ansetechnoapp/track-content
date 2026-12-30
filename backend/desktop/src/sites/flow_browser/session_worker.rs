use super::{
    FlowSession, SessionRecord, SessionStartRequest, SessionStartResult, SessionWorkerCommand,
    SessionWorkerEvent, profile, read_record, write_record,
};
use super::{embed, windows};
use crate::host_window::HostWakeup;
use embed::{Component, ConfigFile, protocol::Command};
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

const PROFILE_LOCK_WAIT: Duration = Duration::from_secs(30);

fn should_purge_stale_session_record(record: &SessionRecord) -> bool {
    record
        .runtime_identity
        .as_ref()
        .is_some_and(|runtime| runtime.protocol_version != embed::protocol::PROTOCOL_VERSION)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProfileLockWait {
    Acquired,
    TimedOut,
    Canceled,
}

fn wait_for_profile_lock(
    lock: &File,
    canceled: &dyn Fn() -> bool,
) -> Result<ProfileLockWait, String> {
    wait_for_profile_lock_with(
        PROFILE_LOCK_WAIT,
        || match lock.try_lock() {
            Ok(()) => Ok(true),
            Err(TryLockError::WouldBlock) => Ok(false),
            Err(TryLockError::Error(error)) => Err(error.to_string()),
        },
        canceled,
        thread::sleep,
    )
}

fn wait_for_profile_lock_with(
    timeout: Duration,
    mut try_lock: impl FnMut() -> Result<bool, String>,
    canceled: &dyn Fn() -> bool,
    mut sleep: impl FnMut(Duration),
) -> Result<ProfileLockWait, String> {
    let started = Instant::now();
    loop {
        if canceled() {
            return Ok(ProfileLockWait::Canceled);
        }
        if try_lock()? {
            let elapsed = started.elapsed().as_millis();
            if elapsed > 0 {
                eprintln!("[cef-profile-lock] acquired elapsed_ms={elapsed}");
            }
            return Ok(ProfileLockWait::Acquired);
        }
        let elapsed = started.elapsed();
        if elapsed >= timeout {
            eprintln!(
                "[cef-profile-lock] result=timeout elapsed_ms={}",
                elapsed.as_millis()
            );
            return Ok(ProfileLockWait::TimedOut);
        }
        sleep((timeout - elapsed).min(Duration::from_millis(100)));
    }
}

fn send_start_result(
    sender: &SyncSender<Result<SessionStartResult, String>>,
    ctx: &HostWakeup,
    result: Result<SessionStartResult, String>,
) {
    let _ = sender.send(result);
    ctx.request_repaint();
}

fn select_initial_startup_page(
    startup_pages: &[super::StartupPage],
    active_index: usize,
) -> (usize, super::StartupPage) {
    let index = active_index.min(startup_pages.len().saturating_sub(1));
    (index, startup_pages[index].clone())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_session_worker(
    request: SessionStartRequest,
    cancel: Arc<AtomicBool>,
    worker_receiver: Receiver<SessionWorkerCommand>,
    worker_sender: SyncSender<SessionWorkerCommand>,
    event_sender: SyncSender<SessionWorkerEvent>,
    event_receiver: Receiver<SessionWorkerEvent>,
    start_sender: SyncSender<Result<SessionStartResult, String>>,
    ctx: HostWakeup,
) {
    let canceled = || cancel.load(Ordering::Acquire);
    if canceled() {
        send_start_result(
            &start_sender,
            &ctx,
            Ok(SessionStartResult {
                generation: request.generation,
                session: None,
                error: None,
            }),
        );
        return;
    }

    let profile = match profile() {
        Ok(profile) => profile,
        Err(error) => {
            send_start_result(&start_sender, &ctx, Err(error));
            return;
        }
    };
    if let Err(error) = fs::create_dir_all(&profile) {
        send_start_result(&start_sender, &ctx, Err(error.to_string()));
        return;
    }
    let lock = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(profile.join("session.lock"))
    {
        Ok(lock) => lock,
        Err(error) => {
            send_start_result(&start_sender, &ctx, Err(error.to_string()));
            return;
        }
    };
    match wait_for_profile_lock(&lock, &canceled) {
        Ok(ProfileLockWait::Acquired) => {}
        Ok(ProfileLockWait::Canceled) => {
            send_start_result(
                &start_sender,
                &ctx,
                Ok(SessionStartResult {
                    generation: request.generation,
                    session: None,
                    error: None,
                }),
            );
            return;
        }
        Ok(ProfileLockWait::TimedOut) => {
            send_start_result(
                &start_sender,
                &ctx,
                Err("Le profil navigateur est resté verrouillé pendant 30 secondes; aucun nouveau composant n’a été lancé.".into()),
            );
            return;
        }
        Err(error) => {
            send_start_result(
                &start_sender,
                &ctx,
                Err(format!(
                    "Verrou du profil navigateur inaccessible : {error}"
                )),
            );
            return;
        }
    }
    if canceled() {
        drop(lock);
        send_start_result(
            &start_sender,
            &ctx,
            Ok(SessionStartResult {
                generation: request.generation,
                session: None,
                error: None,
            }),
        );
        return;
    }

    let record_path = profile.join("session.json");
    let prior_record = match read_record(&record_path) {
        Ok(record) => record,
        Err(error) => {
            drop(lock);
            send_start_result(&start_sender, &ctx, Err(error));
            return;
        }
    };
    if let Some(record) = prior_record {
        let prior_identity = match windows::BrowserProcess::open_after_profile_lock(
            record.process_id,
            &record.executable,
            &canceled,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                drop(lock);
                send_start_result(&start_sender, &ctx, Err(error));
                return;
            }
        };
        let process = match prior_identity {
            windows::ProfileIdentityOutcome::Matching(process)
                if process.created_at == record.process_created_at =>
            {
                Some(process)
            }
            windows::ProfileIdentityOutcome::Matching(process) => {
                drop(process);
                eprintln!(
                    "[cef-profile-identity] pid={} result=identity_changed proof=creation_time_mismatch",
                    record.process_id
                );
                None
            }
            windows::ProfileIdentityOutcome::PidInvalid => {
                eprintln!(
                    "[cef-profile-identity] pid={} result=already_exited proof=invalid_pid",
                    record.process_id
                );
                None
            }
            windows::ProfileIdentityOutcome::AlreadyExited => {
                eprintln!(
                    "[cef-profile-identity] pid={} result=already_exited proof=signaled_process_handle",
                    record.process_id
                );
                None
            }
            windows::ProfileIdentityOutcome::DifferentProcess => {
                eprintln!(
                    "[cef-profile-identity] pid={} result=identity_changed proof=executable_mismatch",
                    record.process_id
                );
                None
            }
            windows::ProfileIdentityOutcome::Canceled => {
                eprintln!(
                    "[cef-profile-identity] pid={} result=canceled phase=identity_read",
                    record.process_id
                );
                drop(lock);
                send_start_result(
                    &start_sender,
                    &ctx,
                    Ok(SessionStartResult {
                        generation: request.generation,
                        session: None,
                        error: None,
                    }),
                );
                return;
            }
        };
        if let Some(process) = process {
            let mut recovery = windows::ProfileRecoveryBackend::new(process);
            match super::profile_recovery::recover_orphan(&record, &mut recovery, &canceled) {
                Ok(super::profile_recovery::RecoveryOutcome::Recovered) => {}
                Ok(super::profile_recovery::RecoveryOutcome::Canceled) => {
                    drop(lock);
                    send_start_result(
                        &start_sender,
                        &ctx,
                        Ok(SessionStartResult {
                            generation: request.generation,
                            session: None,
                            error: None,
                        }),
                    );
                    return;
                }
                Err(error) => {
                    drop(lock);
                    send_start_result(&start_sender, &ctx, Err(error));
                    return;
                }
            }
        } else if should_purge_stale_session_record(&record) {
            eprintln!(
                "[cef-profile-identity] pid={} result=purged_stale_protocol protocol_version={:?} expected={}",
                record.process_id,
                record
                    .runtime_identity
                    .as_ref()
                    .map(|runtime| runtime.protocol_version),
                embed::protocol::PROTOCOL_VERSION
            );
            let _ = fs::remove_file(&record_path);
        }
    }
    match fs::remove_file(profile.join("DevToolsActivePort")) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            drop(lock);
            send_start_result(&start_sender, &ctx, Err(error.to_string()));
            return;
        }
    }
    if canceled() {
        drop(lock);
        send_start_result(
            &start_sender,
            &ctx,
            Ok(SessionStartResult {
                generation: request.generation,
                session: None,
                error: None,
            }),
        );
        return;
    }

    let startup_pages = if request.startup_pages.is_empty() {
        vec![super::StartupPage::eager(
            super::super::browser_tabs::PageState::new(
                super::BROWSER_HOME_URL,
                super::super::browser_sessions::DEFAULT_SESSION_ID,
            ),
        )]
    } else {
        request.startup_pages
    };
    let (initial_index, initial_page) =
        select_initial_startup_page(&startup_pages, request.active_index);
    let restore_plan = (startup_pages.len() > 1).then(|| (startup_pages.clone(), initial_index));
    let surface_policy = if request.controlled {
        None
    } else {
        match super::native_downloads::surface_policy(&profile) {
            Ok(policy) => Some(policy),
            Err(error) => {
                drop(lock);
                send_start_result(&start_sender, &ctx, Err(error));
                return;
            }
        }
    };
    let synced_catalog = match super::super::browser_extensions::sync_webstore_extensions(
        &profile,
        &request.session_ids,
    ) {
        Ok(report) => Some(report.catalog),
        Err(error) => {
            eprintln!("[browser-extensions] startup sync skipped: {error}");
            super::super::browser_extensions::load_catalog(&profile).ok()
        }
    };
    let (shared_extension_dirs, loaded_extension_ids) =
        super::super::browser_extensions::prepare_launch(&profile);
    let (component, mut child, executable, config_file) = match Component::start_with_surface_policy(
        request.parent_window,
        request.initial_bounds,
        profile.clone(),
        initial_page.state.url,
        initial_page.state.session_id,
        request.session_ids,
        request.controlled,
        restore_plan,
        surface_policy,
        request.appearance,
        shared_extension_dirs,
        ctx.clone(),
    ) {
        Ok(started) => started,
        Err(error) => {
            drop(lock);
            send_start_result(&start_sender, &ctx, Err(error));
            return;
        }
    };

    let process_created_at = match windows::BrowserProcess::open(child.id(), &executable) {
        Ok(Some(process)) => process.created_at,
        Ok(None) => {
            finish_failed_start(
                "Le composant Chromium s’est fermé au lancement.".into(),
                request.generation,
                child,
                component,
                lock,
                config_file,
                record_path,
                worker_receiver,
                worker_sender,
                event_receiver,
                start_sender,
                event_sender,
                ctx,
            );
            return;
        }
        Err(error) => {
            finish_failed_start(
                error,
                request.generation,
                child,
                component,
                lock,
                config_file,
                record_path,
                worker_receiver,
                worker_sender,
                event_receiver,
                start_sender,
                event_sender,
                ctx,
            );
            return;
        }
    };
    let parent_process_id = std::process::id();
    let parent_process_created_at = match windows::current_process_created_at() {
        Ok(created_at) => created_at,
        Err(error) => {
            finish_failed_start(
                error,
                request.generation,
                child,
                component,
                lock,
                config_file,
                record_path,
                worker_receiver,
                worker_sender,
                event_receiver,
                start_sender,
                event_sender,
                ctx,
            );
            return;
        }
    };
    let record = SessionRecord {
        schema_version: 5,
        executable,
        runtime_identity: embed::runtime_identity().ok().cloned(),
        process_id: component.pid,
        process_created_at,
        window: None,
        parent_window: request.parent_window,
        parent_process_id,
        parent_process_created_at,
        controlled: request.controlled,
        requested_bounds: Some(component.requested_bounds()),
    };
    if let Err(error) = write_record(&record_path, &record) {
        finish_failed_start(
            error,
            request.generation,
            child,
            component,
            lock,
            config_file,
            record_path,
            worker_receiver,
            worker_sender,
            event_receiver,
            start_sender,
            event_sender,
            ctx,
        );
        return;
    }

    let alive = Arc::clone(&component.alive);
    let session = FlowSession {
        component,
        record: Some(record),
        started_at: Instant::now(),
        view_created: false,
        worker_sender: worker_sender.clone(),
        worker_events: event_receiver,
        pending_record: None,
        record_in_flight: None,
        record_sequence: 0,
        record_retry_at: None,
        record_flush_at: None,
        loaded_extension_ids,
        extensions_catalog: synced_catalog,
    };
    drop(worker_sender);
    send_start_result(
        &start_sender,
        &ctx,
        Ok(SessionStartResult {
            generation: request.generation,
            session: Some(session),
            error: None,
        }),
    );
    supervise_child(
        &mut child,
        lock,
        alive,
        Some(worker_receiver),
        config_file,
        record_path,
        event_sender,
        ctx,
    );
}

#[allow(clippy::too_many_arguments)]
fn finish_failed_start(
    error: String,
    generation: u64,
    mut child: std::process::Child,
    component: Component,
    lock: File,
    config_file: ConfigFile,
    record_path: PathBuf,
    worker_receiver: Receiver<SessionWorkerCommand>,
    worker_sender: SyncSender<SessionWorkerCommand>,
    event_receiver: Receiver<SessionWorkerEvent>,
    start_sender: SyncSender<Result<SessionStartResult, String>>,
    event_sender: SyncSender<SessionWorkerEvent>,
    ctx: HostWakeup,
) {
    let alive = Arc::clone(&component.alive);
    let _ = component.send(Command::Close);
    let session = FlowSession {
        component,
        record: None,
        started_at: Instant::now(),
        view_created: false,
        worker_sender,
        worker_events: event_receiver,
        pending_record: None,
        record_in_flight: None,
        record_sequence: 0,
        record_retry_at: None,
        record_flush_at: None,
        loaded_extension_ids: std::collections::HashSet::new(),
        extensions_catalog: None,
    };
    send_start_result(
        &start_sender,
        &ctx,
        Ok(SessionStartResult {
            generation,
            session: Some(session),
            error: Some(error),
        }),
    );
    supervise_child(
        &mut child,
        lock,
        alive,
        Some(worker_receiver),
        config_file,
        record_path,
        event_sender,
        ctx,
    );
}

#[allow(clippy::too_many_arguments)]
fn supervise_child(
    child: &mut std::process::Child,
    lock: File,
    alive: Arc<AtomicBool>,
    worker_receiver: Option<Receiver<SessionWorkerCommand>>,
    config_file: ConfigFile,
    record_path: PathBuf,
    event_sender: SyncSender<SessionWorkerEvent>,
    ctx: HostWakeup,
) {
    let mut reported_wait_error = false;
    let mut commands_disconnected = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(error) => {
                if !reported_wait_error {
                    let _ = event_sender.try_send(SessionWorkerEvent::Error(format!(
                        "État du processus CEF indisponible; le verrou du profil reste conservé : {error}"
                    )));
                    ctx.request_repaint();
                    reported_wait_error = true;
                }
            }
        }
        if !commands_disconnected && let Some(worker_receiver) = &worker_receiver {
            match worker_receiver.recv_timeout(Duration::from_millis(120)) {
                Ok(SessionWorkerCommand::WriteRecord { sequence, record }) => {
                    let result = write_record(&record_path, &record);
                    let _ =
                        event_sender.send(SessionWorkerEvent::RecordWritten { sequence, result });
                    ctx.request_repaint();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => commands_disconnected = true,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        } else {
            thread::sleep(Duration::from_millis(120));
        }
    }
    drop(lock);
    drop(config_file);
    alive.store(false, Ordering::Release);
    let _ = event_sender.try_send(SessionWorkerEvent::Exited);
    ctx.request_repaint();
}

#[cfg(test)]
mod profile_lock_tests {
    use super::{ProfileLockWait, wait_for_profile_lock_with};
    use std::time::Duration;

    #[test]
    fn waits_for_owner_to_release_the_profile_lock() {
        let mut attempts = 0;
        let result = wait_for_profile_lock_with(
            Duration::from_secs(1),
            || {
                attempts += 1;
                Ok(attempts >= 3)
            },
            &|| false,
            |_| {},
        )
        .unwrap();

        assert_eq!(result, ProfileLockWait::Acquired);
        assert_eq!(attempts, 3);
    }

    #[test]
    fn cancels_profile_lock_wait_without_relaunching() {
        let result =
            wait_for_profile_lock_with(Duration::from_secs(30), || Ok(false), &|| true, |_| {})
                .unwrap();

        assert_eq!(result, ProfileLockWait::Canceled);
    }

    #[test]
    fn lock_wait_timeout_is_bounded() {
        let result =
            wait_for_profile_lock_with(Duration::ZERO, || Ok(false), &|| false, |_| {}).unwrap();

        assert_eq!(result, ProfileLockWait::TimedOut);
    }

    #[test]
    fn stale_protocol_session_record_is_marked_for_purge() {
        use super::super::{SessionRecord, embed};
        use std::path::PathBuf;

        let mut record = SessionRecord {
            schema_version: 5,
            executable: PathBuf::from("track-content-browser.exe"),
            runtime_identity: Some(embed::RuntimeIdentity {
                root: PathBuf::from("runtime"),
                cef: "cef".into(),
                chromium: "chr".into(),
                protocol_version: embed::protocol::PROTOCOL_VERSION.saturating_sub(1),
                offscreen_renderer: false,
                hashes: std::collections::BTreeMap::new(),
            }),
            process_id: 100,
            process_created_at: 200,
            window: None,
            parent_window: 1,
            parent_process_id: 2,
            parent_process_created_at: 3,
            controlled: true,
            requested_bounds: None,
        };
        assert!(super::should_purge_stale_session_record(&record));

        record.runtime_identity.as_mut().unwrap().protocol_version =
            embed::protocol::PROTOCOL_VERSION;
        assert!(!super::should_purge_stale_session_record(&record));
    }

    #[test]
    fn session_worker_starts_active_index_page_not_index_zero() {
        use super::super::super::browser_tabs::PageState;
        use super::super::StartupPage;
        let pages = vec![
            StartupPage::lazy(PageState::new("https://example.org/0", "default")),
            StartupPage::lazy(PageState::new("https://example.org/1", "default")),
            StartupPage::lazy(PageState::new("https://example.org/2", "work")),
            StartupPage::lazy(PageState::new("https://example.org/3", "work")),
        ];
        let (index, selected) = super::select_initial_startup_page(&pages, 3);
        assert_eq!(index, 3);
        assert_eq!(selected.state.url, "https://example.org/3");
        assert_eq!(selected.state.session_id, "work");
    }
}
