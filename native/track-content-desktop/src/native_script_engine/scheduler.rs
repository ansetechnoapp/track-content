//! Ordonnanceur de ressources natif compatible sur disque avec `tools/resource-scheduler.mjs`.
//! Partage le dossier `work/resource-scheduler`, `scheduler.lock` et `leases/<uuid>.json`.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use super::catalog::ResolvedResources;

const MIB: u64 = 1024 * 1024;
const STALE_MUTEX_RECOVERY_MS: u64 = 30_000;
const DEFAULT_WAIT_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemLimits {
    pub total_memory_mi_b: u64,
    pub minimum_free_memory_mi_b: u64,
    pub cpu_threads: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LeaseRecord {
    id: String,
    pid: u32,
    #[serde(default)]
    pids: Vec<u32>,
    resources: ResolvedResources,
    created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MutexRecord {
    pid: u32,
    token: String,
    #[serde(rename = "createdAt")]
    created_at: u64,
}

pub struct NativeResourceScheduler {
    root: PathBuf,
    leases_dir: PathBuf,
    mutex_path: PathBuf,
}

pub struct ActiveLeaseGuard {
    root: PathBuf,
    leases_dir: PathBuf,
    mutex_path: PathBuf,
    lease_id: String,
    resources: ResolvedResources,
}

impl ActiveLeaseGuard {
    pub fn child_env(&self) -> Vec<(String, String)> {
        let payload = json!({
            "id": self.lease_id,
            "resources": self.resources,
        });
        let threads = self.resources.cpu_threads.to_string();
        vec![
            ("TRACK_CONTENT_RESOURCE_LEASE".to_owned(), payload.to_string()),
            (
                "TRACK_RESOURCE_SCHEDULER_DIR".to_owned(),
                self.root.to_string_lossy().into_owned(),
            ),
            ("TRACK_CONTENT_RESERVED_CPU_THREADS".to_owned(), threads.clone()),
            ("OMP_NUM_THREADS".to_owned(), threads.clone()),
            ("MKL_NUM_THREADS".to_owned(), threads.clone()),
            ("OPENBLAS_NUM_THREADS".to_owned(), threads.clone()),
            ("NUMEXPR_NUM_THREADS".to_owned(), threads.clone()),
            ("TF_NUM_INTRAOP_THREADS".to_owned(), threads),
            ("TF_NUM_INTEROP_THREADS".to_owned(), "1".to_owned()),
        ]
    }
}

impl Drop for ActiveLeaseGuard {
    fn drop(&mut self) {
        let cancel = AtomicBool::new(false);
        let target = self.leases_dir.join(format!("{}.json", self.lease_id));
        if let Ok(_guard) = acquire_mutex(&self.root, &self.mutex_path, &cancel, Some(Duration::from_secs(3))) {
            let _ = fs::remove_file(&target);
        } else {
            let _ = fs::remove_file(&target);
        }
    }
}

struct MutexGuard {
    path: PathBuf,
    token: String,
}

impl Drop for MutexGuard {
    fn drop(&mut self) {
        if let Ok(raw) = fs::read_to_string(&self.path)
            && let Ok(rec) = serde_json::from_str::<MutexRecord>(&raw)
            && rec.token == self.token
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub fn now_iso8601() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn file_age_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|mtime| SystemTime::now().duration_since(mtime).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(windows)]
#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[cfg(windows)]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
}

#[cfg(windows)]
fn system_memory_mib() -> (u64, u64) {
    let mut status = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok != 0 {
        (status.ull_total_phys / MIB, status.ull_avail_phys / MIB)
    } else {
        (16 * 1024, 8 * 1024)
    }
}

#[cfg(not(windows))]
fn system_memory_mib() -> (u64, u64) {
    (16 * 1024, 8 * 1024)
}

fn configured_u64(name: &str, fallback: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v >= 1)
        .unwrap_or(fallback)
}

fn process_is_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        const STILL_ACTIVE: u32 = 259;
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut exit_code: u32 = 0;
            let ok = GetExitCodeProcess(handle, &mut exit_code);
            CloseHandle(handle);
            ok != 0 && exit_code == STILL_ACTIVE
        }
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

pub fn default_scheduler_root(data_dir: &Path) -> PathBuf {
    if let Ok(explicit) = std::env::var("TRACK_RESOURCE_SCHEDULER_DIR")
        && !explicit.trim().is_empty()
    {
        return PathBuf::from(explicit.trim());
    }
    if let Ok(primary) = crate::worktree_runtime::primary_root() {
        return primary.join("work").join("resource-scheduler");
    }
    data_dir.join("resource-scheduler")
}

fn acquire_mutex(
    root: &Path,
    mutex_path: &Path,
    cancel: &AtomicBool,
    max_wait: Option<Duration>,
) -> Result<MutexGuard, String> {
    fs::create_dir_all(root)
        .map_err(|err| format!("Impossible de créer le dossier scheduler : {err}"))?;
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Attente de ressources annulée.".to_owned());
        }
        let token = Uuid::new_v4().to_string();
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(mutex_path)
        {
            Ok(mut file) => {
                let rec = MutexRecord {
                    pid: std::process::id(),
                    token: token.clone(),
                    created_at: now_epoch_ms(),
                };
                if let Ok(bytes) = serde_json::to_vec(&rec) {
                    let _ = file.write_all(&bytes);
                }
                return Ok(MutexGuard {
                    path: mutex_path.to_path_buf(),
                    token,
                });
            }
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::PermissionDenied
                ) =>
            {
                let age = file_age_ms(mutex_path);
                let stale = match fs::read_to_string(mutex_path)
                    .ok()
                    .and_then(|raw| serde_json::from_str::<MutexRecord>(&raw).ok())
                {
                    Some(owner) => (!process_is_alive(owner.pid) && age > 1_000) || age > STALE_MUTEX_RECOVERY_MS,
                    None => age > STALE_MUTEX_RECOVERY_MS,
                };
                if stale {
                    let _ = fs::remove_file(mutex_path);
                    continue;
                }
                if let Some(limit) = max_wait
                    && started.elapsed() >= limit
                {
                    return Err("Verrou scheduler occupé trop longtemps.".to_owned());
                }
                thread::sleep(Duration::from_millis(40));
            }
            Err(err) => {
                return Err(format!("Impossible de créer scheduler.lock : {err}"));
            }
        }
    }
}

fn read_leases_locked(leases_dir: &Path) -> Result<Vec<LeaseRecord>, String> {
    fs::create_dir_all(leases_dir)
        .map_err(|err| format!("Impossible de créer le dossier leases : {err}"))?;
    let mut active = Vec::new();
    let entries = fs::read_dir(leases_dir)
        .map_err(|err| format!("Impossible de lire les baux actifs : {err}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        match fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<LeaseRecord>(&raw).ok())
        {
            Some(lease) => {
                let alive = if lease.pids.is_empty() {
                    process_is_alive(lease.pid)
                } else {
                    lease.pids.iter().any(|pid| process_is_alive(*pid))
                };
                if alive {
                    active.push(lease);
                } else {
                    let _ = fs::remove_file(&path);
                }
            }
            None => {
                if file_age_ms(&path) > STALE_MUTEX_RECOVERY_MS {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }
    Ok(active)
}

fn write_lease_atomic(leases_dir: &Path, lease: &LeaseRecord) -> Result<(), String> {
    fs::create_dir_all(leases_dir)
        .map_err(|err| format!("Impossible de créer le dossier leases : {err}"))?;
    let target = leases_dir.join(format!("{}.json", lease.id));
    let pending = leases_dir.join(format!("{}.json.{}.pending", lease.id, Uuid::new_v4()));
    let mut bytes = serde_json::to_vec(lease)
        .map_err(|err| format!("Sérialisation du bail impossible : {err}"))?;
    bytes.push(b'\n');
    fs::write(&pending, &bytes)
        .map_err(|err| format!("Écriture temporaire du bail impossible : {err}"))?;
    if let Err(err) = fs::rename(&pending, &target) {
        let _ = fs::remove_file(&pending);
        return Err(format!("Validation atomique du bail impossible : {err}"));
    }
    Ok(())
}

impl NativeResourceScheduler {
    pub fn new(root: PathBuf) -> Self {
        let leases_dir = root.join("leases");
        let mutex_path = root.join("scheduler.lock");
        Self {
            root,
            leases_dir,
            mutex_path,
        }
    }

    pub fn limits(&self) -> (SystemLimits, u64) {
        let (total_mem, avail_mem) = system_memory_mib();
        let logical = thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1)
            .max(1);
        let min_free = configured_u64("TRACK_RESOURCE_MIN_FREE_MIB", 4096);
        let cpu_threads = configured_u64("TRACK_RESOURCE_CPU_THREADS", u64::from(logical)) as u32;
        (
            SystemLimits {
                total_memory_mi_b: total_mem,
                minimum_free_memory_mi_b: min_free,
                cpu_threads: cpu_threads.max(1),
            },
            avail_mem,
        )
    }

    pub fn status(&self) -> Result<Value, String> {
        let (limits, available_memory_mi_b) = self.limits();
        let cancel = AtomicBool::new(false);
        let _guard = acquire_mutex(&self.root, &self.mutex_path, &cancel, Some(Duration::from_secs(10)))?;
        let leases = read_leases_locked(&self.leases_dir)?;
        let active: Vec<Value> = leases
            .into_iter()
            .map(|l| {
                let pids = if l.pids.is_empty() { vec![l.pid] } else { l.pids };
                json!({
                    "id": l.id,
                    "resources": l.resources,
                    "createdAt": l.created_at,
                    "pids": pids,
                })
            })
            .collect();
        Ok(json!({
            "limits": limits,
            "availableMemoryMiB": available_memory_mi_b,
            "active": active,
        }))
    }

    pub fn acquire_lease<F>(
        &self,
        request: &ResolvedResources,
        wait_timeout: Option<Duration>,
        cancel: &AtomicBool,
        mut on_event: F,
    ) -> Result<ActiveLeaseGuard, String>
    where
        F: FnMut(bool),
    {
        let (limits, _) = self.limits();
        let memory_budget = limits
            .total_memory_mi_b
            .saturating_sub(limits.minimum_free_memory_mi_b);
        if request.memory_mi_b > memory_budget {
            return Err(format!(
                "La tâche demande {} Mio, au-dessus du budget disponible après réserve ({memory_budget} Mio).",
                request.memory_mi_b
            ));
        }
        if request.cpu_threads > limits.cpu_threads {
            return Err(format!(
                "La tâche demande {} threads CPU, au-dessus du plafond configuré ({}).",
                request.cpu_threads, limits.cpu_threads
            ));
        }

        let deadline = Instant::now() + wait_timeout.unwrap_or(DEFAULT_WAIT_TIMEOUT);
        let mut waiting = false;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("Attente de ressources annulée.".to_owned());
            }
            let acquired = {
                let _guard = acquire_mutex(&self.root, &self.mutex_path, cancel, None)?;
                let current = read_leases_locked(&self.leases_dir)?;
                let reserved_mem: u64 = current.iter().map(|l| l.resources.memory_mi_b).sum();
                let reserved_cpu: u32 = current.iter().map(|l| l.resources.cpu_threads).sum();
                let reserved_locks: HashSet<&str> = current
                    .iter()
                    .flat_map(|l| l.resources.locks.iter().map(String::as_str))
                    .collect();
                let (_, avail_mem) = self.limits();
                let enough_budget = reserved_mem.saturating_add(request.memory_mi_b) <= memory_budget
                    && reserved_cpu.saturating_add(request.cpu_threads) <= limits.cpu_threads;
                let enough_free = avail_mem >= limits.minimum_free_memory_mi_b.saturating_add(request.memory_mi_b);
                let locks_ok = request
                    .locks
                    .iter()
                    .all(|lock| !reserved_locks.contains(lock.as_str()));
                if enough_budget && enough_free && locks_ok {
                    let lease = LeaseRecord {
                        id: Uuid::new_v4().to_string(),
                        pid: std::process::id(),
                        pids: vec![std::process::id()],
                        resources: request.clone(),
                        created_at: now_iso8601(),
                    };
                    write_lease_atomic(&self.leases_dir, &lease)?;
                    Some(lease)
                } else {
                    None
                }
            };

            if let Some(lease) = acquired {
                on_event(true);
                return Ok(ActiveLeaseGuard {
                    root: self.root.clone(),
                    leases_dir: self.leases_dir.clone(),
                    mutex_path: self.mutex_path.clone(),
                    lease_id: lease.id,
                    resources: lease.resources,
                });
            }

            if Instant::now() >= deadline {
                return Err(
                    "La tâche est restée en attente trop longtemps; la mémoire ou les ressources demandées ne sont pas disponibles."
                        .to_owned(),
                );
            }
            if !waiting {
                waiting = true;
                on_event(false);
            }
            thread::sleep(Duration::from_millis(250));
        }
    }
}

pub fn process_is_running(pid: u32) -> bool {
    process_is_alive(pid)
}
