//! Thread superviseur Rust événementiel (`tc-dispatch-supervisor`).
//!
//! - Dort sur `Condvar::wait()` quand aucun job n'est prêt ni différé (**0 % CPU, 0 écriture SQLite**).
//! - Réveillé instantanément in-process (`notify_global_wake`) ou cross-process (`cli_notify`).
//! - Implémente le démarrage Option B (mémorisation `Actif / Pause` + récupération crash
//!   `effect_indeterminate` + délai de grâce 5 s annulable en 1 clic).

use super::store::DispatchStore;
use super::{
    DEFAULT_STARTUP_GRACE_MS, DispatchJobRecord, DispatchSummary, JobStatus, QueueLane,
    SupervisorMode, disk_guard, now_ms, register_cef_lease, register_ui_lease, release_cef_lease,
    release_ui_lease,
};
use crate::events::{EventHub, PushEvent};
use serde_json::{Value, json};
use std::sync::{
    Arc, Condvar, Mutex, OnceLock, RwLock,
    atomic::{AtomicBool, AtomicI64, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

/// Résultat renvoyé par un exécuteur de job branché sur le Superviseur (Lots 2/3).
#[derive(Clone, Debug)]
pub enum JobExecutionOutcome {
    Completed(Value),
    Waiting {
        status: JobStatus,
        reason_fr: String,
        not_before_ms: i64,
    },
    Failed {
        code: String,
        message: String,
        retry_after_ms: Option<i64>,
    },
}

/// Contrat d'exécuteur plug-in permettant à `tc-studio` (Lot 2) et `memory_index` (Lot 3)
/// de traiter les jobs `dispatch_jobs` sans aucune dépendance circulaire vers `tc-core`.
pub trait DispatchJobExecutor: Send + Sync + 'static {
    fn execute(&self, job: &DispatchJobRecord) -> JobExecutionOutcome;
}

struct WakeSignal {
    seq: Mutex<u64>,
    cv: Condvar,
}

impl WakeSignal {
    fn new() -> Self {
        Self {
            seq: Mutex::new(0),
            cv: Condvar::new(),
        }
    }

    fn notify(&self) {
        let mut guard = self
            .seq
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = guard.wrapping_add(1);
        self.cv.notify_all();
    }

    fn wait_until(&self, observed: u64, timeout: Option<Duration>) -> u64 {
        let guard = self
            .seq
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *guard != observed {
            return *guard;
        }
        let next_guard = match timeout {
            Some(dur) => self
                .cv
                .wait_timeout(guard, dur)
                .map(|(g, _)| g)
                .unwrap_or_else(|e| e.into_inner().0),
            None => self
                .cv
                .wait(guard)
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        };
        *next_guard
    }
}

static GLOBAL_WAKE: OnceLock<WakeSignal> = OnceLock::new();
static GLOBAL_EXECUTOR: OnceLock<RwLock<Option<Arc<dyn DispatchJobExecutor>>>> = OnceLock::new();
static GRACE_DEADLINE_MS: AtomicI64 = AtomicI64::new(0);
static SUPERVISOR_STARTED: AtomicBool = AtomicBool::new(false);
static SUPERVISOR_SHUTDOWN: AtomicBool = AtomicBool::new(false);

fn global_wake() -> &'static WakeSignal {
    GLOBAL_WAKE.get_or_init(WakeSignal::new)
}

fn global_executor_slot() -> &'static RwLock<Option<Arc<dyn DispatchJobExecutor>>> {
    GLOBAL_EXECUTOR.get_or_init(|| RwLock::new(None))
}

pub fn register_global_executor(executor: Arc<dyn DispatchJobExecutor>) {
    let mut guard = global_executor_slot()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = Some(executor);
    notify_global_wake();
}

pub fn notify_global_wake() {
    global_wake().notify();
}

pub fn current_grace_remaining_ms() -> u64 {
    let deadline = GRACE_DEADLINE_MS.load(Ordering::Acquire);
    if deadline <= 0 {
        return 0;
    }
    let rem = deadline.saturating_sub(now_ms());
    if rem <= 0 {
        GRACE_DEADLINE_MS.store(0, Ordering::Release);
        0
    } else {
        rem as u64
    }
}

/// Annule le délai de grâce de 5 s au démarrage en basculant immédiatement en Pause.
pub fn cancel_startup_grace_to_paused() -> Result<DispatchSummary, String> {
    GRACE_DEADLINE_MS.store(0, Ordering::Release);
    let mut store = DispatchStore::open()?;
    store.set_mode(SupervisorMode::Paused)?;
    notify_global_wake();
    store.summary(0)
}

pub fn request_shutdown() {
    SUPERVISOR_SHUTDOWN.store(true, Ordering::Release);
    notify_global_wake();
}

/// Démarre le thread superviseur unique (idempotent).
pub fn ensure_started(hub: Option<Arc<EventHub>>) {
    if SUPERVISOR_STARTED.swap(true, Ordering::AcqRel) {
        notify_global_wake();
        return;
    }
    SUPERVISOR_SHUTDOWN.store(false, Ordering::Release);

    let _ = thread::Builder::new()
        .name("tc-dispatch-supervisor".to_owned())
        .spawn(move || run_supervisor_loop(hub));
}

fn run_supervisor_loop(hub: Option<Arc<EventHub>>) {
    // 1. Passe de récupération crash + nettoyage CDP orphelin au démarrage.
    let _ = disk_guard::cleanup_stale_cdp_temp_dirs(Duration::from_secs(3_600));
    if let Ok(mut store) = DispatchStore::open() {
        let _ = store.recover_orphaned_jobs_on_boot();
        let mode = store.get_mode().unwrap_or(SupervisorMode::Paused);
        let has_ready = store.has_ready_jobs(now_ms()).unwrap_or(false);
        if mode == SupervisorMode::Active && has_ready {
            GRACE_DEADLINE_MS.store(
                now_ms().saturating_add(DEFAULT_STARTUP_GRACE_MS as i64),
                Ordering::Release,
            );
            broadcast_summary(&store, hub.as_ref());
        }
    }

    let mut observed_seq: u64 = 0;
    let mut last_broadcast = Instant::now() - Duration::from_secs(10);

    while !SUPERVISOR_SHUTDOWN.load(Ordering::Acquire) {
        let wait_timeout = match step_once(hub.as_ref(), &mut last_broadcast) {
            Ok(next_timeout) => next_timeout,
            Err(_) => Some(Duration::from_secs(5)),
        };

        if SUPERVISOR_SHUTDOWN.load(Ordering::Acquire) {
            break;
        }
        observed_seq = global_wake().wait_until(observed_seq, wait_timeout);
    }
}

fn step_once(
    hub: Option<&Arc<EventHub>>,
    last_broadcast: &mut Instant,
) -> Result<Option<Duration>, String> {
    let now = now_ms();
    let grace_rem = current_grace_remaining_ms();
    if grace_rem > 0 {
        return Ok(Some(Duration::from_millis(grace_rem.min(1_000))));
    }

    let mut store = DispatchStore::open()?;
    let promoted = store.promote_due_waiting_jobs(now)?;
    let mode = store.get_mode()?;

    if mode == SupervisorMode::Paused {
        if promoted > 0 {
            maybe_broadcast_summary(&store, hub, last_broadcast);
        }
        return Ok(None);
    }

    // En mode Drain, on ne réclame aucun nouveau job ; dès que running == 0, passage auto en Pause.
    if mode == SupervisorMode::Drain {
        let summary = store.summary(0)?;
        if summary.running_count == 0 {
            store.set_mode(SupervisorMode::Paused)?;
            broadcast_summary(&store, hub);
            return Ok(None);
        }
        return Ok(Some(Duration::from_secs(2)));
    }

    // Mode Active : vérifier l'exécuteur enregistré avant de réclamer.
    let executor = global_executor_slot()
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();

    let Some(executor) = executor else {
        // Aucun exécuteur branché pour le moment : dormir sans consommer de CPU.
        return Ok(None);
    };

    let disk_status = disk_guard::check_default_disk_guard();
    let my_pid = std::process::id();
    let mut dispatched_any = false;

    for lane in QueueLane::ALL {
        if lane == QueueLane::MediaHeavy && disk_status.blocked {
            continue;
        }
        while let Some(job) = store.claim_next_ready(lane, my_pid, now_ms())? {
            dispatched_any = true;
            spawn_job_worker(job, Arc::clone(&executor), hub.cloned());
        }
    }

    if dispatched_any || promoted > 0 {
        maybe_broadcast_summary(&store, hub, last_broadcast);
    }

    let next_wake = store.next_delayed_wakeup_ms(now_ms())?;
    Ok(next_wake.map(|ts| {
        let delta = ts.saturating_sub(now_ms()).max(250) as u64;
        Duration::from_millis(delta)
    }))
}

fn spawn_job_worker(
    job: DispatchJobRecord,
    executor: Arc<dyn DispatchJobExecutor>,
    hub: Option<Arc<EventHub>>,
) {
    let job_id = job.job_id.clone();
    let lane_label = format!("{:?}", job.queue_lane);
    let trace_id = crate::observability::new_trace_id("job");
    let requires_cef = job.requires_cef || job.queue_lane == QueueLane::CefBound;
    let requires_ui = job.requires_ui_webview;

    if requires_cef {
        register_cef_lease(&job_id, 600_000);
    }
    if requires_ui {
        register_ui_lease(&job_id, 600_000);
    }

    let _ = thread::Builder::new()
        .name(format!("tc-job-{}", &job_id[..job_id.len().min(12)]))
        .spawn(move || {
            let started = Instant::now();
            crate::observability::emit_event(
                "info",
                "dispatch_supervisor",
                "job.started",
                &trace_id,
                json!({
                    "job_id": job_id,
                    "lane": lane_label,
                    "requires_cef": requires_cef,
                    "requires_ui": requires_ui,
                }),
            );

            let outcome = executor.execute(&job);
            let elapsed_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;

            if requires_cef {
                release_cef_lease(&job_id);
            }
            if requires_ui {
                release_ui_lease(&job_id);
            }

            if let Ok(mut store) = DispatchStore::open() {
                match outcome {
                    JobExecutionOutcome::Completed(val) => {
                        crate::observability::emit_event(
                            "info",
                            "dispatch_supervisor",
                            "job.completed",
                            &trace_id,
                            json!({
                                "job_id": job_id,
                                "lane": lane_label,
                                "elapsed_ms": elapsed_ms,
                            }),
                        );
                        let _ = store.complete_job(&job_id, val);
                    }
                    JobExecutionOutcome::Waiting {
                        status,
                        reason_fr,
                        not_before_ms,
                    } => {
                        crate::observability::emit_event(
                            "info",
                            "dispatch_supervisor",
                            "job.waiting",
                            &trace_id,
                            json!({
                                "job_id": job_id,
                                "lane": lane_label,
                                "elapsed_ms": elapsed_ms,
                                "not_before_ms": not_before_ms,
                            }),
                        );
                        let _ = store.mark_waiting(&job_id, status, &reason_fr, not_before_ms);
                    }
                    JobExecutionOutcome::Failed {
                        code,
                        message,
                        retry_after_ms,
                    } => {
                        crate::observability::emit_event(
                            "error",
                            "dispatch_supervisor",
                            "job.failed",
                            &trace_id,
                            json!({
                                "job_id": job_id,
                                "lane": lane_label,
                                "elapsed_ms": elapsed_ms,
                                "code": code,
                                "retry_after_ms": retry_after_ms,
                            }),
                        );
                        let _ = store.fail_job(&job_id, &code, &message, retry_after_ms);
                    }
                }
                broadcast_summary(&store, hub.as_ref());
            }
            notify_global_wake();
        });
}

fn maybe_broadcast_summary(
    store: &DispatchStore,
    hub: Option<&Arc<EventHub>>,
    last_broadcast: &mut Instant,
) {
    if last_broadcast.elapsed() < Duration::from_millis(500) {
        return;
    }
    *last_broadcast = Instant::now();
    broadcast_summary(store, hub);
}

fn broadcast_summary(store: &DispatchStore, hub: Option<&Arc<EventHub>>) {
    let Some(hub) = hub else {
        return;
    };
    if let Ok(summary) = store.summary(current_grace_remaining_ms()) {
        hub.broadcast(&PushEvent::new(
            "dispatch.summary.changed",
            json!({ "summary": summary }),
        ));
    }
}
