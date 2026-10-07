import { createHash, randomUUID } from "node:crypto";
import { createReadStream } from "node:fs";
import { mkdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { isAllowedOrigin, localCorsHeaders } from "./local-security.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const LOCAL_VIDEO_PORT = Math.max(1, Math.min(65535, Number.parseInt(process.env.TRACK_VIDEO_PORT || "8788", 10) || 8788));
const LOCAL_VIDEO_ORIGIN = `http://127.0.0.1:${LOCAL_VIDEO_PORT}`;
const LOCAL_DATA_ROOT = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR
  ? path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR)
  : path.join(PROJECT_ROOT, "work");
const MEDIA_ROOT = path.join(LOCAL_DATA_ROOT, "motion-media");
const MAX_MEDIA_BINARY_BYTES = 10 * 1024 * 1024;
const MAX_MEDIA_BODY_BYTES = 16 * 1024 * 1024;
const MAX_MEDIA_DATA_URL_CHARS = 15 * 1024 * 1024;
const MOTION_MEDIA_ID_PATTERN = /^media-[a-f0-9-]{20,80}$/;

function readRecord(value) {
  return value && typeof value === "object" && !Array.isArray(value) ? value : {};
}

function safeText(value, fallback, max) {
  return typeof value === "string" ? value.trim().slice(0, max) : fallback;
}

async function readBody(request, maxBytes, message) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    const bytes = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
    size += bytes.length;
    if (size > maxBytes) throw Object.assign(new Error(message), { statusCode: 413 });
    chunks.push(bytes);
  }
  return Buffer.concat(chunks, size).toString("utf8");
}

function projectHash(projectId) {
  return createHash("sha256").update(projectId).digest("hex").slice(0, 32);
}

function mediaPaths(assetId) {
  return { data: path.join(MEDIA_ROOT, `${assetId}.bin`), meta: path.join(MEDIA_ROOT, `${assetId}.json`) };
}

function decodeMediaDataUrl(value) {
  const match = /^data:(image\/(?:png|jpeg|jpg|webp)|video\/(?:mp4|webm)|audio\/(?:mpeg|wav|x-wav|ogg|aac|mp4|x-m4a));base64,([a-z0-9+/=\r\n]+)$/i.exec(value);
  if (!match) throw Object.assign(new Error("Format média non pris en charge. Utilisez PNG, JPEG, WebP, MP4, WebM ou audio MP3/WAV/M4A."), { statusCode: 400 });
  const data = Buffer.from(match[2], "base64");
  if (!data.length || data.length > MAX_MEDIA_BINARY_BYTES) throw Object.assign(new Error("Média trop volumineux (10 Mo maximum)."), { statusCode: 413 });
  const normalizedMime = match[1].toLowerCase();
  return { mimeType: normalizedMime === "image/jpg" ? "image/jpeg" : normalizedMime, data };
}

export async function createMotionMediaRequest(request) {
  const payload = readRecord(JSON.parse(await readBody(request, MAX_MEDIA_BODY_BYTES, "La requête média dépasse 16 Mo.")));
  const projectId = safeText(payload.projectId, "", 120);
  if (!projectId) return { status: 400, body: { error: "Projet Studio obligatoire." } };
  const dataUrl = typeof payload.dataUrl === "string" ? payload.dataUrl.trim() : "";
  if (dataUrl.length > MAX_MEDIA_DATA_URL_CHARS) throw Object.assign(new Error("Média trop volumineux (10 Mo maximum)."), { statusCode: 413 });
  const decoded = decodeMediaDataUrl(dataUrl);
  const assetId = `media-${randomUUID()}`;
  const paths = mediaPaths(assetId);
  await mkdir(MEDIA_ROOT, { recursive: true });
  try {
    const projectIdHash = projectHash(projectId);
    await writeFile(paths.data, decoded.data);
    await writeFile(paths.meta, JSON.stringify({ assetId, projectIdHash, fileName: safeText(payload.fileName, `${assetId}.img`, 180), mimeType: decoded.mimeType, width: Math.max(0, Math.round(Number(payload.width) || 0)), height: Math.max(0, Math.round(Number(payload.height) || 0)), createdAt: new Date().toISOString() }), "utf8");
  } catch (error) {
    await Promise.all([rm(paths.data, { force: true }).catch(() => undefined), rm(paths.meta, { force: true }).catch(() => undefined)]);
    throw error;
  }
  return { status: 200, body: { assetId, url: `${LOCAL_VIDEO_ORIGIN}/api/motion/media/${assetId}?projectId=${encodeURIComponent(projectId)}` } };
}

export async function deleteMotionMediaRequest(request) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  const match = /^\/api\/motion\/media\/(media-[a-f0-9-]{20,80})$/.exec(url.pathname);
  if (!match || !MOTION_MEDIA_ID_PATTERN.test(match[1])) return { status: 404, body: { error: "Image Motion introuvable." } };
  const requestedProject = url.searchParams.get("projectId")?.trim();
  if (!requestedProject) return { status: 400, body: { error: "Projet Studio obligatoire pour supprimer le média." } };
  const paths = mediaPaths(match[1]);
  try {
    const metadata = readRecord(JSON.parse(await readFile(paths.meta, "utf8")));
    if (metadata.projectIdHash !== projectHash(requestedProject)) return { status: 404, body: { error: "Image Motion introuvable." } };
  } catch {
    return { status: 404, body: { error: "Image Motion introuvable." } };
  }
  await Promise.all([rm(paths.data, { force: true }), rm(paths.meta, { force: true })]);
  return { status: 200, body: { deleted: match[1] } };
}

export async function serveMotionMedia(request, response) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  const match = /^\/api\/motion\/media\/(media-[a-f0-9-]{20,80})$/.exec(url.pathname);
  if (!match || !MOTION_MEDIA_ID_PATTERN.test(match[1]) || request.method !== "GET") return false;
  const paths = mediaPaths(match[1]);
  try {
    const [info, metadataRaw] = await Promise.all([stat(paths.data), readFile(paths.meta, "utf8")]);
    const metadata = readRecord(JSON.parse(metadataRaw));
    const requestedProject = url.searchParams.get("projectId")?.trim();
    if (!requestedProject) throw Object.assign(new Error("Projet Studio obligatoire pour accéder au média."), { statusCode: 400 });
    if (metadata.projectIdHash !== projectHash(requestedProject)) throw new Error("Média introuvable.");
    const fileName = safeText(metadata.fileName, `${match[1]}.img`, 180).replace(/[\\/\r\n"]+/g, "_") || `${match[1]}.img`;
    const contentDisposition = url.searchParams.get("download") === "1"
      ? `attachment; filename*=UTF-8''${encodeURIComponent(fileName)}`
      : "inline";
    response.writeHead(200, { "Content-Type": safeText(metadata.mimeType, "application/octet-stream", 80), "Content-Length": String(info.size), "Content-Disposition": contentDisposition, "X-Content-Type-Options": "nosniff", "Cache-Control": "private, max-age=31536000, immutable", ...localCorsHeaders(request.headers, "GET, OPTIONS") });
    createReadStream(paths.data).pipe(response);
  } catch (error) {
    const status = Number(error?.statusCode) || 404;
    response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "GET, OPTIONS") });
    response.end(JSON.stringify({ error: status === 400 ? "Projet Studio obligatoire pour accéder au média." : "Image Motion introuvable." }));
  }
  return true;
}

export async function handleMotionMedia(request, response) {
  const url = new URL(request.url || "/", "http://127.0.0.1");
  if (url.pathname.startsWith("/api/motion/media/")) {
    if (request.method === "OPTIONS") {
      response.writeHead(204, localCorsHeaders(request.headers, "GET, DELETE, OPTIONS"));
      response.end();
      return true;
    }
    if (request.method === "DELETE") {
      if (!isAllowedOrigin(request.headers)) {
        response.writeHead(403, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "DELETE, OPTIONS") });
        response.end(JSON.stringify({ error: "Origine locale requise." }));
        return true;
      }
      try {
        const result = await deleteMotionMediaRequest(request);
        response.writeHead(result.status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "DELETE, OPTIONS") });
        response.end(JSON.stringify(result.body));
      } catch (error) {
        const status = Number(error?.statusCode) || 500;
        response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "DELETE, OPTIONS") });
        response.end(JSON.stringify({ error: error instanceof Error ? error.message.slice(0, 240) : "Suppression média impossible." }));
      }
      return true;
    }
    return serveMotionMedia(request, response);
  }
  if (url.pathname !== "/api/motion/media") return false;
  if (request.method === "OPTIONS") {
    response.writeHead(204, localCorsHeaders(request.headers, "POST, OPTIONS"));
    response.end();
    return true;
  }
  if (request.method !== "POST" || !isAllowedOrigin(request.headers)) {
    response.writeHead(request.method !== "POST" ? 405 : 403, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
    response.end(JSON.stringify({ error: request.method !== "POST" ? "Méthode non prise en charge." : "Origine locale requise." }));
    return true;
  }
  try {
    const result = await createMotionMediaRequest(request);
    response.writeHead(result.status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
    response.end(JSON.stringify(result.body));
  } catch (error) {
    const status = Number(error?.statusCode) || (error instanceof SyntaxError ? 400 : 422);
    response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store", ...localCorsHeaders(request.headers, "POST, OPTIONS") });
    response.end(JSON.stringify({ error: error instanceof Error ? error.message.slice(0, 240) : "Import média impossible." }));
  }
  return true;
}
