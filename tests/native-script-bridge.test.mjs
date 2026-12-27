import assert from "node:assert/strict";
import { access, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import os from "node:os";
import { spawn } from "node:child_process";
import path, { join } from "node:path";
import { fileURLToPath } from "node:url";
import readline from "node:readline";
import test from "node:test";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const bridge = path.join(root, "backend/desktop/script-bridge.mjs");

function callBridge(requests, extraEnv = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [bridge], { cwd: root, windowsHide: true, env: { ...process.env, ...extraEnv }, stdio: ["pipe", "pipe", "pipe"] });
    let stdout = "";
    let stderr = "";
    const timeout = setTimeout(() => {
      child.kill();
      reject(new Error("Le pont Node n’a pas fermé après la fin des requêtes."));
    }, 30_000); // large : une machine chargée dépasse 5 s
    child.stdout.setEncoding("utf8").on("data", (chunk) => { stdout += chunk; });
    child.stderr.setEncoding("utf8").on("data", (chunk) => { stderr += chunk; });
    child.once("error", (error) => { clearTimeout(timeout); reject(error); });
    child.once("close", (code) => {
      clearTimeout(timeout);
      if (code !== 0) return reject(new Error(`Pont terminé (${code}) : ${stderr}`));
      try { resolve(stdout.trim().split(/\r?\n/).filter(Boolean).map((line) => JSON.parse(line))); }
      catch (error) { reject(new Error(`Réponse JSON invalide : ${error.message}; ${stdout}`)); }
    });
    child.stdin.end(`${requests.map((request) => JSON.stringify(request)).join("\n")}\n`);
  });
}

test("the desktop bridge exposes the existing allowlist and validates declared choices", async () => {
  const [catalogResponse, planResponse] = await callBridge([
    { id: "catalog", command: "catalog" },
    { id: "plan", command: "plan", script_id: "audio.voice-polish", inputs: {
      inputAudio: "C:\\media\\source.wav",
      outputAudio: "C:\\media\\source-clean.wav",
      voiceSource: "recorded",
      voicePace: "calm",
      hum: "60",
      declip: "on",
    } },
  ]);
  assert.equal(catalogResponse.id, "catalog");
  assert.ok(catalogResponse.result.scripts.length > 20);
  assert.equal(planResponse.id, "plan");
  assert.equal(planResponse.result.resolved_inputs.voicePace, "calm");
  assert.equal(planResponse.result.resolved_inputs.declip, "on");
  assert.ok(planResponse.result.resolved_commands[0].args.includes("--voice-pace"));
  assert.deepEqual(planResponse.result.resolved_commands[0].args.slice(-2), ["--declip", "on"]);
});

test("the desktop bridge rejects unknown scripts and inputs", async () => {
  const [unknownScript, unknownInput] = await callBridge([
    { id: "bad-script", command: "plan", script_id: "cmd.exe", inputs: {} },
    { id: "bad-input", command: "plan", script_id: "runtime.node-version", inputs: { shell: "whoami" } },
  ]);
  assert.match(unknownScript.error, /introuvable/);
  assert.match(unknownInput.error, /entrée|inconnu|déclar/i);
});

test("the desktop bridge hides and rejects legacy CapCut writes without canonical identity", async () => {
  const disabledIds = [
    "capcut.split-apply",
    "capcut.remove-apply",
    "capcut.overlay-insert",
  ];
  const exportInputs = {
    projectId: "studio-project-1",
    manifestPath: "project/00000008/production/capcut-manifest.json",
  };
  const requests = [
    { id: "catalog", command: "catalog" },
    ...disabledIds.map((scriptId, index) => ({
      id: `plan-${index}`,
      command: "plan",
      script_id: scriptId,
      inputs: {},
    })),
    { id: "plan-export", command: "plan", script_id: "capcut.production-export", project_id: exportInputs.projectId, inputs: exportInputs },
    { id: "run-export", command: "run", script_id: "capcut.production-export", project_id: exportInputs.projectId, inputs: exportInputs },
  ];
  const responses = await callBridge(requests);
  const catalog = responses[0].result.scripts;
  assert.ok(catalog.length > 20);
  assert.ok(catalog.some((script) => script.id === "capcut.production-export"));
  for (const [index, scriptId] of disabledIds.entries()) {
    assert.equal(catalog.some((script) => script.id === scriptId), false);
    assert.match(responses[index + 1].error, /projectId\/draftId|projectId et draftId/i);
  }
  const exportPlan = responses.find((response) => response.id === "plan-export");
  const exportRun = responses.find((response) => response.id === "run-export");
  assert.equal(exportPlan.result.requires_human_approval, true);
  assert.match(exportRun.error, /confirmation humaine récente dans Track Content Desktop/u);
  assert.equal(exportRun.result, undefined);
});

test("the desktop bridge requires a matching one-time human approval for writes", async () => {
  const inputs = {
    inputAudio: "C:\\media\\source.wav",
    outputAudio: "C:\\media\\source-clean.wav",
    voiceSource: "recorded",
    voicePace: "calm",
    hum: "60",
    declip: "off",
  };
  const child = spawn(process.execPath, [bridge], { cwd: root, windowsHide: true, stdio: ["pipe", "pipe", "pipe"] });
  const lines = readline.createInterface({ input: child.stdout });
  const pending = new Map();
  lines.on("line", (line) => {
    const response = JSON.parse(line);
    pending.get(response.id)?.(response);
    pending.delete(response.id);
  });
  const request = (id, command, fields) => new Promise((resolve, reject) => {
    const timeout = setTimeout(() => { pending.delete(id); reject(new Error(`Délai dépassé : ${id}`)); }, 3_000);
    pending.set(id, (response) => { clearTimeout(timeout); resolve(response); });
    child.stdin.write(`${JSON.stringify({ id, command, ...fields })}\n`);
  });
  const approval = await request("approve", "approve", { script_id: "audio.voice-polish", inputs });
  assert.ok(approval.result.approval_id);
  const changedInputRun = await request("run", "run", {
    script_id: "audio.voice-polish",
    inputs: { ...inputs, hum: "off" },
    approval_id: approval.result.approval_id,
  });
  assert.match(changedInputRun.error, /confirmation ne correspond plus/);
  child.stdin.end();
  await new Promise((resolve) => child.once("close", resolve));
});

test("the desktop bridge runs a read-only registry entry and persists its result", async () => {
  const runRoot = await mkdtemp(join(os.tmpdir(), "track-desktop-agent-runs-"));
  const child = spawn(process.execPath, [bridge], {
    cwd: root,
    windowsHide: true,
    env: { ...process.env, TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot },
    stdio: ["pipe", "pipe", "pipe"],
  });
  const lines = readline.createInterface({ input: child.stdout });
  const pending = new Map();
  lines.on("line", (line) => {
    const response = JSON.parse(line);
    pending.get(response.id)?.(response);
    pending.delete(response.id);
  });
  const request = (id, command, fields) => new Promise((resolve, reject) => {
    const timeout = setTimeout(() => { pending.delete(id); reject(new Error(`Délai dépassé : ${id}`)); }, 10_000);
    pending.set(id, (response) => { clearTimeout(timeout); resolve(response); });
    child.stdin.write(`${JSON.stringify({ id, command, ...fields })}\n`);
  });
  try {
    const started = await request("run", "run", { script_id: "runtime.node-version", project_id: "bridge-test", inputs: {} });
    assert.ok(started.result.runId);
    let run = started.result;
    for (let attempt = 0; attempt < 50 && ["queued", "running"].includes(run.status); attempt += 1) {
      await new Promise((resolve) => setTimeout(resolve, 100));
      const response = await request("status", "status", { project_id: "bridge-test", run_id: run.runId });
      assert.equal(response.id, "status");
      run = response.result;
    }
    assert.equal(run.status, "completed", run.error);
    assert.ok(run.logs.some((entry) => entry.message.includes("v")));
    const history = await request("history", "runs", { project_id: "bridge-test" });
    assert.equal(history.result[0].runId, run.runId);
  } finally {
    child.stdin.end();
    await new Promise((resolve) => child.once("close", resolve));
    await rm(runRoot, { recursive: true, force: true });
  }
});

test("a second desktop bridge sends cancellation to the live runner through its shared data folder", async () => {
  const runRoot = await mkdtemp(join(os.tmpdir(), "track-desktop-agent-cancel-"));
  const projectId = "cancel-test";
  const runId = "agent-run-active";
  const ownerHash = createHash("sha256").update("desktop").digest("hex");
  const scope = join(runRoot, ownerHash, projectId);
  const runPath = join(scope, `${runId}.json`);
  const child = spawn(process.execPath, [bridge], {
    cwd: root,
    windowsHide: true,
    env: { ...process.env, TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot },
    stdio: ["pipe", "pipe", "pipe"],
  });
  const lines = readline.createInterface({ input: child.stdout });
  let resolveResponse;
  const response = new Promise((resolve) => { resolveResponse = resolve; });
  lines.on("line", (line) => resolveResponse(JSON.parse(line)));
  try {
    await mkdir(scope, { recursive: true });
    await writeFile(runPath, JSON.stringify({
      runId,
      projectId,
      scriptId: "runtime.node-version",
      processId: process.pid,
      status: "running",
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      inputs: {},
      logs: [],
    }));
    child.stdin.end(`${JSON.stringify({ id: "cancel", command: "cancel", project_id: projectId, run_id: runId })}\n`);
    const result = await response;
    assert.equal(result.id, "cancel");
    assert.equal(result.result.status, "running");
    await access(`${runPath}.cancel`);
    await new Promise((resolve) => child.once("close", resolve));
  } finally {
    if (!child.killed) child.kill();
    await rm(runRoot, { recursive: true, force: true });
  }
});

test("the native bridge exposes the complete script history instead of the web manager's recent-page cap", async () => {
  const runRoot = await mkdtemp(join(os.tmpdir(), "track-desktop-agent-history-"));
  const projectId = "complete-history";
  const ownerHash = createHash("sha256").update("desktop").digest("hex");
  const scope = join(runRoot, ownerHash, projectId);
  await mkdir(scope, { recursive: true });
  const createdAt = new Date().toISOString();
  await Promise.all(Array.from({ length: 65 }, (_, index) => {
    const runId = `agent-run-${String(index).padStart(3, "0")}`;
    return writeFile(join(scope, `${runId}.json`), JSON.stringify({
      runId,
      projectId,
      scriptId: "runtime.node-version",
      status: "completed",
      createdAt,
      updatedAt: createdAt,
      inputs: {},
      logs: [],
    }));
  }));
  try {
    const [history] = await callBridge([{ id: "history", command: "runs", project_id: projectId }], { TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot });
    assert.equal(history.result.length, 65);
  } finally {
    await rm(runRoot, { recursive: true, force: true });
  }
});

test("the cockpit bridge lists runs across projects and exposes scheduler status only to hub requests", async () => {
  const runRoot = await mkdtemp(join(os.tmpdir(), "track-desktop-agent-runs-all-"));
  const ownerHash = createHash("sha256").update("desktop").digest("hex");
  const createdAt = new Date().toISOString();
  try {
    for (const projectId of ["cockpit-project-a", "cockpit-project-b"]) {
      const scope = join(runRoot, ownerHash, projectId);
      await mkdir(scope, { recursive: true });
      await writeFile(join(scope, `agent-run-${projectId}.json`), JSON.stringify({
        runId: `agent-run-${projectId}`,
        projectId,
        scriptId: "runtime.node-version",
        status: "completed",
        createdAt,
        updatedAt: createdAt,
        inputs: {},
        logs: [],
      }));
    }
    const responses = await callBridge([
      { id: "hub.runs.project:1", command: "runs", project_id: "cockpit-project-a" },
      { id: "hub.runs.all:2", command: "runs_all", limit: 500 },
      { id: "hub.scheduler.status:3", command: "scheduler.status" },
      { id: "legacy.runs.all", command: "runs_all", limit: 500 },
    ], { TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot });
    const projectHistory = responses.find((response) => response.id === "hub.runs.project:1");
    const history = responses.find((response) => response.id === "hub.runs.all:2");
    const scheduler = responses.find((response) => response.id === "hub.scheduler.status:3");
    const rejected = responses.find((response) => response.id === "legacy.runs.all");
    assert.deepEqual(projectHistory.result.map((run) => run.projectId), ["cockpit-project-a"]);
    assert.equal(history.result.schema_version, 1);
    assert.deepEqual(new Set(history.result.runs.map((run) => run.projectId)), new Set(["cockpit-project-a", "cockpit-project-b"]));
    assert.equal(scheduler.id, "hub.scheduler.status:3");
    assert.ok(scheduler.result.limits);
    assert.ok(Array.isArray(scheduler.result.active));
    assert.match(rejected.error, /réservée au cockpit Scripts agents/u);
  } finally {
    await rm(runRoot, { recursive: true, force: true });
  }
});

test("the native bridge records dry-run without starting a command", async () => {
  const runRoot = await mkdtemp(join(os.tmpdir(), "track-desktop-agent-dry-run-"));
  try {
    const [started] = await callBridge([
      { id: "hub.run:1", command: "run", script_id: "video.tools-check", project_id: "cockpit-dry-run", inputs: {}, dry_run: true },
    ], { TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot });
    assert.ok(started.result.runId);
    assert.equal(started.result.dryRun, true);
    const [status] = await callBridge([
      { id: "hub.status:2", command: "status", project_id: "cockpit-dry-run", run_id: started.result.runId },
    ], { TRACK_AGENT_SCRIPT_RUNS_DIR: runRoot });
    assert.equal(status.result.dryRun, true);
    assert.equal(status.result.status, "completed");
    assert.ok(status.result.logs.some((entry) => entry.message.includes("aucune commande n’est exécutée")));
  } finally {
    await rm(runRoot, { recursive: true, force: true });
  }
});
