#!/usr/bin/env node

import { getAgentScript, listAgentScripts, serializeAgentScript } from "./agent-script-registry.mjs";
import { getAgentScriptRun, startAgentScript } from "./agent-script-runner.mjs";

function usage() {
  console.log(`Gestionnaire de scripts agent · Track Content

Usage:
  pnpm run agent:scripts -- list
  pnpm run agent:scripts -- show <script-id>
  pnpm run agent:scripts -- plan <script-id>
  pnpm run agent:scripts -- run <script-id> --project-id <id> [--dry-run] [--input key=value]

Le registre n’accepte que des scripts déclarés. Les commandes sont lancées
sans shell et les workflows s’exécutent séquentiellement.`);
}

function parseArgs(argv) {
  if (argv[0] === "--") argv = argv.slice(1);
  const [command = "list", scriptId = ""] = argv;
  const options = { command, scriptId, inputs: {}, dryRun: false, projectId: "cli-local" };
  for (let index = 2; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--dry-run") options.dryRun = true;
    else if (value === "--project-id") options.projectId = argv[++index] || options.projectId;
    else if (value === "--input") {
      const pair = String(argv[++index] || "").split("=");
      if (pair.length >= 2) options.inputs[pair.shift()] = pair.join("=");
    }
  }
  return options;
}

function printScript(script) {
  console.log(JSON.stringify(serializeAgentScript(script), null, 2));
}

async function waitForRun(owner, projectId, runId) {
  for (;;) {
    const run = await getAgentScriptRun({ owner, projectId, runId });
    if (!run) throw new Error("Le journal d’exécution est introuvable.");
    if (["completed", "failed", "cancelled"].includes(run.status)) return run;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.command === "--help" || options.command === "-h") return usage();
  if (options.command === "list") {
    for (const script of listAgentScripts()) console.log(`${script.id} | ${script.type} | ${script.family} | ${script.name}`);
    return;
  }
  const script = getAgentScript(options.scriptId);
  if (!script) throw new Error(`Script agent introuvable : ${options.scriptId}`);
  if (options.command === "show" || options.command === "plan") {
    printScript(script);
    return;
  }
  if (options.command !== "run") throw new Error(`Commande inconnue : ${options.command}`);
  const run = await startAgentScript({ owner: "terminal", projectId: options.projectId, scriptId: script.id, inputs: options.inputs, dryRun: options.dryRun });
  console.log(`Run ${run.runId} · ${options.dryRun ? "plan" : "exécution"} démarré.`);
  const result = await waitForRun("terminal", options.projectId, run.runId);
  console.log(JSON.stringify(result, null, 2));
  if (result.status !== "completed") process.exitCode = 1;
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
