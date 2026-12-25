#!/usr/bin/env node

import { readFile } from "node:fs/promises";
import path from "node:path";
import {
  buildAgentScriptCommandPlan,
  getAgentScript,
  listAgentScripts,
  serializeAgentScript,
  validateAgentScriptInputs,
} from "./agent-script-registry.mjs";

const DEFAULT_WAIT_TIMEOUT_MS = 45 * 60 * 1_000;
let runtimeInitialized = false;

async function ensureWorktreeRuntime() {
  if (runtimeInitialized) return;
  const { initializeWorktreeRuntime } = await import("./worktree-runtime.mjs");
  initializeWorktreeRuntime();
  runtimeInitialized = true;
}

function desktopSessionUrl() {
  return `${process.env.TRACK_APP_URL || `http://127.0.0.1:${process.env.TRACK_APP_PORT || "3100"}`}/api/desktop/session`;
}

async function resolveRunContext() {
  await ensureWorktreeRuntime();
  try {
    const response = await fetch(desktopSessionUrl(), { signal: AbortSignal.timeout(2500), cache: "no-store" });
    const session = await response.json();
    if (response.ok
      && session?.service_id === "track-content-web-dev"
      && session?.environment === "development"
      && session?.persistence?.kind === "cloudflare-d1"
      && session?.persistence?.mode === "local-development"
      && session?.persistence?.ready === true
      && typeof session?.owner_key === "string"
      && session.owner_key.trim()) return { owner: session.owner_key, sharedDesktop: true };
  } catch {
    // Standalone/offline CLI runs retain their isolated terminal history below.
  }
  return { owner: "terminal", sharedDesktop: false };
}

async function loadRunner({ sharedDesktop }) {
  if (sharedDesktop) {
    const { desktopDataRoot } = await import("./desktop-data-root.mjs");
    process.env.TRACK_AGENT_SCRIPT_RUNS_DIR = path.join(desktopDataRoot(), "agent-script-runs");
  }
  return import("./agent-script-runner.mjs");
}

function usage() {
  console.log(`Gestionnaire de scripts agent · Track Content

Usage:
  node tools/agent-script-manager.mjs <commande> [...]   (ou pnpm run agent:scripts -- <commande> [...])

Commandes:
  list [--json] [--active-only | --exclude-legacy]
  commands [--json]
  search <mot-clé> [--json] [--active-only | --exclude-legacy]
  quick [alias] [--project-id <id>] [--dry-run] [--json]
  show <script-id>
  plan <script-id> [--inputs-file <fichier.json>] [--input clé=valeur]
  run <script-id> --project-id <id> [--dry-run] [--inputs-file <fichier.json>] [--input clé=valeur]
  approve-run <script-id> --project-id <id> --approval-text <autorisation> [--inputs-file <fichier.json>] [--input clé=valeur]
  status <run-id> --project-id <id>

Raccourcis package.json : pnpm run scripts:list | scripts:commands | scripts:find -- <mot-clé>
                            pnpm run scripts:preflight | scripts:project-audit

Les exécutables sont allowlistés dans tools/agent-script-registry.mjs.
Les workflows s’exécutent dans l’ordre déclaré, sans shell arbitraire.
L’attente d’un run est bornée à 45 minutes par défaut; utilise --wait-timeout-ms pour l’ajuster (maximum 24 heures).`);
  console.log("Le terminal exécute les actions en lecture seule. Les scripts protégés demandent une confirmation Desktop. Les rendus audio sont déposés dans le projet puis écoutés et validés dans Studio de montage → Audio → Sources; aucun flux de narration ne publie de lecteur dans Outils web.");
}

function parseArgs(argv) {
  argv = argv.filter((value) => value !== "--");
  const command = argv[0] || "list";
  const options = {
    command,
    scriptId: "",
    inputs: {},
    inputsFile: "",
    json: false,
    dryRun: false,
    excludeLegacy: false,
    projectId: "cli-local",
    projectIdProvided: false,
    approvalText: "",
    waitTimeoutMs: DEFAULT_WAIT_TIMEOUT_MS,
  };
  for (let index = 1; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--dry-run") options.dryRun = true;
    else if (value === "--json") options.json = true;
    else if (value === "--active-only" || value === "--exclude-legacy") options.excludeLegacy = true;
    else if (value === "--inputs-file") {
      const inputsFile = argv[++index] || "";
      if (!inputsFile || inputsFile.startsWith("--")) throw new Error("--inputs-file exige un chemin de fichier JSON.");
      options.inputsFile = inputsFile;
    }
    else if (value === "--project-id") {
      const projectId = argv[++index] || "";
      if (!projectId || projectId.startsWith("--")) throw new Error("--project-id exige un identifiant explicite.");
      options.projectId = projectId;
      options.projectIdProvided = true;
    }
    else if (value === "--approval-text") {
      const approvalText = argv[++index] || "";
      if (!approvalText || approvalText.startsWith("--")) throw new Error("--approval-text exige le texte explicite de l’autorisation.");
      options.approvalText = approvalText;
    }
    else if (value === "--wait-timeout-ms") {
      const waitTimeoutMs = Number(argv[++index]);
      if (!Number.isSafeInteger(waitTimeoutMs) || waitTimeoutMs < 1 || waitTimeoutMs > 24 * 60 * 60 * 1_000) {
        throw new Error("--wait-timeout-ms doit être un entier entre 1 et 86400000.");
      }
      options.waitTimeoutMs = waitTimeoutMs;
    }
    else if (value === "--input") {
      const pair = String(argv[++index] || "");
      const separator = pair.indexOf("=");
      if (separator < 1) throw new Error("Format d’entrée attendu : --input clé=valeur.");
      options.inputs[pair.slice(0, separator)] = pair.slice(separator + 1);
    } else if (!value.startsWith("-") && !options.scriptId) {
      options.scriptId = value;
    } else {
      throw new Error(`Option inconnue : ${value}. Utilise « pnpm run agent:scripts -- help ».`);
    }
  }
  return options;
}

async function resolveInputs(options) {
  if (!options.inputsFile) return options.inputs;
  const raw = JSON.parse(await readFile(path.resolve(options.inputsFile), "utf8"));
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    throw new Error("--inputs-file doit contenir un objet JSON { \"clé\": \"valeur\" }.");
  }
  const merged = {};
  for (const [key, value] of Object.entries(raw)) {
    if (value === null || value === undefined) continue;
    if (Array.isArray(value)) {
      if (!value.every((item) => ["string", "number", "boolean"].includes(typeof item))) {
        throw new Error(`Le paramètre « ${key} » dans --inputs-file ne peut contenir que des valeurs scalaires.`);
      }
      merged[key] = value.map(String).join("\n");
    } else if (["string", "number", "boolean"].includes(typeof value)) {
      merged[key] = String(value);
    } else {
      throw new Error(`Le paramètre « ${key} » dans --inputs-file doit être une chaîne, un nombre, un booléen ou une liste de chaînes.`);
    }
  }
  return { ...merged, ...options.inputs };
}

async function readQuickActions() {
  const entries = JSON.parse(await readFile(new URL("../scripts/quick-actions.json", import.meta.url), "utf8"));
  if (!Array.isArray(entries)) throw new Error("scripts/quick-actions.json doit contenir une liste.");
  return entries;
}

async function readPackageScripts() {
  const pkg = JSON.parse(await readFile(new URL("../package.json", import.meta.url), "utf8"));
  return Object.entries(pkg.scripts || {}).map(([name, command]) => ({ name, command }));
}

function printQuickActions(entries, asJson = false) {
  if (asJson) {
    console.log(JSON.stringify(entries.map((action) => ({
      ...action,
      risk: getAgentScript(action.scriptId)?.risk || "inconnu",
    })), null, 2));
    return;
  }
  console.log("Raccourcis rapides :");
  for (const action of entries) {
    const script = getAgentScript(action.scriptId);
    console.log(`${action.id} | ${script?.risk || "inconnu"} | ${action.scriptId} | ${action.description}`);
  }
}

async function printCommands(asJson = false) {
  const scripts = await readPackageScripts();
  if (asJson) {
    console.log(JSON.stringify(scripts, null, 2));
    return;
  }
  for (const { name, command } of scripts) console.log(`pnpm run ${name} | ${command}`);
}

async function search(term, asJson = false, excludeLegacy = false) {
  const normalized = String(term || "").trim().toLocaleLowerCase("fr");
  if (!normalized) throw new Error("Indique un mot-clé, par exemple « capcut » ou « voice ».");
  const agents = listAgentScripts()
    .filter((script) => !excludeLegacy || (!script.executionDisabledReason && script.legacy !== true))
    .filter((script) => [script.id, script.name, script.family, script.description].join(" ").toLocaleLowerCase("fr").includes(normalized));
  const commands = (await readPackageScripts()).filter(({ name, command }) => `${name} ${command}`.toLocaleLowerCase("fr").includes(normalized));
  if (asJson) {
    console.log(JSON.stringify({ query: term, scripts: agents, commands }, null, 2));
    return;
  }
  console.log("Scripts agents :");
  if (!agents.length) console.log("  Aucun résultat.");
  else for (const script of agents) console.log(`  ${script.id} | ${script.risk} | ${script.name}`);
  console.log("Commandes pnpm :");
  if (!commands.length) console.log("  Aucun résultat.");
  else for (const { name, command } of commands) console.log(`  pnpm run ${name} | ${command}`);
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (["help", "--help", "-h"].includes(options.command)) return usage();
  if (options.command === "status") {
    if (!options.scriptId) throw new Error("Indique le run à consulter : status <run-id>.");
    const runContext = await resolveRunContext();
    let run;
    if (!runContext.sharedDesktop) {
      const { recoverAgentRunSnapshot } = await import("./agent-run-recovery.mjs");
      // Offline lookup is a local snapshot inspection, never an adopted identity.
      run = await recoverAgentRunSnapshot({ projectId: options.projectId, runId: options.scriptId });
    } else {
      run = await (await loadRunner(runContext)).getAgentScriptRun({ owner: runContext.owner, projectId: options.projectId, runId: options.scriptId });
    }
    if (!run) throw new Error(`Le journal d’exécution du run ${options.scriptId} n’est pas disponible dans les historiques consultés; cela ne prouve pas l’absence d’effet.`);
    if (run.recovery) console.error("Lecture locale d’un journal enregistré, propriétaire de session non confirmé. Le statut persisté ne vérifie ni le worker ni ses effets et n’autorise aucune reprise automatique.");
    console.log(JSON.stringify(run, null, 2));
    return;
  }
  if (options.command === "list") {
    const scripts = listAgentScripts().filter((script) => !options.excludeLegacy || (!script.executionDisabledReason && script.legacy !== true));
    if (options.json) {
      console.log(JSON.stringify(scripts, null, 2));
      return;
    }
    for (const script of scripts) console.log(`${script.id} | ${script.type} | ${script.risk} | ${script.family} | ${script.name}`);
    return;
  }
  if (options.command === "commands") return printCommands(options.json);
  if (options.command === "search") return search(options.scriptId, options.json, options.excludeLegacy);
  if (options.command === "quick") {
    const actions = await readQuickActions();
    if (!options.scriptId || options.scriptId === "list") return printQuickActions(actions, options.json);
    const action = actions.find((entry) => entry.id === options.scriptId);
    if (!action) throw new Error(`Raccourci inconnu : ${options.scriptId}. Lance « pnpm run agent:scripts -- quick » pour les voir.`);
    options.scriptId = action.scriptId;
  }

  const script = getAgentScript(options.scriptId);
  if (!script) throw new Error(`Script agent introuvable : ${options.scriptId}`);
  if (options.command === "show") {
    console.log(JSON.stringify(serializeAgentScript(script), null, 2));
    return;
  }
  const inputs = await resolveInputs(options);
  if (options.command === "plan") {
    const validated = validateAgentScriptInputs(script, inputs);
    console.log(JSON.stringify({
      ...serializeAgentScript(script),
      resolvedInputs: validated,
      resolvedCommands: buildAgentScriptCommandPlan(script, validated),
    }, null, 2));
    return;
  }
  if (options.command !== "run" && options.command !== "quick" && options.command !== "approve-run") throw new Error(`Commande inconnue : ${options.command}`);

  const {
    agentScriptAllowsConversationApproval: allowsConversationApproval,
    agentScriptNeedsHumanApproval: needsHumanApproval,
  } = await import("./agent-script-registry.mjs");

  const conversationApprovalRun = options.command === "approve-run";
  if (options.approvalText && !conversationApprovalRun) {
    throw new Error("--approval-text s’utilise uniquement avec approve-run.");
  }
  if (conversationApprovalRun) {
    if (options.dryRun) throw new Error("approve-run démarre un vrai run; utilise « plan » pour un aperçu sans exécution.");
    if (!options.projectIdProvided) throw new Error("approve-run exige --project-id explicite pour lier l’autorisation au projet.");
    if (!options.approvalText.trim()) throw new Error("approve-run exige --approval-text avec l’autorisation explicite de l’utilisateur.");
  } else if (!options.dryRun && needsHumanApproval(script.id)) {
    const approvalPath = allowsConversationApproval(script.id)
      ? ` Cette action autorise aussi « approve-run ${script.id} --project-id <id> --approval-text <autorisation explicite> ».`
      : " Elle exige une confirmation dans Track Content Desktop.";
    throw new Error(`Action protégée; utilise « plan » pour consulter les commandes.${approvalPath}`);
  }

  const runContext = await resolveRunContext();
  const runOwner = runContext.owner;
  const {
    agentScriptNeedsHumanApproval,
    createConversationApproval,
    getAgentScriptRun,
  } = await loadRunner(runContext);
  let humanApproval = null;
  if (conversationApprovalRun) {
    humanApproval = createConversationApproval(script.id, options.projectId, inputs, options.approvalText);
  } else if (!options.dryRun && agentScriptNeedsHumanApproval(script.id)) {
    throw new Error("Action protégée; utilise « plan » pour consulter les commandes.");
  }

  const [{ startAgentScriptWorker }, { DEFAULT_AGENT_SCRIPT_WAIT_TIMEOUT_MS, waitForAgentScriptRun }] = await Promise.all([
    import("./agent-script-worker-client.mjs"),
    import("./agent-script-run-wait.mjs"),
  ]);
  const waitTimeoutMs = options.waitTimeoutMs ?? DEFAULT_AGENT_SCRIPT_WAIT_TIMEOUT_MS;
  const run = await startAgentScriptWorker({
    owner: runOwner,
    projectId: options.projectId,
    scriptId: script.id,
    inputs,
    dryRun: options.dryRun,
    humanApproval,
  });
  console.log(`Run ${run.runId} · ${conversationApprovalRun ? "approbation conversationnelle et exécution" : options.dryRun ? "plan" : "exécution"} de ${script.id} démarré.`);
  const result = await waitForAgentScriptRun(runOwner, options.projectId, run.runId, getAgentScriptRun, {
    timeoutMs: waitTimeoutMs,
  });
  console.log(JSON.stringify(result, null, 2));
  if (result.status !== "completed") process.exitCode = 1;
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
