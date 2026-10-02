import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import path from "node:path";

const runner = new URL("../tools/hyperframes-native-runner.mjs", import.meta.url).href;
const scheduler = new URL("../tools/resource-scheduler.mjs", import.meta.url).href;

async function fixture(t, body) {
  const root = await mkdtemp(path.join(tmpdir(), "track-hyperframes-process-"));
  t.after(async () => {
    assert.equal(path.dirname(path.resolve(root)), path.resolve(tmpdir()));
    await rm(root, { recursive: true, force: true });
  });
  const entry = path.join(root, "fixture.mjs");
  await writeFile(entry, `import assert from 'node:assert/strict';
import { readFile, writeFile, mkdir, readdir, symlink } from 'node:fs/promises';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { runHyperFramesProcess, cleanupHyperFramesOutputs } from ${JSON.stringify(runner)};
import { withResourceLease, getResourceSchedulerStatus } from ${JSON.stringify(scheduler)};
const heartbeat = ${JSON.stringify(path.join(root, "heartbeat.txt"))};
const cancel = ${JSON.stringify(path.join(root, "cancel.marker"))};
const fixtureRoot = ${JSON.stringify(root)};
const grandchild = "const fs = require('node:fs'); setInterval(() => fs.appendFileSync(process.argv[1], '.'), 50);";
const parent = "require('node:child_process').spawn(process.execPath, ['-e', process.argv[1], process.argv[2]], { windowsHide: true, stdio: 'ignore' }); setInterval(() => {}, 1000);";
${body}
assert.equal((await getResourceSchedulerStatus()).active.length, 0);`);
  const result = spawnSync(process.execPath, [entry], {
    encoding: "utf8", windowsHide: true, timeout: 20_000,
    env: { ...process.env, TRACK_CONTENT_RESOURCE_LEASE: "", TRACK_AGENT_CANCEL_FILE: "", TRACK_RESOURCE_SCHEDULER_DIR: path.join(root, "scheduler"), TRACK_CONTENT_DESKTOP_DATA_DIR: path.join(root, "data") },
  });
  assert.equal(result.status, 0, result.stderr || result.error?.message);
}

test("HyperFrames preserves a bounded engine failure diagnostic", async (t) => {
  await fixture(t, `await withResourceLease({ memoryMiB: 256, cpuThreads: 1, locks: [] }, async () => {
  await assert.rejects(runHyperFramesProcess(process.execPath, ['-e', "process.stderr.write('x'.repeat(10000) + String.fromCharCode(10) + 'fixture dependency unavailable'); process.exit(7);"], undefined, process.env), (error) => {
    assert.match(error.message, /code 7/);
    assert.match(error.message, /fixture dependency unavailable/);
    assert.ok(error.message.length < 4300);
    return true;
  });
});`);
});

test("HyperFrames cleanup removes only the failed job's files and sibling transaction", async (t) => {
  await fixture(t, `
const output = path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, 'artifacts', 'hyperframes', 'fixture');
const job = '12345678-1234-1234-1234-123456789abc';
const other = '87654321-4321-4321-4321-cba987654321';
await mkdir(output, { recursive: true });
for (const extension of ['webm', 'mp4', 'json']) await writeFile(path.join(output, job + '.' + extension), 'partial');
const transaction = '.' + job + '.hf-transaction-ABC123';
await mkdir(path.join(output, transaction, 'frames'), { recursive: true });
await writeFile(path.join(output, transaction, 'frames', 'frame.png'), 'partial frame');
const protectedTransaction = '.' + other + '.hf-transaction-DEF456';
await mkdir(path.join(output, protectedTransaction));
await writeFile(path.join(output, other + '.mp4'), 'completed');
await writeFile(path.join(output, '.' + job + '.hf-transaction-unknown'), 'unrecognised file');
await assert.rejects(cleanupHyperFramesOutputs(output, '../escape'), /Identifiant/);
await assert.rejects(cleanupHyperFramesOutputs(fixtureRoot, job), /chemin de résultat sort/);
await cleanupHyperFramesOutputs(output, job);
assert.deepEqual((await readdir(output)).sort(), [protectedTransaction, other + '.mp4', '.' + job + '.hf-transaction-unknown'].sort());
assert.equal(await readFile(path.join(output, other + '.mp4'), 'utf8'), 'completed');
`);
});

test("HyperFrames cleanup refuses a transaction junction and preserves its target", { skip: process.platform !== "win32" }, async (t) => {
  await fixture(t, `
const output = path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, 'artifacts', 'hyperframes', 'fixture');
const target = path.join(fixtureRoot, 'protected');
const job = '12345678-1234-1234-1234-123456789abc';
await mkdir(output, { recursive: true });
await mkdir(target);
await writeFile(path.join(target, 'keep.txt'), 'protected');
await symlink(target, path.join(output, '.' + job + '.hf-transaction-ABC123'), 'junction');
await assert.rejects(cleanupHyperFramesOutputs(output, job), /non sûre/);
assert.equal(await readFile(path.join(target, 'keep.txt'), 'utf8'), 'protected');
`);
});

test("HyperFrames timeout stops the engine's descendants before releasing the lease", { skip: process.platform !== "win32" }, async (t) => {
  await fixture(t, `await withResourceLease({ memoryMiB: 256, cpuThreads: 1, locks: [] }, async () => {
  await assert.rejects(runHyperFramesProcess(process.execPath, ['-e', parent, grandchild, heartbeat], undefined, process.env, { timeoutMs: 1500 }), { code: 'ETIMEDOUT' });
  await delay(300);
  const stopped = await readFile(heartbeat, 'utf8');
  assert.ok(stopped.length > 0, 'grandchild must have run');
  await delay(400);
  assert.equal(await readFile(heartbeat, 'utf8'), stopped, 'grandchild must stop on timeout');
});`);
});

test("HyperFrames cancellation stops a running engine and its descendants", { skip: process.platform !== "win32" }, async (t) => {
  await fixture(t, `await withResourceLease({ memoryMiB: 256, cpuThreads: 1, locks: [] }, async () => {
  process.env.TRACK_AGENT_CANCEL_FILE = cancel;
  const pending = runHyperFramesProcess(process.execPath, ['-e', parent, grandchild, heartbeat], undefined, process.env, { timeoutMs: 10000 });
  const rejected = assert.rejects(pending, { code: 'ABORT_ERR' });
  let ready = false;
  for (let attempt = 0; attempt < 40; attempt++) {
    try { ready = (await readFile(heartbeat, 'utf8')).length > 0; } catch { /* child starts asynchronously */ }
    if (ready) break;
    await delay(50);
  }
  assert.equal(ready, true, 'cancellation must interrupt an active child');
  await writeFile(cancel, 'cancel fixture');
  await rejected;
  await delay(300);
  const stopped = await readFile(heartbeat, 'utf8');
  await delay(400);
  assert.equal(await readFile(heartbeat, 'utf8'), stopped, 'grandchild must stop on cancellation');
});`);
});
