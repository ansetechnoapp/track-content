import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import path from "node:path";
import { resolveAgentScriptResources } from "../tools/resource-scheduler.mjs";

const scheduler = new URL("../tools/resource-scheduler.mjs", import.meta.url).href;

test("write scripts inherit the project and CapCut locks while read scripts stay lock-free", () => {
  const append = resolveAgentScriptResources({
    id: "capcut.comparison-append",
    risk: "write",
    resources: { profile: "write", memoryMiB: 768, cpuThreads: 1, locks: ["comparison-append"] },
  }, "project-1");
  assert.deepEqual(append.locks, ["capcut-write", "comparison-append", "project-write:project-1"]);

  const render = resolveAgentScriptResources({
    id: "capcut.frame-animation-render",
    risk: "render",
    resources: { profile: "render", memoryMiB: 2048, cpuThreads: 2, locks: [] },
  }, "project-1");
  assert.deepEqual(render.locks, ["capcut-write", "heavy-render"], "un rendu CapCut cumule le verrou lourd et le verrou CapCut");

  const inspect = resolveAgentScriptResources({
    id: "capcut.draft-inspect",
    risk: "read",
    resources: { profile: "light", memoryMiB: 128, cpuThreads: 1, locks: [] },
  }, "project-1");
  assert.deepEqual(inspect.locks, [], "une lecture ne détient aucun verrou d’écriture");
});

async function fixture(t, body) {
  const root = await mkdtemp(path.join(tmpdir(), "track-resource-inheritance-"));
  t.after(async () => {
    assert.equal(path.dirname(path.resolve(root)), path.resolve(tmpdir()));
    await rm(root, { recursive: true, force: true });
  });
  const entry = path.join(root, "fixture.mjs");
  await writeFile(entry, `import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { withResourceLease, resourceLeaseEnvironment, registerResourceProcess, verifyResourceLease, getResourceSchedulerStatus } from ${JSON.stringify(scheduler)};
${body}`);
  const result = spawnSync(process.execPath, [entry], {
    encoding: "utf8", windowsHide: true, timeout: 20_000,
    env: { ...process.env, TRACK_CONTENT_RESOURCE_LEASE: "", TRACK_RESOURCE_SCHEDULER_DIR: path.join(root, "scheduler") },
  });
  assert.equal(result.status, 0, result.stderr || result.error?.message);
}

test("a subprocess registers its own child against the parent's real lease without AsyncLocalStorage", async (t) => {
  await fixture(t, `
if (process.argv[2] === 'child') {
  const sleeper = spawn(process.execPath, ['-e', 'setTimeout(() => {}, 60000)'], { windowsHide: true, stdio: 'ignore' });
  const closed = once(sleeper, 'close');
  try {
    const release = await registerResourceProcess(sleeper.pid);
    const lease = await verifyResourceLease({ memoryMiB: 16, cpuThreads: 1, locks: ['fixture-lock'] });
    const active = (await getResourceSchedulerStatus()).active;
    assert.equal(active.length, 1);
    assert.equal(active[0].id, lease.id);
    assert.ok(active[0].pids.includes(sleeper.pid), 'grandchild must be registered');
    await release();
    assert.ok(!(await getResourceSchedulerStatus()).active[0].pids.includes(sleeper.pid));
  } finally { sleeper.kill(); await closed; }
} else {
  await withResourceLease({ memoryMiB: 64, cpuThreads: 1, locks: ['fixture-lock'] }, async () => {
    const result = spawnSync(process.execPath, [process.argv[1], 'child'], { env: resourceLeaseEnvironment(), encoding: 'utf8', timeout: 10000, windowsHide: true });
    assert.equal(result.status, 0, result.stderr);
  });
  assert.equal((await getResourceSchedulerStatus()).active.length, 0);
}`);
});

test("a stale or malformed inherited lease cannot silently launch untracked children", async (t) => {
  await fixture(t, `
process.env.TRACK_CONTENT_RESOURCE_LEASE = JSON.stringify({ id: '00000000-0000-0000-0000-000000000000', resources: { memoryMiB: 64, cpuThreads: 1, locks: [] } });
await assert.rejects(registerResourceProcess(process.pid), /ENOENT/);
await assert.rejects(verifyResourceLease({ memoryMiB: 16, cpuThreads: 1 }), /ENOENT/);
await assert.rejects(withResourceLease({ memoryMiB: 16, cpuThreads: 1 }, () => assert.fail('expired lease admitted')), /ENOENT/);
process.env.TRACK_CONTENT_RESOURCE_LEASE = '{';
await assert.rejects(registerResourceProcess(process.pid), /hérité est invalide/);
await assert.rejects(withResourceLease({ memoryMiB: 16, cpuThreads: 1 }, () => assert.fail('invalid lease admitted')), /hérité est invalide/);
process.env.TRACK_CONTENT_RESOURCE_LEASE = JSON.stringify({ id: '../escape', resources: {} });
await assert.rejects(registerResourceProcess(process.pid), /hérité est invalide/);
`);
});

test("inflating the inherited environment does not enlarge the persisted budget or lock set", async (t) => {
  await fixture(t, `
if (process.argv[2] === 'child') {
  await assert.rejects(withResourceLease({ memoryMiB: 128, cpuThreads: 1, locks: ['invented-lock'] }, () => assert.fail('inflated lease admitted')), /réellement enregistré/);
  await assert.rejects(verifyResourceLease({ memoryMiB: 128, cpuThreads: 1, locks: ['invented-lock'] }), /insuffisant/);
  await withResourceLease({ memoryMiB: 16, cpuThreads: 1, locks: ['fixture-lock'] }, async () => {
    assert.equal(JSON.parse(resourceLeaseEnvironment().TRACK_CONTENT_RESOURCE_LEASE).resources.memoryMiB, 64);
    await assert.rejects(withResourceLease({ memoryMiB: 128, cpuThreads: 1, locks: [] }, () => assert.fail('nested inflated budget admitted')), /budget réservé/);
  });
} else {
  await withResourceLease({ memoryMiB: 64, cpuThreads: 1, locks: ['fixture-lock'] }, async () => {
    const environment = resourceLeaseEnvironment();
    const lease = JSON.parse(environment.TRACK_CONTENT_RESOURCE_LEASE);
    lease.resources.memoryMiB = 256;
    lease.resources.locks.push('invented-lock');
    const result = spawnSync(process.execPath, [process.argv[1], 'child'], { env: { ...environment, TRACK_CONTENT_RESOURCE_LEASE: JSON.stringify(lease) }, encoding: 'utf8', timeout: 10000, windowsHide: true });
    assert.equal(result.status, 0, result.stderr);
  });
}`);
});

test("an EPERM on an existing Windows scheduler lock is retried as contention", async (t) => {
  await fixture(t, `
const fs = (await import('node:fs/promises')).default;
const { syncBuiltinESMExports } = await import('node:module');
const path = await import('node:path');
const schedulerRoot = process.env.TRACK_RESOURCE_SCHEDULER_DIR;
const mutexPath = path.join(schedulerRoot, 'scheduler.lock');
await fs.mkdir(schedulerRoot, { recursive: true });
await fs.writeFile(mutexPath, JSON.stringify({ pid: process.pid, token: 'fixture', createdAt: Date.now() }));
const originalOpen = fs.open;
let deniedOnce = true;
fs.open = async (file, flags, ...args) => {
  if (deniedOnce && path.resolve(String(file)) === path.resolve(mutexPath) && flags === 'wx') {
    deniedOnce = false;
    throw Object.assign(new Error('simulated Windows exclusive-open collision'), { code: 'EPERM' });
  }
  return originalOpen(file, flags, ...args);
};
syncBuiltinESMExports();
const pending = getResourceSchedulerStatus();
await new Promise((resolve) => setTimeout(resolve, 10));
await fs.rm(mutexPath, { force: true });
const status = await pending;
assert.equal(deniedOnce, false, 'scheduler must observe the simulated Windows EPERM');
assert.deepEqual(status.active, []);
`);
});
