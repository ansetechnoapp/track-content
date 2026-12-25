import { resolveAgentScriptResources } from "./resource-scheduler.mjs";
import { PROJECT_ROOT, VALID_SCRIPT_TYPES } from "./registry/dsl.mjs";
import { DIAGNOSTICS_AND_MEDIA_SCRIPTS } from "./registry/diagnostics-and-media.mjs";
import { MOTION_AND_CANVAS_SCRIPTS } from "./registry/motion-and-canvas.mjs";
import { AUDIO_AND_SPEECH_SCRIPTS } from "./registry/audio-and-speech.mjs";
import { PROJECTS_AND_STUDIO_SCRIPTS } from "./registry/projects-and-studio.mjs";
import { CAPCUT_AND_LEGACY_SCRIPTS } from "./registry/capcut-and-legacy.mjs";

/**
 * Registre explicite des commandes que les agents peuvent demander.
 * Aucun texte saisi dans l'interface ne devient une commande shell : sans shell
 * arbitraire, les exécutables et arguments sont résolus depuis les modules de
 * domaine sous tools/registry/.
 *
 * Types déclarés : type: "task" | type: "workflow" | type: "template" | type: "utility".
 */
export const AGENT_SCRIPTS = Object.freeze([
  ...DIAGNOSTICS_AND_MEDIA_SCRIPTS,
  ...MOTION_AND_CANVAS_SCRIPTS,
  ...AUDIO_AND_SPEECH_SCRIPTS,
  ...PROJECTS_AND_STUDIO_SCRIPTS,
  ...CAPCUT_AND_LEGACY_SCRIPTS,
]);

export { VALID_SCRIPT_TYPES };

export function getAgentScript(scriptId) {
  return AGENT_SCRIPTS.find((script) => script.id === String(scriptId || "")) || null;
}

function allScriptsAreReadOnly(script) {
  if (script.type === "template") return true;
  if (script.risk !== "read") return false;
  return (script.steps || []).every((step) => {
    const child = getAgentScript(step.scriptId);
    return child ? allScriptsAreReadOnly(child) : false;
  });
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
  return !allScriptsAreReadOnly(script);
}

export function agentScriptAllowsConversationApproval(scriptId) {
  const script = getAgentScript(scriptId);
  return script?.desktopApprovalOnly === true && script.conversationApprovalAllowed === true;
}

export function listAgentScripts() {
  return AGENT_SCRIPTS.map((script) => serializeAgentScript(script));
}

function previewArg(value) {
  if (value && typeof value === "object" && typeof value.input === "string") {
    return [value.flag, `<${value.input}>`].filter(Boolean).join(" ");
  }
  return String(value);
}

export function commandPreview(script) {
  if (script.type === "workflow") return `workflow · ${script.steps.length} étapes séquentielles`;
  if (script.type === "template") return script.entrypoint;
  return [script.command.executable, ...script.command.args.map(previewArg)].join(" ");
}

export function serializeAgentScript(script) {
  const publicScript = Object.fromEntries(Object.entries(script).filter(([key]) => key !== "command"));
  return { ...publicScript, resources: resolveAgentScriptResources(script), commandPreview: commandPreview(script) };
}

export function resolveAgentCommand(script, values = {}) {
  if (!script.command || !script.command.executable || script.type === "workflow" || script.type === "template") return null;
  const inputDefinitions = new Map((script.inputs || []).map((definition) => [definition.id, definition]));
  const args = [];
  for (const token of script.command.args) {
    if (token && typeof token === "object" && typeof token.input === "string") {
      const definition = inputDefinitions.get(token.input);
      if (!definition) throw new Error(`L’entrée « ${token.input} » n’est pas déclarée par ${script.id}.`);
      const value = String(values[token.input] ?? "").trim();
      if (!value) {
        if (definition.required) throw new Error(`L’entrée « ${definition.label} » est obligatoire.`);
        continue;
      }
      if (token.flag) args.push(String(token.flag));
      args.push(value);
      continue;
    }
    args.push(String(token));
  }
  return { executable: script.command.executable, args, cwd: PROJECT_ROOT };
}

export function validateAgentScriptInputs(script, values = {}) {
  const normalized = {};
  const definitions = script.inputs || [];
  const knownIds = new Set(definitions.map((definition) => definition.id));
  const unknownId = Object.keys(values || {}).find((id) => !knownIds.has(id));
  if (unknownId) throw new Error(`Entrée inconnue pour ${script.id} : ${unknownId}. Utilise « show ${script.id} » pour voir les paramètres disponibles.`);

  for (const definition of definitions) {
    const value = String(values?.[definition.id] ?? "").trim();
    if (definition.required && !value) throw new Error(`L’entrée « ${definition.label} » est obligatoire.`);
    if (value.length > 10000) throw new Error(`L’entrée « ${definition.label} » est trop longue.`);
    if (value && definition.type === "number") {
      const number = Number(value);
      if (!Number.isFinite(number)) throw new Error(`L’entrée « ${definition.label} » doit être un nombre.`);
      if (definition.integer && !Number.isInteger(number)) throw new Error(`L’entrée « ${definition.label} » doit être un nombre entier.`);
      if (typeof definition.minimum === "number" && number < definition.minimum) throw new Error(`L’entrée « ${definition.label} » doit être au moins ${definition.minimum}.`);
      if (typeof definition.maximum === "number" && number > definition.maximum) throw new Error(`L’entrée « ${definition.label} » doit être au plus ${definition.maximum}.`);
    }
    if (value && Array.isArray(definition.choices) && !definition.choices.includes(value)) {
      throw new Error(`Valeur invalide pour « ${definition.label} ». Choix possibles : ${definition.choices.join(", ")}.`);
    }
    normalized[definition.id] = value;
  }
  return normalized;
}

export function resolveWorkflowStepInputs(step, childScript, parentValues = {}) {
  const childIds = new Set((childScript.inputs || []).map((definition) => definition.id));
  const childValues = {};
  for (const definition of childScript.inputs || []) {
    if (Object.hasOwn(parentValues, definition.id)) childValues[definition.id] = parentValues[definition.id];
  }

  for (const [childInputId, source] of Object.entries(step.inputs || {})) {
    if (!childIds.has(childInputId)) throw new Error(`L’entrée « ${childInputId} » n’existe pas dans l’étape ${childScript.id}.`);
    if (source && typeof source === "object" && typeof source.input === "string") {
      if (!Object.hasOwn(parentValues, source.input)) throw new Error(`L’étape ${childScript.id} attend l’entrée parent « ${source.input} », qui n’est pas fournie.`);
      childValues[childInputId] = parentValues[source.input];
    } else {
      childValues[childInputId] = String(source ?? "");
    }
  }

  return validateAgentScriptInputs(childScript, childValues);
}

export function buildAgentScriptCommandPlan(script, values = {}) {
  const rootValues = validateAgentScriptInputs(script, values);
  const plan = [];

  function visit(current, currentValues) {
    if (current.type === "template") {
      plan.push({ scriptId: current.id, name: current.name, template: current.entrypoint });
      return;
    }
    if (current.type === "workflow") {
      for (const step of current.steps || []) {
        const child = getAgentScript(step.scriptId);
        if (!child) throw new Error(`Étape inconnue : ${step.scriptId}.`);
        visit(child, resolveWorkflowStepInputs(step, child, currentValues));
      }
      return;
    }
    const command = resolveAgentCommand(current, currentValues);
    if (!command) throw new Error(`Le script ${current.id} ne possède pas de commande exécutable.`);
    plan.push({ scriptId: current.id, name: current.name, risk: current.risk, resources: resolveAgentScriptResources(current), executable: command.executable, args: command.args });
  }

  visit(script, rootValues);
  return plan;
}

export { PROJECT_ROOT };
