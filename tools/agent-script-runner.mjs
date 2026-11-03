import { createHash, randomUUID } from "node:crypto";
import { mkdir, readdir, readFile, rename, unlink, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { buildAgentScriptCommandPlan, getAgentScript, listAgentScripts, resolveAgentCommand, resolveWorkflowStepInputs, validateAgentScriptInputs } from "./agent-script-registry.mjs";
import {
  appendAgentRunLog,
  MAX_AGENT_RUN_LOG_LINES,
  MAX_AGENT_RUN_LOG_STRUCTURED_LINE_CHARACTERS,
} from "./agent-run-log.mjs";
import { runLocalCommand } from "./local-process.mjs";
import { resolveAgentScriptResources } from "./resource-scheduler.mjs";

const ROOT = path.resolve(process.env.TRACK_AGENT_SCRIPT_RUNS_DIR || fileURLToPath(new URL("../work/agent-script-runs", import.meta.url)));
const MAX_RUNS = 60;
const HEAVY_RENDER_RESOURCE_WAIT_TIMEOUT_MS = 2 * 60 * 60 * 1000;
const runs = new Map();
const activeRunIds = new Set();
const runPersistenceQueues = new Map();
let activeRunId = "";

function httpError(message, status) {
  return Object.assign(new Error(message), { status });
}

function runCacheScope(owner, projectId) {
  return `${ownerFolder(owner)}:${safeId(projectId)}:`;
}

function runCacheKey(owner, projectId, runId) {
  return `${runCacheScope(owner, projectId)}${safeId(runId)}`;
}

function updateActiveRunId() {
  activeRunId = activeRunIds.values().next().value || "";
}

function scopedActiveRunIds(owner, projectId) {
  const prefix = runCacheScope(owner, projectId);
  return [...runs.entries()]
    .filter(([key, run]) => key.startsWith(prefix) && activeRunIds.has(run.runId))
    .map(([, run]) => run.runId);
}

function safeId(value, fallback = "") {
  const normalized = String(value || "").trim();
  if (!normalized) return fallback;
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(normalized)) throw httpError("Identifiant de script invalide.", 400);
  return normalized;
}

function ownerFolder(owner) {
  if (!owner) throw new Error("Compte absent.");
  return createHash("sha256").update(String(owner)).digest("hex");
}

function scopeFolder(owner, projectId) {
  return path.join(ROOT, ownerFolder(owner), safeId(projectId));
}

function runFile(owner, projectId, runId) {
  return path.join(scopeFolder(owner, projectId), safeId(runId) + ".json");
}

function cancelFile(owner, projectId, runId) {
  return `${runFile(owner, projectId, runId)}.cancel`;
}

async function readBody(request) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > 512 * 1024) throw httpError("La demande de script dépasse 512 Ko.", 413);
    chunks.push(chunk);
  }
  return Buffer.concat(chunks).toString("utf8");
}

function json(response, status, data) {
  response.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
  });
  response.end(JSON.stringify(data));
}

function publicRun(run) {
  const serializableRun = Object.fromEntries(Object.entries(run).filter(([key]) => key !== "controller"));
  return {
    ...serializableRun,
    logs: run.logs.slice(-MAX_AGENT_RUN_LOG_LINES),
  };
}

export function scriptDesktopApprovalEnvironment(script, approval, projectId) {
  const environment = {
    TRACK_AGENT_DESKTOP_APPROVAL_ID: "",
    TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID: "",
    TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID: "",
    TRACK_AGENT_DESKTOP_APPROVED_AT: "",
  };
  const approvalId = typeof approval?.approvalId === "string" ? approval.approvalId.trim() : "";
  if (script?.desktopApprovalOnly !== true || approval?.approvedBy !== "desktop-user" || !approvalId
    || approval.scriptId !== script.id || approval.projectId !== projectId) return environment;
  environment.TRACK_AGENT_DESKTOP_APPROVAL_ID = approval.approvalId;
  environment.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID = script.id;
  environment.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID = projectId;
  if (["capcut.visual-variation-watch-start", "capcut.visual-variation-watch-stop"].includes(script.id)) {
    environment.TRACK_AGENT_DESKTOP_APPROVED_AT = typeof approval.approvedAt === "string" ? approval.approvedAt : "";
  }
  return environment;
}

export function createConversationApproval(scriptId, projectId, inputs, approvalText) {
  const script = getAgentScript(scriptId);
  if (script?.desktopApprovalOnly !== true || script.conversationApprovalAllowed !== true) {
    throw httpError(`Le script ${scriptId} n’autorise pas l’approbation depuis la conversation.`, 403);
  }
  const text = typeof approvalText === "string" ? approvalText.trim() : "";
  if (!text || text.length > 2_000 || /[\0\r]/u.test(text)) {
    throw httpError("L’approbation doit contenir le texte explicite de l’utilisateur (2 000 caractères maximum).", 422);
  }
  const normalizedProjectId = safeId(projectId);
  const normalizedInputs = validateAgentScriptInputs(script, inputs);
  return {
    approvedBy: "conversation-user",
    approvalSource: "conversation",
    approvalText: text,
    approvedAt: new Date().toISOString(),
    approvalId: randomUUID(),
    scriptId: script.id,
    projectId: normalizedProjectId,
    inputsFingerprint: createHash("sha256").update(JSON.stringify(normalizedInputs)).digest("hex"),
  };
}

export function agentScriptAllowsConversationApproval(scriptId) {
  const script = getAgentScript(scriptId);
  return script?.desktopApprovalOnly === true && script.conversationApprovalAllowed === true;
}

class RunPersistenceError extends Error {
  constructor(runId, cause) {
    const reason = cause instanceof Error ? cause.message : String(cause);
    super(`Échec de persistance du run ${runId} : ${reason}`, { cause });
    this.name = "RunPersistenceError";
    this.code = "AGENT_RUN_PERSISTENCE";
  }
}

async function persistRun(run, owner) {
  const target = runFile(owner, run.projectId, run.runId);
  let snapshot;
  try {
    snapshot = JSON.stringify(publicRun(run), null, 2);
  } catch (error) {
    throw new RunPersistenceError(run.runId, error);
  }
  const previous = runPersistenceQueues.get(target) || Promise.resolve();
  const operation = previous.catch(() => undefined).then(async () => {
    const directory = path.dirname(target);
    const temporary = target + "." + randomUUID() + ".pending";
    try {
      await mkdir(directory, { recursive: true });
      await writeFile(temporary, snapshot, { flag: "wx" });
      let renameError;
      for (let attempt = 0; attempt < 6; attempt += 1) {
        try {
          await rename(temporary, target);
          renameError = null;
          break;
        } catch (error) {
          renameError = error;
          if (!new Set(["EPERM", "EACCES", "EBUSY"]).has(error?.code) || attempt === 5) break;
          await new Promise((resolve) => setTimeout(resolve, 25 * (2 ** attempt)));
        }
      }
      if (renameError) throw renameError;
    } catch (error) {
      await unlink(temporary).catch(() => undefined);
      throw new RunPersistenceError(run.runId, error);
    }
  });
  runPersistenceQueues.set(target, operation);
  try {
    await operation;
  } finally {
    if (runPersistenceQueues.get(target) === operation) runPersistenceQueues.delete(target);
  }
}

function log(run, stream, message) {
  const maxLineCharacters = stream === "stdout" && run.scriptId === "audacity.run-files"
    ? MAX_AGENT_RUN_LOG_STRUCTURED_LINE_CHARACTERS
    : undefined;
  appendAgentRunLog(run, stream, message, { maxLineCharacters });
}

function allCommandPreviews(script, inputs) {
  return buildAgentScriptCommandPlan(script, inputs).map((entry) => {
    if (entry.template) return entry.template;
    return JSON.stringify([entry.executable, ...entry.args]);
  });
}

function allScriptsAreReadOnly(script) {
  if (script.type === "template") return true;
  if (script.risk !== "read") return false;
  return (script.steps || []).every((step) => {
    const child = getAgentScript(step.scriptId);
    return child ? allScriptsAreReadOnly(child) : false;
  });
}

export function agentScriptExecutionTimeoutMs(script) {
  const renderMayRunLonger = script?.risk === "render" && script?.resources?.locks?.includes("heavy-render");
  const maximumMs = renderMayRunLonger ? 90 * 60 * 1000 : 30 * 60 * 1000;
  return Math.min(maximumMs, Math.max(10 * 60 * 1000, Number(script?.timeoutSeconds || 600) * 1000));
}

function hasApprovedVoiceReviewGate(script) {
  return script.id === "audio.voice-narration"
    && script.reviewApprovalRequired === "audio.voice-review-status"
    && script.risk === "write"
    && script.registerProjectArtifacts === true
    && script.resources?.locks?.includes("voice-tts")
    && script.desktopApprovalOnly !== true;
}

function hasVoiceAuditionGate(script) {
  return script.id === "audio.voice-audition"
    && script.risk === "write"
    && script.registerProjectArtifacts === true
    && script.resources?.locks?.includes("voice-tts")
    && script.reviewApprovalRequired === undefined
    && script.desktopApprovalOnly !== true;
}

export function agentScriptNeedsHumanApproval(scriptId) {
  const script = getAgentScript(scriptId);
  if (!script) throw new Error("Script agent inconnu.");
  // This one operation updates only the derived project identity projection.
  // It is explicitly authorized by the repository owner and remains closed,
  // reversible, preflighted against exact identities, and scheduler-locked.
  if (script.id === "project.registry-sync"
    && script.automaticMaintenance === true
    && script.risk === "write"
    && script.resources?.locks?.includes("project-registry-write")) return false;
  // The web narration path has two explicit user-review gates: it first
  // validates an approved voice-audition decision inside the script, then
  // publishes the full narration as pending in that same review center. It
  // writes only new, unique project artifacts and never mutates CapCut or the
  // native Desktop database. Keep this exception tied to its exact registered
  // script, approval gate, output registration, and scheduler lock.
  if (hasApprovedVoiceReviewGate(script)) return false;
  // Voice policy (memory/agents/03-video-capcut-medias.md, « Voix de synthèse »)
  // pre-authorizes audio generation: an audition is a short extract published
  // as `pending` in the shared review register, with the default voice when none
  // is specified. It registers new project artifacts only and never mutates
  // CapCut or the native Desktop database, so no separate permission is needed;
  // the user still owns every listen-and-validate decision.
  if (hasVoiceAuditionGate(script)) return false;
  return !allScriptsAreReadOnly(script);
}

export async function executeDefinition(script, run, owner, controller, parentStep = null, inputs = run.inputs, persist = persistRun) {
  if (controller.signal.aborted) throw Object.assign(new Error("Exécution annulée."), { code: "ABORT_ERR" });
  if (script.executionDisabledReason) throw new Error(script.executionDisabledReason);
  if (script.type === "template") throw new Error("Un template est un plan consultatif. Utilise « plan »; il ne peut pas exécuter ses étapes automatiquement.");
  if (script.type === "workflow") {
    for (const step of script.steps || []) {
      const child = getAgentScript(step.scriptId);
      if (!child) throw new Error(`Étape inconnue : ${step.scriptId}.`);
      const childInputs = resolveWorkflowStepInputs(step, child, inputs);
      const stepRun = parentStep ? null : run.steps.find((candidate) => candidate.stepId === step.scriptId);
      if (stepRun) {
        stepRun.status = "running";
        stepRun.startedAt = new Date().toISOString();
      }
      log(run, "system", `Étape : ${step.label}`);
      await persist(run, owner);
      try {
        await executeDefinition(child, run, owner, controller, stepRun, childInputs, persist);
        if (stepRun) {
          stepRun.status = "completed";
          stepRun.completedAt = new Date().toISOString();
        }
      } catch (error) {
        if (stepRun) {
          stepRun.status = controller.signal.aborted ? "skipped" : "failed";
          stepRun.completedAt = new Date().toISOString();
          stepRun.error = error instanceof Error ? error.message : String(error);
        }
        throw error;
      }
      await persist(run, owner);
    }
    return;
  }

  const command = resolveAgentCommand(script, validateAgentScriptInputs(script, inputs));
  if (!command) throw new Error(`Le script ${script.id} ne possède pas de commande exécutable.`);
  log(run, "system", `Commande autorisée : ${command.executable} ${command.args.join(" ")}`);
  await persistRun(run, owner);
  const childCancelMarker = `${cancelFile(owner, run.projectId, run.runId)}.child`;
  const result = await runLocalCommand(command.executable, command.args, {
    cwd: command.cwd,
    signal: controller.signal,
    timeoutMs: agentScriptExecutionTimeoutMs(script),
    waitTimeoutMs: script.risk === "render" && script.resources?.locks?.includes("heavy-render")
      ? HEAVY_RENDER_RESOURCE_WAIT_TIMEOUT_MS
      : undefined,
    maxStdoutBytes: 200_000,
    maxStderrBytes: 50_000,
    resources: resolveAgentScriptResources(script, run.projectId),
    gracefulCancel: script.gracefulCancellation === true,
    additionalEnv: {
      TRACK_AGENT_SCRIPT_RUN_ID: run.runId,
      TRACK_AGENT_SCRIPT_PROJECT_ID: run.projectId,
      TRACK_AGENT_SCRIPT_ID: run.scriptId,
      ...scriptDesktopApprovalEnvironment(script, run.humanApproval, run.projectId),
      ...(script.registerProjectArtifacts ? {
        TRACK_AGENT_ARTIFACT_OWNER: owner,
        TRACK_AGENT_ARTIFACT_PROJECT_ID: run.projectId,
      } : {}),
      ...(script.gracefulCancellation === true ? { TRACK_AGENT_CANCEL_FILE: childCancelMarker } : {}),
    },
    onResourceWaiting: (resources) => {
      run.status = "queued";
      if (parentStep) parentStep.status = "queued";
      log(run, "system", `En attente du budget partagé · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads · ${resources.locks.join(", ") || "aucun verrou exclusif"}.`);
      return persistRun(run, owner);
    },
    onResourceAcquired: (resources) => {
      run.status = "running";
      if (parentStep) {
        parentStep.status = "running";
        parentStep.startedAt ||= new Date().toISOString();
      }
      log(run, "system", `Ressources réservées · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads · ${resources.locks.join(", ") || "aucun verrou exclusif"}.`);
      return persistRun(run, owner);
    },
  }).finally(() => unlink(childCancelMarker).catch(() => undefined));
  log(run, "stdout", result.stdout);
  log(run, "stderr", result.stderr);
  if (parentStep) parentStep.exitCode = result.code;
  if (result.code !== 0) {
    const exitCode = result.code === -1 ? "aucun code de sortie communiqué par le processus (4294967295 sous Windows)" : `le code ${result.code}`;
    const signal = result.signal ? ` · signal ${result.signal}` : "";
    log(run, "system", `Processus enfant ${result.pid || "inconnu"} terminé avec ${exitCode}${signal}.`);
    const diagnostic = [result.stderr, result.stdout]
      .map((value) => String(value || "").trim())
      .filter(Boolean)
      .map((value) => value.slice(-4_000))
      .join(" · ")
      .replace(/\s+/gu, " ");
    throw new Error(`${script.name} a échoué avec ${exitCode}${signal}.${diagnostic ? ` Sortie : ${diagnostic}` : ""}`);
  }
}

export async function executeRun(run, owner, script, { persist = persistRun } = {}) {
  const controller = new AbortController();
  let checkingCancellation = false;
  let cancellationTimer = null;
  try {
    run.controller = controller;
    activeRunIds.add(run.runId);
    updateActiveRunId();
    run.status = "running";
    run.startedAt = new Date().toISOString();
    run.updatedAt = run.startedAt;
    cancellationTimer = setInterval(async () => {
      if (checkingCancellation || controller.signal.aborted || ["completed", "failed", "cancelled"].includes(run.status)) return;
      checkingCancellation = true;
      try {
        const marker = cancelFile(owner, run.projectId, run.runId);
        try {
          await readFile(marker);
        } catch (error) {
          if (error?.code !== "ENOENT") log(run, "system", `Échec de lecture du signal d’annulation : ${error.message || error}`);
          return;
        }
        await unlink(marker).catch(() => undefined);
        if (["completed", "failed", "cancelled"].includes(run.status)) return;
        controller.abort();
        log(run, "system", "Annulation reçue du canal de contrôle partagé.");
        try {
          await persistRun(run, owner);
        } catch (error) {
          const message = error instanceof Error ? error.message : String(error);
          log(run, "system", `État d’annulation non sauvegardé : ${message}`);
          process.stderr.write(`[agent-script-runner] run ${run.runId}: ${message}\n`);
        }
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        log(run, "system", `Échec du contrôle d’annulation : ${message}`);
      } finally {
        checkingCancellation = false;
      }
    }, 200);
    cancellationTimer.unref?.();
    const maintenanceSync = script.id === "project.registry-sync" && script.automaticMaintenance === true;
    const reviewGatedNarration = hasApprovedVoiceReviewGate(script);
    log(run, "system", allScriptsAreReadOnly(script)
      ? "Mode lecture seule confirmé."
      : maintenanceSync
        ? "Projection d’identités dérivée autorisée automatiquement; sources précontrôlées et verrouillées par le scheduler."
        : reviewGatedNarration
          ? "La génération est autorisée après validation vocale enregistrée; le résultat audio restera en attente de votre revue."
          : run.humanApproval?.approvalSource === "conversation"
            ? "Autorisation donnée dans la conversation et liée au projet et aux paramètres de ce run."
            : "Le script demande une écriture ou un rendu : une approbation autorisée est requise.");
    await persist(run, owner);
    if (run.dryRun) {
      log(run, "system", "Prévisualisation uniquement : aucune commande n’est exécutée.");
    } else {
      await executeDefinition(script, run, owner, controller, null, run.inputs, persist);
    }
    run.status = "completed";
    run.completedAt = new Date().toISOString();
    log(run, "system", run.dryRun ? "Plan prêt." : "Exécution terminée avec succès.");
  } catch (error) {
    run.status = error?.code === "ABORT_ERR" ? "cancelled" : "failed";
    run.error = error instanceof Error ? error.message : String(error);
    run.completedAt = new Date().toISOString();
    log(run, "system", run.error);
  } finally {
    if (cancellationTimer) clearInterval(cancellationTimer);
    run.controller = null;
    activeRunIds.delete(run.runId);
    updateActiveRunId();
    run.updatedAt = new Date().toISOString();
    try {
      await persist(run, owner);
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      run.status = "failed";
      run.error = run.error ? `${run.error} · ${message}` : message;
      run.completedAt = new Date().toISOString();
      log(run, "system", `Le statut terminal n’a pas pu être sauvegardé : ${message}`);
      try {
        await persist(run, owner);
      } catch (retryError) {
        const retryMessage = retryError instanceof Error ? retryError.message : String(retryError);
        log(run, "system", `Nouvel échec de sauvegarde du statut terminal : ${retryMessage}`);
        process.stderr.write(`[agent-script-runner] run ${run.runId}: ${retryMessage}\n`);
      }
    }
  }
  return publicRun(run);
}

function hydrateRun(snapshot) {
  if (!snapshot?.runId || !snapshot?.projectId || !snapshot?.scriptId) return null;
  const run = { ...snapshot, controller: null };
  if (run.status === "queued" || run.status === "running") {
    let processIsAlive = false;
    try {
      if (Number.isInteger(run.processId) && run.processId > 0) {
        process.kill(run.processId, 0);
        processIsAlive = true;
      }
    } catch (error) {
      processIsAlive = error?.code === "EPERM";
    }
    if (!processIsAlive) {
      const recoveredAt = new Date().toISOString();
      run.status = "failed";
      run.error = "Le service local s’est arrêté avant la fin de cette exécution. Relance le script après vérification.";
      run.completedAt = recoveredAt;
      run.updatedAt = recoveredAt;
      appendAgentRunLog(run, "system", run.error, { now: () => recoveredAt });
    }
  }
  return run;
}

export function preferCachedRun(cached, snapshot) {
  if (!cached) return hydrateRun(snapshot);
  if (cached.controller && (cached.status === "queued" || cached.status === "running")) return cached;

  const cachedUpdatedAt = Date.parse(cached.updatedAt || cached.completedAt || cached.createdAt || "");
  const snapshotUpdatedAt = Date.parse(snapshot?.updatedAt || snapshot?.createdAt || "");
  if (Number.isFinite(cachedUpdatedAt) && (!Number.isFinite(snapshotUpdatedAt) || cachedUpdatedAt > snapshotUpdatedAt)) {
    return cached;
  }
  return hydrateRun(snapshot);
}

async function loadRun(owner, projectId, runId, { signal } = {}) {
  const key = runCacheKey(owner, projectId, runId);
  const cached = runs.get(key);
  if (cached?.projectId === projectId
    && cached.controller
    && ["queued", "running"].includes(cached.status)) return cached;
  try {
    const snapshot = JSON.parse(await readFile(runFile(owner, projectId, runId), { encoding: "utf8", signal }));
    const run = preferCachedRun(cached?.projectId === projectId ? cached : null, snapshot);
    if (run) runs.set(key, run);
    return run;
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

async function listRuns(owner, projectId, limit = MAX_RUNS) {
  const directory = scopeFolder(owner, projectId);
  const names = await readdir(directory).catch((error) => error?.code === "ENOENT" ? [] : Promise.reject(error));
  const result = [];
  for (const name of names.filter((entry) => entry.endsWith(".json"))) {
    try {
      const snapshot = JSON.parse(await readFile(path.join(directory, name), "utf8"));
      const key = runCacheKey(owner, projectId, snapshot.runId);
      const run = preferCachedRun(runs.get(key), snapshot);
      if (!run) continue;
      runs.set(key, run);
      result.push(publicRun(run));
    } catch {
      // Keep the manager available if an interrupted write left a bad file.
    }
  }
  const sorted = result.sort((left, right) => Date.parse(right.createdAt) - Date.parse(left.createdAt));
  return limit > 0 ? sorted.slice(0, limit) : sorted;
}

export async function listAgentScriptRuns({ owner, projectId, limit = MAX_RUNS }) {
  return listRuns(owner, safeId(projectId), limit);
}

export async function startAgentScript({ owner, projectId, scriptId, inputs = {}, dryRun = false, humanApproval = null }) {
  const script = getAgentScript(scriptId);
  if (!script) throw httpError("Script agent inconnu.", 404);
  if (script.executionDisabledReason) throw httpError(script.executionDisabledReason, 403);
  if (script.type === "template" && !dryRun) throw httpError("Un template est un plan consultatif. Utilise « plan » ou l’option de prévisualisation; il ne peut pas exécuter ses étapes automatiquement.", 422);
  const normalizedProjectId = safeId(projectId);
  let normalizedInputs;
  try {
    normalizedInputs = validateAgentScriptInputs(script, inputs);
  } catch (error) {
    error.status = error.status || 422;
    throw error;
  }
  if (script.desktopApprovalOnly && !dryRun) {
    const approvedAt = Date.parse(humanApproval?.approvedAt || "");
    const expectedFingerprint = createHash("sha256").update(JSON.stringify(normalizedInputs)).digest("hex");
    const approvalIsFresh = Number.isFinite(approvedAt) && approvedAt <= Date.now() + 1_000 && Date.now() - approvedAt <= 10 * 60 * 1_000;
    const approvalMatches = humanApproval?.scriptId === script.id
      && humanApproval?.projectId === normalizedProjectId
      && Boolean(humanApproval?.approvalId)
      && approvalIsFresh
      && humanApproval?.inputsFingerprint === expectedFingerprint;
    const desktopApproval = owner === "desktop" && humanApproval?.approvedBy === "desktop-user";
    const conversationApproval = script.conversationApprovalAllowed === true
      && humanApproval?.approvedBy === "conversation-user"
      && humanApproval?.approvalSource === "conversation"
      && typeof humanApproval?.approvalText === "string"
      && Boolean(humanApproval.approvalText.trim());
    if (!approvalMatches || (!desktopApproval && !conversationApproval)) {
      throw httpError("Cette action exige une confirmation récente liée au script, au projet et aux paramètres, depuis une voie d’approbation autorisée.", 403);
    }
  }
  const commandPreview = allCommandPreviews(script, normalizedInputs);
  const now = new Date().toISOString();
  const run = {
    runId: "agent-run-" + randomUUID(),
    processId: process.pid,
    projectId: normalizedProjectId,
    scriptId: script.id,
    scriptType: script.type,
    status: "queued",
    dryRun: Boolean(dryRun),
    inputs: normalizedInputs,
    humanApproval,
    resources: resolveAgentScriptResources(script, normalizedProjectId),
    commandPreview,
    steps: (script.steps || []).map((step) => ({ stepId: step.scriptId, label: step.label, status: "queued" })),
    logs: [],
    logsTruncated: false,
    droppedLogLines: 0,
    droppedLogCharacters: 0,
    createdAt: now,
    updatedAt: now,
    controller: null,
  };
  const key = runCacheKey(owner, normalizedProjectId, run.runId);
  runs.set(key, run);
  try {
    await persistRun(run, owner);
  } catch (error) {
    runs.delete(key);
    throw error;
  }
  void executeRun(run, owner, script).catch((error) => {
    const failedAt = new Date().toISOString();
    const message = error instanceof Error ? error.message : String(error);
    run.controller?.abort();
    run.controller = null;
    run.status = "failed";
    run.error = message;
    run.completedAt = failedAt;
    run.updatedAt = failedAt;
    log(run, "system", `Erreur inattendue du cycle de vie : ${message}`);
    activeRunIds.delete(run.runId);
    updateActiveRunId();
    void persistRun(run, owner).catch((persistError) => {
      const persistMessage = persistError instanceof Error ? persistError.message : String(persistError);
      process.stderr.write(`[agent-script-runner] run ${run.runId}: ${persistMessage}\n`);
    });
  });
  return publicRun(run);
}

export async function cancelAgentScript({ owner, projectId, runId }) {
  const run = await loadRun(owner, projectId, runId);
  if (!run) throw httpError("Exécution de script introuvable.", 404);
  if (run.controller && ["queued", "running"].includes(run.status)) {
    run.controller.abort();
    log(run, "system", "Annulation demandée par l’utilisateur.");
    await persistRun(run, owner);
  } else if (["queued", "running"].includes(run.status)) {
    await writeFile(cancelFile(owner, projectId, runId), new Date().toISOString(), { flag: "w" });
    // The worker owns this snapshot. Persisting this process's cached copy can
    // overwrite a terminal state the worker wrote between the read and marker.
    return publicRun(await loadRun(owner, projectId, runId) || run);
  }
  return publicRun(run);
}

export async function getAgentScriptRun({ owner, projectId, runId, signal }) {
  const run = await loadRun(owner, projectId, runId, { signal });
  return run ? publicRun(run) : null;
}

export async function handleAgentScripts(request, response) {
  const url = new URL(request.url, "http://127.0.0.1");
  if (!url.pathname.startsWith("/api/agent-scripts")) return false;
  if (request.headers.origin || request.headers["sec-fetch-site"] || request.headers["x-track-internal"] !== "agent-scripts-v1") {
    json(response, 403, { error: "Accès réservé à l’interface locale du projet." });
    return true;
  }

  try {
    const owner = String(request.headers["x-track-owner"] || "").trim();
    if (!owner) throw httpError("Compte requis pour accéder aux exécutions.", 401);
    const projectId = String(url.searchParams.get("projectId") || "").trim();
    if (!projectId) throw httpError("Un projet Studio est obligatoire pour exécuter un script agent.", 400);
    const segments = url.pathname.split("/").filter(Boolean);
    const runId = segments[2] === "runs" && segments[3] ? decodeURIComponent(segments[3]) : "";

    if (request.method === "GET" && !runId) {
      const scopedIds = scopedActiveRunIds(owner, projectId);
      json(response, 200, {
        scripts: listAgentScripts().filter((script) =>
          !script.executionDisabledReason && (owner === "desktop" || !script.desktopApprovalOnly)),
        runs: await listRuns(owner, projectId),
        activeRunId: scopedIds[0] || "",
        activeRunIds: scopedIds,
      });
      return true;
    }
    if (request.method === "GET" && runId) {
      const run = await loadRun(owner, projectId, runId);
      if (!run) throw Object.assign(new Error("Exécution de script introuvable."), { code: "ENOENT" });
      json(response, 200, { run: publicRun(run) });
      return true;
    }
    if (request.method === "POST" && !runId) {
      let body;
      try {
        body = JSON.parse(await readBody(request) || "{}");
      } catch (error) {
        if (error?.status) throw error;
        if (error instanceof SyntaxError) throw httpError("La demande de script n’est pas un JSON valide.", 400);
        throw error;
      }
      if (!body || typeof body !== "object" || Array.isArray(body)) throw httpError("La demande de script doit former un objet JSON.", 400);
      const run = await startAgentScript({ owner, projectId, scriptId: body.scriptId, inputs: body.inputs, dryRun: body.dryRun });
      json(response, 202, { run });
      return true;
    }
    if (request.method === "POST" && runId && segments[4] === "cancel") {
      const run = await cancelAgentScript({ owner, projectId, runId });
      json(response, 200, { run });
      return true;
    }
    throw httpError("Opération de script agent non prise en charge.", 405);
  } catch (error) {
    const status = Number.isInteger(error?.status)
      ? error.status
      : error?.code === "ENOENT" ? 404
        : error?.message?.includes("déjà en cours") ? 409
          : 500;
    const message = status >= 500
      ? "Le gestionnaire local de scripts est indisponible. Consulte les journaux du projet."
      : error instanceof Error ? error.message : "Script agent indisponible.";
    json(response, status, { error: message });
    return true;
  }
}

export { activeRunId };
