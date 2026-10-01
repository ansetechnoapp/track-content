#!/usr/bin/env node

import { createWriteStream } from "node:fs";
import { access, mkdir, rename, rm, statfs, writeFile } from "node:fs/promises";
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

export function parseArgs(argv) {
  const values = {};
  const allowed = new Set(["--action", "--project-id", "--draft-id", "--project-title", "--source-media-id", "--sensitivity", "--keep-ambiguous", "--merge-short-gaps"]);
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
  if (!new Set(["inspect", "preflight", "analyze"]).has(action)) throw new Error("Action speech attendue : inspect, preflight ou analyze.");
  const projectId = required(values, "--project-id");
  const draftId = required(values, "--draft-id");
  const projectTitle = required(values, "--project-title");
  if (projectId.length > 150 || projectId === "desktop-global") throw new Error("projectId Desktop invalide.");
  if (!/^[A-Za-z0-9._-]{1,120}$/.test(draftId)) throw new Error("draftId CapCut invalide.");
  if (projectTitle.length > 160) throw new Error("Le titre du projet dépasse 160 caractères.");
  const sourceMediaId = values["--source-media-id"] || "";
  if (sourceMediaId && !/^[A-Za-z0-9._:-]{1,180}$/.test(sourceMediaId)) throw new Error("sourceMediaId invalide.");
  const sensitivity = values["--sensitivity"] || "normal";
  if (!new Set(["prudent", "normal", "agressif"]).has(sensitivity)) throw new Error("La sensibilité doit être prudent, normal ou agressif.");
  const boolean = (key, fallback) => {
    if (values[key] === undefined) return fallback;
    if (values[key] === "true") return true;
    if (values[key] === "false") return false;
    throw new Error(`${key} doit valoir true ou false.`);
  };
  if (action !== "inspect" && !sourceMediaId) throw new Error("Le sourceMediaId d’une vidéo CapCut sélectionnée est obligatoire pour cette action.");
  return { action, projectId, draftId, projectTitle, sourceMediaId, sensitivity,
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
    const receipt = request.action === "analyze"
      ? await withResourceLease(SPEECH_ANALYSIS_RESOURCES, () => run(request), {
        onWaiting: (resources) => process.stderr.write(`En attente du bail speech · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads.\n`),
        onAcquired: (resources) => process.stderr.write(`Bail speech réservé · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads.\n`),
      })
      : await run(request);
    process.stdout.write(`${JSON.stringify(receipt)}\n`);
  } catch (error) {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  }
}

if (path.resolve(process.argv[1] || "") === fileURLToPath(import.meta.url)) await main();
