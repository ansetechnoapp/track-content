#!/usr/bin/env node

import { access, readFile, readdir } from "node:fs/promises";
import { existsSync } from "node:fs";
import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { AGENT_SCRIPTS } from "../tools/agent-script-registry.mjs";
import { auditAgentDocs } from "./agent-docs-audit.mjs";
import { pendingSkillPointers } from "./sync-claude-skills.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const errors = [];
const scriptsById = new Map();

function report(condition, message) {
  if (!condition) errors.push(message);
}

function listGitFiles(...options) {
  return execFileSync("git", ["ls-files", "-z", ...options], { cwd: ROOT, encoding: "utf8" }).split("\0").filter(Boolean);
}

function findProjectScriptFiles(value) {
  const text = Array.isArray(value) ? value.filter((item) => typeof item === "string").join(" ") : String(value || "");
  return [...text.matchAll(/(?:^|[\s"'`])((?:tools|scripts)[\\/][^\s"'`]+)/g)]
    .map((match) => match[1].replace(/[),;]+$/g, ""));
}

const fileVerificationCache = new Map();

async function verifyProjectScriptFile(reference, source) {
  const resolved = path.resolve(ROOT, reference.replaceAll("\\", path.sep).replaceAll("/", path.sep));
  const relative = path.relative(ROOT, resolved);
  if (relative.startsWith("..") || path.isAbsolute(relative)) {
    report(false, `${source} sort du dépôt : ${reference}.`);
    return;
  }
  let exists = fileVerificationCache.get(resolved);
  if (exists === undefined) {
    exists = await access(resolved).then(() => true).catch(() => false);
    fileVerificationCache.set(resolved, exists);
  }
  if (!exists) {
    report(false, `${source} référence un fichier absent : ${reference}.`);
  }
}

async function listToolSourceFiles(directory) {
  const files = [];
  for (const entry of await readdir(directory, { withFileTypes: true })) {
    const fullPath = path.join(directory, entry.name);
    if (entry.isDirectory()) files.push(...await listToolSourceFiles(fullPath));
    else if (entry.isFile() && /\.(?:mjs|cjs|js|ts|tsx|py)$/.test(entry.name)) files.push(fullPath);
  }
  return files;
}

for (const script of AGENT_SCRIPTS) {
  report(!scriptsById.has(script.id), `Identifiant de script en double : ${script.id}.`);
  scriptsById.set(script.id, script);
  const inputIds = new Set();
  for (const definition of script.inputs || []) {
    report(!inputIds.has(definition.id), `Entrée en double dans ${script.id} : ${definition.id}.`);
    inputIds.add(definition.id);
    report(["text", "textarea", "multiline", "path", "number", "choice"].includes(definition.type), `Type d’entrée invalide dans ${script.id} : ${definition.id}.`);
    if (definition.type === "choice") {
      report(Array.isArray(definition.choices) && definition.choices.length > 0, `Choix absents dans ${script.id} : ${definition.id}.`);
    }
    if (Array.isArray(definition.choices)) {
      report(definition.choices.every((choice) => typeof choice === "string" && choice.trim()), `Choix invalides dans ${script.id} : ${definition.id}.`);
      report(new Set(definition.choices).size === definition.choices.length, `Choix en double dans ${script.id} : ${definition.id}.`);
    }
    if (typeof definition.minimum === "number" && typeof definition.maximum === "number") {
      report(definition.minimum <= definition.maximum, `Bornes numériques inversées dans ${script.id} : ${definition.id}.`);
    }
  }
  for (const token of script.command?.args || []) {
    if (token && typeof token === "object") {
      report(typeof token.input === "string", `Argument de commande mal formé dans ${script.id}.`);
      if (typeof token.input === "string") report(inputIds.has(token.input), `Commande ${script.id} référence une entrée non déclarée : ${token.input}.`);
      if (token.flag) report(String(token.flag).startsWith("-"), `Option invalide pour ${script.id} : ${token.flag}.`);
    }
  }
  if (script.risk === "render") {
    const resources = script.resources;
    report(Boolean(resources && Number.isInteger(resources.memoryMiB) && resources.memoryMiB > 0
      && Number.isInteger(resources.cpuThreads) && resources.cpuThreads > 0
      && Array.isArray(resources.locks) && resources.locks.length > 0),
    `Le rendu ${script.id} doit déclarer RAM, CPU et verrou dans le registre.`);
  }
  for (const reference of findProjectScriptFiles(script.command?.args || [])) {
    await verifyProjectScriptFile(reference, `Le script agent ${script.id}`);
  }
}

const visited = new Set();
const visiting = new Set();
function checkWorkflow(script) {
  if (visited.has(script.id)) return;
  if (visiting.has(script.id)) {
    report(false, `Cycle détecté dans le workflow ${script.id}.`);
    return;
  }
  visiting.add(script.id);
  const parentInputs = new Set((script.inputs || []).map((definition) => definition.id));
  report(Array.isArray(script.steps), `Les étapes de ${script.id} doivent être une liste.`);
  for (const step of Array.isArray(script.steps) ? script.steps : []) {
    if (!step || typeof step !== "object" || typeof step.scriptId !== "string") {
      report(false, `Étape mal formée dans ${script.id}.`);
      continue;
    }
    const child = scriptsById.get(step.scriptId);
    report(Boolean(child), `Étape ${step.scriptId} introuvable dans ${script.id}.`);
    if (!child) continue;

    const childInputs = new Set((child.inputs || []).map((definition) => definition.id));
    for (const [childInputId, source] of Object.entries(step.inputs || {})) {
      report(childInputs.has(childInputId), `Mapping vers une entrée absente de ${child.id} : ${childInputId}.`);
      if (source && typeof source === "object") {
        report(typeof source.input === "string", `Mapping mal formé vers ${child.id}.${childInputId}.`);
        if (typeof source.input === "string") report(parentInputs.has(source.input), `${script.id} ne déclare pas l’entrée parent ${source.input} utilisée par ${child.id}.`);
      } else {
        report(typeof source === "string", `Valeur de mapping invalide vers ${child.id}.${childInputId}.`);
      }
    }
    for (const definition of child.inputs || []) {
      if (script.type === "workflow" && definition.required && !parentInputs.has(definition.id) && !Object.hasOwn(step.inputs || {}, definition.id)) {
        report(false, `${script.id} ne fournit pas l’entrée obligatoire ${definition.id} à ${child.id}.`);
      }
    }
    if (child.type === "workflow") checkWorkflow(child);
  }
  visiting.delete(script.id);
  visited.add(script.id);
}

for (const script of AGENT_SCRIPTS) if (["workflow", "template"].includes(script.type)) checkWorkflow(script);

let quickActions = [];
let packageScripts = {};
try {
  quickActions = JSON.parse(await readFile(path.join(ROOT, "scripts/quick-actions.json"), "utf8"));
  report(Array.isArray(quickActions), "scripts/quick-actions.json doit contenir une liste.");
} catch (error) {
  report(false, `Impossible de lire scripts/quick-actions.json : ${error.message}`);
}

const aliases = new Set();
for (const action of Array.isArray(quickActions) ? quickActions : []) {
  if (!action || typeof action !== "object") {
    report(false, "Chaque raccourci doit être un objet.");
    continue;
  }
  report(typeof action.id === "string" && typeof action.scriptId === "string" && typeof action.description === "string", "Chaque raccourci doit déclarer id, scriptId et description sous forme de texte.");
  report(Boolean(action.id && action.scriptId && action.description), "Chaque raccourci doit déclarer id, scriptId et description.");
  report(!aliases.has(action.id), `Alias rapide en double : ${action.id}.`);
  aliases.add(action.id);
  const script = scriptsById.get(action.scriptId);
  report(Boolean(script), `Le raccourci ${action.id} référence un script absent : ${action.scriptId}.`);
  report(script?.type !== "template", `Le raccourci ${action.id} ne peut pas lancer un template consultatif.`);
}

try {
  const pkg = JSON.parse(await readFile(path.join(ROOT, "package.json"), "utf8"));
  packageScripts = pkg.scripts || {};
  report(Boolean(packageScripts["agent:scripts"]), "La commande agent:scripts doit rester disponible dans package.json.");
  report(Boolean(packageScripts["scripts:doctor"]), "La commande scripts:doctor doit rester disponible dans package.json.");
  for (const [name, command] of Object.entries(packageScripts)) {
    for (const reference of findProjectScriptFiles(command)) {
      await verifyProjectScriptFile(reference, `La commande pnpm ${name}`);
    }
    if (!name.startsWith("scripts:")) continue;
    const suffix = name.slice("scripts:".length);
    if (["list", "commands", "find", "doctor"].includes(suffix)) continue;
    report(String(command).includes(`quick ${suffix}`), `La commande courte ${name} ne cible pas l’alias quick ${suffix}.`);
  }
} catch (error) {
  report(false, `Impossible de lire package.json : ${error.message}`);
}

const hyperFramesServicePath = path.join(ROOT, "tools", "hyperframes-render-service.mjs");
const toolSourceFiles = await listToolSourceFiles(path.join(ROOT, "tools"));
await Promise.all(toolSourceFiles.map(async (sourcePath) => {
  const source = await readFile(sourcePath, "utf8");
  if (source.includes("createHyperFramesCompositionRender") && path.resolve(sourcePath) !== hyperFramesServicePath) {
    report(source.includes("hyperframes-render-service.mjs"), `${path.relative(ROOT, sourcePath).replaceAll("\\", "/")} lance HyperFrames sans passer par le service partagé.`);
  }
  if (/\bKokoro\s*\(/.test(source)) {
    report(source.includes("TRACK_CONTENT_RESOURCE_LEASE"), `${path.relative(ROOT, sourcePath).replaceAll("\\", "/")} charge Kokoro sans exiger le bail RAM/CPU partagé.`);
  }
}));

if (await access(hyperFramesServicePath).then(() => true).catch(() => false)) {
  const hyperFramesService = await readFile(hyperFramesServicePath, "utf8");
  report(hyperFramesService.includes("withResourceLease("), "Le service HyperFrames doit prendre un bail RAM/CPU partagé avant le rendu.");
} else {
  report(false, "Le service de rendu HyperFrames partagé est absent.");
}

// CapCut is the only approved editor in this repository. Keep the retired
// installer out of the executable tool surface even though old references may
// remain in archived notes.
const forbiddenOperationalScripts = ["tools/setup-kdenlive.ps1", "bun.lock", "package-lock.json"];
for (const reference of forbiddenOperationalScripts) {
  try {
    await access(path.join(ROOT, reference));
    report(false, `Fichier ou script interdit présent : ${reference}.`);
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
  }
}

for (const instructionFile of ["CLAUDE.md", "GEMINI.md"]) {
  try {
    const content = await readFile(path.join(ROOT, instructionFile), "utf8");
    const lineCount = content.split(/\r?\n/).length;
    report(lineCount <= 15, `${instructionFile} dépasse 15 lignes (${lineCount}) : garder uniquement le pointeur vers AGENTS.md.`);
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
  }
}

for (const { target } of pendingSkillPointers(ROOT)) {
  report(false, `Renvoi de skill périmé, .claude/skills/${target} : lancer node scripts/sync-claude-skills.mjs.`);
}

let trackedFiles = [];
let repositoryFiles = [];
try {
  trackedFiles = listGitFiles();
  repositoryFiles = listGitFiles("--cached", "--others", "--exclude-standard")
    .filter((file) => existsSync(path.join(ROOT, file)));
} catch {
  // Ignore when git metadata is unavailable (e.g., packaged tarball).
}
for (const file of trackedFiles) {
  const base = path.basename(file);
  if (/_probe\.png$/i.test(base) || /-chat-.*\.md$/i.test(base)) {
    report(false, `Artefact local/debug suivi par Git : ${file}.`);
  }
}
for (const problem of auditAgentDocs(ROOT, repositoryFiles)) report(false, problem);

if (errors.length) {
  console.error(`Catalogue invalide (${errors.length} erreur${errors.length === 1 ? "" : "s"}) :`);
  for (const error of errors) console.error(`- ${error}`);
  process.exitCode = 1;
} else {
  console.log(`Catalogue valide : ${AGENT_SCRIPTS.length} scripts agent, ${quickActions.length} raccourcis, ${Object.keys(packageScripts).length} commandes pnpm.`);
  console.log("Entrées, options, workflows, références et alias cohérents.");
  console.log("Consignes des agents : liens, chemins cités, tailles, commandes et renvois de skills contrôlés.");
}
