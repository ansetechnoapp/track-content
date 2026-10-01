import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import test from "node:test";
import { agentScriptNeedsHumanApproval, preferCachedRun } from "../tools/agent-script-runner.mjs";
import { getAgentScript, resolveAgentCommand } from "../tools/agent-script-registry.mjs";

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
  assert.match(packageJson, /"video:quiz-preflight": "node tools\/quiz-video-desktop-render-runner\.mjs --preflight-only"/);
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

test("Quiz video has a read-only preflight and an approved, resource-locked render action", () => {
  const preflight = getAgentScript("quiz-video.preflight");
  assert.ok(preflight);
  assert.equal(preflight.risk, "read");
  assert.equal(agentScriptNeedsHumanApproval(preflight.id), false);
  const preflightInputs = {
    projectId: "project-1",
    quality: "preview",
    draftJson: JSON.stringify({ schemaVersion: 1, projectId: "project-1" }),
  };
  const preflightCommand = resolveAgentCommand(preflight, preflightInputs);
  assert.ok(preflightCommand.args.includes("--preflight-only"));

  const script = getAgentScript("quiz-video.render");
  assert.ok(script);
  assert.equal(script.risk, "render");
  assert.equal(script.desktopApprovalOnly, true);
  assert.equal(agentScriptNeedsHumanApproval(script.id), true);
  assert.deepEqual(script.resources.locks, ["heavy-render"]);
  assert.ok(script.inputs.some((input) => input.id === "draftJson" && input.hidden === true));
  const inputs = {
    projectId: "project-1",
    quality: "preview",
    draftJson: JSON.stringify({ schemaVersion: 1, projectId: "project-1" }),
  };
  const command = resolveAgentCommand(script, inputs);
  assert.equal(command.args[0], "tools/quiz-video-desktop-render-runner.mjs");
  assert.equal(command.args.at(-1), inputs.draftJson);
});

test("HyperFrames has a closed preflight and a Desktop-approved bundled render", async () => {
  const preflight = getAgentScript("hyperframes.preflight");
  const render = getAgentScript("hyperframes.render");
  assert.ok(preflight && render);
  assert.equal(preflight.risk, "read");
  assert.equal(agentScriptNeedsHumanApproval(preflight.id), false);
  assert.equal(render.risk, "render");
  assert.equal(render.desktopApprovalOnly, true);
  assert.equal(render.gracefulCancellation, true);
  assert.equal(agentScriptNeedsHumanApproval(render.id), true);
  assert.deepEqual(render.resources, { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });
  const command = resolveAgentCommand(render, { projectId: "project-1", quality: "final" });
  assert.deepEqual(command.args, ["tools/hyperframes-native-runner.mjs", "--action", "render", "--project-id", "project-1", "--quality", "final"]);
  const runner = await source("tools/hyperframes-native-runner.mjs");
  assert.doesNotMatch(runner, /pnpm\s+dlx/u);
  assert.match(runner, /TRACK_AGENT_CANCEL_FILE/u);
  assert.match(runner, /agent-progress/u);
});

test("speech analysis requires a fresh Desktop approval and shared resource lease", () => {
  const sources = getAgentScript("speech.sources");
  const preflight = getAgentScript("speech.preflight");
  const analyze = getAgentScript("speech.analyze");
  assert.ok(sources && preflight && analyze);
  assert.equal(agentScriptNeedsHumanApproval(sources.id), false);
  assert.equal(agentScriptNeedsHumanApproval(preflight.id), false);
  assert.equal(analyze.risk, "render");
  assert.equal(analyze.desktopApprovalOnly, true);
  assert.equal(agentScriptNeedsHumanApproval(analyze.id), true);
  assert.deepEqual(analyze.resources, {
    profile: "render",
    memoryMiB: 6144,
    cpuThreads: 2,
    locks: ["heavy-render", "capcut-write"],
  });
});

test("Vectorize Desktop actions preserve optional prompts and bind the project revision", () => {
  const preflight = getAgentScript("vectorize.preflight");
  const render = getAgentScript("vectorize.run");
  const exportTrack = getAgentScript("vectorize.export");
  assert.ok(preflight && render && exportTrack);
  const inputs = {
    projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A", expectedRevision: "4",
    sourceMediaId: "photo-1", profile: "logo",
  };
  const emptyPrompt = resolveAgentCommand(preflight, inputs);
  assert.deepEqual(emptyPrompt.args, [
    "tools/vectorize-native-runner.mjs", "--action", "preflight", "--project-id", "project-a",
    "--draft-id", "draft-a", "--project-title", "Projet A", "--expected-revision", "4",
    "--source-media-id", "photo-1", "--profile", "logo",
  ]);
  const prompt = resolveAgentCommand(render, { ...inputs, prompt: "portrait stylisé" });
  assert.deepEqual(prompt.args.slice(-2), ["--prompt", "portrait stylisé"]);
  assert.equal(render.desktopApprovalOnly, true);
  assert.equal(render.gracefulCancellation, true);
  assert.equal(agentScriptNeedsHumanApproval(render.id), true);
  assert.deepEqual(render.resources, { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });
  assert.equal(exportTrack.desktopApprovalOnly, true);
  assert.deepEqual(exportTrack.resources.locks, ["capcut-write"]);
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

test("a separate desktop client can observe an active run owned by a live runner process", () => {
  const activeSnapshot = {
    runId: "agent-run-live-process",
    projectId: "desktop-global",
    scriptId: "runtime.node-version",
    processId: process.pid,
    status: "running",
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
  };
  assert.equal(preferCachedRun(null, activeSnapshot).status, "running");
});
