#!/usr/bin/env node

import readline from "node:readline";
import { createHash, randomUUID } from "node:crypto";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import {
  buildAgentScriptCommandPlan,
  getAgentScript,
  listAgentScripts,
  resolveAgentCommand,
  serializeAgentScript,
  validateAgentScriptInputs,
} from "../../tools/agent-script-registry.mjs";
import { getResourceSchedulerStatus } from "../../tools/resource-scheduler.mjs";
import {
  agentScriptNeedsHumanApproval,
  cancelAgentScript,
  getAgentScriptRun,
  listAllAgentScriptRuns,
  listAgentScriptRuns,
  startAgentScript,
} from "../../tools/agent-script-runner.mjs";
import { listCapcutDraftImages } from "../../tools/capcut-track-export-service.mjs";
import { listCapcutCaptureSources } from "../../tools/capcut-captures-service.mjs";
import { inspectNativeCapcutControlAudit, planNativeCapcutTransitions, renderNativeCapcutCutPreviews } from "../../tools/capcut-control-native-service.mjs";

const input = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
const approvals = new Map();
const execFileAsync = promisify(execFile);
const EXECUTION_DISABLED_SCRIPTS = new Set(
  listAgentScripts().filter((script) => script.executionDisabledReason).map((script) => script.id),
);

function getEnabledNativeScript(scriptId) {
  const script = getAgentScript(scriptId);
  if (!script) throw new Error(`Script agent introuvable : ${scriptId || ""}`);
  if (script.executionDisabledReason) throw new Error(script.executionDisabledReason);
  return script;
}

process.stdout.on("error", (error) => {
  if (error?.code !== "EPIPE") throw error;
  process.stdout.write = () => false;
});

function inputFingerprint(inputs) {
  return createHash("sha256").update(JSON.stringify(inputs)).digest("hex");
}

async function inspectRuntime(scriptId, label) {
  const script = getAgentScript(scriptId);
  if (!script) return { id: scriptId, label, available: false, error: "Diagnostic absent du registre." };
  const command = resolveAgentCommand(script, {});
  if (!command) return { id: scriptId, label, available: false, error: "Commande de diagnostic indisponible." };
  try {
    const result = await execFileAsync(command.executable, command.args, {
      cwd: command.cwd,
      windowsHide: true,
      timeout: 15_000,
      maxBuffer: 64 * 1024,
    });
    const output = `${result.stdout || ""}\n${result.stderr || ""}`.trim();
    return { id: scriptId, label, available: true, version: output.split(/\r?\n/u)[0] || "Disponible" };
  } catch (error) {
    return { id: scriptId, label, available: false, error: error instanceof Error ? error.message : String(error) };
  }
}

async function inspectRuntimes() {
  const runtimes = await Promise.all([
    inspectRuntime("runtime.node-version", "Node.js"),
    inspectRuntime("runtime.python-version", "Python"),
    inspectRuntime("video.ffmpeg-version", "FFmpeg"),
    inspectRuntime("video.tools-check", "Outils vidéo"),
  ]);
  return { schema_version: 1, runtimes };
}

function write(id, result, error) {
  const response = error
    ? { id, error: error instanceof Error ? error.message : String(error) }
    : { id, result };
  process.stdout.write(`${JSON.stringify(response)}\n`);
}

async function dispatch(request) {
  if (!request || typeof request !== "object" || typeof request.id !== "string") {
    throw new Error("Requête du pont invalide : identifiant requis.");
  }
  switch (request.command) {
    case "catalog":
      return {
        schema_version: 1,
        scripts: listAgentScripts()
          .filter((script) => !EXECUTION_DISABLED_SCRIPTS.has(script.id))
          .map((script) => ({
            ...script,
            requires_human_approval: agentScriptNeedsHumanApproval(script.id),
          })),
      };
    case "plan": {
      const script = getEnabledNativeScript(request.script_id);
      const inputs = validateAgentScriptInputs(script, request.inputs || {});
      return {
        schema_version: 1,
        script: serializeAgentScript(script),
        requires_human_approval: agentScriptNeedsHumanApproval(script.id),
        resolved_inputs: inputs,
        resolved_commands: buildAgentScriptCommandPlan(script, inputs),
      };
    }
    case "approve": {
      const script = getEnabledNativeScript(request.script_id);
      if (!agentScriptNeedsHumanApproval(script.id)) throw new Error("Un script en lecture seule ne demande pas de validation d’écriture.");
      const inputs = validateAgentScriptInputs(script, request.inputs || {});
      const approvalId = randomUUID();
      const projectId = request.project_id || "desktop-global";
      const approvedAt = new Date().toISOString();
      approvals.set(approvalId, {
        scriptId: script.id,
        projectId,
        inputsFingerprint: inputFingerprint(inputs),
        approvedAt,
        expiresAt: Date.now() + 10 * 60 * 1000,
      });
      return { schema_version: 1, approval_id: approvalId, approved_at: approvedAt, expires_in_seconds: 600 };
    }
    case "run": {
      const script = getEnabledNativeScript(request.script_id);
      const inputs = validateAgentScriptInputs(script, request.inputs || {});
      const dryRun = request.dry_run === true;
      let humanApproval = null;
      if (agentScriptNeedsHumanApproval(script.id) && !dryRun) {
        const approval = approvals.get(request.approval_id);
        if (!approval || approval.expiresAt < Date.now()) {
          approvals.delete(request.approval_id);
          throw new Error("Cette exécution exige une confirmation humaine récente dans Track Content Desktop.");
        }
        if (approval.scriptId !== script.id || approval.projectId !== (request.project_id || "desktop-global") || approval.inputsFingerprint !== inputFingerprint(inputs)) {
          throw new Error("La confirmation ne correspond plus au script, au projet ou aux paramètres affichés.");
        }
        approvals.delete(request.approval_id);
        humanApproval = {
          approvedBy: "desktop-user",
          approvedAt: approval.approvedAt,
          approvalId: request.approval_id,
          scriptId: script.id,
          projectId: approval.projectId,
          inputsFingerprint: inputFingerprint(inputs),
        };
      }
      return await startAgentScript({
        owner: "desktop",
        projectId: request.project_id || "desktop-global",
        scriptId: script.id,
        inputs,
        dryRun,
        humanApproval,
      });
    }
    case "runs":
      return await listAgentScriptRuns({ owner: "desktop", projectId: request.project_id || "desktop-global", limit: 0 });
    case "runs_all": {
      if (!request.id.startsWith("hub.")) throw new Error("La commande runs_all est réservée au cockpit Scripts agents.");
      const limit = request.limit === undefined ? 120 : request.limit;
      return {
        schema_version: 1,
        runs: await listAllAgentScriptRuns({ owner: "desktop", limit }),
      };
    }
    case "scheduler.status":
      if (!request.id.startsWith("hub.")) throw new Error("L’état du scheduler est réservé au cockpit Scripts agents.");
      return await getResourceSchedulerStatus();
    case "diagnostics":
      if (!request.id.startsWith("hub.")) throw new Error("Les diagnostics de runtimes sont réservés au cockpit Scripts agents.");
      return await inspectRuntimes();
    case "status": {
      const run = await getAgentScriptRun({
        owner: "desktop",
        projectId: request.project_id || "desktop-global",
        runId: request.run_id,
      });
      if (!run) throw new Error("Exécution de script introuvable.");
      return run;
    }
    case "cancel":
      return await cancelAgentScript({
        owner: "desktop",
        projectId: request.project_id || "desktop-global",
        runId: request.run_id,
      });
    case "vectorize.sources": {
      const projectId = String(request.project_id || "").trim();
      const draftId = String(request.draft_id || "").trim();
      const projectTitle = String(request.project_title || "");
      if (!projectId || !draftId || !projectTitle) {
        throw new Error("L’inspection Vectorize exige le projet Desktop, le draftId lié et son titre exact.");
      }
      const result = await listCapcutDraftImages(draftId);
      if (result.name !== projectTitle) {
        throw new Error("Le titre du brouillon CapCut ne correspond pas exactement au projet Studio lié.");
      }
      return { schema_version: 1, projectId, projectTitle, ...result };
    }
    case "captures.sources": {
      const projectId = String(request.project_id || "").trim();
      const draftId = String(request.draft_id || "").trim();
      const projectTitle = String(request.project_title || "");
      if (!projectId || !draftId || !projectTitle) {
        throw new Error("L’inspection Captures exige le projet Desktop, le draftId lié et son titre exact.");
      }
      const result = await listCapcutCaptureSources(draftId, projectTitle);
      return { schema_version: 1, projectId, projectTitle, ...result };
    }
    case "capcut.audit": {
      return await inspectNativeCapcutControlAudit({
        dataRoot: process.env.TRACK_CONTENT_DESKTOP_DATA_DIR,
        projectId: request.project_id,
        draftId: request.draft_id,
        projectTitle: request.project_title,
      });
    }
    case "capcut.transitions.plan": {
      return await planNativeCapcutTransitions({
        dataRoot: process.env.TRACK_CONTENT_DESKTOP_DATA_DIR,
        projectId: request.project_id,
        draftId: request.draft_id,
        projectTitle: request.project_title,
        action: request.action,
        transitionSlug: request.transition_slug || "",
        transitionSequence: request.transition_sequence || [],
        backup: request.backup || "",
        expectedFingerprint: request.expected_fingerprint || "",
      });
    }
    case "capcut.cut.preview": {
      return await renderNativeCapcutCutPreviews({
        dataRoot: process.env.TRACK_CONTENT_DESKTOP_DATA_DIR,
        projectId: request.project_id,
        draftId: request.draft_id,
        projectTitle: request.project_title,
        cut: request.cut,
        trackIndex: request.track_index,
      });
    }
    default:
      throw new Error(`Commande du pont inconnue : ${request.command || ""}`);
  }
}

input.on("line", (line) => {
  let request;
  try {
    request = JSON.parse(line);
  } catch (error) {
    write("", null, error);
    return;
  }
  void dispatch(request).then(
    (result) => write(request.id, result),
    (error) => write(request.id, null, error),
  );
});

// EOF closes the request channel, while accepted jobs keep running and persist their final state.
