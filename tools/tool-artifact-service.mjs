import { createHash, randomUUID } from "node:crypto";
import { mkdir, readdir, readFile, rename, unlink, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const DEFAULT_ROOT = path.resolve(fileURLToPath(new URL("../work/tools-artifacts", import.meta.url)));
const MAX_BODY_BYTES = 48 * 1024 * 1024;
// Keep this set aligned with ToolId in app/domain/tools-workspace.ts. These
// modules already persist results through the shared artifact API.
const TOOL_IDS = new Set(["speech", "captures", "voice", "audio", "capcut", "reuse", "comparison", "motion", "dynamic-text", "quiz-video", "frame-animation", "visual-variation", "compilation", "hyperframes", "vectorize", "scripts", "dossiers", "media"]);
const ARTIFACT_KINDS = new Set(["image", "audio", "video", "subtitle", "text", "json", "report"]);

function safeId(value, fallback = "") {
  const normalized = String(value || "").trim();
  if (!normalized) return fallback;
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(normalized)) throw new Error("Identifiant d’artefact invalide.");
  return normalized;
}

function ownerFolder(owner) {
  if (!owner) throw new Error("Compte absent.");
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
    if (size > MAX_BODY_BYTES) throw new Error("Le résultat de l’outil dépasse 48 Mo.");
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

function publicArtifact(artifact) {
  return {
    ...artifact,
    downloadUrl: "/api/tools/artifacts/" + encodeURIComponent(artifact.artifactId) + "?projectId=" + encodeURIComponent(artifact.projectId || ""),
  };
}

async function readArtifact(dir, artifactId) {
  return JSON.parse(await readFile(path.join(dir, safeId(artifactId) + ".json"), "utf8"));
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
    if (!projectId) throw new Error("Un projet Studio lié à CapCut est obligatoire pour enregistrer un résultat.");
    const dir = scopeFolder(owner, projectId);

    if (url.pathname === "/api/tools/artifacts/purge-motion-prompts") {
      if (request.method !== "POST") throw new Error("Méthode non prise en charge.");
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

    if (request.method !== "POST" || artifactId) throw new Error("Opération d’artefact non prise en charge.");
    const body = JSON.parse(await readBody(request));
    const toolId = safeId(body.toolId);
    const kind = safeId(body.kind);
    const name = String(body.name || "").trim();
    const mimeType = String(body.mimeType || "application/octet-stream").trim();
    if (!TOOL_IDS.has(toolId)) throw new Error("Outil d’origine invalide.");
    if (!ARTIFACT_KINDS.has(kind)) throw new Error("Type de résultat invalide.");
    if (!name || name.length > 180) throw new Error("Nom de résultat invalide.");
    if (!mimeType || mimeType.length > 160) throw new Error("Type MIME invalide.");
    if (!Object.prototype.hasOwnProperty.call(body, "data")) throw new Error("Contenu du résultat absent.");
    if (body.metadata !== undefined && (!body.metadata || typeof body.metadata !== "object" || Array.isArray(body.metadata))) throw new Error("Métadonnées invalides.");
    if (body.prompt !== undefined && (typeof body.prompt !== "string" || body.prompt.length > 120000)) throw new Error("Prompt trop volumineux.");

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
    return true;
  } catch (error) {
    json(response, error?.code === "ENOENT" ? 404 : 422, { error: error instanceof Error ? error.message : "Résultat indisponible." });
    return true;
  }
}
