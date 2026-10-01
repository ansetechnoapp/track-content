#!/usr/bin/env node

import { pathToFileURL } from "node:url";
import { planNativeCapcutTransitions, runNativeCapcutTransitions } from "./capcut-control-native-service.mjs";

const FLAGS = new Set([
  "action", "target-action", "project-id", "draft-id", "project-title", "transition-slug",
  "transition-sequence", "backup", "expected-fingerprint",
]);
const MUTATION_SCRIPT_IDS = Object.freeze({
  apply: "capcut.transitions-apply",
  "remove-all": "capcut.transitions-remove-all",
  restore: "capcut.transitions-restore",
});

export function parseArgs(argv) {
  const values = {};
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    const value = argv[index + 1];
    if (!flag?.startsWith("--") || !FLAGS.has(flag.slice(2)) || value === undefined || value.startsWith("--")) {
      throw new Error("Options refusées : utilisez uniquement les champs déclarés pour le contrôle des transitions CapCut.");
    }
    const key = flag.slice(2);
    if (Object.hasOwn(values, key)) throw new Error(`Option répétée : ${flag}.`);
    values[key] = value;
    index += 1;
  }
  const action = values.action;
  if (!new Set(["plan", "apply", "remove-all", "restore"]).has(action)) {
    throw new Error("action doit être plan, apply, remove-all ou restore.");
  }
  const context = {
    projectId: String(values["project-id"] || ""),
    draftId: String(values["draft-id"] || ""),
    projectTitle: String(values["project-title"] || ""),
    transitionSlug: String(values["transition-slug"] || ""),
    backup: String(values.backup || ""),
    expectedFingerprint: String(values["expected-fingerprint"] || ""),
  };
  if ([context.projectId, context.draftId, context.projectTitle].some((value) => !value.trim() || value !== value.trim())) {
    throw new Error("project-id, draft-id et project-title sont obligatoires.");
  }
  if (context.projectId.length > 150 || context.draftId.length > 200 || context.projectTitle.length > 160) {
    throw new Error("Le contexte projet dépasse les limites du registre Desktop.");
  }
  if (action === "plan") {
    const targetAction = values["target-action"];
    if (!new Set(["apply", "remove-all", "restore"]).has(targetAction)) throw new Error("target-action doit être apply, remove-all ou restore.");
    context.targetAction = targetAction;
  } else {
    context.targetAction = action;
    if (values["target-action"] !== undefined) throw new Error("target-action n’est utilisable qu’avec action=plan.");
  }

  const selectedAction = context.targetAction;
  const hasTransitionSlug = values["transition-slug"] !== undefined;
  const hasTransitionSequence = values["transition-sequence"] !== undefined;
  const hasBackup = values.backup !== undefined;
  if (selectedAction === "apply") {
    if (hasBackup) throw new Error("backup n’est utilisable qu’avec l’action restore.");
    if (hasTransitionSlug && hasTransitionSequence) throw new Error("Choisissez une transition ou une séquence, pas les deux.");
    if (!hasTransitionSlug && !hasTransitionSequence) throw new Error("Fournissez transition-slug ou transition-sequence pour apply.");
    if (hasTransitionSlug && !context.transitionSlug.trim()) throw new Error("transition-slug ne peut pas être vide.");
    if (context.transitionSlug.length > 160) throw new Error("transition-slug dépasse la longueur maximale.");
  } else if (selectedAction === "restore") {
    if (hasTransitionSlug || hasTransitionSequence) throw new Error("Les options de transition ne sont utilisables qu’avec apply.");
    if (!hasBackup || !context.backup.trim() || context.backup !== context.backup.trim()) throw new Error("backup est obligatoire pour restore.");
  } else if (hasTransitionSlug || hasTransitionSequence || hasBackup) {
    throw new Error("remove-all n’accepte que son action et le contexte du projet.");
  }
  if (context.expectedFingerprint.length > 1024) throw new Error("expected-fingerprint dépasse la longueur maximale.");
  if (values["transition-sequence"] !== undefined) {
    let parsed;
    try { parsed = JSON.parse(values["transition-sequence"]); } catch { throw new Error("transition-sequence doit être un tableau JSON."); }
    if (!Array.isArray(parsed) || parsed.length < 1 || parsed.length > 24 || parsed.some((item) => typeof item !== "string" || !item.trim())) {
      throw new Error("transition-sequence doit contenir de 1 à 24 slugs non vides.");
    }
    if (parsed.some((item) => item !== item.trim() || item.length > 160)) {
      throw new Error("Chaque slug de transition doit être sans espaces périphériques et contenir au plus 160 caractères.");
    }
    context.transitionSequence = parsed;
  } else context.transitionSequence = [];
  if (context.transitionSlug && context.transitionSequence.length) throw new Error("Choisissez une transition ou une séquence, pas les deux.");
  if (action !== "plan") {
    const expectedScript = MUTATION_SCRIPT_IDS[action];
    if (!expectedScript || !String(process.env.TRACK_AGENT_DESKTOP_APPROVAL_ID || "").trim()
      || process.env.TRACK_AGENT_DESKTOP_APPROVED_SCRIPT_ID !== expectedScript
      || process.env.TRACK_AGENT_DESKTOP_APPROVED_PROJECT_ID !== context.projectId) {
      throw new Error("Cette écriture exige une confirmation Desktop récente liée à l’action et au projet.");
    }
  }
  return { action, ...context };
}

export async function executeNativeCapcutControl(args, env = process.env) {
  const dataRoot = String(env.TRACK_CONTENT_DESKTOP_DATA_DIR || "");
  if (!dataRoot) throw new Error("TRACK_CONTENT_DESKTOP_DATA_DIR est absent.");
  if (args.action === "plan") return planNativeCapcutTransitions({ dataRoot, ...args, action: args.targetAction });
  return runNativeCapcutTransitions({ dataRoot, ...args, action: args.targetAction });
}

async function main() {
  try {
    const result = await executeNativeCapcutControl(parseArgs(process.argv.slice(2)));
    process.stdout.write(`${JSON.stringify(result)}\n`);
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main();
