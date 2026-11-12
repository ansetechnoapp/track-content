#!/usr/bin/env node

import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { loadToolsProjectArtifacts, resolveReviewGroup } from "./voice-review-client.mjs";

function argsFrom(argv) {
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    const value = argv[index + 1];
    if (!key.startsWith("--") || !value || value.startsWith("--") || values.has(key)) throw new Error(`Argument invalide près de ${key || "fin de commande"}.`);
    values.set(key, value);
    index += 1;
  }
  return values;
}

function requiredId(value, label) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(value || "")) throw new Error(`${label} invalide.`);
  return value;
}

async function main() {
  throw new Error("Contrat retiré : les validations de narration se consultent dans Studio de montage → Audio → Sources.");
  const args = argsFrom(process.argv.slice(2));
  const projectId = requiredId(args.get("--project-id"), "projectId");
  const requestId = requiredId(args.get("--request-id"), "Identifiant de narration");
  const { artifacts } = await loadToolsProjectArtifacts(projectId);
  const group = resolveReviewGroup(artifacts, { groupId: requestId, action: "voice-narration" });
  if (group.items.length !== 1 || group.choices.length !== 1 || group.choices[0].artifacts.length !== 1) {
    throw new Error(`La narration ${requestId} est absente ou son groupe de validation est incohérent.`);
  }
  const choice = group.choices[0];
  const artifact = choice.artifacts[0];
  const decisionIds = group.latestGroupDecision?.data?.artifactIds;
  if (group.status === "approved"
    && (!Array.isArray(decisionIds) || decisionIds.length !== 1 || decisionIds[0] !== artifact.artifactId)) {
    throw new Error("La décision enregistrée ne correspond pas à l’artefact audio complet.");
  }
  const status = group.status === "approved" ? "approved"
    : group.status === "all_rejected" ? "rejected"
      : group.status === "awaiting_user_choice" ? "pending" : "inconsistent";
  console.log(JSON.stringify({
    schema_version: 1,
    project_id: projectId,
    request_id: requestId,
    status,
    continue_allowed: status === "approved",
    voice: artifact.metadata?.voice || null,
    duration_seconds: artifact.metadata?.durationSeconds || null,
    word_timing_status: artifact.metadata?.wordTimingStatus || null,
    word_timing_warning: artifact.metadata?.wordTimingWarning || null,
    artifact_id: artifact.artifactId,
    decision_artifact_id: group.latestGroupDecision?.artifactId || null,
  }, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  });
}
