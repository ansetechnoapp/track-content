#!/usr/bin/env node

import { localServiceUrl, localAppUrl } from "./local-service-urls.mjs";

const ARTIFACT_SERVER = localServiceUrl("video", "/api/tools/artifacts");
const DESKTOP_SESSION_URL = localAppUrl("/api/desktop/session");

function argsFrom(argv) {
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    const value = argv[index + 1];
    if (!key.startsWith("--") || !value || value.startsWith("--") || values.has(key)) {
      throw new Error(`Argument invalide près de ${key || "fin de commande"}.`);
    }
    values.set(key, value);
    index += 1;
  }
  return values;
}

function requiredId(value, label) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(value || "")) throw new Error(`${label} invalide.`);
  return value;
}

async function json(response, label) {
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload || typeof payload !== "object") {
    throw new Error(payload?.error || `${label} indisponible (HTTP ${response.status}).`);
  }
  return payload;
}

async function main() {
  throw new Error("Contrat retiré : les validations vocales se consultent dans Studio de montage → Audio → Sources.");
  const args = argsFrom(process.argv.slice(2));
  const projectId = requiredId(args.get("--project-id"), "projectId");
  const batchId = requiredId(args.get("--batch-id"), "Identifiant de batch");
  const session = await json(await fetch(DESKTOP_SESSION_URL, { signal: AbortSignal.timeout(5000) }), "Session locale Desktop");
  if (session.service_id !== "track-content-web-dev"
    || session.environment !== "development"
    || session.persistence?.kind !== "cloudflare-d1"
    || session.persistence?.mode !== "local-development"
    || session.persistence?.ready !== true
    || typeof session.owner_key !== "string"
    || !session.owner_key.trim()) {
    throw new Error("La session Desktop n’a pas confirmé le propriétaire et la persistance locale attendus.");
  }

  const query = new URLSearchParams({ projectId });
  const headers = { "X-Track-Internal": "tools-v1", "X-Track-Owner": session.owner_key };
  const payload = await json(await fetch(`${ARTIFACT_SERVER}?${query}`, { headers, signal: AbortSignal.timeout(5000) }), "Registre des résultats");
  const auditions = payload.artifacts.filter((artifact) => artifact.metadata?.action === "voice-audition"
    && (artifact.metadata?.reviewGroupId === batchId || artifact.review?.groupId === batchId));
  if (!auditions.length) throw new Error(`Aucune audition du batch ${batchId} n’existe pour le projet ${projectId}.`);

  const decisions = payload.artifacts
    .filter((artifact) => artifact.metadata?.action === "voice-review-decision" && artifact.metadata?.reviewGroupId === batchId)
    .sort((left, right) => Date.parse(right.createdAt) - Date.parse(left.createdAt));
  const latestGroupDecision = decisions[0];
  const choices = new Map();
  for (const artifact of auditions) {
    const choiceId = artifact.review?.choiceId || artifact.metadata.reviewChoiceId;
    if (typeof choiceId !== "string" || !choiceId) continue;
    const choice = choices.get(choiceId) || { choiceId, voice: artifact.metadata?.voice || choiceId, samples: [], statuses: [] };
    choice.samples.push(artifact.metadata?.sampleLabel || artifact.name);
    choices.set(choiceId, choice);
  }
  const resultChoices = [...choices.values()].map((choice) => ({
    ...choice,
    status: latestGroupDecision?.metadata.decision === "approved"
      ? latestGroupDecision.metadata.reviewChoiceId === choice.choiceId ? "approved" : "rejected"
      : decisions.find((decision) => decision.metadata.reviewChoiceId === choice.choiceId)?.metadata.decision === "rejected"
        ? "rejected"
        : "pending",
  }));
  const approved = resultChoices.filter((choice) => choice.status === "approved");
  const pending = resultChoices.filter((choice) => choice.status === "pending");
  const state = approved.length === 1
    ? "approved"
    : approved.length > 1 ? "inconsistent"
      : pending.length ? "awaiting_user_choice"
        : resultChoices.every((choice) => choice.status === "rejected") ? "all_rejected" : "inconsistent";

  console.log(JSON.stringify({
    schema_version: 1,
    project_id: projectId,
    batch_id: batchId,
    status: state,
    continue_allowed: state === "approved",
    approved_voice: approved[0]?.voice || null,
    choices: resultChoices,
  }, null, 2));
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
