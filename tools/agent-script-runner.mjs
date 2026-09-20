import { createHash, randomUUID } from "node:crypto";
import { mkdir, readdir, readFile, rename, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { getAgentScript, listAgentScripts, resolveAgentCommand, serializeAgentScript, validateAgentScriptInputs } from "./agent-script-registry.mjs";
import { runLocalCommand } from "./local-process.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../work/agent-script-runs", import.meta.url)));
const MAX_LOG_LINES = 500;
const MAX_RUNS = 60;
const runs = new Map();
let activeRunId = "";

function safeId(value, fallback = "") {
  const normalized = String(value || "").trim();
  if (!normalized) return fallback;
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(normalized)) throw new Error("Identifiant de script invalide.");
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

async function readBody(request) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > 512 * 1024) throw new Error("La demande de script dépasse 512 Ko.");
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
    logs: run.logs.slice(-MAX_LOG_LINES),
  };
}

async function persistRun(run, owner) {
  const directory = scopeFolder(owner, run.projectId);
  await mkdir(directory, { recursive: true });
  const target = runFile(owner, run.projectId, run.runId);
  const temporary = target + "." + randomUUID() + ".pending";
  await writeFile(temporary, JSON.stringify(publicRun(run), null, 2), { flag: "wx" });
  await rename(temporary, target);
}

function log(run, stream, message) {
  const text = String(message || "").trimEnd();
  if (!text) return;
  for (const line of text.split(/\r?\n/)) {
    run.logs.push({ timestamp: new Date().toISOString(), stream, message: line.slice(0, 4000) });
  }
  run.logs = run.logs.slice(-MAX_LOG_LINES);
  run.updatedAt = new Date().toISOString();
}

function allCommandPreviews(script, result = []) {
  if (script.type === "workflow" || script.type === "template") {
    for (const step of script.steps || []) {
      const child = getAgentScript(step.scriptId);
      if (child) allCommandPreviews(child, result);
    }
    return result;
  }
  result.push(serializeAgentScript(script).commandPreview);
  return result;
}

function allScriptsAreReadOnly(script) {
  if (script.risk !== "read") return false;
  return (script.steps || []).every((step) => {
    const child = getAgentScript(step.scriptId);
    return child ? allScriptsAreReadOnly(child) : false;
  });
}

async function executeDefinition(script, run, owner, controller, parentStep = null) {
  if (controller.signal.aborted) throw Object.assign(new Error("Exécution annulée."), { code: "ABORT_ERR" });
  if (script.type === "workflow" || script.type === "template") {
    for (const step of script.steps || []) {
      const child = getAgentScript(step.scriptId);
      if (!child) throw new Error(`Étape inconnue : ${step.scriptId}.`);
      const stepRun = parentStep ? null : run.steps.find((candidate) => candidate.stepId === step.scriptId);
      if (stepRun) {
        stepRun.status = "running";
        stepRun.startedAt = new Date().toISOString();
      }
      log(run, "system", `Étape : ${step.label}`);
      await persistRun(run, owner);
      try {
        await executeDefinition(child, run, owner, controller, stepRun);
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
      await persistRun(run, owner);
    }
    return;
  }

  const command = resolveAgentCommand(script, run.inputs);
  if (!command) throw new Error(`Le script ${script.id} ne possède pas de commande exécutable.`);
  log(run, "system", `Commande autorisée : ${command.executable} ${command.args.join(" ")}`);
  await persistRun(run, owner);
  const result = await runLocalCommand(command.executable, command.args, {
    cwd: command.cwd,
    signal: controller.signal,
    timeoutMs: 10 * 60 * 1000,
    maxStdoutBytes: 200_000,
    maxStderrBytes: 50_000,
  });
  log(run, "stdout", result.stdout);
  log(run, "stderr", result.stderr);
  if (parentStep) parentStep.exitCode = result.code;
  if (result.code !== 0) throw new Error(`${script.name} a échoué avec le code ${result.code}.`);
}

async function executeRun(run, owner, script) {
  const controller = new AbortController();
  run.controller = controller;
  activeRunId = run.runId;
  run.status = "running";
  run.startedAt = new Date().toISOString();
  run.updatedAt = run.startedAt;
  log(run, "system", allScriptsAreReadOnly(script) ? "Mode lecture seule confirmé." : "Le script demande une écriture ou un rendu : validation humaine requise.");
  await persistRun(run, owner);
  try {
    if (run.dryRun) {
      log(run, "system", "Prévisualisation uniquement : aucune commande n’est exécutée.");
    } else {
      await executeDefinition(script, run, owner, controller);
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
    run.controller = null;
    if (activeRunId === run.runId) activeRunId = "";
    run.updatedAt = new Date().toISOString();
    await persistRun(run, owner);
  }
}

function hydrateRun(snapshot) {
  if (!snapshot?.runId || !snapshot?.projectId || !snapshot?.scriptId) return null;
  const run = { ...snapshot, controller: null };
  if (run.status === "queued" || run.status === "running") {
    run.status = "failed";
    run.error = "Le service local a redémarré avant la fin de cette exécution. Relance le script après vérification.";
    run.completedAt = new Date().toISOString();
    run.logs = [...(Array.isArray(run.logs) ? run.logs : []), {
      timestamp: new Date().toISOString(),
      stream: "system",
      message: run.error,
    }].slice(-MAX_LOG_LINES);
  }
  return run;
}

async function loadRun(owner, projectId, runId) {
  const cached = runs.get(runId);
  if (cached && cached.projectId === projectId) return cached;
  try {
    const snapshot = JSON.parse(await readFile(runFile(owner, projectId, runId), "utf8"));
    const run = hydrateRun(snapshot);
    if (run) runs.set(run.runId, run);
    return run;
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
}

async function listRuns(owner, projectId) {
  const directory = scopeFolder(owner, projectId);
  const names = await readdir(directory).catch((error) => error?.code === "ENOENT" ? [] : Promise.reject(error));
  const result = [];
  for (const name of names.filter((entry) => entry.endsWith(".json"))) {
    try {
      const run = hydrateRun(JSON.parse(await readFile(path.join(directory, name), "utf8")));
      if (!run) continue;
      runs.set(run.runId, run);
      result.push(publicRun(run));
    } catch {
      // Keep the manager available if an interrupted write left a bad file.
    }
  }
  return result.sort((left, right) => Date.parse(right.createdAt) - Date.parse(left.createdAt)).slice(0, MAX_RUNS);
}

export async function startAgentScript({ owner, projectId, scriptId, inputs = {}, dryRun = false }) {
  if (activeRunId) throw new Error("Un autre script agent est déjà en cours. Attends la fin du journal avant de relancer.");
  const script = getAgentScript(scriptId);
  if (!script) throw new Error("Script agent inconnu.");
  const normalizedProjectId = safeId(projectId);
  const normalizedInputs = validateAgentScriptInputs(script, inputs);
  const now = new Date().toISOString();
  const run = {
    runId: "agent-run-" + randomUUID(),
    projectId: normalizedProjectId,
    scriptId: script.id,
    scriptType: script.type,
    status: "queued",
    dryRun: Boolean(dryRun),
    inputs: normalizedInputs,
    commandPreview: allCommandPreviews(script),
    steps: (script.steps || []).map((step) => ({ stepId: step.scriptId, label: step.label, status: "queued" })),
    logs: [],
    createdAt: now,
    updatedAt: now,
    controller: null,
  };
  runs.set(run.runId, run);
  await persistRun(run, owner);
  void executeRun(run, owner, script);
  return publicRun(run);
}

export async function cancelAgentScript({ owner, projectId, runId }) {
  const run = await loadRun(owner, projectId, runId);
  if (!run) throw new Error("Exécution de script introuvable.");
  if (run.controller && ["queued", "running"].includes(run.status)) {
    run.controller.abort();
    log(run, "system", "Annulation demandée par l’utilisateur.");
    await persistRun(run, owner);
  }
  return publicRun(run);
}

export async function getAgentScriptRun({ owner, projectId, runId }) {
  const run = await loadRun(owner, projectId, runId);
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
    const owner = request.headers["x-track-owner"];
    const projectId = String(url.searchParams.get("projectId") || "").trim();
    if (!projectId) throw new Error("Un projet Studio est obligatoire pour exécuter un script agent.");
    const segments = url.pathname.split("/").filter(Boolean);
    const runId = segments[2] === "runs" && segments[3] ? decodeURIComponent(segments[3]) : "";

    if (request.method === "GET" && !runId) {
      json(response, 200, { scripts: listAgentScripts(), runs: await listRuns(owner, projectId), activeRunId });
      return true;
    }
    if (request.method === "GET" && runId) {
      const run = await loadRun(owner, projectId, runId);
      if (!run) throw Object.assign(new Error("Exécution de script introuvable."), { code: "ENOENT" });
      json(response, 200, { run: publicRun(run) });
      return true;
    }
    if (request.method === "POST" && !runId) {
      const body = JSON.parse(await readBody(request) || "{}");
      const run = await startAgentScript({ owner, projectId, scriptId: body.scriptId, inputs: body.inputs, dryRun: body.dryRun });
      json(response, 202, { run });
      return true;
    }
    if (request.method === "POST" && runId && segments[4] === "cancel") {
      const run = await cancelAgentScript({ owner, projectId, runId });
      json(response, 200, { run });
      return true;
    }
    throw new Error("Opération de script agent non prise en charge.");
  } catch (error) {
    const status = error?.code === "ENOENT" ? 404 : error?.message?.includes("déjà en cours") ? 409 : 422;
    json(response, status, { error: error instanceof Error ? error.message : "Script agent indisponible." });
    return true;
  }
}

export { activeRunId };
