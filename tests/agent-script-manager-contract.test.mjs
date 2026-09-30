import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import test from "node:test";
import { preferCachedRun } from "../tools/agent-script-runner.mjs";

const execFileAsync = promisify(execFile);

async function source(file) {
  return readFile(new URL(`../${file}`, import.meta.url), "utf8");
}

test("the agent script registry declares tasks, workflows, templates and utilities", async () => {
  const [registry, runner, manager, domain, component, shell, packageJson] = await Promise.all([
    source("tools/agent-script-registry.mjs"),
    source("tools/agent-script-runner.mjs"),
    source("tools/agent-script-manager.mjs"),
    source("app/domain/agent-scripts.ts"),
    source("app/components/agent-script-manager.tsx"),
    source("app/components/unified-studio-shell.tsx"),
    source("package.json"),
  ]);
  assert.match(registry, /export const AGENT_SCRIPTS/);
  assert.match(registry, /type: "task"/);
  assert.match(registry, /type: "workflow"/);
  assert.match(registry, /type: "template"/);
  assert.match(registry, /type: "utility"/);
  assert.match(registry, /resolveAgentCommand/);
  assert.match(registry, /sans shell/i);
  assert.match(runner, /runLocalCommand\(command\.executable, command\.args/);
  assert.match(runner, /status = "failed"/);
  assert.match(manager, /agent:scripts/);
  assert.match(domain, /AgentScriptRun/);
  assert.match(component, /useAgentScriptsQuery/);
  assert.match(component, /Prévisualiser sans exécuter/);
  assert.match(component, /Lancer le script/);
  assert.match(shell, /AgentScriptManager/);
  assert.match(shell, /key: "scripts"/);
  assert.match(packageJson, /"agent:scripts": "node tools\/agent-script-manager\.mjs"/);
});

test("the terminal manager exposes a registry plan without executing a command", async () => {
  const result = await execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "plan", "video.preflight"], { windowsHide: true });
  const plan = JSON.parse(result.stdout);
  assert.equal(plan.id, "video.preflight");
  assert.equal(plan.type, "workflow");
  assert.equal(plan.steps.length, 5);
  assert.match(plan.commandPreview, /workflow/);
});

test("the server rejects direct browser access to the agent script runtime", async () => {
  const runner = await source("tools/agent-script-runner.mjs");
  assert.match(runner, /x-track-internal.*agent-scripts-v1/);
  assert.match(runner, /Accès réservé à l’interface locale/);
  assert.match(runner, /x-track-owner/);
});

test("history refresh keeps the live run and its cancellation controller", () => {
  const controller = new AbortController();
  const liveRun = {
    runId: "agent-run-live",
    projectId: "project-a",
    scriptId: "video.preflight",
    status: "running",
    updatedAt: "2026-09-30T09:00:02.000Z",
    controller,
  };
  const persistedSnapshot = {
    ...liveRun,
    status: "running",
    updatedAt: "2026-09-30T09:00:01.000Z",
    controller: undefined,
  };

  assert.equal(preferCachedRun(liveRun, persistedSnapshot), liveRun);
  assert.equal(preferCachedRun(liveRun, persistedSnapshot).controller, controller);
});

test("a newer in-memory terminal state wins over an older running snapshot", () => {
  const completedRun = {
    runId: "agent-run-complete",
    projectId: "project-a",
    scriptId: "video.preflight",
    status: "completed",
    updatedAt: "2026-09-30T09:00:03.000Z",
    controller: null,
  };
  const staleSnapshot = {
    ...completedRun,
    status: "running",
    updatedAt: "2026-09-30T09:00:02.000Z",
  };

  assert.equal(preferCachedRun(completedRun, staleSnapshot), completedRun);
  assert.equal(preferCachedRun(null, staleSnapshot).status, "failed");
});
