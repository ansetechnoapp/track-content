import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { spawn, execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { promisify } from "node:util";
import test from "node:test";
import { startAgentScriptWorker } from "../tools/agent-script-worker-client.mjs";

const execFileAsync = promisify(execFile);
const runnerUrl = pathToFileURL(fileURLToPath(new URL("../tools/agent-script-runner.mjs", import.meta.url))).href;

async function temporaryDirectory(prefix) {
  return mkdtemp(path.join(os.tmpdir(), prefix));
}

async function waitForFile(file, timeoutMs = 5_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      return await readFile(file, "utf8");
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error(`Fichier non créé dans le délai prévu : ${file}`);
}

async function waitForTerminalRun(file, timeoutMs = 5_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const snapshot = JSON.parse(await readFile(file, "utf8"));
      if (["completed", "failed", "cancelled"].includes(snapshot.status)) return snapshot;
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error(`Le run n’a pas atteint un état terminal dans le délai prévu : ${file}`);
}

test("the detached worker owns the run and persists its terminal snapshot", async (t) => {
  const runRoot = await temporaryDirectory("track-agent-worker-run-");
  t.after(() => rm(runRoot, { recursive: true, force: true }));
  const owner = "l10-worker-owner";
  const projectId = "l10-worker-project";
  const env = { ...process.env, TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot };

  const run = await startAgentScriptWorker({
    owner,
    projectId,
    scriptId: "runtime.node-version",
    inputs: {},
    dryRun: true,
  }, { env });

  assert.notEqual(run.processId, process.pid, "the detached worker must own the lifecycle");
  const ownerFolder = createHash("sha256").update(owner).digest("hex");
  const snapshotPath = path.join(runRoot, ownerFolder, projectId, `${run.runId}.json`);
  const snapshot = await waitForTerminalRun(snapshotPath);
  assert.equal(snapshot.status, "completed");
  assert.equal(snapshot.scriptId, "runtime.node-version");
  assert.equal(snapshot.processId, run.processId);
});

test("a separate runner process refreshes a cached run from its durable snapshot", async (t) => {
  const runRoot = await temporaryDirectory("track-agent-worker-refresh-");
  t.after(() => rm(runRoot, { recursive: true, force: true }));
  const owner = "l10-refresh-owner";
  const projectId = "l10-refresh-project";
  const runId = "agent-run-l10-refresh";
  const ownerFolder = createHash("sha256").update(owner).digest("hex");
  const snapshotPath = path.join(runRoot, ownerFolder, projectId, `${runId}.json`);
  await mkdir(path.dirname(snapshotPath), { recursive: true });
  const runningSnapshot = {
    runId,
    projectId,
    scriptId: "runtime.node-version",
    processId: process.pid,
    status: "running",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    logs: [],
  };
  await writeFile(snapshotPath, JSON.stringify(runningSnapshot));

  const childCode = `
    import { getAgentScriptRun } from ${JSON.stringify(runnerUrl)};
    const identity = ${JSON.stringify({ owner, projectId, runId })};
    const first = await getAgentScriptRun(identity);
    process.stdout.write(JSON.stringify({ first: first?.status }) + "\\n");
    await new Promise((resolve) => setTimeout(resolve, 500));
    const second = await getAgentScriptRun(identity);
    process.stdout.write(JSON.stringify({ second: second?.status }) + "\\n");
  `;
  const child = spawn(process.execPath, ["--input-type=module", "-e", childCode], {
    env: { ...process.env, TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot },
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });
  t.after(() => child.kill());
  child.stdout.setEncoding("utf8");
  child.stderr.setEncoding("utf8");
  let output = "";
  let stderr = "";
  let firstLineResolve;
  const firstLine = new Promise((resolve) => { firstLineResolve = resolve; });
  child.stdout.on("data", (chunk) => {
    output += chunk;
    if (output.includes("\n")) firstLineResolve();
  });
  child.stderr.on("data", (chunk) => { stderr += chunk; });
  let firstLineTimeout;
  await Promise.race([
    firstLine,
    new Promise((_, reject) => {
      firstLineTimeout = setTimeout(() => reject(new Error(`Runner subprocess did not load the initial snapshot. ${stderr}`)), 5_000);
      firstLineTimeout.unref?.();
    }),
  ]);
  clearTimeout(firstLineTimeout);
  const [firstOutput] = output.split("\n");
  assert.equal(JSON.parse(firstOutput).first, "running");

  const completedSnapshot = {
    ...runningSnapshot,
    status: "completed",
    completedAt: new Date().toISOString(),
    updatedAt: new Date(Date.now() + 2_000).toISOString(),
  };
  await writeFile(snapshotPath, JSON.stringify(completedSnapshot));
  const close = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", (code, signal) => resolve({ code, signal }));
  });

  assert.equal(close.code, 0, stderr);
  const lines = output.trim().split("\n").map((line) => JSON.parse(line));
  assert.deepEqual(lines, [{ first: "running" }, { second: "completed" }]);
});

test("a remote cancellation signals the owner without rewriting its snapshot", async (t) => {
  const runRoot = await temporaryDirectory("track-agent-worker-cancel-");
  t.after(() => rm(runRoot, { recursive: true, force: true }));
  const owner = "l10-cancel-owner";
  const projectId = "l10-cancel-project";
  const runId = "agent-run-l10-cancel";
  const ownerFolder = createHash("sha256").update(owner).digest("hex");
  const runDirectory = path.join(runRoot, ownerFolder, projectId);
  const snapshotPath = path.join(runDirectory, `${runId}.json`);
  const markerPath = `${snapshotPath}.cancel`;
  await mkdir(runDirectory, { recursive: true });
  const snapshot = {
    runId,
    projectId,
    scriptId: "runtime.node-version",
    processId: process.pid,
    status: "running",
    createdAt: "2026-10-07T10:00:00.000Z",
    updatedAt: "2026-10-07T10:00:01.000Z",
    logs: [],
  };
  const snapshotText = JSON.stringify(snapshot);
  await writeFile(snapshotPath, snapshotText);
  const childCode = `
    import { cancelAgentScript } from ${JSON.stringify(runnerUrl)};
    const run = await cancelAgentScript(${JSON.stringify({ owner, projectId, runId })});
    console.log(run.status);
  `;
  const result = await execFileAsync(process.execPath, ["--input-type=module", "-e", childCode], {
    env: { ...process.env, TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot },
    windowsHide: true,
  });

  assert.equal(result.stdout.trim(), "running");
  assert.equal(await readFile(snapshotPath, "utf8"), snapshotText, "the remote requester must not persist its stale run copy");
  assert.ok(await readFile(markerPath, "utf8"), "the owner receives a durable cancellation marker");
});

test("the CLI parent exits while the detached worker continues after its handshake", async (t) => {
  const tempRoot = await temporaryDirectory("track-agent-worker-detach-");
  t.after(() => rm(tempRoot, { recursive: true, force: true }));
  const workerPath = path.join(tempRoot, "delayed-worker.mjs");
  const markerPath = path.join(tempRoot, "worker-survived-parent.txt");
  await writeFile(workerPath, `
    import { writeFile } from "node:fs/promises";
    process.stdin.resume();
    process.stdin.once("end", () => {
      process.stdout.write(JSON.stringify({ run: { runId: "agent-run-detached-test" } }) + "\\n", () => {
        process.stdout.end();
        setTimeout(() => { void writeFile(${JSON.stringify(markerPath)}, "alive"); }, 2_500);
      });
    });
  `);
  const clientUrl = pathToFileURL(fileURLToPath(new URL("../tools/agent-script-worker-client.mjs", import.meta.url))).href;
  const parentCode = `
    import { startAgentScriptWorker } from ${JSON.stringify(clientUrl)};
    const run = await startAgentScriptWorker({ owner: "test", projectId: "test", scriptId: "runtime.node-version" }, { workerPath: ${JSON.stringify(workerPath)} });
    console.log(run.runId);
  `;
  const startedAt = Date.now();
  const result = await execFileAsync(process.execPath, ["--input-type=module", "-e", parentCode], { windowsHide: true, timeout: 5_000 });
  const parentDurationMs = Date.now() - startedAt;

  assert.match(result.stdout, /agent-run-detached-test/);
  assert.ok(parentDurationMs < 2_200, `CLI process waited ${parentDurationMs} ms for a worker scheduled to live at least 2,500 ms`);
  assert.equal(await waitForFile(markerPath), "alive");
});

test("the detached worker returns validation failures as structured startup errors", async (t) => {
  const runRoot = await temporaryDirectory("track-agent-worker-error-");
  t.after(() => rm(runRoot, { recursive: true, force: true }));
  await assert.rejects(
    startAgentScriptWorker({
      owner: "l10-worker-owner",
      projectId: "l10-worker-project",
      scriptId: "capcut.production-export",
      inputs: {},
      dryRun: true,
    }, { env: { ...process.env, TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot } }),
    (error) => error.status === 422 && /L’entrée « Identifiant Studio exact du projet actif » est obligatoire\./.test(error.message),
  );
});
