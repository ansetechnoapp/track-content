import { randomUUID } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { mkdir, open, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { AsyncLocalStorage } from "node:async_hooks";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPOSITORY_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));

function primaryWorktreeRoot() {
  try {
    const output = execFileSync("git", ["-C", REPOSITORY_ROOT, "worktree", "list", "--porcelain"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      windowsHide: true,
    });
    const entries = [];
    let entry = null;
    for (const line of output.split(/\r?\n/u)) {
      if (line.startsWith("worktree ")) {
        if (entry) entries.push(entry);
        entry = { root: line.slice("worktree ".length), prunable: false };
      } else if (entry && line.startsWith("prunable ")) {
        entry.prunable = true;
      }
    }
    if (entry) entries.push(entry);
    const active = entries.filter((candidate) => !candidate.prunable && existsSync(candidate.root));
    return { primaryRoot: active[0]?.root || null, entries: active };
  } catch {
    return { primaryRoot: null, entries: [] };
  }
}

function currentWorktreeRoot(entries) {
  if (entries.length === 1) {
    const onlyRoot = path.resolve(entries[0].root);
    const repoResolved = path.resolve(REPOSITORY_ROOT);
    const same = process.platform === "win32"
      ? onlyRoot.toLowerCase() === repoResolved.toLowerCase()
      : onlyRoot === repoResolved;
    if (same) return onlyRoot;
  }
  try {
    return execFileSync("git", ["-C", REPOSITORY_ROOT, "rev-parse", "--show-toplevel"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      windowsHide: true,
    }).trim();
  } catch {
    return REPOSITORY_ROOT;
  }
}

function rootEnvValue(root, key) {
  try {
    const contents = readFileSync(path.join(root, ".env"), "utf8").replace(/^\uFEFF/u, "");
    for (const line of contents.split(/\r?\n/u)) {
      const match = line.trim().match(/^(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/u);
      if (!match || match[1] !== key) continue;
      let value = match[2].trim();
      if ((value.startsWith("\"") && value.endsWith("\"")) || (value.startsWith("'") && value.endsWith("'"))) {
        value = value.slice(1, -1);
      } else {
        value = value.replace(/\s+#.*$/u, "").trim();
      }
      return value || null;
    }
  } catch {
    return null;
  }
  return null;
}

let cachedSchedulerPaths = null;

function schedulerPaths() {
  if (cachedSchedulerPaths) return cachedSchedulerPaths;
  const { primaryRoot: PRIMARY_WORKTREE_ROOT, entries } = primaryWorktreeRoot();
  const CURRENT_WORKTREE_ROOT = currentWorktreeRoot(entries);
  const schedulerOwnerRoot = PRIMARY_WORKTREE_ROOT || CURRENT_WORKTREE_ROOT;
  const primaryWorktreeIsCurrent = !PRIMARY_WORKTREE_ROOT
    || (process.platform === "win32"
      ? path.resolve(CURRENT_WORKTREE_ROOT).toLowerCase() === path.resolve(PRIMARY_WORKTREE_ROOT).toLowerCase()
      : path.resolve(CURRENT_WORKTREE_ROOT) === path.resolve(PRIMARY_WORKTREE_ROOT));
  const configuredSchedulerRoot = rootEnvValue(schedulerOwnerRoot, "TRACK_RESOURCE_SCHEDULER_DIR")
    || (primaryWorktreeIsCurrent ? process.env.TRACK_RESOURCE_SCHEDULER_DIR : null);
  const DEFAULT_SCHEDULER_ROOT = PRIMARY_WORKTREE_ROOT
    ? path.join(PRIMARY_WORKTREE_ROOT, "work", "resource-scheduler")
    : process.env.TRACK_CONTENT_DESKTOP_DATA_DIR
      ? path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, "resource-scheduler")
      : path.join(REPOSITORY_ROOT, "work/resource-scheduler");
  const root = path.resolve(
    configuredSchedulerRoot
      ? path.isAbsolute(configuredSchedulerRoot)
        ? configuredSchedulerRoot
        : path.join(PRIMARY_WORKTREE_ROOT || REPOSITORY_ROOT, configuredSchedulerRoot)
      : DEFAULT_SCHEDULER_ROOT,
  );
  cachedSchedulerPaths = {
    root,
    leases: path.join(root, "leases"),
    mutex: path.join(root, "scheduler.lock"),
  };
  return cachedSchedulerPaths;
}
const MiB = 1024 * 1024;
const context = new AsyncLocalStorage();
const DEFAULT_WAIT_TIMEOUT_MS = 30 * 60 * 1000;
const STALE_MUTEX_RECOVERY_MS = 30_000;

function configuredInteger(name, fallback, minimum = 1, maximum = Number.MAX_SAFE_INTEGER) {
  const value = Number.parseInt(process.env[name] || "", 10);
  return Number.isInteger(value) && value >= minimum && value <= maximum ? value : fallback;
}

function systemLimits() {
  const logicalThreads = typeof os.availableParallelism === "function" ? os.availableParallelism() : os.cpus().length;
  return {
    totalMemoryMiB: Math.floor(os.totalmem() / MiB),
    minimumFreeMemoryMiB: configuredInteger("TRACK_RESOURCE_MIN_FREE_MIB", 8192),
    cpuThreads: configuredInteger("TRACK_RESOURCE_CPU_THREADS", Math.max(1, Math.floor(logicalThreads / 2))),
  };
}

function normalizeRequest(request = {}) {
  const profile = String(request.profile || "light").slice(0, 40);
  const memoryMiB = Number(request.memoryMiB ?? (profile === "render" ? 4096 : 256));
  const cpuThreads = Number(request.cpuThreads ?? (profile === "render" ? 3 : 1));
  const locks = [...new Set((Array.isArray(request.locks) ? request.locks : []).map((value) => String(value).trim()).filter(Boolean))].sort();
  if (!Number.isInteger(memoryMiB) || memoryMiB < 1 || !Number.isInteger(cpuThreads) || cpuThreads < 1) {
    throw new Error("Ressources invalides : memoryMiB et cpuThreads doivent être des entiers positifs.");
  }
  if (locks.some((lock) => lock.length > 120 || /[\r\n]/.test(lock))) throw new Error("Nom de verrou de ressource invalide.");
  return { profile, memoryMiB, cpuThreads, locks };
}

export function resolveAgentScriptResources(script, projectId = "") {
  const defaults = script?.risk === "render"
    ? { profile: "render", memoryMiB: 4096, cpuThreads: 3, locks: ["heavy-render"] }
    : script?.risk === "write"
      ? { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: [] }
      : { profile: "light", memoryMiB: 256, cpuThreads: 1, locks: [] };
  const declared = script?.resources && typeof script.resources === "object" ? script.resources : {};
  const locks = [...(defaults.locks || []), ...(Array.isArray(declared.locks) ? declared.locks : [])];
  if (script?.risk === "write" && projectId) locks.push(`project-write:${String(projectId).replace(/[^a-zA-Z0-9._-]/g, "_").slice(0, 100)}`);
  if (script?.id?.startsWith("capcut.") && script.risk !== "read") locks.push("capcut-write");
  if (["project.dossier-index", "project.type-reconcile", "project.dossier-create"].includes(script?.id)) {
    locks.push("project-dossier-index", "project-registry-write");
  }
  return normalizeRequest({ ...defaults, ...declared, locks });
}

function sleep(ms, signal) {
  if (signal?.aborted) return Promise.reject(abortError());
  return new Promise((resolve, reject) => {
    const timer = setTimeout(done, ms);
    function done() {
      signal?.removeEventListener("abort", onAbort);
      resolve();
    }
    function onAbort() {
      clearTimeout(timer);
      signal?.removeEventListener("abort", onAbort);
      reject(abortError());
    }
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}

function abortError() {
  return Object.assign(new Error("Attente de ressources annulée."), { code: "ABORT_ERR" });
}

function processIsAlive(pid) {
  if (!Number.isInteger(pid) || pid < 1) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error?.code === "EPERM";
  }
}

async function tryOpenMutexFile(mutexPath) {
  try {
    return await open(mutexPath, "wx");
  } catch (error) {
    if (error?.code === "EEXIST") return null;
    if (error?.code !== "EPERM") throw error;

    // Windows can report EPERM instead of EEXIST when another process has
    // just created the exclusive lock file. Confirm the path before treating
    // that result as contention; retry once if the competing lock vanished.
    try {
      await stat(mutexPath);
      return null;
    } catch (statError) {
      if (statError?.code !== "ENOENT") throw statError;
    }

    try {
      return await open(mutexPath, "wx");
    } catch (retryError) {
      if (retryError?.code === "EEXIST") return null;
      if (retryError?.code === "EPERM") {
        try {
          await stat(mutexPath);
          return null;
        } catch (statError) {
          if (statError?.code !== "ENOENT") throw statError;
        }
      }
      throw retryError;
    }
  }
}

async function waitForExistingMutex(mutexPath, signal) {
  try {
    const [text, info] = await Promise.all([readFile(mutexPath, "utf8"), stat(mutexPath)]);
    const owner = JSON.parse(text);
    const ageMs = Date.now() - info.mtimeMs;
    if ((!processIsAlive(owner.pid) && ageMs > 1000) || ageMs > STALE_MUTEX_RECOVERY_MS) {
      // A live process can still leave a mutex file behind after its short
      // critical section has failed to clean it up. Scheduler callbacks only
      // inspect and atomically update small lease records, so a file this old
      // is stale even when its recorded PID remains alive elsewhere.
      await rm(mutexPath, { force: true });
    }
  } catch (readError) {
    if (readError?.code === "ENOENT") return;
    try {
      const info = await stat(mutexPath);
      if (Date.now() - info.mtimeMs > STALE_MUTEX_RECOVERY_MS) await rm(mutexPath, { force: true });
    } catch { /* Retry below. */ }
  }
  await sleep(60, signal);
}

async function acquireMutex(signal) {
  const { root, mutex } = schedulerPaths();
  await mkdir(root, { recursive: true });
  for (;;) {
    if (signal?.aborted) throw abortError();
    const token = randomUUID();
    const handle = await tryOpenMutexFile(mutex);
    if (!handle) {
      await waitForExistingMutex(mutex, signal);
      continue;
    }
    await handle.writeFile(JSON.stringify({ pid: process.pid, token, createdAt: Date.now() }));
    return async () => {
      await handle.close().catch(() => undefined);
      try {
        const current = JSON.parse(await readFile(mutex, "utf8"));
        if (current.token === token) await rm(mutex, { force: true });
      } catch { /* Another process already recovered a stale mutex. */ }
    };
  }
}

async function withMutex(callback, signal) {
  const release = await acquireMutex(signal);
  try { return await callback(); } finally { await release(); }
}

async function readLeases() {
  const { leases: leasesDir } = schedulerPaths();
  await mkdir(leasesDir, { recursive: true });
  const entries = await readdir(leasesDir, { withFileTypes: true });
  const leases = [];
  for (const entry of entries) {
    if (!entry.isFile() || !entry.name.endsWith(".json")) continue;
    const file = path.join(leasesDir, entry.name);
    try {
      const lease = JSON.parse(await readFile(file, "utf8"));
      const pids = Array.isArray(lease.pids) ? lease.pids : [lease.pid];
      if (!pids.some(processIsAlive)) {
        await rm(file, { force: true });
        continue;
      }
      leases.push(lease);
    } catch {
      try {
        const info = await stat(file);
        if (Date.now() - info.mtimeMs > 30_000) await rm(file, { force: true });
      } catch { /* A concurrent cleanup removed it. */ }
    }
  }
  return leases;
}

async function writeLease(lease) {
  const { leases: leasesDir } = schedulerPaths();
  const target = path.join(leasesDir, `${lease.id}.json`);
  const temporary = `${target}.${randomUUID()}.pending`;
  await writeFile(temporary, `${JSON.stringify(lease)}\n`, { flag: "wx" });
  await rename(temporary, target);
}

function fits(lease, request) {
  const grantedLocks = new Set(lease.resources?.locks || []);
  return request.memoryMiB <= Number(lease.resources?.memoryMiB || 0)
    && request.cpuThreads <= Number(lease.resources?.cpuThreads || 0)
    && request.locks.every((lock) => grantedLocks.has(lock));
}

function inheritedLease() {
  const serialized = process.env.TRACK_CONTENT_RESOURCE_LEASE;
  if (!serialized) return null;
  try {
    const lease = JSON.parse(serialized);
    if (!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iu.test(lease?.id || "") || !lease.resources) {
      throw new Error("Le bail de ressources hérité est invalide.");
    }
    return lease;
  } catch {
    throw new Error("Le bail de ressources hérité est invalide.");
  }
}

async function addProcess(leaseId, pid, signal, request) {
  return withMutex(async () => {
    const file = path.join(schedulerPaths().leases, `${leaseId}.json`);
    const lease = JSON.parse(await readFile(file, "utf8"));
    if (request && !fits(lease, request)) {
      throw new Error("Le budget demandé dépasse le bail réellement enregistré par le script parent.");
    }
    lease.pids = [...new Set([...(lease.pids || [lease.pid]), pid])];
    await writeLease(lease);
    return lease;
  }, signal);
}

async function removeProcess(leaseId, pid) {
  try {
    await withMutex(async () => {
      const file = path.join(schedulerPaths().leases, `${leaseId}.json`);
      const lease = JSON.parse(await readFile(file, "utf8"));
      lease.pids = (lease.pids || [lease.pid]).filter((value) => value !== pid);
      await writeLease(lease);
    });
  } catch { /* The parent released the lease after the child exited. */ }
}

export function resourceLeaseEnvironment(env = process.env) {
  const active = context.getStore()?.lease || inheritedLease();
  if (!active) return env;
  const threads = String(active.resources.cpuThreads);
  return {
    ...env,
    TRACK_CONTENT_RESOURCE_LEASE: JSON.stringify({ id: active.id, resources: active.resources }),
    TRACK_RESOURCE_SCHEDULER_DIR: schedulerPaths().root,
    TRACK_CONTENT_RESERVED_CPU_THREADS: threads,
    OMP_NUM_THREADS: threads,
    MKL_NUM_THREADS: threads,
    OPENBLAS_NUM_THREADS: threads,
    NUMEXPR_NUM_THREADS: threads,
    TF_NUM_INTRAOP_THREADS: threads,
    TF_NUM_INTEROP_THREADS: "1",
  };
}

export async function registerResourceProcess(pid) {
  const lease = context.getStore()?.lease || inheritedLease();
  if (!lease || !Number.isInteger(pid)) return () => undefined;
  await addProcess(lease.id, pid);
  return () => removeProcess(lease.id, pid);
}

export async function verifyResourceLease(rawRequest) {
  const request = normalizeRequest(rawRequest);
  const active = context.getStore()?.lease || inheritedLease();
  if (!active) throw new Error("Aucun bail de ressources partagé n’est détenu.");
  return withMutex(async () => {
    const lease = JSON.parse(await readFile(path.join(schedulerPaths().leases, `${active.id}.json`), "utf8"));
    if (lease.id !== active.id || !fits(lease, request) || !(lease.pids || [lease.pid]).some(processIsAlive)) {
      throw new Error("Le bail réellement enregistré est expiré ou insuffisant pour cette opération.");
    }
    return { id: lease.id, resources: lease.resources };
  });
}

export async function withResourceLease(rawRequest, callback, { signal, waitTimeoutMs, onWaiting, onAcquired } = {}) {
  const request = normalizeRequest(rawRequest);
  const active = context.getStore()?.lease;
  if (active) {
    if (!fits(active, request)) throw new Error("Une étape demande plus de ressources que le budget réservé par son script parent.");
    return callback();
  }

  const inherited = inheritedLease();
  if (inherited) {
    if (!fits(inherited, request)) throw new Error("Le sous-processus demande plus de ressources que le budget hérité du script parent.");
    const persisted = await addProcess(inherited.id, process.pid, signal, request);
    try {
      return await context.run({ lease: persisted }, callback);
    } finally {
      await removeProcess(inherited.id, process.pid);
    }
  }

  const limits = systemLimits();
  const memoryBudgetMiB = limits.totalMemoryMiB - limits.minimumFreeMemoryMiB;
  if (request.memoryMiB > memoryBudgetMiB) throw new Error(`La tâche demande ${request.memoryMiB} Mio, au-dessus du budget disponible après réserve (${Math.max(0, memoryBudgetMiB)} Mio).`);
  if (request.cpuThreads > limits.cpuThreads) throw new Error(`La tâche demande ${request.cpuThreads} threads CPU, au-dessus du plafond configuré (${limits.cpuThreads}).`);

  const deadline = Date.now() + (Number.isFinite(waitTimeoutMs) ? Math.max(1, waitTimeoutMs) : DEFAULT_WAIT_TIMEOUT_MS);
  let waiting = false;
  let lease;
  while (!lease) {
    if (signal?.aborted) throw abortError();
    lease = await withMutex(async () => {
      const current = await readLeases();
      const reservedMemoryMiB = current.reduce((sum, entry) => sum + Number(entry.resources?.memoryMiB || 0), 0);
      const reservedCpuThreads = current.reduce((sum, entry) => sum + Number(entry.resources?.cpuThreads || 0), 0);
      const reservedLocks = new Set(current.flatMap((entry) => entry.resources?.locks || []));
      const enoughBudget = reservedMemoryMiB + request.memoryMiB <= memoryBudgetMiB
        && reservedCpuThreads + request.cpuThreads <= limits.cpuThreads;
      const enoughFreeMemory = Math.floor(os.freemem() / MiB) >= limits.minimumFreeMemoryMiB + request.memoryMiB;
      const locksAvailable = request.locks.every((lock) => !reservedLocks.has(lock));
      if (!enoughBudget || !enoughFreeMemory || !locksAvailable) return null;
      const created = {
        id: randomUUID(),
        pid: process.pid,
        pids: [process.pid],
        resources: request,
        createdAt: new Date().toISOString(),
      };
      await writeLease(created);
      return created;
    }, signal);
    if (lease) break;
    if (Date.now() >= deadline) throw new Error("La tâche est restée en attente trop longtemps; la mémoire ou les ressources demandées ne sont pas disponibles.");
    if (!waiting) {
      waiting = true;
      await onWaiting?.(request);
    }
    await sleep(500, signal);
  }

  const store = { lease };
  try {
    await onAcquired?.(request);
    return await context.run(store, callback);
  } finally {
    await withMutex(async () => rm(path.join(schedulerPaths().leases, `${lease.id}.json`), { force: true }));
  }
}

export async function getResourceSchedulerStatus() {
  const limits = systemLimits();
  const leases = await withMutex(readLeases);
  return {
    limits,
    availableMemoryMiB: Math.floor(os.freemem() / MiB),
    active: leases.map(({ id, resources, createdAt, pids }) => ({ id, resources, createdAt, pids: pids || [] })),
  };
}
