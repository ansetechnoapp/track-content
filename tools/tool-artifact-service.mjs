import { createHash, randomUUID } from "node:crypto";
import { mkdir, readdir, readFile, rename, unlink, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const DEFAULT_ROOT = path.resolve(fileURLToPath(new URL("../work/tools-artifacts", import.meta.url)));
const MAX_BODY_BYTES = 48 * 1024 * 1024;
const reviewDecisionLocks = new Map();
// Keep this runtime allowlist aligned with TOOL_IDS in app/domain/tool-catalog.ts.
// The native catalog has 18 modules; motion-hyperframes is a web origin backed by native motion.
const TOOL_IDS = new Set(["speech", "captures", "voice", "audio", "capcut", "reuse", "comparison", "motion", "dynamic-text", "quiz-video", "frame-animation", "visual-variation", "compilation", "hyperframes", "motion-hyperframes", "vectorize", "scripts", "dossiers", "media"]);
const ARTIFACT_KINDS = new Set(["image", "audio", "video", "subtitle", "text", "json", "report"]);

function httpError(message, status) {
  return Object.assign(new Error(message), { status });
}

function safeId(value, fallback = "") {
  const normalized = String(value || "").trim();
  if (!normalized) return fallback;
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(normalized)) throw httpError("Identifiant d’artefact invalide.", 400);
  return normalized;
}

function ownerFolder(owner) {
  if (!owner) throw httpError("Compte absent.", 401);
  return createHash("sha256").update(String(owner)).digest("hex");
}

function scopeFolder(owner, projectId) {
  const root = process.env.TRACK_TOOLS_ARTIFACT_ROOT
    ? path.resolve(process.env.TRACK_TOOLS_ARTIFACT_ROOT)
    : DEFAULT_ROOT;
  return path.join(root, ownerFolder(owner), safeId(projectId));
}

async function readBody(request) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > MAX_BODY_BYTES) throw httpError("Le résultat de l’outil dépasse 48 Mo.", 413);
    chunks.push(chunk);
  }
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(chunks));
  } catch {
    throw httpError("Le résultat de l’outil doit être encodé en UTF-8 valide.", 400);
  }
}

function json(response, status, data) {
  response.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
  });
  response.end(JSON.stringify(data));
}

function publicArtifact(artifact) {
  return {
    ...artifact,
    downloadUrl: "/api/tools/artifacts/" + encodeURIComponent(artifact.artifactId) + "?projectId=" + encodeURIComponent(artifact.projectId || ""),
  };
}

async function readArtifact(dir, artifactId) {
  return JSON.parse(await readFile(path.join(dir, safeId(artifactId) + ".json"), "utf8"));
}

async function withReviewDecisionLock(key, action) {
  const previous = reviewDecisionLocks.get(key) || Promise.resolve();
  let release;
  const current = new Promise((resolve) => { release = resolve; });
  reviewDecisionLocks.set(key, current);
  await previous;
  try {
    return await action();
  } finally {
    release();
    if (reviewDecisionLocks.get(key) === current) reviewDecisionLocks.delete(key);
  }
}

async function validateVoiceReviewDecision(dir, body) {
  const data = body.data;
  const metadata = body.metadata;
  if (body.toolId !== "voice"
    || metadata?.action !== "voice-review-decision"
    || !data || typeof data !== "object"
    || !["approved", "rejected"].includes(data.decision)
    || metadata.decision !== data.decision
    || typeof data.reviewGroupId !== "string"
    || metadata.reviewGroupId !== data.reviewGroupId
    || typeof data.reviewChoiceId !== "string"
    || metadata.reviewChoiceId !== data.reviewChoiceId
    || !Array.isArray(data.artifactIds)
    || data.artifactIds.length === 0
    || data.artifactIds.some((id) => typeof id !== "string")) {
    throw httpError("Décision de revue vocale invalide.", 422);
  }

  const names = await readdir(dir).catch((error) => error?.code === "ENOENT" ? [] : Promise.reject(error));
  const artifacts = [];
  for (const name of names.filter((item) => item.endsWith(".json"))) {
    try {
      artifacts.push(JSON.parse(await readFile(path.join(dir, name), "utf8")));
    } catch {
      // An incomplete file cannot satisfy a review decision.
    }
  }
  const matchingItems = artifacts.filter((artifact) => {
    const action = artifact.metadata?.action;
    const groupId = artifact.metadata?.reviewGroupId || artifact.review?.groupId;
    const choiceId = artifact.metadata?.reviewChoiceId || artifact.review?.choiceId;
    return ["voice-audition", "voice-narration"].includes(action)
      && groupId === data.reviewGroupId
      && choiceId === data.reviewChoiceId;
  });
  const expectedIds = matchingItems.map((artifact) => artifact.artifactId).sort();
  const requestedIds = [...new Set(data.artifactIds)].sort();
  if (expectedIds.length === 0 || expectedIds.length !== data.artifactIds.length
    || expectedIds.some((id, index) => id !== requestedIds[index])) {
    throw httpError("La décision ne correspond pas à tous les résultats de cette option vocale.", 422);
  }

  const groupDecisions = artifacts
    .filter((artifact) => artifact.metadata?.action === "voice-review-decision"
      && artifact.metadata?.reviewGroupId === data.reviewGroupId)
    .sort((left, right) => Date.parse(right.createdAt || "") - Date.parse(left.createdAt || ""));
  const latestApproval = groupDecisions.find((artifact) => artifact.metadata?.decision === "approved");
  const priorChoiceDecision = groupDecisions.find((artifact) => artifact.metadata?.reviewChoiceId === data.reviewChoiceId);
  const sameDecision = (artifact) => artifact
    && artifact.metadata?.decision === data.decision
    && artifact.metadata?.reviewChoiceId === data.reviewChoiceId
    && Array.isArray(artifact.data?.artifactIds)
    && [...artifact.data.artifactIds].sort().every((id, index) => id === requestedIds[index])
    && artifact.data.artifactIds.length === requestedIds.length;

  if (latestApproval) {
    if (sameDecision(latestApproval)) return latestApproval;
    throw httpError("Une option de ce groupe a déjà été validée. Actualisez pour relire la décision partagée.", 409);
  }
  if (priorChoiceDecision) {
    if (sameDecision(priorChoiceDecision)) return priorChoiceDecision;
    throw httpError("Cette option a déjà reçu une décision. Actualisez pour relire l’espace partagé.", 409);
  }
  return null;
}

function withoutPromptFields(value) {
  if (Array.isArray(value)) return value.map(withoutPromptFields);
  if (!value || typeof value !== "object") return value;
  return Object.fromEntries(Object.entries(value)
    .filter(([key]) => !key.toLocaleLowerCase().includes("prompt"))
    .map(([key, entry]) => [key, withoutPromptFields(entry)]));
}

export async function handleToolArtifacts(request, response) {
  const url = new URL(request.url, "http://127.0.0.1");
  if (!url.pathname.startsWith("/api/tools/artifacts")) return false;
  if (request.headers.origin || request.headers["sec-fetch-site"] || request.headers["x-track-internal"] !== "tools-v1") {
    json(response, 403, { error: "Accès réservé à l’interface locale du projet." });
    return true;
  }

  try {
    const segments = url.pathname.split("/").filter(Boolean);
    const artifactId = segments.length === 4 ? decodeURIComponent(segments[3]) : "";
    const owner = request.headers["x-track-owner"];
    const projectId = String(url.searchParams.get("projectId") || "").trim();
    if (!projectId) throw httpError("Un projet Studio lié à CapCut est obligatoire pour enregistrer un résultat.", 409);
    const dir = scopeFolder(owner, projectId);

    if (url.pathname === "/api/tools/artifacts/purge-motion-prompts") {
      if (request.method !== "POST") throw httpError("Méthode non prise en charge.", 405);
      const names = await readdir(dir).catch((error) => error?.code === "ENOENT" ? [] : Promise.reject(error));
      let purged = 0;
      for (const name of names.filter((item) => item.endsWith(".json"))) {
        const target = path.join(dir, name);
        try {
          const artifact = JSON.parse(await readFile(target, "utf8"));
          if (artifact.toolId !== "motion") continue;
          const cleaned = withoutPromptFields(artifact);
          if (JSON.stringify(cleaned) === JSON.stringify(artifact)) continue;
          const temporary = path.join(dir, name + "." + randomUUID() + ".pending");
          await writeFile(temporary, JSON.stringify(cleaned), { flag: "wx" });
          await rename(temporary, target);
          purged += 1;
        } catch {
          // Keep the result center usable when an old artifact is incomplete.
        }
      }
      json(response, 200, { purged });
      return true;
    }

    if (request.method === "GET" && !artifactId) {
      const names = await readdir(dir).catch((error) => error?.code === "ENOENT" ? [] : Promise.reject(error));
      const artifacts = [];
      for (const name of names.filter((item) => item.endsWith(".json"))) {
        try {
          artifacts.push(publicArtifact(JSON.parse(await readFile(path.join(dir, name), "utf8"))));
        } catch {
          // Ignore an incomplete artifact and keep the result center usable.
        }
      }
      artifacts.sort((left, right) => Date.parse(right.updatedAt || right.createdAt || "") - Date.parse(left.updatedAt || left.createdAt || ""));
      json(response, 200, { artifacts: artifacts.slice(0, 100) });
      return true;
    }

    if (request.method === "GET" && artifactId) {
      json(response, 200, { artifact: publicArtifact(await readArtifact(dir, artifactId)) });
      return true;
    }

    if (request.method === "DELETE" && artifactId) {
      await unlink(path.join(dir, safeId(artifactId) + ".json"));
      json(response, 200, { deleted: artifactId });
      return true;
    }

    if (request.method !== "POST" || artifactId) throw httpError("Opération d’artefact non prise en charge.", 405);
    let body;
    try {
      body = JSON.parse(await readBody(request));
    } catch (error) {
      if (error?.status) throw error;
      if (error instanceof SyntaxError) throw httpError("Le résultat de l’outil n’est pas un JSON valide.", 400);
      throw error;
    }
    if (!body || typeof body !== "object" || Array.isArray(body)) {
      throw httpError("Le résultat de l’outil doit former un objet JSON.", 400);
    }
    const toolId = safeId(body.toolId);
    const kind = safeId(body.kind);
    const name = String(body.name || "").trim();
    const mimeType = String(body.mimeType || "application/octet-stream").trim();
    if (!TOOL_IDS.has(toolId)) throw httpError("Outil d’origine invalide.", 422);
    if (!ARTIFACT_KINDS.has(kind)) throw httpError("Type de résultat invalide.", 422);
    if (!name || name.length > 180) throw httpError("Nom de résultat invalide.", 422);
    if (!mimeType || mimeType.length > 160) throw httpError("Type MIME invalide.", 422);
    if (!Object.prototype.hasOwnProperty.call(body, "data")) throw httpError("Contenu du résultat absent.", 422);
    if (body.metadata !== undefined && (!body.metadata || typeof body.metadata !== "object" || Array.isArray(body.metadata))) throw httpError("Métadonnées invalides.", 422);
    if (body.prompt !== undefined && (typeof body.prompt !== "string" || body.prompt.length > 120000)) throw httpError("Prompt trop volumineux.", 413);

    const writeArtifact = async () => {
      const existingDecision = body.metadata?.action === "voice-review-decision"
        ? await validateVoiceReviewDecision(dir, body)
        : null;
      if (existingDecision) {
        json(response, 200, { artifact: publicArtifact(existingDecision), idempotent: true });
        return;
      }
      await persistArtifact(dir, body, { projectId, toolId, kind, name, mimeType }, response);
    };
    if (body.metadata?.action === "voice-review-decision") {
      await withReviewDecisionLock(`${owner}:${projectId}:${body.data?.reviewGroupId || ""}`, writeArtifact);
      return true;
    }
    await writeArtifact();
    return true;
  } catch (error) {
    const status = Number.isInteger(error?.status)
      ? error.status
      : error?.code === "ENOENT" ? 404
        : error?.message?.includes("déjà") ? 409
          : 500;
    const message = status >= 500
      ? "Le registre local des résultats est indisponible. Réessaie après le rétablissement du service."
      : error instanceof Error ? error.message : "Résultat indisponible.";
    json(response, status, { error: message });
    return true;
  }
}

async function persistArtifact(dir, body, { projectId, toolId, kind, name, mimeType }, response) {
    const now = new Date().toISOString();
    const artifact = {
      artifactId: safeId(body.artifactId, "artifact-" + randomUUID()),
      projectId,
      toolId,
      name,
      kind,
      mimeType,
      data: body.data,
      ...(typeof body.prompt === "string" && body.prompt ? { prompt: body.prompt } : {}),
      metadata: body.metadata || {},
      createdAt: now,
      updatedAt: now,
    };
    await mkdir(dir, { recursive: true });
    const target = path.join(dir, artifact.artifactId + ".json");
    const temporary = path.join(dir, artifact.artifactId + "." + randomUUID() + ".pending");
    await writeFile(temporary, JSON.stringify(artifact), { flag: "wx" });
    await rename(temporary, target);
    json(response, 201, { artifact: publicArtifact(artifact) });
}
