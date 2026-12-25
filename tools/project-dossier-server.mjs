#!/usr/bin/env node

import { createHash, randomUUID } from "node:crypto";
import { createServer } from "node:http";
import { lstat, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { readProjectRegistryAudit } from "./project-registry-audit-service.mjs";
import { verifyCoordinatorProof } from "./project-coordinator-proof.mjs";
import { isAllowedOrigin, localCorsHeaders } from "./local-security.mjs";

import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

initializeWorktreeRuntime();
const PORT = Number(process.env.PROJECT_DOSSIER_PORT || 8790);
const PROJECT_ROOT = path.resolve(process.cwd(), "project");
const DOSSIER_ID = /^\d{8,}$/;
// Le type de contenu reste une vue lue depuis Info.md; l'autorité est le projet Studio.
const PENDING_TYPE_VALUES = new Set(["", "à renseigner", "à préciser", "à classer", "à définir", "non classé"]);
const DOCUMENT_NAMES = new Set(["Info.md", "plan.md", "Prompts.md", "users.md"]);
const PROMPT_FILE_NAME = /^\d{2,}-[a-z0-9-]+\.md$/;
const SCENE_FILE_NAME = /^scene-\d{2,}-[a-z0-9-]+\.md$/;
const MAX_USER_NOTES_BYTES = 100_000;
const MAX_REQUEST_BYTES = MAX_USER_NOTES_BYTES + 4096;
const execute = promisify(execFile);

async function createCanonicalProject(input) {
  if (!input || typeof input !== "object" || Array.isArray(input) || Object.keys(input).some(key => !["title", "format", "channel", "referenceUrl", "draftId", "productionIntent"].includes(key))) throw new Error("Requête de création invalide.");
  if (typeof input.title !== "string" || !input.title || input.title !== input.title.trim() || input.title.length > 120 || /[\r\n]/.test(input.title)) throw new Error("Titre exact invalide.");
  const args = [path.join(process.cwd(), "tools/project-dossier-manager.mjs"), "create", "--title", input.title];
  for (const [key, flag] of [["format", "--format"], ["channel", "--channel"], ["referenceUrl", "--reference-url"], ["draftId", "--draft-id"]]) {
    if (input[key]) {
      if (typeof input[key] !== "string" || input[key].length > 500) throw new Error(`Valeur ${key} invalide.`);
      args.push(flag, input[key]);
    }
  }
  if (input.productionIntent) args.push("--intent-json", JSON.stringify(input.productionIntent));
  try {
    const { stdout } = await execute(process.execPath, args, { cwd: process.cwd(), windowsHide: true, timeout: 300_000, maxBuffer: 2 * 1024 * 1024 });
    return JSON.parse(stdout);
  } catch (error) { throw Object.assign(new Error(error.stderr?.trim() || error.message), { status: 409 }); }
}

function json(response, request, status, data) {
  response.writeHead(status, {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
    ...localCorsHeaders(request.headers, "GET, POST, PUT, OPTIONS"),
  });
  response.end(JSON.stringify(data));
}

function sha256(value) {
  return createHash("sha256").update(value, "utf8").digest("hex");
}

function dossierType(info) {
  const value = (info.match(/^- Type de contenu\s*:\s*(.+)$/m)?.[1] || "").trim();
  return PENDING_TYPE_VALUES.has(value.toLowerCase()) ? "" : value;
}

async function resolveFolder(folderId) {
  if (!DOSSIER_ID.test(folderId)) return null;
  const folderPath = path.resolve(PROJECT_ROOT, folderId);
  if (!folderPath.startsWith(`${PROJECT_ROOT}${path.sep}`)) return null;
  const info = await lstat(folderPath).catch(() => null);
  return info?.isDirectory() && !info.isSymbolicLink() ? folderPath : null;
}

async function readDocument(folderPath, name) {
  if (!DOCUMENT_NAMES.has(name)) throw Object.assign(new Error("Fichier de projet non autorisé."), { status: 400 });
  const filePath = path.join(folderPath, name);
  const info = await lstat(filePath).catch((error) => error?.code === "ENOENT" ? null : Promise.reject(error));
  if (!info) return "";
  if (!info.isFile() || info.isSymbolicLink()) throw Object.assign(new Error(`Le fichier ${name} n’est pas un fichier local régulier.`), { status: 409 });
  return readFile(filePath, "utf8");
}

async function readPromptFiles(folderPath) {
  const promptFolder = path.join(folderPath, "Prompts");
  async function readDirectory(directoryPath, filePattern, kind, relativeFolder = "") {
    const folderInfo = await lstat(directoryPath).catch((error) => error?.code === "ENOENT" ? null : Promise.reject(error));
    if (!folderInfo) return [];
    if (!folderInfo.isDirectory() || folderInfo.isSymbolicLink()) {
      throw Object.assign(new Error("Un dossier de prompts doit être un dossier local régulier."), { status: 409 });
    }
    const entries = await readdir(directoryPath, { withFileTypes: true });
    const files = [];
    for (const entry of entries) {
      if (!entry.isFile() || !filePattern.test(entry.name)) continue;
      const filePath = path.join(directoryPath, entry.name);
      const fileInfo = await lstat(filePath);
      if (!fileInfo.isFile() || fileInfo.isSymbolicLink()) continue;
      const content = await readFile(filePath, "utf8");
      files.push({
        fileName: relativeFolder ? `${relativeFolder}/${entry.name}` : entry.name,
        title: content.match(/^#\s+(.+)$/m)?.[1]?.trim() || entry.name,
        content,
        kind,
      });
    }
    return files;
  }

  const preparationFiles = await readDirectory(promptFolder, PROMPT_FILE_NAME, "guide");
  const sceneFiles = await readDirectory(path.join(promptFolder, "Scenes"), SCENE_FILE_NAME, "scene", "Scenes");
  const files = [...preparationFiles, ...sceneFiles];
  return files.sort((left, right) => {
    if (left.kind !== right.kind) return left.kind === "guide" ? -1 : 1;
    const order = (name) => BigInt(name.match(/(?:^|scene-)(\d+)/)?.[1] || name.match(/^(\d+)/)?.[1] || "0");
    const leftOrder = order(left.fileName);
    const rightOrder = order(right.fileName);
    return leftOrder < rightOrder ? -1 : leftOrder > rightOrder ? 1 : left.fileName.localeCompare(right.fileName);
  });
}

async function listDossiers() {
  const rootInfo = await lstat(PROJECT_ROOT).catch(() => null);
  if (!rootInfo?.isDirectory() || rootInfo.isSymbolicLink()) throw Object.assign(new Error("Le registre project/ est indisponible."), { status: 404 });
  const entries = await readdir(PROJECT_ROOT, { withFileTypes: true });
  const projects = [];
  for (const entry of entries) {
    if (!DOSSIER_ID.test(entry.name) || !entry.isDirectory()) continue;
    const folderPath = await resolveFolder(entry.name);
    if (!folderPath) continue;
    const info = await readDocument(folderPath, "Info.md");
    projects.push({
      folderId: entry.name,
      projectId: info.match(/^- Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`/m)?.[1] || "",
      draftId: info.match(/^- Identifiant CapCut \(`draftId`\)\s*:\s*`([^`]+)`/m)?.[1] || "",
      title: info.match(/^- Titre exact du projet\s*:\s*`([^`]+)`/m)?.[1] || "Titre à renseigner",
      contentType: dossierType(info),
    });
  }
  projects.sort((left, right) => BigInt(left.folderId) < BigInt(right.folderId) ? -1 : 1);
  return projects;
}

async function readDossier(folderId) {
  const folderPath = await resolveFolder(folderId);
  if (!folderPath) throw Object.assign(new Error("Dossier de projet introuvable."), { status: 404 });
  const files = Object.fromEntries(await Promise.all([...DOCUMENT_NAMES].map(async (name) => [name, await readDocument(folderPath, name)])));
  return {
    folderId,
    title: files["Info.md"].match(/^- Titre exact du projet\s*:\s*`([^`]+)`/m)?.[1] || "Titre à renseigner",
    contentType: dossierType(files["Info.md"]),
    files,
    promptFiles: await readPromptFiles(folderPath),
    usersSha256: sha256(files["users.md"]),
  };
}

async function readJsonBody(request) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > MAX_REQUEST_BYTES) throw Object.assign(new Error("La requête dépasse la taille autorisée."), { status: 413 });
    chunks.push(chunk);
  }
  try {
    return JSON.parse(Buffer.concat(chunks).toString("utf8"));
  } catch {
    throw Object.assign(new Error("Le contenu de la requête JSON est invalide."), { status: 400 });
  }
}

async function saveUserNotes(request, folderId) {
  if (!request.headers.origin) throw Object.assign(new Error("Origine web requise pour écrire dans users.md."), { status: 403 });
  const folderPath = await resolveFolder(folderId);
  if (!folderPath) throw Object.assign(new Error("Dossier de projet introuvable."), { status: 404 });
  const payload = await readJsonBody(request);
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) throw Object.assign(new Error("Les remarques sont invalides."), { status: 400 });
  if (typeof payload.content !== "string" || Buffer.byteLength(payload.content, "utf8") > MAX_USER_NOTES_BYTES) {
    throw Object.assign(new Error("users.md accepte du texte de 100 Ko maximum."), { status: 413 });
  }
  if (typeof payload.expectedSha256 !== "string" || !/^[a-f0-9]{64}$/.test(payload.expectedSha256)) {
    throw Object.assign(new Error("La version de départ de users.md est absente ou invalide."), { status: 422 });
  }
  const current = await readDocument(folderPath, "users.md");
  const currentSha256 = sha256(current);
  if (currentSha256 !== payload.expectedSha256) {
    return { status: 409, value: {
      error: "users.md a changé depuis son ouverture. Le texte enregistré a été conservé; compare les deux versions avant d’enregistrer.",
      current: { content: current, sha256: currentSha256 },
    } };
  }

  const target = path.join(folderPath, "users.md");
  const temporary = path.join(folderPath, `.users-${randomUUID()}.pending`);
  try {
    await writeFile(temporary, payload.content, { encoding: "utf8", flag: "wx" });
    await rename(temporary, target);
  } catch (error) {
    await rm(temporary, { force: true }).catch(() => undefined);
    throw error;
  }
  return { status: 200, value: { saved: true, sha256: sha256(payload.content) } };
}

const server = createServer(async (request, response) => {
  if (!isAllowedOrigin(request.headers)) {
    json(response, request, 403, { error: "Origine locale non autorisée." });
    return;
  }
  if (request.method === "OPTIONS") {
    response.writeHead(204, localCorsHeaders(request.headers, "GET, PUT, OPTIONS"));
    response.end();
    return;
  }
  try {
    const url = new URL(request.url || "/", `http://127.0.0.1:${PORT}`);
    if (request.method === "GET" && url.pathname === "/health") {
      json(response, request, 200, { service: "project-dossier-v1", worktreeId: process.env.TRACK_WORKTREE_ID || null, ready: true, capabilities: ["registry.audit.v1", "registry.create.v1"] });
      return;
    }
    if (request.method === "GET" && url.pathname === "/registry/audit") {
      json(response, request, 200, await readProjectRegistryAudit());
      return;
    }
    if (request.method === "POST" && url.pathname === "/registry/create") {
      json(response, request, 200, await createCanonicalProject(await readJsonBody(request)));
      return;
    }
    if (request.method === "POST" && url.pathname === "/registry/verify-create") {
      const input = await readJsonBody(request);
      await verifyCoordinatorProof(input.proof, input.project);
      json(response, request, 200, { verified: true });
      return;
    }
    if (request.method === "GET" && url.pathname === "/api/project-dossiers") {
      json(response, request, 200, { projects: await listDossiers() });
      return;
    }
    const match = url.pathname.match(/^\/api\/project-dossiers\/(\d{8,})(?:\/(users))?$/);
    if (request.method === "GET" && match && !match[2]) {
      json(response, request, 200, await readDossier(match[1]));
      return;
    }
    if (request.method === "PUT" && match?.[2] === "users") {
      const result = await saveUserNotes(request, match[1]);
      json(response, request, result.status, result.value);
      return;
    }
    json(response, request, 404, { error: "Route dossier introuvable." });
  } catch (error) {
    const status = Number.isInteger(error?.status) ? error.status : 500;
    json(response, request, status, { error: error instanceof Error ? error.message : "Service dossier local indisponible." });
  }
});

server.listen(PORT, "127.0.0.1", () => {
  console.log(`[project-dossiers] service local prêt sur http://127.0.0.1:${PORT}`);
});
