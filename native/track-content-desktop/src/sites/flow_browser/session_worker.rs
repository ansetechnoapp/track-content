use super::{
    FlowSession, SessionRecord, SessionStartRequest, SessionStartResult, SessionWorkerCommand,
    SessionWorkerEvent, profile, read_record, write_record,
};
use super::{embed, windows};
use eframe::egui;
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
fn send_start_result(
    sender: &SyncSender<Result<SessionStartResult, String>>,
    ctx: &egui::Context,
    result: Result<SessionStartResult, String>,
) {
    let _ = sender.send(result);
    ctx.request_repaint();
}

pub(super) fn run_session_worker(
    request: SessionStartRequest,
    cancel: Arc<AtomicBool>,
    worker_receiver: Receiver<SessionWorkerCommand>,
    worker_sender: SyncSender<SessionWorkerCommand>,
    event_sender: SyncSender<SessionWorkerEvent>,
    event_receiver: Receiver<SessionWorkerEvent>,
    start_sender: SyncSender<Result<SessionStartResult, String>>,
    ctx: egui::Context,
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
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            send_start_result(
                &start_sender,
                &ctx,
                Err(
                    "Le profil navigateur est déjà utilisé par une autre fenêtre Track Content."
                        .into(),
                ),
            );
            return;
        }
        Err(TryLockError::Error(error)) => {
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
    if let Some(record) = prior_record
        && let Some(process) = match windows::BrowserProcess::open_after_profile_lock(
            record.process_id,
            &record.executable,
        ) {
            Ok(process) => process,
            Err(error) => {
                drop(lock);
                send_start_result(&start_sender, &ctx, Err(error));
                return;
            }
        }
        && process.created_at == record.process_created_at
    {
        drop(lock);
        send_start_result(
            &start_sender,
            &ctx,
            Err("Le précédent composant navigateur ferme encore son profil; réessaie dans un instant.".into()),
        );
        return;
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
        vec![super::super::browser_tabs::PageState {
            url: "about:blank".to_owned(),
            session_id: super::super::browser_sessions::DEFAULT_SESSION_ID.to_owned(),
        }]
    } else {
        request.startup_pages
    };
    let Some(initial_page) = startup_pages.first().cloned() else {
        drop(lock);
        send_start_result(
            &start_sender,
            &ctx,
            Err("Aucune page initiale à ouvrir.".into()),
        );
        return;
    };
    let restore_plan =
        (startup_pages.len() > 1).then(|| (startup_pages.clone(), request.active_index));
    let (component, mut child, executable, config_file) = match Component::start(
        request.parent_window,
        request.initial_bounds,
        profile.clone(),
        initial_page.url,
        initial_page.session_id,
        request.session_ids,
        request.controlled,
        restore_plan,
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
    let record = SessionRecord {
        schema_version: 4,
        executable,
        runtime_identity: embed::runtime_identity().ok().cloned(),
        process_id: component.pid,
        process_created_at,
        window: None,
        parent_window: request.parent_window,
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
    ctx: egui::Context,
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

fn supervise_child(
    child: &mut std::process::Child,
    lock: File,
    alive: Arc<AtomicBool>,
    worker_receiver: Option<Receiver<SessionWorkerCommand>>,
    config_file: ConfigFile,
    record_path: PathBuf,
    event_sender: SyncSender<SessionWorkerEvent>,
    ctx: egui::Context,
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
