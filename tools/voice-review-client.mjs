import { localServiceUrl, localAppUrl } from "./local-service-urls.mjs";

const ARTIFACT_SERVER = localServiceUrl("video", "/api/tools/artifacts");
const DESKTOP_SESSION_URL = localAppUrl("/api/desktop/session");

async function requiredJson(response, label) {
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload || typeof payload !== "object") {
    throw new Error(payload?.error || `${label} indisponible (HTTP ${response.status}).`);
  }
  return payload;
}

export async function loadToolsProjectArtifacts(projectId) {
  const session = await requiredJson(
    await fetch(DESKTOP_SESSION_URL, { signal: AbortSignal.timeout(5_000) }),
    "Session locale Desktop",
  );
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
  const payload = await requiredJson(
    await fetch(`${ARTIFACT_SERVER}?${query}`, { headers, signal: AbortSignal.timeout(5_000) }),
    "Registre des résultats",
  );
  if (!Array.isArray(payload.artifacts)) throw new Error("Le registre des résultats n’a pas renvoyé son inventaire attendu.");
  return { session, artifacts: payload.artifacts };
}

export function resolveReviewGroup(artifacts, { groupId, action }) {
  const items = artifacts.filter((artifact) => artifact.metadata?.action === action
    && (artifact.metadata?.reviewGroupId === groupId || artifact.review?.groupId === groupId));
  const decisions = artifacts
    .filter((artifact) => artifact.metadata?.action === "voice-review-decision"
      && artifact.metadata?.reviewGroupId === groupId)
    .sort((left, right) => Date.parse(right.createdAt) - Date.parse(left.createdAt));
  const latestGroupDecision = decisions[0] || null;
  const grouped = new Map();
  for (const artifact of items) {
    const choiceId = artifact.review?.choiceId || artifact.metadata?.reviewChoiceId;
    if (typeof choiceId !== "string" || !choiceId) continue;
    const current = grouped.get(choiceId) || { choiceId, artifacts: [], decisions: [] };
    current.artifacts.push(artifact);
    grouped.set(choiceId, current);
  }
  for (const decision of decisions) {
    const choiceId = decision.metadata?.reviewChoiceId;
    const current = grouped.get(choiceId);
    if (current) current.decisions.push(decision);
  }

  const choices = [...grouped.values()].map((choice) => {
    const latestChoiceDecision = choice.decisions[0];
    let status = "pending";
    if (latestGroupDecision?.metadata?.decision === "approved") {
      status = latestGroupDecision.metadata.reviewChoiceId === choice.choiceId ? "approved" : "rejected";
    } else if (latestChoiceDecision?.metadata?.decision === "rejected") {
      status = "rejected";
    }
    return { choiceId: choice.choiceId, artifacts: choice.artifacts, status };
  });
  const approved = choices.filter((choice) => choice.status === "approved");
  const pending = choices.filter((choice) => choice.status === "pending");
  const status = approved.length === 1
    ? "approved"
    : approved.length > 1 ? "inconsistent"
      : pending.length ? "awaiting_user_choice"
        : choices.length && choices.every((choice) => choice.status === "rejected") ? "all_rejected" : "inconsistent";

  return { groupId, action, items, choices, decisions, latestGroupDecision, status };
}
