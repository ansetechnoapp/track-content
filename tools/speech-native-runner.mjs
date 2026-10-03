#!/usr/bin/env node

import { createReadStream, createWriteStream } from "node:fs";
import { access, lstat, mkdir, open, readdir, realpath, rename, rm, stat, statfs, writeFile, readFile } from "node:fs/promises";
import { createHash, randomUUID } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { spawn } from "node:child_process";
import { createServer } from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { Readable, Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const VIDEO_EXTENSIONS = new Set([".mp4", ".mov", ".m4v", ".mkv", ".webm", ".avi", ".mpeg", ".mpg", ".wmv", ".ts", ".mts", ".m2ts"]);
const MAX_SOURCE_BYTES = 250 * 1024 * 1024;
const MIN_RESULT_RESERVE_BYTES = 64 * 1024 * 1024;
const SERVICE_READY_TIMEOUT_MS = 15_000;
const SPEECH_ANALYSIS_RESOURCES = { profile: "render", memoryMiB: 6144, cpuThreads: 2, locks: ["heavy-render", "capcut-write"] };
const SPEECH_SEPARATION_RESOURCES = { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] };
const SPEECH_PREVIEW_RESOURCES = { profile: "light", memoryMiB: 512, cpuThreads: 1, locks: ["heavy-render"] };
const MAX_REVIEW_REQUEST_BYTES = 8 * 1024 * 1024;
const MAX_DESKTOP_SOURCE_BYTES = 250 * 1024 * 1024;
const MAX_PREVIEW_FRAME_BYTES = 2 * 1024 * 1024;
export const SUPPORTED_SPEECH_ANALYSIS_VERSION = "word-timecodes-v6-visual-context-speech-only";

export function assertSeparationHealth(health) {
  if (health?.ready !== true || health?.ffmpeg !== true || health?.analysisVersion !== SUPPORTED_SPEECH_ANALYSIS_VERSION) {
    throw new Error(`Le moteur Paroles, FFmpeg ou la version d’analyse nécessaire à la séparation n’est pas prêt. ${String(health?.message || "")} Version reçue : ${String(health?.analysisVersion || "absente")}.`);
  }
}

export function parseArgs(argv) {
  const values = {};
  const allowed = new Set(["--action", "--project-id", "--draft-id", "--project-title", "--source-media-id", "--timestamp-seconds", "--sensitivity", "--keep-ambiguous", "--merge-short-gaps", "--review-request-path", "--review-request-sha256"]);
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    if (!key.startsWith("--") || index + 1 >= argv.length || argv[index + 1].startsWith("--")) {
      throw new Error(`Argument invalide près de ${key}.`);
    }
    if (!allowed.has(key)) throw new Error(`Argument hors allowlist : ${key}.`);
    if (Object.hasOwn(values, key)) throw new Error(`Argument répété : ${key}.`);
    values[key] = argv[++index];
  }
  const action = values["--action"];
  if (!new Set(["inspect", "preview-frame", "preflight", "analyze", "separate-copy"]).has(action)) throw new Error("Action speech attendue : inspect, preview-frame, preflight, analyze ou separate-copy.");
  const projectId = required(values, "--project-id");
  const draftId = required(values, "--draft-id");
  const projectTitle = required(values, "--project-title");
  if (projectId.length > 150 || projectId === "desktop-global") throw new Error("projectId Desktop invalide.");
  if (!/^[A-Za-z0-9._-]{1,120}$/.test(draftId)) throw new Error("draftId CapCut invalide.");
  if (projectTitle.length > 160) throw new Error("Le titre du projet dépasse 160 caractères.");
  const sourceMediaId = values["--source-media-id"] || "";
  if (sourceMediaId && !/^[A-Za-z0-9._:-]{1,180}$/.test(sourceMediaId)) throw new Error("sourceMediaId invalide.");
  const timestampText = values["--timestamp-seconds"];
  const timestampSeconds = timestampText === undefined ? null : Number(timestampText);
  if (timestampText !== undefined && (!/^\d+(?:\.\d+)?$/.test(timestampText) || !Number.isFinite(timestampSeconds) || timestampSeconds < 0 || timestampSeconds > 86_400)) {
    throw new Error("Le repère visuel doit être un nombre entre 0 et 86400 secondes.");
  }
  if (action === "preview-frame" && timestampSeconds === null) throw new Error("Le repère visuel est obligatoire pour preview-frame.");
  if (action !== "preview-frame" && timestampText !== undefined) throw new Error("--timestamp-seconds ne s’utilise qu’avec preview-frame.");
  const sensitivity = values["--sensitivity"] || "normal";
  if (!new Set(["prudent", "normal", "agressif"]).has(sensitivity)) throw new Error("La sensibilité doit être prudent, normal ou agressif.");
  const boolean = (key, fallback) => {
    if (values[key] === undefined) return fallback;
    if (values[key] === "true") return true;
    if (values[key] === "false") return false;
    throw new Error(`${key} doit valoir true ou false.`);
  };
  if (action !== "inspect" && !sourceMediaId) throw new Error("Le sourceMediaId d’une vidéo CapCut sélectionnée est obligatoire pour cette action.");
  const reviewRequestPath = values["--review-request-path"] || "";
  const reviewRequestSha256 = values["--review-request-sha256"] || "";
  if (action === "separate-copy" && (!reviewRequestPath || !/^[a-f0-9]{64}$/i.test(reviewRequestSha256))) {
    throw new Error("La séparation exige la demande Paroles enregistrée dans Desktop et son SHA-256.");
  }
  return { action, projectId, draftId, projectTitle, sourceMediaId, timestampSeconds, sensitivity,
    reviewRequestPath, reviewRequestSha256,
    keepAmbiguous: boolean("--keep-ambiguous", true), mergeShortGaps: boolean("--merge-short-gaps", true) };
}

function required(values, key) {
  const value = String(values[key] || "").trim();
  if (!value) throw new Error(`${key} est obligatoire.`);
  return value;
}

export function verifyDesktopLinkAt(dataDir, { projectId, draftId, projectTitle }) {
  const databasePath = path.join(dataDir, "track-content.db");
  let database;
  try {
    database = new DatabaseSync(databasePath, { readOnly: true });
    const row = database.prepare(`
      SELECT p.project_id, p.title, p.current_revision, p.archived_at_ms,
             l.draft_id, l.studio_title, l.capcut_title
      FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id
      WHERE p.project_id=?
    `).get(projectId);
    if (!row) throw new Error(`Le projet Desktop ${projectId} n’existe pas.`);
    if (row.archived_at_ms !== null) throw new Error("Le projet Desktop archivé ne peut pas recevoir une analyse speech.");
    if (row.draft_id !== draftId) throw new Error("Le draftId demandé ne correspond pas à la liaison CapCut persistante du projet Desktop.");
    if (row.title !== projectTitle || row.studio_title !== projectTitle || row.capcut_title !== projectTitle) {
      throw new Error("Le titre du projet Desktop, Studio et CapCut doit correspondre exactement avant l’analyse.");
    }
    if (!Number.isInteger(row.current_revision) || row.current_revision < 1) throw new Error("La révision active du projet Desktop est invalide.");
    return { projectId: row.project_id, projectTitle: row.title, draftId: row.draft_id, expectedRevision: row.current_revision };
  } catch (error) {
    if (error instanceof Error && error.message.includes("no such table")) throw new Error("La base Desktop ne contient pas le registre de liaison attendu.");
    throw error;
  } finally {
    database?.close();
  }
}

export function speechVideoSources(media = []) {
  return (Array.isArray(media) ? media : []).filter((item) => {
    const extension = path.extname(String(item?.fileName || item?.path || "")).toLowerCase();
    return Boolean(item?.mediaId && VIDEO_EXTENSIONS.has(extension) && Number(item?.duration) > 0);
  }).map((item) => ({
    mediaId: String(item.mediaId), fileName: String(item.fileName || path.basename(String(item.path || "Vidéo CapCut"))),
    name: String(item.name || item.fileName || "Vidéo CapCut"), path: String(item.path || ""),
    duration: Number(item.duration), width: Number(item.width || 0), height: Number(item.height || 0),
    materialIds: Array.isArray(item.materialIds) ? item.materialIds.map(String) : [],
    occurrenceCount: Number(item.occurrenceCount || 0), trackIndexes: Array.isArray(item.trackIndexes) ? item.trackIndexes.map(Number) : [],
    occurrences: Array.isArray(item.occurrences) ? item.occurrences : [],
  }));
}

export function speechAnalysisSource(source) {
  if (!source || typeof source !== "object") return null;
  const mediaId = String(source.mediaId || "");
  if (!mediaId) return null;
  return {
    mediaId,
    fileName: String(source.fileName || ""),
    path: String(source.path || ""),
  };
}

function runPreviewFfmpeg(executable, sourcePath, timestampSeconds) {
  return new Promise((resolve, reject) => {
    const child = spawn(executable, [
      "-hide_banner", "-loglevel", "error", "-nostdin", "-threads", "1",
      "-ss", timestampSeconds.toFixed(3), "-i", sourcePath,
      "-frames:v", "1", "-an", "-sn", "-dn",
      "-vf", "scale=320:320:force_original_aspect_ratio=decrease,pad=320:320:(ow-iw)/2:(oh-ih)/2,setsar=1",
      "-f", "image2pipe", "-vcodec", "mjpeg", "-q:v", "5", "pipe:1",
    ], { windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    const output = [];
    const errors = [];
    let outputBytes = 0;
    let errorBytes = 0;
    let timedOut = false;
    const timer = setTimeout(() => { timedOut = true; child.kill(); }, 30_000);
    child.stdout.on("data", (chunk) => {
      outputBytes += chunk.length;
      if (outputBytes > MAX_PREVIEW_FRAME_BYTES) child.kill();
      else output.push(chunk);
    });
    child.stderr.on("data", (chunk) => {
      if (errorBytes < 64 * 1024) {
        errors.push(chunk.subarray(0, 64 * 1024 - errorBytes));
        errorBytes += chunk.length;
      }
    });
    child.once("error", (error) => {
      clearTimeout(timer);
      reject(new Error(`FFmpeg n’a pas pu démarrer : ${error.message}`));
    });
    child.once("close", (code) => {
      clearTimeout(timer);
      if (timedOut) return reject(new Error("L’extraction de l’image a dépassé 30 secondes."));
      if (outputBytes > MAX_PREVIEW_FRAME_BYTES) return reject(new Error("L’image extraite dépasse la limite Desktop de 2 Mio."));
      const bytes = Buffer.concat(output);
      if (code !== 0 || bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== 0xd8) {
        const detail = Buffer.concat(errors).toString("utf8").trim();
        return reject(new Error(detail || `FFmpeg n’a pas extrait l’image (code ${code}).`));
      }
      resolve(bytes);
    });
  });
}

async function previewFrame(baseUrl, context) {
  const { project, media } = await loadSpeechProject(baseUrl, context);
  const source = media.find((item) => item.mediaId === context.sourceMediaId);
  if (!source) throw new Error("La vidéo choisie n’existe plus dans le brouillon CapCut lié.");
  const timestampSeconds = context.timestampSeconds;
  if (timestampSeconds === null || timestampSeconds > source.duration) {
    throw new Error("Le repère visuel dépasse la durée actuelle de la vidéo CapCut.");
  }
  if (!source.path) throw new Error("Le chemin du média choisi est absent du brouillon CapCut.");
  const resolvedPath = await realpath(source.path).catch((error) => {
    throw new Error(`La vidéo liée n’est pas accessible sur disque : ${error.message}`);
  });
  const sourceStat = await stat(resolvedPath).catch((error) => {
    throw new Error(`Lecture des métadonnées de la vidéo liée impossible : ${error.message}`);
  });
  if (!sourceStat.isFile() || sourceStat.size <= 0 || sourceStat.size > MAX_DESKTOP_SOURCE_BYTES) {
    throw new Error("L’aperçu accepte uniquement le fichier vidéo ordinaire sélectionné dans CapCut, d’une taille maximale de 250 Mio.");
  }
  const sourceSnapshot = { size: sourceStat.size, mtimeMs: sourceStat.mtimeMs };
  const projectKey = createHash("sha256").update(context.projectId).digest("hex").slice(0, 24);
  const previewDirectory = path.join(context.dataDir, "artifacts", "speech-preview", projectKey);
  await mkdir(previewDirectory, { recursive: true });
  const filesystem = await statfs(context.dataDir, { bigint: true });
  const freeBytes = filesystem.bavail * filesystem.bsize;
  if (freeBytes < BigInt(MAX_PREVIEW_FRAME_BYTES)) throw new Error("L’espace libre de la bibliothèque Desktop ne suffit pas pour le fichier d’aperçu de 2 Mio.");
  const staleBefore = Date.now() - 24 * 60 * 60 * 1000;
  for (const entry of await readdir(previewDirectory, { withFileTypes: true })) {
    if (!entry.isFile() || !/^speech-frame-[0-9a-f-]{36}\.jpg$/i.test(entry.name)) continue;
    const candidate = path.join(previewDirectory, entry.name);
    const metadata = await stat(candidate).catch(() => null);
    if (metadata && metadata.mtimeMs < staleBefore) await rm(candidate, { force: true }).catch(() => undefined);
  }
  const imagePath = path.join(previewDirectory, `speech-frame-${randomUUID()}.jpg`);
  const health = await getJson(baseUrl, "/health");
  if (health?.ffmpeg !== true) throw new Error(health?.message || "FFmpeg est indisponible pour l’aperçu visuel.");
  const executable = String(process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_BIN || "ffmpeg").trim();
  const image = await runPreviewFfmpeg(executable, resolvedPath, timestampSeconds);
  const sourceAfter = await stat(resolvedPath).catch((error) => {
    throw new Error(`La source CapCut n’est plus accessible après l’extraction : ${error.message}`);
  });
  if (sourceAfter.size !== sourceSnapshot.size || sourceAfter.mtimeMs !== sourceSnapshot.mtimeMs) {
    throw new Error("La vidéo CapCut a changé pendant l’extraction; l’aperçu est rejeté et la source reste intacte.");
  }
  await writeFile(imagePath, image, { flag: "wx" });
  return {
    format: "track-content-speech-frame-preview-v1", schemaVersion: 1,
    projectId: context.projectId, projectTitle: project.name, draftId: context.draftId,
    sourceMediaId: context.sourceMediaId, fileName: source.fileName,
    timestampSeconds, mimeType: "image/jpeg", imagePath,
    imageSha256: createHash("sha256").update(image).digest("hex"),
    capcutWritePerformed: false,
  };
}

async function reserveLoopbackPort() {
  const server = createServer();
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const port = server.address().port;
  await new Promise((resolve, reject) => server.close((error) => error ? reject(error) : resolve()));
  return port;
}

async function startService(dataDir) {
  const port = await reserveLoopbackPort();
  const stderr = [];
  const child = spawn(process.execPath, [path.join(ROOT, "tools", "speech-removal-server.mjs")], {
    cwd: ROOT,
    windowsHide: true,
    stdio: ["ignore", "ignore", "pipe"],
    env: { ...resourceLeaseEnvironment(), TRACK_SPEECH_PORT: String(port), TRACK_SPEECH_NATIVE_WORKER: "1", TRACK_CONTENT_DESKTOP_DATA_DIR: dataDir },
  });
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk) => {
    if (stderr.join("").length < 12_000) stderr.push(String(chunk).slice(0, 12_000));
  });
  const baseUrl = `http://127.0.0.1:${port}`;
  const deadline = Date.now() + SERVICE_READY_TIMEOUT_MS;
  while (Date.now() < deadline) {
    if (child.exitCode !== null) throw new Error(`Le service local Paroles s’est arrêté au démarrage. ${stderr.join("").trim()}`);
    try {
      const response = await fetch(`${baseUrl}/api/capcut/control/projects`, { signal: AbortSignal.timeout(2_000) });
      if (response.status !== 404) return { child, baseUrl, stderr };
    } catch { /* attente du démarrage local */ }
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  child.kill();
  throw new Error(`Le service local Paroles n’a pas ouvert son API à temps. ${stderr.join("").trim()}`);
}

async function stopService(child) {
  if (child.exitCode !== null) return;
  child.kill();
  await Promise.race([
    new Promise((resolve) => child.once("exit", resolve)),
    new Promise((resolve) => setTimeout(resolve, 4_000)),
  ]);
}

async function getJson(baseUrl, pathname, { timeoutMs = 20_000 } = {}) {
  const response = await fetch(new URL(pathname, baseUrl), { cache: "no-store", signal: AbortSignal.timeout(timeoutMs) });
  const body = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(body.error || body.message || `Le service local a répondu ${response.status}.`);
  return body;
}

async function postJson(baseUrl, pathname, body, { timeoutMs = 120_000 } = {}) {
  const response = await fetch(new URL(pathname, baseUrl), {
    method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body),
    cache: "no-store", signal: AbortSignal.timeout(timeoutMs),
  });
  const payload = await response.json().catch(() => ({}));
  if (!response.ok) throw new Error(payload.error || payload.message || `Le service local a répondu ${response.status}.`);
  return payload;
}

function isWithin(root, target) {
  const relative = path.relative(root, target);
  return relative !== "" && relative !== ".." && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative);
}

async function hashFile(filePath) {
  const digest = createHash("sha256");
  const stream = createReadStream(filePath);
  for await (const chunk of stream) digest.update(chunk);
  return digest.digest("hex");
}

export async function readReviewedRequest(dataDir, context) {
  const desktopRoot = await realpath(dataDir);
  const requestRoot = await realpath(path.join(desktopRoot, "requests", "speech")).catch(() => "");
  const requestedPath = path.resolve(context.reviewRequestPath);
  if (!requestRoot || !isWithin(requestRoot, requestedPath)) throw new Error("La demande de séparation doit rester dans Desktop/requests/speech.");
  const info = await lstat(requestedPath).catch((error) => { throw new Error(`Demande de séparation inaccessible : ${error.message}`); });
  if (!info.isFile() || info.isSymbolicLink() || info.size < 1 || info.size > MAX_REVIEW_REQUEST_BYTES) throw new Error("La demande de séparation doit être un fichier JSON Desktop ordinaire de 1 à 8 Mio.");
  const canonicalPath = await realpath(requestedPath);
  if (canonicalPath !== requestedPath || !isWithin(requestRoot, canonicalPath)) throw new Error("Le chemin de demande de séparation est un lien ou sort du dossier Desktop autorisé.");
  const bytes = await readFile(canonicalPath);
  const actualRequestHash = createHash("sha256").update(bytes).digest("hex");
  if (actualRequestHash.toLowerCase() !== context.reviewRequestSha256.toLowerCase()) throw new Error("La demande Paroles a changé depuis son précontrôle dans Desktop.");
  let request;
  try { request = JSON.parse(bytes.toString("utf8")); } catch { throw new Error("La demande de séparation n’est pas un JSON valide."); }
  if (request?.format !== "track-content-speech-review-request-v1" || request?.schema_version !== 1
      || request.project_id !== context.projectId || request.draft_id !== context.draftId
      || request.expected_revision !== context.expectedRevision || request.source_media_id !== context.sourceMediaId
      || request.analysis_version !== context.analysisVersion) {
    throw new Error("La demande Paroles ne correspond plus au projet, à la liaison, à la révision ou au moteur actif.");
  }
  const sourceHash = String(request.source_sha256 || "");
  if (!/^[a-f0-9]{64}$/i.test(sourceHash)) throw new Error("La source de la demande Paroles n’a pas de SHA-256 valide.");
  const sourcePath = path.resolve(String(request.source_path || ""));
  const artifactRoot = await realpath(path.join(desktopRoot, "artifacts", "speech"));
  const sourceInfo = await lstat(sourcePath).catch((error) => { throw new Error(`Copie Desktop de la source introuvable : ${error.message}`); });
  if (!sourceInfo.isFile() || sourceInfo.isSymbolicLink() || sourceInfo.size < 1 || sourceInfo.size > MAX_DESKTOP_SOURCE_BYTES) {
    throw new Error("La copie Desktop de la source doit être un fichier vidéo ordinaire de 1 à 250 Mio.");
  }
  const canonicalSourcePath = await realpath(sourcePath);
  if (!isWithin(artifactRoot, canonicalSourcePath) || canonicalSourcePath !== sourcePath) throw new Error("La copie de source doit rester dans les artefacts Paroles de Desktop.");
  const actualSourceHash = await hashFile(canonicalSourcePath);
  if (actualSourceHash.toLowerCase() !== sourceHash.toLowerCase()) throw new Error("L’empreinte de la copie Desktop ne correspond plus à l’analyse.");
  const segments = Array.isArray(request.segments) ? request.segments : [];
  if (!segments.length || segments.length > 5000) throw new Error("La demande doit contenir entre 1 et 5 000 segments relus.");
  const editableSegments = segments.map((segment, index) => {
    const start = Number(segment?.start_seconds);
    const end = Number(segment?.end_seconds);
    const visualContext = ({
      human_visible: "human-visible", "human-visible": "human-visible",
      non_human_visible: "non-human-visible", "non-human-visible": "non-human-visible",
      unknown: "unknown",
    })[segment?.visual_context];
    if (!Number.isFinite(start) || !Number.isFinite(end) || start < 0 || end <= start || end > Number(request.duration_seconds) + 0.05) {
      throw new Error(`Le segment ${index + 1} a des bornes invalides.`);
    }
    if (segment?.decision !== "keep" && !["human-visible", "non-human-visible"].includes(visualContext)) {
      throw new Error(`Le segment ${index + 1} à séparer n’a pas de contexte visuel confirmé.`);
    }
    return {
      segmentId: String(segment.segment_id || `segment-${index + 1}`), start, end,
      text: String(segment.text || ""), confidence: segment.confidence ?? null,
      reason: String(segment.reason || ""), sources: Array.isArray(segment.sources) ? segment.sources.map(String) : [],
      visualContext, review: segment.decision === "keep" ? "keep" : "remove",
    };
  });
  if (!editableSegments.some((segment) => segment.review === "remove")) throw new Error("Aucune plage relue n’est marquée pour la séparation.");
  return { request, requestPath: canonicalPath, sourcePath: canonicalSourcePath, editableSegments, sourceHash };
}

async function timelineMirrorFingerprint(projectPath) {
  const names = new Set(["draft_content.json", "draft_info.json", "template-2.tmp"]);
  const rows = [];
  async function visit(directory, relative) {
    for (const entry of await readdir(directory, { withFileTypes: true })) {
      const absolute = path.join(directory, entry.name);
      const nextRelative = path.join(relative, entry.name);
      if (entry.isSymbolicLink()) continue;
      if (entry.isDirectory()) await visit(absolute, nextRelative);
      else if (entry.isFile() && names.has(entry.name)) {
        const bytes = await readFile(absolute);
        rows.push({ path: nextRelative.replaceAll("\\", "/"), sha256: createHash("sha256").update(bytes).digest("hex"), sizeBytes: bytes.length });
      }
    }
  }
  await visit(projectPath, "");
  rows.sort((left, right) => left.path.localeCompare(right.path));
  if (!rows.some((row) => row.path.endsWith("draft_content.json"))) throw new Error("Aucune timeline source CapCut n’a été trouvée pour contrôler la préservation.");
  return createHash("sha256").update(JSON.stringify(rows)).digest("hex");
}

async function directoryBytes(directory) {
  let total = 0;
  let visited = 0;
  async function visit(current) {
    for (const entry of await readdir(current, { withFileTypes: true })) {
      if (entry.name.toLowerCase() === ".locked") continue;
      const absolute = path.join(current, entry.name);
      const info = await lstat(absolute);
      if (info.isSymbolicLink()) continue;
      if (info.isDirectory()) await visit(absolute);
      else if (info.isFile()) {
        total += info.size;
        visited += 1;
        if (visited > 100_000 || total > 200 * 1024 * 1024 * 1024) throw new Error("Le brouillon CapCut dépasse les limites de précontrôle de copie (100 000 fichiers ou 200 Gio).");
      }
    }
  }
  await visit(directory);
  return total;
}

async function runSpeechSeparationOnCopy(dataDir, baseUrl, link, context) {
  const health = await getJson(baseUrl, "/health", { timeoutMs: 15_000 });
  assertSeparationHealth(health);
  const reviewed = await readReviewedRequest(dataDir, { ...context, analysisVersion: health.analysisVersion });
  const sourceEnvelope = await getJson(baseUrl, `/api/capcut/control/projects/${encodeURIComponent(link.draftId)}/speech`);
  const source = assertCapcutProject(sourceEnvelope, link);
  const sourcePath = source.projectPath;
  if (!sourcePath) throw new Error("Le chemin du brouillon source lié n’a pas été résolu depuis son draftId.");
  const sourceDirectoryBytes = await directoryBytes(sourcePath);
  const capcutFs = await statfs(path.dirname(sourcePath), { bigint: true });
  const capcutFreeBytes = capcutFs.bavail * capcutFs.bsize;
  if (capcutFreeBytes < BigInt(sourceDirectoryBytes) + 512n * 1024n * 1024n) {
    throw new Error("L’espace libre sur le volume CapCut ne suffit pas à créer une copie complète avec 512 Mio de réserve.");
  }
  const sourceTimelineSha256Before = await timelineMirrorFingerprint(sourcePath);
  const apiPath = `/api/capcut/control/projects/${encodeURIComponent(link.draftId)}/speech`;
  const currentState = sourceEnvelope.state || {};
  const stateRevision = Number(currentState.stateRevision || 0);
  const analysis = {
    analysisVersion: health.analysisVersion,
    sourceMediaId: context.sourceMediaId,
    sourceHash: reviewed.sourceHash,
    duration: Number(reviewed.request.duration_seconds),
    visualHuman: { status: "reviewed", source: "desktop-confirmed-review" },
    segments: reviewed.editableSegments.map(({ segmentId, start, end, text, confidence, reason, sources, visualContext }) => ({
      segmentId, start, end, text, confidence, reason, sources, visualContext,
    })),
  };
  await postJson(baseUrl, `${apiPath}/state`, { sourceMediaId: context.sourceMediaId, stateRevision: stateRevision + 1 });
  await postJson(baseUrl, `${apiPath}/state`, {
    stateRevision: stateRevision + 2, analysis, editableSegments: reviewed.editableSegments,
    sensitivity: reviewed.request.sensitivity, keepAmbiguous: reviewed.request.keep_ambiguous,
    mergeShortGaps: reviewed.request.merge_short_gaps,
  });
  const sourcePreflight = await postJson(baseUrl, `${apiPath}/preflight`, {
    mode: "separate", sourceMediaId: context.sourceMediaId, operationId: `speech-copy-preflight-${randomUUID()}`,
  });
  if (sourcePreflight?.result?.preflight?.ok !== true) {
    throw new Error("Le précontrôle CapCut du brouillon lié a refusé la séparation; aucune copie n’a été créée.");
  }
  const copyResponse = await postJson(baseUrl, `${apiPath}/prepare-copy`, {
    confirm: true, title: link.projectTitle, sourceMediaId: context.sourceMediaId,
  });
  const copy = copyResponse?.copy;
  if (!copy?.draftId || copy.draftId === link.draftId || copy.title !== link.projectTitle || !copy.projectPath
      || copyResponse?.state?.automationMode !== "working-copy"
      || !String(copyResponse?.sourceMediaId || "")) {
    throw new Error("Le service n’a pas retourné une copie CapCut distincte portant le titre Studio exact.");
  }
  let applied;
  let copyPreflight;
  try {
    const copiedApiPath = `/api/capcut/control/projects/${encodeURIComponent(copy.draftId)}/speech`;
    copyPreflight = await postJson(baseUrl, `${copiedApiPath}/preflight`, {
      mode: "separate", sourceMediaId: String(copyResponse.sourceMediaId || context.sourceMediaId), operationId: `speech-separate-${context.runId}`,
    });
    if (copyPreflight?.result?.preflight?.ok !== true) {
      throw new Error("Le précontrôle de la copie CapCut a refusé l’opération.");
    }
    applied = await postJson(baseUrl, `${copiedApiPath}/apply`, {
      confirm: true, mode: "separate", sourceMediaId: String(copyResponse.sourceMediaId || context.sourceMediaId),
      operationId: copyPreflight.operationId,
    });
    const result = applied?.result;
    if (result?.operation !== "separate" || result?.existing_tracks_preserved !== true || Number(result?.category_count) < 3 || Number(result?.created_track_count) < 3) {
      throw new Error("Le reçu CapCut ne confirme pas trois pistes de séparation distinctes.");
    }
  } catch (error) {
    throw new Error(`La copie CapCut ${copy.draftId} a été créée mais n’est pas reliée au projet Desktop. Le brouillon d’origine n’a pas été écrit. Dossier de la copie : ${copy.projectPath}. Détail : ${error instanceof Error ? error.message : String(error)}`);
  }
  const sourceTimelineSha256After = await timelineMirrorFingerprint(sourcePath);
  if (sourceTimelineSha256Before !== sourceTimelineSha256After) {
    throw new Error(`La copie ${copy.draftId} a été traitée, mais une modification externe de la source a été détectée. La liaison Desktop n’a pas changé; vérifiez la copie ${copy.projectPath}.`);
  }
  const operationId = `speech-separate-${randomUUID()}`;
  const projectKey = createHash("sha256").update(link.projectId).digest("hex").slice(0, 24);
  const resultDir = path.join(dataDir, "artifacts", "speech", projectKey, operationId);
  await mkdir(resultDir, { recursive: true });
  const reportPath = path.join(resultDir, "separation-report.json");
  const report = {
    format: "track-content-speech-separation-report-v1", schemaVersion: 1,
    operationId, projectId: link.projectId, projectTitle: link.projectTitle,
    sourceDraftId: link.draftId, draftId: copy.draftId, expectedRevision: link.expectedRevision,
    sourceMediaId: String(copyResponse.sourceMediaId), sourceSha256: reviewed.sourceHash,
    analysisVersion: health.analysisVersion, rangeCount: reviewed.editableSegments.filter((segment) => segment.review === "remove").length,
    sourceTimelineSha256Before, sourceTimelineSha256After,
    copy: { path: copy.projectPath, rootMetadataBackup: copy.rootMetadataBackup || "", title: copy.title },
    preflight: { source: sourcePreflight, copy: copyPreflight },
    applied: applied.result, capcutWritePerformed: true,
  };
  const reportBytes = Buffer.from(`${JSON.stringify(report, null, 2)}\n`, "utf8");
  const reportHandle = await open(reportPath, "wx");
  try { await reportHandle.writeFile(reportBytes); await reportHandle.sync(); } finally { await reportHandle.close(); }
  return {
    format: "track-content-speech-separation-output-v1", schemaVersion: 1,
    operationId, projectId: link.projectId, projectTitle: link.projectTitle,
    sourceDraftId: link.draftId, draftId: copy.draftId, expectedRevision: link.expectedRevision,
    sourceMediaId: String(copyResponse.sourceMediaId), sourceSha256: reviewed.sourceHash,
    copy, state: copyResponse.state, rangeCount: report.rangeCount, categoryCount: Number(applied.result.category_count),
    createdTrackCount: Number(applied.result.created_track_count), backup: applied.result.backup || "",
    reportPath, reportSha256: createHash("sha256").update(reportBytes).digest("hex"),
    capcutWritePerformed: true,
  };
}

function assertCapcutProject(body, context) {
  const project = body?.project;
  if (!project || project.draftId !== context.draftId || project.name !== context.projectTitle) {
    throw new Error("Le projet CapCut local ne correspond pas au draftId lié et au titre Studio exact.");
  }
  return project;
}

async function loadSpeechProject(baseUrl, context) {
  const body = await getJson(baseUrl, `/api/capcut/control/projects/${encodeURIComponent(context.draftId)}/speech`);
  const project = assertCapcutProject(body, context);
  return { project, media: speechVideoSources(body.media), state: body.state || {} };
}

async function preflight(baseUrl, dataDir, context, requestedMediaId) {
  const blockers = [];
  let engine = null;
  try {
    const response = await fetch(`${baseUrl}/health`, { cache: "no-store", signal: AbortSignal.timeout(15_000) });
    engine = await response.json().catch(() => null);
    if (!response.ok || engine?.ready !== true || engine?.ffmpeg !== true) {
      blockers.push(engine?.message || "Le moteur local, FFmpeg, whisper.cpp ou son modèle n’est pas prêt.");
    }
  } catch (error) {
    blockers.push(`Contrôle du moteur local impossible : ${error instanceof Error ? error.message : String(error)}`);
  }

  const { project, media } = await loadSpeechProject(baseUrl, context);
  const source = media.find((item) => item.mediaId === requestedMediaId || item.materialIds.includes(requestedMediaId));
  if (!source) blockers.push("La vidéo sélectionnée n’existe plus dans le brouillon CapCut lié.");
  let sourceBytes = 0;
  if (source) {
    const url = new URL(`/api/capcut/control/projects/${encodeURIComponent(context.draftId)}/speech/source`, baseUrl);
    url.searchParams.set("mediaId", requestedMediaId);
    const response = await fetch(url, { method: "HEAD", cache: "no-store", signal: AbortSignal.timeout(20_000) });
    if (!response.ok) blockers.push("La source du brouillon ne peut pas être lue depuis CapCut.");
    else {
      sourceBytes = Number(response.headers.get("content-length") || 0);
      if (!(sourceBytes > 0)) blockers.push("La taille de la source CapCut est absente ou nulle.");
      if (sourceBytes > MAX_SOURCE_BYTES) blockers.push("La source dépasse la limite de 250 Mio prévue par ce portage.");
    }
  }

  let freeBytes = 0;
  try {
    const fs = await statfs(dataDir, { bigint: true });
    freeBytes = Number(fs.bavail * fs.bsize > BigInt(Number.MAX_SAFE_INTEGER) ? BigInt(Number.MAX_SAFE_INTEGER) : fs.bavail * fs.bsize);
    if (sourceBytes && BigInt(freeBytes) < BigInt(sourceBytes) + BigInt(MIN_RESULT_RESERVE_BYTES)) {
      blockers.push("L’espace libre dans la bibliothèque Desktop ne suffit pas pour conserver une copie vérifiable de la source.");
    }
  } catch (error) {
    blockers.push(`Espace libre de la destination Desktop impossible à vérifier : ${error instanceof Error ? error.message : String(error)}`);
  }
  return {
    format: "track-content-speech-preflight-v1", schemaVersion: 1, ready: blockers.length === 0, blockers,
    projectId: context.projectId, projectTitle: context.projectTitle, draftId: context.draftId,
    expectedRevision: context.expectedRevision, sourceMediaId: requestedMediaId, sourceName: source?.fileName || "",
    source: speechAnalysisSource(source),
    sensitivity: context.sensitivity || "normal", keepAmbiguous: context.keepAmbiguous !== false,
    mergeShortGaps: context.mergeShortGaps !== false,
    sourceBytes, destination: dataDir, freeBytes,
    engine: engine ? { ready: engine.ready === true, ffmpeg: engine.ffmpeg === true, analysisVersion: engine.analysisVersion || "", message: engine.message || "", optionalTools: engine.optionalTools || [] } : null,
    project: { name: project.name, duration: project.duration || 0, fps: project.fps || 0 },
    warnings: ["L’admission RAM/CPU est réservée à nouveau par le scheduler partagé au démarrage de l’analyse.", "Le brouillon CapCut est lu pour l’analyse; aucune timeline n’est modifiée."],
  };
}

async function writeVerifiedSource(baseUrl, dataDir, context, media, analysis, operationDir) {
  const url = new URL(`/api/capcut/control/projects/${encodeURIComponent(context.draftId)}/speech/source`, baseUrl);
  url.searchParams.set("mediaId", media.mediaId);
  const response = await fetch(url, { cache: "no-store", signal: AbortSignal.timeout(120_000) });
  if (!response.ok || !response.body) throw new Error("La source CapCut n’a pas pu être recopiée dans la bibliothèque Desktop.");
  const candidateExt = path.extname(media.fileName || media.path).toLowerCase();
  const extension = VIDEO_EXTENSIONS.has(candidateExt) ? candidateExt : ".mp4";
  const sourcePath = path.join(operationDir, `source${extension}`);
  const partialPath = `${sourcePath}.partial`;
  const digest = createHash("sha256");
  let copiedBytes = 0;
  const hasher = new Transform({ transform(chunk, _encoding, callback) {
    copiedBytes += chunk.length;
    if (copiedBytes > MAX_SOURCE_BYTES) { callback(new Error("La source CapCut a dépassé la limite de 250 Mio pendant sa copie.")); return; }
    digest.update(chunk);
    callback(null, chunk);
  } });
  try {
    await pipeline(Readable.fromWeb(response.body), hasher, createWriteStream(partialPath, { flags: "wx" }));
    const sourceSha256 = digest.digest("hex");
    if (sourceSha256 !== String(analysis.sourceHash || "").toLowerCase()) throw new Error("La source CapCut a changé pendant l’analyse; son empreinte diffère du rapport.");
    await rename(partialPath, sourcePath);
    return { sourcePath, sourceSha256 };
  } catch (error) {
    await rm(partialPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function run(context) {
  const dataDirText = String(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || "").trim();
  if (!dataDirText) throw new Error("Le dossier de données par utilisateur Track Content Desktop n’est pas configuré.");
  const dataDir = path.resolve(dataDirText);
  await access(dataDir);
  const link = verifyDesktopLinkAt(dataDir, context);
  if (link.projectTitle !== context.projectTitle || link.draftId !== context.draftId) throw new Error("La liaison Desktop a changé; recharge le projet natif avant de continuer.");
  const { child, baseUrl } = await startService(dataDir);
  try {
    if (context.action === "inspect") {
      const { project, media } = await loadSpeechProject(baseUrl, link);
      return { format: "track-content-speech-sources-v1", schemaVersion: 1, projectId: link.projectId, projectTitle: link.projectTitle,
        draftId: link.draftId, sources: media, speechStatus: project.speechStatus || "untouched", stateAvailable: project.speechStateAvailable === true };
    }
    if (context.action === "preview-frame") return await previewFrame(baseUrl, { ...link, ...context, dataDir });
    if (context.action === "separate-copy") {
      return await runSpeechSeparationOnCopy(dataDir, baseUrl, link, { ...context, expectedRevision: link.expectedRevision, runId: randomUUID() });
    }
    const analysisContext = { ...link, ...context };
    const result = await preflight(baseUrl, dataDir, analysisContext, context.sourceMediaId);
    if (context.action === "preflight") return result;
    if (!result.ready) throw new Error(`Le précontrôle Paroles bloque l’analyse : ${result.blockers.join(" ")}`);

    const operationId = `speech-analysis-${randomUUID()}`;
    const projectKey = createHash("sha256").update(link.projectId).digest("hex").slice(0, 24);
    const operationDir = path.join(dataDir, "artifacts", "speech", projectKey, operationId);
    await mkdir(path.dirname(operationDir), { recursive: true });
    await mkdir(operationDir);
    let keepDirectory = false;
    try {
      const form = new FormData();
      form.set("draftId", link.draftId);
      form.set("sourceMediaId", context.sourceMediaId);
      form.set("sensitivity", context.sensitivity);
      form.set("keepAmbiguous", String(context.keepAmbiguous));
      form.set("mergeShortGaps", String(context.mergeShortGaps));
      form.set("assistants", JSON.stringify({ mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false }));
      const response = await fetch(`${baseUrl}/api/speech/analyze`, { method: "POST", body: form, signal: AbortSignal.timeout(18 * 60 * 1000) });
      const payload = await response.json().catch(() => ({}));
      if (!response.ok || !payload?.analysis || !Array.isArray(payload.analysis.segments)) {
        throw new Error(payload.error || "Le moteur local n’a pas retourné un rapport speech complet.");
      }
      const source = await writeVerifiedSource(baseUrl, dataDir, link, result.source, payload.analysis, operationDir);
      const analysis = { ...payload.analysis, sourcePath: source.sourcePath };
      const report = {
        format: "track-content-speech-analysis-v1", schemaVersion: 1, operationId,
        projectId: link.projectId, projectTitle: link.projectTitle, draftId: link.draftId,
        expectedRevision: link.expectedRevision, sourceMediaId: context.sourceMediaId,
        sourcePath: source.sourcePath, sourceSha256: source.sourceSha256,
        settings: { sensitivity: context.sensitivity, keepAmbiguous: context.keepAmbiguous, mergeShortGaps: context.mergeShortGaps },
        analysis,
      };
      const reportPath = path.join(operationDir, "analysis.json");
      const reportBytes = Buffer.from(`${JSON.stringify(report, null, 2)}\n`, "utf8");
      await writeFile(reportPath, reportBytes, { flag: "wx" });
      keepDirectory = true;
      return { format: "track-content-speech-analysis-output-v1", schemaVersion: 1, operationId,
        projectId: link.projectId, projectTitle: link.projectTitle, draftId: link.draftId,
        expectedRevision: link.expectedRevision, sourceMediaId: context.sourceMediaId,
        reportPath, sourcePath: source.sourcePath, sourceSha256: source.sourceSha256,
        reportSha256: createHash("sha256").update(reportBytes).digest("hex"),
        segmentCount: payload.analysis.segments.length, durationSeconds: payload.analysis.duration,
        settings: report.settings, capcutWritePerformed: false };
    } finally {
      if (!keepDirectory) await rm(operationDir, { recursive: true, force: true }).catch(() => undefined);
    }
  } finally {
    await stopService(child);
  }
}

async function main() {
  try {
    const request = parseArgs(process.argv.slice(2));
    const receipt = request.action === "preview-frame"
      ? await withResourceLease(SPEECH_PREVIEW_RESOURCES, () => run(request), {
        onWaiting: () => process.stderr.write("En attente du bail pour l’aperçu de la vidéo CapCut.\n"),
        onAcquired: () => process.stderr.write("Bail d’aperçu réservé · 512 Mio RAM · 1 thread.\n"),
      })
      : request.action === "analyze"
      ? await withResourceLease(SPEECH_ANALYSIS_RESOURCES, () => run(request), {
        onWaiting: (resources) => process.stderr.write(`En attente du bail speech · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads.\n`),
        onAcquired: (resources) => process.stderr.write(`Bail speech réservé · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads.\n`),
      })
      : request.action === "separate-copy"
        ? await withResourceLease(SPEECH_SEPARATION_RESOURCES, () => run(request), {
          onWaiting: (resources) => process.stderr.write(`En attente du bail de copie CapCut · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} thread.\n`),
          onAcquired: (resources) => process.stderr.write(`Bail de copie CapCut réservé · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} thread.\n`),
        })
        : await run(request);
    process.stdout.write(`${JSON.stringify(receipt)}\n`);
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}

if (path.resolve(process.argv[1] || "") === fileURLToPath(import.meta.url)) await main();
