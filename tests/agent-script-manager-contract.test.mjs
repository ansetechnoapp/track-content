import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { Readable } from "node:stream";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import test from "node:test";
import { agentScriptNeedsHumanApproval, handleAgentScripts, preferCachedRun, startAgentScript } from "../tools/agent-script-runner.mjs";
import { getAgentScript, listAgentScripts, resolveAgentCommand } from "../tools/agent-script-registry.mjs";
import { HYPERFRAMES_RENDER_RESOURCES } from "../tools/hyperframes-render-resources.mjs";

const execFileAsync = promisify(execFile);

async function source(file) {
  return readFile(new URL(`../${file}`, import.meta.url), "utf8");
}

test("the agent script registry declares tasks, workflows, templates and utilities", async () => {
  const [registry, runner, manager, domain, component, shellModules, shellConfiguration, packageJson] = await Promise.all([
    source("tools/agent-script-registry.mjs"),
    source("tools/agent-script-runner.mjs"),
    source("tools/agent-script-manager.mjs"),
    source("app/domain/agent-scripts.ts"),
    source("app/components/agent-script-manager.tsx"),
    source("app/components/studio-shell-modules.tsx"),
    source("app/components/studio-shell-configuration.tsx"),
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
  assert.match(manager, /startAgentScriptWorker\(/);
  assert.match(domain, /AgentScriptRun/);
  assert.match(component, /useAgentScriptsQuery/);
  assert.match(component, /Prévisualiser sans exécuter/);
  assert.match(component, /Lancer le script/);
  assert.match(shellModules, /AgentScriptManager/);
  assert.match(shellConfiguration, /scripts:\s*\{\s*label:/);
  assert.match(packageJson, /"agent:scripts": "node tools\/agent-script-manager\.mjs"/);
  assert.match(packageJson, /"video:quiz-preflight": "node tools\/quiz-video-desktop-render-runner\.mjs --preflight-only"/);
});

test("the script catalog distinguishes loading, request failures and genuine empty results", async () => {
  const [component, api] = await Promise.all([
    source("app/components/agent-script-manager.tsx"),
    source("app/store/api.ts"),
  ]);
  assert.match(component, /currentData: data/);
  assert.match(component, /Chargement du registre des scripts/);
  assert.match(component, /Registre indisponible/);
  assert.match(component, /Actualisation impossible/);
  assert.match(component, /Le registre ne contient aucun script/);
  assert.match(component, /Aucun script dans ce filtre/);
  assert.match(component, /onClick=\{\(\) => void refetch\(\)\}/);
  assert.match(component, /role=\{message\.kind === "error" \? "alert" : "status"\}/);
  assert.match(api, /invalidatesTags: \(_result, _error, arg\) => \[\{ type: "AgentScripts", id: "LIST:" \+ arg\.projectId \}\]/);
  assert.doesNotMatch(component, /await refetch\(\)/);
});

test("the terminal manager exposes a registry plan without executing a command", async () => {
  const result = await execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "plan", "video.preflight"], { windowsHide: true });
  const plan = JSON.parse(result.stdout);
  assert.equal(plan.id, "video.preflight");
  assert.equal(plan.type, "workflow");
  assert.equal(plan.steps.length, 5);
  assert.match(plan.commandPreview, /workflow/);
});

test("the terminal manager refuses write actions even when its owner environment is changed", async () => {
  await assert.rejects(
    execFileAsync(process.execPath, ["tools/agent-script-manager.mjs", "run", "capcut.split-apply"], {
      windowsHide: true,
      env: { ...process.env, TRACK_AGENT_SCRIPT_OWNER: "desktop" },
    }),
    (error) => {
      assert.match(error.stderr, /exige une confirmation dans Track Content Desktop/);
      assert.doesNotMatch(error.stderr, /Run agent-run-/);
      return true;
    },
  );
});

test("the server rejects direct browser access to the agent script runtime", async () => {
  const runner = await source("tools/agent-script-runner.mjs");
  assert.match(runner, /x-track-internal.*agent-scripts-v1/);
  assert.match(runner, /Accès réservé à l’interface locale/);
  assert.match(runner, /x-track-owner/);
});

test("the local agent script API separates missing owner, invalid JSON and oversized bodies", async () => {
  async function invoke({ owner = "owner-a", body = "{}", method = "POST" } = {}) {
    const request = Readable.from([Buffer.from(body)]);
    request.method = method;
    request.url = "/api/agent-scripts?projectId=project-a";
    request.headers = { "x-track-internal": "agent-scripts-v1", ...(owner ? { "x-track-owner": owner } : {}) };
    const response = {
      status: 0,
      body: "",
      writeHead(status) { this.status = status; },
      end(bodyText) { this.body = bodyText || ""; },
    };
    await handleAgentScripts(request, response);
    return { status: response.status, body: JSON.parse(response.body) };
  }

  assert.equal((await invoke({ owner: "" })).status, 401);
  assert.equal((await invoke({ body: "{" })).status, 400);
  assert.equal((await invoke({ body: " ".repeat(512 * 1024 + 1) })).status, 413);
  assert.match((await invoke({ body: "{" })).body.error, /JSON valide/);
});

test("unbound CapCut and web audio contracts are hidden from Web and rejected by the runner", async () => {
  const disabledIds = [
    "capcut.split-apply",
    "capcut.remove-apply",
    "capcut.overlay-insert",
    "audio.voice-audition",
    "audio.voice-review-status",
    "audio.voice-narration",
    "audio.voice-narration-review-status",
  ];
  const request = Readable.from([]);
  request.method = "GET";
  request.url = "/api/agent-scripts?projectId=project-a";
  request.headers = { "x-track-internal": "agent-scripts-v1", "x-track-owner": "owner-a" };
  const response = {
    status: 0,
    body: "",
    writeHead(status) { this.status = status; },
    end(bodyText) { this.body = bodyText || ""; },
  };
  await handleAgentScripts(request, response);
  const catalog = JSON.parse(response.body).scripts;
  assert.equal(catalog.some((entry) => entry.id === "audio.voice-narration-duo"), false, "la génération duo reste une action Desktop");
  assert.equal(getAgentScript("audio.voice-narration-duo")?.desktopApprovalOnly, true);

  for (const scriptId of disabledIds) {
    const script = getAgentScript(scriptId);
    assert.ok(script?.executionDisabledReason, `${scriptId} must document why execution is disabled`);
    assert.equal(agentScriptNeedsHumanApproval(scriptId), script.risk !== "read");
    assert.equal(catalog.some((entry) => entry.id === scriptId), false);
    assert.equal(listAgentScripts().some((entry) => entry.id === scriptId), true, "the local plan catalog remains inspectable");
    await assert.rejects(
      startAgentScript({ owner: "owner-a", projectId: "project-a", scriptId, inputs: {} }),
      (error) => error.status === 403 && error.message === script.executionDisabledReason,
    );
    await assert.rejects(
      startAgentScript({ owner: "owner-a", projectId: "project-a", scriptId, inputs: {}, dryRun: true }),
      (error) => error.status === 403 && error.message === script.executionDisabledReason,
    );
  }

  const exportScript = getAgentScript("capcut.production-export");
  assert.ok(exportScript);
  assert.equal(exportScript.executionDisabledReason, undefined);
  assert.equal(exportScript.desktopApprovalOnly, true);
  assert.equal(agentScriptNeedsHumanApproval(exportScript.id), true);
  assert.equal(catalog.some((entry) => entry.id === exportScript.id), false, "les scripts exigeant l’approbation Desktop ne sont pas proposés dans l’interface Web");
  assert.equal(listAgentScripts().some((entry) => entry.id === exportScript.id), true, "le registre Desktop conserve l’action approuvée");
  await assert.rejects(
    startAgentScript({
      owner: "owner-a",
      projectId: "project-a",
      scriptId: exportScript.id,
      inputs: {
        projectId: "project-a",
        manifestPath: "project/00000008/production/capcut-manifest.json",
      },
    }),
    (error) => error.status === 403 && /confirmation récente liée au script, au projet et aux paramètres/.test(error.message),
  );
});

test("authorization classes distinguish Web user starts, CLI guards, Desktop receipts and exact exceptions", async () => {
  const [webRoute, desktopBridge, nativeUi, cli] = await Promise.all([
    source("app/api/agent-scripts/route.ts"),
    source("native/track-content-desktop/script-bridge.mjs"),
    source("native/track-content-desktop/src/app/script_ui.rs"),
    source("tools/agent-script-manager.mjs"),
  ]);
  const registrySync = await source("tools/project-registry-sync.mjs");
  const readOnly = getAgentScript("video.preflight");
  const webStartedWrite = getAgentScript("video.prepare-workspace");
  const desktopOnlyWrite = getAgentScript("capcut.transitions-apply");
  const registryException = getAgentScript("project.registry-sync");
  const legacyVoiceContract = getAgentScript("audio.voice-narration");
  const studioVoiceContract = getAgentScript("audio.voice-narration-duo");

  assert.equal(agentScriptNeedsHumanApproval(readOnly.id), false);
  assert.equal(agentScriptNeedsHumanApproval(webStartedWrite.id), true);
  assert.equal(webStartedWrite.desktopApprovalOnly, undefined);
  assert.equal(agentScriptNeedsHumanApproval(desktopOnlyWrite.id), true);
  assert.equal(desktopOnlyWrite.desktopApprovalOnly, true);
  assert.equal(agentScriptNeedsHumanApproval(registryException.id), false);
  assert.equal(agentScriptNeedsHumanApproval(legacyVoiceContract.id), true);
  assert.ok(legacyVoiceContract.executionDisabledReason);
  assert.equal(agentScriptNeedsHumanApproval(studioVoiceContract.id), true);
  assert.equal(studioVoiceContract.desktopApprovalOnly, true);
  assert.match(webRoute, /assertSameOriginProductionRequest\(request\)/);
  assert.match(webRoute, /requireOwnedContentProductionProject\(user\.userId, projectId, \{ allowArchived: false \}\)/);
  assert.match(webRoute, /same-origin, authenticated POST is Web's explicit user start request/);
  assert.doesNotMatch(webRoute, /agentScriptNeedsHumanApproval/);
  assert.match(cli, /agentScriptNeedsHumanApproval\(script\.id\)/);
  assert.match(desktopBridge, /approvalId/);
  assert.match(desktopBridge, /expiresAt: Date\.now\(\) \+ 10 \* 60 \* 1000/);
  assert.match(nativeUi, /J’autorise cette écriture ou ce rendu dans Track Content Desktop/);
  assert.match(nativeUi, /plan_matches_inputs/);
  assert.match(registrySync, /new Error\(`une source requise est indisponible ou incomplète\./);
  assert.doesNotMatch(registrySync, /new Error\(`Synchronisation suspendue : une source requise/);
  await assert.rejects(
    startAgentScript({
      owner: "web-owner",
      projectId: "project-a",
      scriptId: desktopOnlyWrite.id,
      inputs: {
        projectId: "project-a",
        draftId: "draft-a",
        projectTitle: "Projet A",
        transitionSlug: "fondu-panneau",
      },
    }),
    (error) => error.status === 403 && /confirmation récente liée au script, au projet et aux paramètres/.test(error.message),
  );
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
  const runnerIndex = command.args.indexOf("tools/quiz-video-desktop-render-runner.mjs");
  assert.ok(runnerIndex > 0, "the TypeScript runtime flag must precede the quiz runner");
  assert.equal(command.args[runnerIndex - 1], "--experimental-strip-types");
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
  assert.deepEqual(render.resources, HYPERFRAMES_RENDER_RESOURCES);
  const command = resolveAgentCommand(render, { projectId: "project-1", quality: "final" });
  assert.deepEqual(command.args, ["tools/hyperframes-native-runner.mjs", "--action", "render", "--project-id", "project-1", "--quality", "final"]);
  const runner = await source("tools/hyperframes-native-runner.mjs");
  assert.doesNotMatch(runner, /pnpm\s+dlx/u);
  assert.match(runner, /TRACK_AGENT_CANCEL_FILE/u);
  assert.match(runner, /agent-progress/u);
});

test("Motion WebM runner observes Desktop cancellation and requests HyperFrames cleanup", async () => {
  const preflight = getAgentScript("video.motion-sequence-preflight");
  const render = getAgentScript("video.motion-sequence-render");
  assert.ok(preflight && render);
  assert.equal(preflight.risk, "read");
  assert.equal(agentScriptNeedsHumanApproval(preflight.id), false);
  assert.equal(render.risk, "render");
  assert.equal(render.desktopApprovalOnly, true);
  assert.equal(render.gracefulCancellation, true);
  assert.equal(render.registerProjectArtifacts, true);
  assert.equal(render.inputs.find((input) => input.id === "preflightRequestSha256").hidden, true);
  assert.equal(agentScriptNeedsHumanApproval(render.id), true);
  assert.deepEqual(render.resources, { profile: "render", memoryMiB: 4096, cpuThreads: 3, locks: ["heavy-render"] });
  const requestPath = "C:\\Users\\test\\AppData\\Local\\TrackContent\\Desktop\\agent-inputs\\motion.json";
  const preflightRequestSha256 = "a".repeat(64);
  assert.deepEqual(resolveAgentCommand(render, { requestPath, preflightRequestSha256 }).args, [
    "tools/motion-sequence-desktop-runner.mjs", "--request", requestPath,
    "--preflight-request-sha256", preflightRequestSha256,
  ]);
  const runner = await source("tools/motion-sequence-desktop-runner.mjs");
  const manager = await source("tools/agent-script-runner.mjs");
  assert.match(runner, /TRACK_AGENT_CANCEL_FILE/u);
  assert.match(runner, /registerRenderCancellation\(cancel\)/u);
  assert.match(runner, /cancellation\.assertNotCancelled\(\)/u);
  assert.match(runner, /cleanupHyperFramesRender\(hyperFramesJobId, "desktop-motion-sequence"\)/u);
  assert.match(manager, /TRACK_AGENT_CANCEL_FILE:\s*childCancelMarker/u);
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

test("voice sync preflight and apply are allowlisted with an approved CapCut write lease", async () => {
  const preflight = getAgentScript("audio.capcut-sync-preflight");
  const apply = getAgentScript("audio.capcut-sync-apply");
  assert.ok(preflight && apply);
  assert.equal(preflight.risk, "read");
  assert.equal(agentScriptNeedsHumanApproval(preflight.id), false);
  assert.equal(apply.risk, "write");
  assert.equal(apply.desktopApprovalOnly, true);
  assert.equal(agentScriptNeedsHumanApproval(apply.id), true);
  assert.deepEqual(apply.resources, { profile: "audio-processing", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] });
  const common = { requestPath: "C:\\Users\\test\\AppData\\Local\\TrackContent\\Desktop\\agent-inputs\\voice-sync.json", requestSha256: "a".repeat(64) };
  assert.deepEqual(resolveAgentCommand(preflight, common).args, ["tools/capcut-voice-sync-native-service.mjs", "--action", "preflight", "--request", common.requestPath, "--sha256", common.requestSha256]);
  const applyInputs = { ...common, preflightFingerprint: "b".repeat(64) };
  assert.deepEqual(resolveAgentCommand(apply, applyInputs).args, ["tools/capcut-voice-sync-native-service.mjs", "--action", "apply", "--request", applyInputs.requestPath, "--sha256", applyInputs.requestSha256, "--preflight-fingerprint", applyInputs.preflightFingerprint]);
  const docs = await source("native/track-content-desktop/schemas/capcut-voice-sync-request.v1.schema.json");
  assert.equal(JSON.parse(docs).additionalProperties, false);
});

test("comparison CapCut append has a project-scoped preflight and approved transaction", () => {
  const preflight = getAgentScript("capcut.comparison-append-preflight");
  const append = getAgentScript("capcut.comparison-append");
  assert.ok(preflight && append);
  assert.equal(preflight.risk, "read");
  assert.equal(agentScriptNeedsHumanApproval(preflight.id), false);
  assert.equal(append.risk, "write");
  assert.equal(append.desktopApprovalOnly, true);
  assert.equal(agentScriptNeedsHumanApproval(append.id), true);
  assert.deepEqual(append.resources, { profile: "write", memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] });
  const inputs = {
    projectId: "project-a", draftId: "draft-a", projectTitle: "Projet A",
    requestPath: "C:\\Users\\test\\AppData\\Local\\TrackContent\\Desktop\\artifacts\\comparison\\a1\\comparison-1\\manifest.json",
    trackTitle: "COMPARAISON",
  };
  assert.deepEqual(resolveAgentCommand(preflight, inputs).args, [
    "tools/capcut-comparison-native-runner.mjs", "--action", "preflight", "--project-id", "project-a",
    "--draft-id", "draft-a", "--project-title", "Projet A", "--request-path", inputs.requestPath, "--track-title", "COMPARAISON",
  ]);
  assert.deepEqual(resolveAgentCommand(append, inputs).args, [
    "tools/capcut-comparison-native-runner.mjs", "--action", "insert", "--project-id", "project-a",
    "--draft-id", "draft-a", "--project-title", "Projet A", "--request-path", inputs.requestPath, "--track-title", "COMPARAISON",
  ]);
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
