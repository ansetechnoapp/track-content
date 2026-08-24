#!/usr/bin/env node

import { existsSync } from "node:fs";
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { randomUUID } from "node:crypto";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { createReadStream } from "node:fs";
import { Readable, Writable } from "node:stream";
import ffmpegStatic from "ffmpeg-static";
import { normalizeSegments, restrictSegmentsToInaSpeech } from "./speech-detection.mjs";
import { buildNonSpeechSegments, subtractProtectedSegments } from "./speech-segment-operations.mjs";
import { buildOtioTimeline, buildTimelineDecisions, buildTimelineManifest, OTIO_TIMELINE_VERSION } from "./otio-timeline.mjs";

const PORT = Number.parseInt(process.env.TRACK_SPEECH_PORT || "8789", 10);
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const SPEECH_ANALYSIS_VERSION = "word-timecodes-v3";
const EXPORT_VERIFICATION_PASSES = 2;
const PROJECTS_ROOT = path.join(process.cwd(), "work", "speech-projects");
const ACTIVE_PROJECT_FILE = path.join(PROJECTS_ROOT, "active-project.json");
const PROJECT_ID_PATTERN = /^speech-[a-z0-9-]+$/;
const DEFAULT_PROJECT_ASSISTANTS = { mediaInfo: true, sceneDetection: true, subtitleSync: false, visualCheck: false, losslessCut: false };
const projectLocks = new Map();

function resolveFfmpegCommand() {
  const configured = process.env.FFMPEG_BIN;
  if (configured && existsSync(configured) && canRun(configured, ["-version"])) return configured;
  if (ffmpegStatic && existsSync(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg", ["-version"])) return "ffmpeg";
  throw new Error("FFmpeg est introuvable. Installez-le localement ou réinstallez les dépendances du projet.");
}

function canRun(command, args = ["--help"]) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true });
  return !result.error && (result.status === 0 || result.status === 1);
}

function resolveInaPython() {
  const configured = process.env.INA_SPEECH_PYTHON;
  const localCandidates = [
    path.join(process.cwd(), ".venv-ina-speech", "Scripts", "python.exe"),
    path.join(process.cwd(), ".venv-ina-speech", "bin", "python"),
  ];
  for (const candidate of [configured, ...localCandidates].filter(Boolean)) {
    if (existsSync(candidate) && canRunSuccessfully(candidate, ["-c", "import importlib.util,sys; names=('inaSpeechSegmenter','tensorflow','onnxruntime'); sys.exit(0 if all(importlib.util.find_spec(name) for name in names) else 1)"])) return candidate;
  }
  return null;
}

function resolveInaScript() {
  const script = path.join(process.cwd(), "tools", "ina-speech-segmenter.py");
  return existsSync(script) ? script : null;
}

function canRunSuccessfully(command, args = ["--help"]) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true });
  return !result.error && result.status === 0;
}

function resolveMediaInfoCommand() {
  const configured = process.env.MEDIAINFO_BIN;
  for (const candidate of [configured, "MediaInfo", "mediainfo"].filter(Boolean)) {
    if (canRunSuccessfully(candidate, ["--Version"])) return candidate;
  }
  return null;
}

function resolveSceneRunner() {
  const configured = process.env.PYSCENEDETECT_BIN;
  for (const candidate of [configured, "scenedetect"].filter(Boolean)) {
    if (canRunSuccessfully(candidate, ["--version"])) return { command: candidate, mode: "cli" };
  }
  const python = process.env.PYTHON_BIN || "python";
  if (canRunSuccessfully(python, ["-c", "import scenedetect"])) return { command: python, mode: "python" };
  return null;
}

function resolveFfsubsyncRunner() {
  const configured = process.env.FFSUBSYNC_BIN;
  for (const candidate of [configured, "ffsubsync"].filter(Boolean)) {
    if (canRunSuccessfully(candidate, ["--help"])) return { command: candidate, mode: "cli" };
  }
  const python = process.env.PYTHON_BIN || "python";
  if (canRunSuccessfully(python, ["-c", "import ffsubsync"])) return { command: python, mode: "python" };
  return null;
}

function resolveOpenCvPython() {
  const python = process.env.OPENCV_PYTHON || process.env.PYTHON_BIN || "python";
  return canRunSuccessfully(python, ["-c", "import cv2"]) ? python : null;
}

function optionalToolStatus() {
  return {
    mediaInfo: Boolean(resolveMediaInfoCommand()),
    sceneDetection: Boolean(resolveSceneRunner()),
    subtitleSync: Boolean(resolveFfsubsyncRunner()),
    visualCheck: Boolean(resolveOpenCvPython()),
  };
}

function resolveWhisperCommand() {
  const configured = process.env.WHISPER_CPP_BIN;
  if (configured && canRun(configured)) return configured;
  const localCandidates = [
    path.join(process.cwd(), "tools", "whisper", "Release", process.platform === "win32" ? "whisper-cli.exe" : "whisper-cli"),
    path.join(process.cwd(), "tools", "whisper", "whisper-cli"),
  ];
  for (const candidate of [...localCandidates, "whisper-cli", "whisper-cpp", "main"]) {
    if (canRun(candidate)) return candidate;
  }
  return null;
}

function resolveWhisperModel() {
  const configured = process.env.WHISPER_MODEL_PATH;
  if (configured) return configured;
  for (const candidate of [
    path.join(process.cwd(), "models", "ggml-base.bin"),
    path.join(process.cwd(), "models", "ggml-base.en.bin"),
    path.join(process.cwd(), "models", "ggml-small.bin"),
  ]) {
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

function resolveVadModel() {
  const configured = process.env.WHISPER_VAD_MODEL_PATH;
  if (configured && existsSync(configured)) return configured;
  for (const candidate of [
    path.join(process.cwd(), "models", "ggml-silero-v6.2.0.bin"),
    path.join(process.cwd(), "models", "ggml-silero-v6.2.0-ggml.bin"),
  ]) {
    if (existsSync(candidate)) return candidate;
  }
  return null;
}

function engineStatus() {
  const whisperCommand = resolveWhisperCommand();
  const whisperModel = resolveWhisperModel();
  const vadModel = resolveVadModel();
  const inaPython = resolveInaPython();
  const inaScript = resolveInaScript();
  const inaReady = Boolean(inaPython && inaScript);
  return { whisperCommand, whisperModel, vadModel, vadReady: Boolean(vadModel), inaPython, inaScript, inaReady, ready: Boolean(whisperCommand && whisperModel) };
}

function runCommand(command, args, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd, stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => { stdout = `${stdout}${chunk.toString()}`.slice(-12000); });
    child.stderr.on("data", (chunk) => { stderr = `${stderr}${chunk.toString()}`.slice(-12000); });
    child.on("error", reject);
    child.on("exit", (code) => code === 0 ? resolve({ stdout, stderr }) : reject(new Error(`${command} a échoué (${code ?? "code inconnu"}). ${stderr.trim()}`)));
  });
}

function toWebRequest(request) {
  const body = request.method === "GET" || request.method === "HEAD" ? undefined : Readable.toWeb(request);
  return new Request(`http://127.0.0.1:${PORT}${request.url || "/"}`, { method: request.method, headers: request.headers, body, duplex: "half" });
}

function addCorsHeaders(response, origin) {
  response.headers.set("Access-Control-Allow-Origin", origin || "*");
  response.headers.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
  response.headers.set("Access-Control-Allow-Headers", "Content-Type");
  response.headers.set("Access-Control-Expose-Headers", "Content-Disposition, Content-Length, X-Track-Content-Verification, X-Track-Content-Export");
  return response;
}

async function health() {
  const status = engineStatus();
  const configuredFfmpeg = process.env.FFMPEG_BIN;
  const ffmpegReady = Boolean(
    (configuredFfmpeg && existsSync(configuredFfmpeg) && canRun(configuredFfmpeg, ["-version"]))
    || (ffmpegStatic && existsSync(ffmpegStatic))
    || canRun("ffmpeg", ["-version"]),
  );
  const message = !status.ready
    ? "whisper.cpp et son modèle doivent être configurés."
    : status.inaReady
      ? status.vadReady
        ? "Le moteur local est prêt avec inaSpeechSegmenter, Silero VAD et Whisper."
        : "Le moteur local est prêt avec inaSpeechSegmenter et Whisper, mais le modèle Silero VAD manque encore."
      : status.vadReady
        ? "Le moteur local est prêt avec Whisper et Silero VAD ; inaSpeechSegmenter sera utilisé dès que son environnement CPU sera disponible."
        : "Le moteur local est prêt avec Whisper, mais Silero VAD et inaSpeechSegmenter sont à configurer.";
  return Response.json({ service: "speech-removal", ffmpeg: ffmpegReady, optionalTools: optionalToolStatus(), analysisVersion: SPEECH_ANALYSIS_VERSION, ...status, message });
}

function validateUploadedVideo(uploaded) {
  if (!(uploaded instanceof File)) throw new HttpError("Sélectionnez une vidéo locale.", 400);
  if (uploaded.size > MAX_INPUT_BYTES) throw new HttpError("La vidéo doit faire moins de 250 Mo.", 413);
  const hasVideoExtension = /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts)$/i.test(String(uploaded.name || ""));
  if (!uploaded.type.startsWith("video/") && !hasVideoExtension) throw new HttpError("Le fichier sélectionné n’est pas une vidéo.", 400);
}

function projectDirectory(projectId) {
  if (!PROJECT_ID_PATTERN.test(projectId)) throw new HttpError("Identifiant de projet invalide.", 400);
  return path.join(PROJECTS_ROOT, projectId);
}

async function ensureProjectStore() {
  await mkdir(PROJECTS_ROOT, { recursive: true });
}

async function readActiveProjectId() {
  try {
    const payload = JSON.parse(await readFile(ACTIVE_PROJECT_FILE, "utf8"));
    return Object.prototype.hasOwnProperty.call(payload, "projectId") ? payload.projectId : undefined;
  } catch (error) {
    if (error?.code === "ENOENT") return undefined;
    return undefined;
  }
}

async function writeActiveProjectId(projectId) {
  await ensureProjectStore();
  await writeFile(ACTIVE_PROJECT_FILE, JSON.stringify({ projectId, updatedAt: new Date().toISOString() }, null, 2), "utf8");
}

async function readProject(projectId) {
  const directory = projectDirectory(projectId);
  try {
    return JSON.parse(await readFile(path.join(directory, "project.json"), "utf8"));
  } catch (error) {
    if (error?.code === "ENOENT") throw new HttpError("Projet vidéo introuvable.", 404);
    throw error;
  }
}

async function writeProject(project) {
  const directory = projectDirectory(project.projectId);
  await writeFile(path.join(directory, "project.json"), JSON.stringify(project, null, 2), "utf8");
  return project;
}

async function withProjectLock(projectId, task) {
  const previous = projectLocks.get(projectId) || Promise.resolve();
  let release;
  const current = new Promise((resolve) => { release = resolve; });
  const queue = previous.then(() => current);
  projectLocks.set(projectId, queue);
  await previous;
  try {
    return await task();
  } finally {
    release();
    if (projectLocks.get(projectId) === queue) projectLocks.delete(projectId);
  }
}

async function updateProject(projectId, changes, { activate = false } = {}) {
  return withProjectLock(projectId, async () => {
    const project = await readProject(projectId);
    if (project.status === "reset" && changes.status !== "reset") {
      throw new HttpError("Ce projet a été réinitialisé. Importez une nouvelle vidéo pour continuer.", 409);
    }
    const allowedKeys = [
      "analysis", "editableSegments", "selectedSegmentIndex", "selectionRange", "reviewApproved",
      "sensitivity", "keepAmbiguous", "mergeShortGaps", "processingProfile", "assistants",
      "referenceSubtitle", "outputFile", "timelineFile", "decisionsFile", "status",
    ];
    for (const key of allowedKeys) {
      if (!Object.prototype.hasOwnProperty.call(changes, key)) continue;
      if (key === "referenceSubtitle" && changes[key] && project.referenceSubtitle?.file && !changes[key].file) {
        project[key] = { ...project.referenceSubtitle, ...changes[key] };
      } else {
        project[key] = changes[key];
      }
    }
    project.updatedAt = new Date().toISOString();
    const savedProject = await writeProject(project);
    if (activate && savedProject.status !== "reset") await writeActiveProjectId(savedProject.projectId);
    return savedProject;
  });
}

async function createVideoProject(formData) {
  const uploaded = formData.get("video");
  validateUploadedVideo(uploaded);
  await ensureProjectStore();
  const projectId = `speech-${Date.now().toString(36)}-${randomUUID().replaceAll("-", "").slice(0, 10)}`;
  const directory = projectDirectory(projectId);
  await mkdir(path.join(directory, "output"), { recursive: true });
  const extension = path.extname(String(uploaded.name || "")).toLowerCase();
  const allowedExtensions = new Set([".mp4", ".mov", ".m4v", ".avi", ".mkv", ".webm", ".mpeg", ".mpg", ".wmv", ".ts"]);
  const sourceFile = `source${allowedExtensions.has(extension) ? extension : ".mp4"}`;
  await writeFile(path.join(directory, sourceFile), Buffer.from(await uploaded.arrayBuffer()));
  const now = new Date().toISOString();
  const project = await writeProject({
    projectId,
    sourceFile,
    sourceName: String(uploaded.name || sourceFile),
    sourceType: String(uploaded.type || "video/mp4"),
    createdAt: now,
    updatedAt: now,
    status: "active",
    analysis: null,
    editableSegments: [],
    selectedSegmentIndex: null,
    selectionRange: null,
    reviewApproved: false,
    sensitivity: "normal",
    keepAmbiguous: false,
    mergeShortGaps: true,
    processingProfile: "rapide",
    assistants: { ...DEFAULT_PROJECT_ASSISTANTS },
    referenceSubtitle: null,
    outputFile: null,
    timelineFile: null,
    decisionsFile: null,
  });
  await writeActiveProjectId(project.projectId);
  return project;
}

async function findNewestProject({ excludeProjectId = null, createdAfter = null } = {}) {
  const entries = await readdir(PROJECTS_ROOT, { withFileTypes: true });
  const projects = [];
  for (const entry of entries) {
    if (!entry.isDirectory() || !PROJECT_ID_PATTERN.test(entry.name) || entry.name === excludeProjectId) continue;
    try {
      const project = await readProject(entry.name);
      if (project.status === "reset") continue;
      if (createdAfter !== null && Date.parse(project.createdAt || "") <= createdAfter) continue;
      projects.push(project);
    } catch {
      // Ignore incomplete project folders and keep the local workspace usable.
    }
  }
  projects.sort((a, b) => Date.parse(b.updatedAt || "") - Date.parse(a.updatedAt || ""));
  return projects[0] || null;
}

async function getLatestProject() {
  await ensureProjectStore();
  const activeProjectId = await readActiveProjectId();
  if (activeProjectId !== undefined) {
    if (!activeProjectId) return null;
    try {
      const activeProject = await readProject(activeProjectId);
      return activeProject.status === "reset" ? null : activeProject;
    } catch {
      return null;
    }
  }
  const latestProject = await findNewestProject();
  if (latestProject) await writeActiveProjectId(latestProject.projectId);
  return latestProject;
}

async function saveProjectState(request, projectId) {
  let payload;
  try {
    payload = await request.json();
  } catch {
    throw new HttpError("L’état du projet est invalide.", 400);
  }
  const project = await updateProject(projectId, payload && typeof payload === "object" ? payload : {}, { activate: true });
  return Response.json({ project });
}

async function resetProject(projectId) {
  const project = await readProject(projectId);
  const reset = await updateProject(projectId, {
    status: "reset",
    analysis: null,
    editableSegments: [],
    selectedSegmentIndex: null,
    selectionRange: null,
    reviewApproved: false,
    outputFile: null,
    timelineFile: null,
    decisionsFile: null,
  });
  const activeProjectId = await readActiveProjectId();
  if (activeProjectId === projectId || activeProjectId === undefined) {
    const createdAt = Date.parse(project.createdAt || "");
    const newerProject = await findNewestProject({ excludeProjectId: projectId, createdAfter: Number.isFinite(createdAt) ? createdAt : null });
    await writeActiveProjectId(newerProject?.projectId || null);
  }
  return Response.json({ project: reset });
}

async function saveProjectReference(request, projectId) {
  const formData = await request.formData();
  const uploaded = formData.get("referenceSubtitle");
  if (!(uploaded instanceof File) || uploaded.size === 0) throw new HttpError("Ajoutez un fichier SRT ou VTT.", 400);
  if (uploaded.size > 10 * 1024 * 1024) throw new HttpError("Le fichier de référence doit faire moins de 10 Mo.", 413);
  if (!/\.(srt|vtt)$/i.test(String(uploaded.name || ""))) throw new HttpError("Le fichier de référence doit être un SRT ou un VTT.", 400);
  const directory = projectDirectory(projectId);
  const extension = String(uploaded.name).toLowerCase().endsWith(".vtt") ? ".vtt" : ".srt";
  const referenceFile = `reference-subtitle${extension}`;
  await writeFile(path.join(directory, referenceFile), Buffer.from(await uploaded.arrayBuffer()));
  const project = await updateProject(projectId, {
    referenceSubtitle: { name: String(uploaded.name), size: uploaded.size, lastModified: uploaded.lastModified, type: String(uploaded.type || ""), file: referenceFile },
    status: "active",
  }, { activate: true });
  return Response.json({ project });
}

async function prepareInput(formData) {
  const projectId = String(formData.get("projectId") || "").trim();
  if (!projectId) return { ...(await saveUpload(formData)), projectId: null, project: null };
  const project = await readProject(projectId);
  if (project.status === "reset") throw new HttpError("Ce projet a été réinitialisé. Importez une nouvelle vidéo pour continuer.", 409);
  const inputPath = path.join(projectDirectory(projectId), project.sourceFile);
  if (!existsSync(inputPath)) throw new HttpError("La vidéo source du projet est introuvable.", 404);
  return { tempDir: await mkdtemp(path.join(os.tmpdir(), "track-content-speech-")), inputPath, projectId, project };
}

async function saveUpload(formData) {
  const uploaded = formData.get("video");
  validateUploadedVideo(uploaded);
  const tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-speech-"));
  const inputPath = path.join(tempDir, "source-video");
  await writeFile(inputPath, Buffer.from(await uploaded.arrayBuffer()));
  return { tempDir, inputPath };
}

async function saveReferenceSubtitle(formData, tempDir, project = null) {
  const uploaded = formData.get("referenceSubtitle");
  if (uploaded instanceof File && uploaded.size > 0) {
    if (uploaded.size > 10 * 1024 * 1024) throw new HttpError("Le fichier de sous-titres doit faire moins de 10 Mo.", 413);
    if (!/\.(srt|vtt)$/i.test(String(uploaded.name || ""))) throw new HttpError("Le fichier de référence doit être un SRT ou un VTT.", 400);
    const subtitlePath = path.join(tempDir, "reference-subtitle" + (String(uploaded.name).toLowerCase().endsWith(".vtt") ? ".vtt" : ".srt"));
    await writeFile(subtitlePath, Buffer.from(await uploaded.arrayBuffer()));
    return subtitlePath;
  }
  if (project?.referenceSubtitle?.file) {
    const storedPath = path.join(projectDirectory(project.projectId), project.referenceSubtitle.file);
    if (existsSync(storedPath)) {
      const subtitlePath = path.join(tempDir, `reference-subtitle${path.extname(storedPath)}`);
      await copyFile(storedPath, subtitlePath);
      return subtitlePath;
    }
  }
  return null;
}

function parseAssistantOptions(value) {
  let parsed = {};
  try { parsed = JSON.parse(String(value || "{}")); } catch { parsed = {}; }
  return {
    mediaInfo: Boolean(parsed?.mediaInfo),
    sceneDetection: Boolean(parsed?.sceneDetection),
    subtitleSync: Boolean(parsed?.subtitleSync),
    visualCheck: Boolean(parsed?.visualCheck),
    losslessCut: Boolean(parsed?.losslessCut),
  };
}

function assistantReport(key, name, status, detail) {
  return { key, name, status, detail };
}

async function runOptionalAssistants({ options, inputPath, subtitlePath, tempDir, media }) {
  const reports = [];
  let updatedMedia = media;
  let sceneBoundaries = [];
  let subtitleSegments = [];

  if (!options.mediaInfo) {
    reports.push(assistantReport("mediaInfo", "MediaInfo", "not-selected", "Contrôle désactivé pour garder l’analyse rapide."));
  } else {
    const command = resolveMediaInfoCommand();
    if (!command) reports.push(assistantReport("mediaInfo", "MediaInfo", "unavailable", "Commande introuvable ; l’inspection FFmpeg reste utilisée."));
    else {
      try {
        const result = await runCommand(command, ["--Output=JSON", inputPath], tempDir);
        const summary = parseMediaInfoSummary(JSON.parse(result.stdout));
        if (summary.duration > 0) updatedMedia = { ...updatedMedia, duration: summary.duration };
        reports.push(assistantReport("mediaInfo", "MediaInfo", "used", `${summary.width && summary.height ? `${summary.width}×${summary.height}` : "Format vidéo détecté"}${summary.videoCodec ? ` · ${summary.videoCodec}` : ""}${summary.audioCodec ? ` · audio ${summary.audioCodec}` : ""}.`));
      } catch (error) {
        reports.push(assistantReport("mediaInfo", "MediaInfo", "unavailable", `Lecture impossible ; FFmpeg reste utilisé (${shortError(error)}).`));
      }
    }
  }

  if (!options.sceneDetection) {
    reports.push(assistantReport("sceneDetection", "PySceneDetect", "not-selected", "Les raccords restent gérés par la détection de parole standard."));
  } else {
    const runner = resolveSceneRunner();
    if (!runner) reports.push(assistantReport("sceneDetection", "PySceneDetect", "unavailable", "PySceneDetect n’est pas détecté ; l’analyse continue sans ralentissement supplémentaire."));
    else {
      try {
        sceneBoundaries = await detectScenes(inputPath, tempDir, runner);
        reports.push(assistantReport("sceneDetection", "PySceneDetect", "used", `${sceneBoundaries.length} changement${sceneBoundaries.length > 1 ? "s" : ""} de plan utilisé${sceneBoundaries.length > 1 ? "s" : ""} pour sécuriser les raccords.`));
      } catch (error) {
        reports.push(assistantReport("sceneDetection", "PySceneDetect", "unavailable", `Détection impossible ; les limites Whisper sont conservées (${shortError(error)}).`));
      }
    }
  }

  if (!options.subtitleSync) {
    reports.push(assistantReport("subtitleSync", "FFsubsync", "not-selected", "Aucune vérification de sous-titres demandée."));
  } else if (!subtitlePath) {
    reports.push(assistantReport("subtitleSync", "FFsubsync", "unavailable", "Ajoutez un fichier SRT ou VTT pour activer cette vérification."));
  } else {
    const runner = resolveFfsubsyncRunner();
    if (!runner) reports.push(assistantReport("subtitleSync", "FFsubsync", "unavailable", "FFsubsync n’est pas détecté ; la transcription locale reste la référence."));
    else {
      try {
        const syncedPath = path.join(tempDir, "reference-subtitle-synced.srt");
        const args = runner.mode === "python"
          ? ["-m", "ffsubsync", inputPath, "-i", subtitlePath, "-o", syncedPath]
          : [inputPath, "-i", subtitlePath, "-o", syncedPath];
        await runCommand(runner.command, args, tempDir);
        subtitleSegments = parseSubtitleSegments(await readFile(syncedPath, "utf8"));
        reports.push(assistantReport("subtitleSync", "FFsubsync", "used", `${subtitleSegments.length} plage${subtitleSegments.length > 1 ? "s" : ""} synchronisée${subtitleSegments.length > 1 ? "s" : ""} pour contrôler les segments ambigus.`));
      } catch (error) {
        reports.push(assistantReport("subtitleSync", "FFsubsync", "unavailable", `Synchronisation impossible ; la transcription locale reste utilisée (${shortError(error)}).`));
      }
    }
  }

  if (!options.visualCheck) {
    reports.push(assistantReport("visualCheck", "OpenCV", "not-selected", "Contrôle visuel désactivé pour préserver la vitesse."));
  } else {
    const python = resolveOpenCvPython();
    if (!python) reports.push(assistantReport("visualCheck", "OpenCV", "unavailable", "Le module cv2 n’est pas détecté dans Python ; aucun contrôle visuel supplémentaire."));
    else {
      try {
        const result = await runOpenCvCheck(python, inputPath, tempDir);
        reports.push(assistantReport("visualCheck", "OpenCV", "used", `${result.sampled} images contrôlées${result.darkFrames ? ` · ${result.darkFrames} image${result.darkFrames > 1 ? "s" : ""} très sombre${result.darkFrames > 1 ? "s" : ""}` : ""}.`));
      } catch (error) {
        reports.push(assistantReport("visualCheck", "OpenCV", "unavailable", `Contrôle visuel impossible ; l’analyse continue (${shortError(error)}).`));
      }
    }
  }

  reports.push(options.losslessCut
    ? assistantReport("losslessCut", "LosslessCut", "manual", "Pré-découpe manuelle déclarée ; aucun réencodage automatique n’est ajouté.")
    : assistantReport("losslessCut", "LosslessCut", "not-selected", "Pré-découpe externe non demandée."));

  return { reports, media: updatedMedia, sceneBoundaries, subtitleSegments };
}

function parseMediaInfoSummary(payload) {
  const tracks = Array.isArray(payload?.media?.track) ? payload.media.track : [];
  const general = tracks.find((track) => track?.["@type"] === "General") || {};
  const video = tracks.find((track) => track?.["@type"] === "Video") || {};
  const audio = tracks.find((track) => track?.["@type"] === "Audio") || {};
  return {
    // MediaInfo's JSON output reports Duration in seconds (unlike some
    // MediaInfo API wrappers that expose milliseconds). Keeping the value in
    // seconds is required because the FFmpeg/Whisper timeline uses seconds.
    duration: Number(general.Duration || 0),
    width: Number(video.Width || 0),
    height: Number(video.Height || 0),
    videoCodec: video.CodecID || video.Format || "",
    audioCodec: audio.Format || "",
  };
}

async function detectScenes(inputPath, tempDir, runner) {
  if (runner.mode === "python") {
    const script = "import json,sys; from scenedetect import detect, ContentDetector; scenes=detect(sys.argv[1], ContentDetector(), show_progress=False); print(json.dumps([[float(a.get_seconds()), float(b.get_seconds())] for a,b in scenes]))";
    const result = await runCommand(runner.command, ["-c", script, inputPath], tempDir);
    return normalizeScenePairs(JSON.parse(result.stdout.trim().split(/\r?\n/).filter(Boolean).at(-1) || "[]"));
  }
  const outputDir = path.join(tempDir, "pyscenedetect");
  await mkdir(outputDir, { recursive: true });
  await runCommand(runner.command, ["-i", inputPath, "-o", outputDir, "detect-content", "list-scenes"], tempDir);
  const csvName = (await readdir(outputDir)).find((name) => name.toLowerCase().endsWith(".csv"));
  if (!csvName) throw new Error("aucune liste de scènes produite");
  const csv = await readFile(path.join(outputDir, csvName), "utf8");
  return normalizeScenePairs(csv.split(/\r?\n/).slice(1).map((line) => {
    const columns = line.split(",");
    return [Number(columns[3]), Number(columns[6])];
  }));
}

function normalizeScenePairs(pairs) {
  return (Array.isArray(pairs) ? pairs : []).map((pair) => ({ start: Number(pair?.[0]), end: Number(pair?.[1]) })).filter((pair) => Number.isFinite(pair.start) && Number.isFinite(pair.end) && pair.end > pair.start);
}

function parseSubtitleSegments(value) {
  const segments = [];
  const pattern = /(\d{1,2}:\d{2}(?::\d{2})?[,.]\d{3})\s*-->\s*(\d{1,2}:\d{2}(?::\d{2})?[,.]\d{3})/g;
  for (const match of String(value).matchAll(pattern)) {
    const start = subtitleTimestampToSeconds(match[1]);
    const end = subtitleTimestampToSeconds(match[2]);
    if (end > start) segments.push({ start, end });
  }
  return segments;
}

function subtitleTimestampToSeconds(value) {
  const parts = String(value).replace(",", ".").split(":").map(Number);
  if (parts.length === 2) return parts[0] * 60 + parts[1];
  return parts[0] * 3600 + parts[1] * 60 + parts[2];
}

async function runOpenCvCheck(python, inputPath, tempDir) {
  const script = "import cv2,json,sys; cap=cv2.VideoCapture(sys.argv[1]); total=int(cap.get(cv2.CAP_PROP_FRAME_COUNT) or 0); count=min(24,total); dark=0; sampled=0;\nfor i in range(count):\n pos=int(i*max(total-1,0)/max(count-1,1)); cap.set(cv2.CAP_PROP_POS_FRAMES,pos); ok,frame=cap.read();\n if ok:\n  sampled+=1; dark+=int(float(frame.mean())<12)\ncap.release(); print(json.dumps({'sampled':sampled,'darkFrames':dark}))";
  const result = await runCommand(python, ["-c", script, inputPath], tempDir);
  return JSON.parse(result.stdout.trim().split(/\r?\n/).filter(Boolean).at(-1) || "{}");
}

function snapSpeechSegmentsToScenes(segments, scenes) {
  const boundaries = scenes.flatMap((scene) => [scene.start, scene.end]);
  const snap = (value) => {
    const nearest = boundaries.reduce((best, boundary) => Math.abs(boundary - value) < Math.abs(best - value) ? boundary : best, value);
    return Math.abs(nearest - value) <= 0.4 ? nearest : value;
  };
  return segments.map((segment) => ({ ...segment, start: snap(segment.start), end: snap(segment.end) })).filter((segment) => segment.end > segment.start);
}

function alignSegmentsWithSubtitles(segments, subtitles) {
  return segments.filter((segment) => {
    if ((segment.confidence || 0) >= 0.75 && !segment.confidenceEstimated) return true;
    return subtitles.some((subtitle) => Math.min(segment.end, subtitle.end) - Math.max(segment.start, subtitle.start) >= 0.2);
  }).map((segment) => {
    const match = subtitles.find((subtitle) => Math.min(segment.end, subtitle.end) - Math.max(segment.start, subtitle.start) >= 0.2);
    return match ? { ...segment, start: Math.min(segment.start, match.start), end: Math.max(segment.end, match.end) } : segment;
  });
}

function shortError(error) {
  return error instanceof Error ? error.message.slice(0, 180) : "erreur inconnue";
}

async function inspectMedia(inputPath, command) {
  const result = spawnSync(command, ["-hide_banner", "-i", inputPath], { encoding: "utf8", windowsHide: true });
  const output = `${result.stdout || ""}\n${result.stderr || ""}`;
  const durationMatch = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  const duration = durationMatch ? Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3]) : 0;
  return { duration, hasAudio: /Audio:/i.test(output) };
}

async function analyzeSpeech(request) {
  let tempDir = null;
  try {
    const formData = await request.formData();
    const saved = await prepareInput(formData);
    tempDir = saved.tempDir;
    const command = resolveFfmpegCommand();
    const engine = engineStatus();
    if (!engine.ready) throw new HttpError("Le moteur local n’est pas configuré. Vérifiez whisper.cpp, les modèles GGML et l’environnement Python 3.13 de inaSpeechSegmenter avant de relancer le projet.", 503);
    let media = await inspectMedia(saved.inputPath, command);
    if (!media.hasAudio) throw new HttpError("Cette vidéo ne contient pas de piste audio exploitable.", 422);
    const assistantOptions = parseAssistantOptions(formData.get("assistants"));
    const referenceSubtitle = await saveReferenceSubtitle(formData, tempDir, saved.project);
    const assistants = await runOptionalAssistants({ options: assistantOptions, inputPath: saved.inputPath, subtitlePath: referenceSubtitle, tempDir, media });
    media = assistants.media;

    const sensitivity = String(formData.get("sensitivity") || "prudent");
    // This tool has one safety contract: it removes confirmed human speech
    // moments only. Do not allow a client flag to weaken that protection.
    const keepAmbiguous = String(formData.get("keepAmbiguous") || "true") === "true";
    const mergeShortGaps = String(formData.get("mergeShortGaps") || "true") === "true";
    let segments = await detectSpeechSegments({
      inputPath: saved.inputPath,
      tempDir,
      command,
      engine,
      media,
      sensitivity,
      keepAmbiguous,
      mergeShortGaps,
      suffix: "analysis",
    });
    if (assistants.sceneBoundaries.length) segments = snapSpeechSegmentsToScenes(segments, assistants.sceneBoundaries);
    if (assistants.subtitleSegments.length) segments = alignSegmentsWithSubtitles(segments, assistants.subtitleSegments);
    const warnings = [];
    warnings.push(engine.inaReady
      ? "Protection active : la musique, l’ambiance et les bruits ne sont retirés que lorsqu’une zone parole est classée par inaSpeechSegmenter puis confirmée par le VAD et la transcription."
      : "inaSpeechSegmenter n’est pas disponible : l’analyse continue avec Whisper + Silero VAD, puis utilisera automatiquement le filtre musique/parole après installation de .venv-ina-speech.");
    if (!engine.vadReady) warnings.push("Le modèle Silero VAD n’est pas configuré : les activités sonores non confirmées sont conservées par prudence et la précision des limites sera moins bonne.");
    if (!segments.length) warnings.push("Aucune parole confirmée : la vidéo sera conservée telle quelle.");
    if (segments.some((segment) => (segment.confidence || 0) < 0.65 || segment.confidenceEstimated)) warnings.push("Certains segments ont une confiance estimée ou modérée : vérifiez la timeline avant l’export.");
    const reports = [...assistants.reports, engine.inaReady
      ? assistantReport("inaSpeechSegmenter", "inaSpeechSegmenter", "used", "Classification parole/musique/bruit utilisée comme filtre avant la décision Whisper.")
      : assistantReport("inaSpeechSegmenter", "inaSpeechSegmenter", "unavailable", "Environnement Python 3.13 CPU indisponible ; le moteur existant reste utilisé sans ce filtre.")];
    const engineLabel = engine.inaReady ? "inaSpeechSegmenter (speech/music/noise) + " : "";
    const vadLabel = engine.vadReady ? "Silero VAD + " : "";
    const requestSignature = String(formData.get("requestSignature") || "").trim();
    const analysis = {
      analysisVersion: SPEECH_ANALYSIS_VERSION,
      ...(requestSignature ? { requestSignature } : {}),
      duration: media.duration,
      segments,
      warnings,
      assistants: reports,
      engine: `${engineLabel}whisper.cpp + ${vadLabel}FFmpeg`,
    };
    if (saved.projectId) {
      await updateProject(saved.projectId, {
        status: "active",
        analysis,
        editableSegments: segments.map((segment) => ({ ...segment, review: "remove" })),
        selectedSegmentIndex: null,
        selectionRange: null,
        reviewApproved: false,
        outputFile: null,
      });
    }
    return Response.json({ analysis });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

async function detectInaSegments({ inputPath, tempDir, command, engine, suffix }) {
  if (!engine.inaReady || !engine.inaPython || !engine.inaScript) {
    return null;
  }
  const outputPath = path.join(tempDir, `${suffix}-ina.json`);
  try {
    await runCommand(engine.inaPython, [engine.inaScript, "--input", inputPath, "--output", outputPath, "--ffmpeg", command, "--batch-size", "32"], tempDir);
    const payload = JSON.parse(await readFile(outputPath, "utf8"));
    return (Array.isArray(payload?.segments) ? payload.segments : []).map((segment) => ({
      label: String(segment?.label || ""),
      start: Number(segment?.start),
      end: Number(segment?.end),
    })).filter((segment) => Number.isFinite(segment.start) && Number.isFinite(segment.end) && segment.end > segment.start);
  } catch (error) {
    if (error instanceof HttpError) throw error;
    throw new HttpError(`inaSpeechSegmenter n’a pas pu analyser l’audio : ${shortError(error)}`, 503);
  }
}

async function detectSpeechSegments({ inputPath, tempDir, command, engine, media, sensitivity, keepAmbiguous, mergeShortGaps, suffix }) {
  if (!media.hasAudio) return [];
  const audioPath = path.join(tempDir, `${suffix}.wav`);
  await runCommand(command, ["-hide_banner", "-loglevel", "error", "-y", "-i", inputPath, "-vn", "-ac", "1", "-ar", "" + 16000, "-c:a", "pcm_s16le", audioPath], tempDir);
  const inaSegments = await detectInaSegments({ inputPath: audioPath, tempDir, command, engine, suffix });
  const outputPrefix = path.join(tempDir, `${suffix}-transcription`);
  const musicPresent = true;
  await runCommand(engine.whisperCommand, buildWhisperArgs({ engine, audioPath, outputPrefix, sensitivity, keepAmbiguous, musicPresent }), tempDir);
  const raw = JSON.parse(await readFile(`${outputPrefix}.json`, "utf8"));
  const confirmedSpeech = normalizeSegments(raw, media.duration, sensitivity, musicPresent, keepAmbiguous, mergeShortGaps, engine.vadReady);
  return inaSegments ? restrictSegmentsToInaSpeech(confirmedSpeech, inaSegments) : confirmedSpeech;
}

function buildWhisperArgs({ engine, audioPath, outputPrefix, sensitivity, keepAmbiguous, musicPresent }) {
  // Whisper is used as a speech confirmer, not as a generic sound detector.
  // Suppressing non-speech tokens and decoder fallback reduces music/ambience
  // hallucinations before the stricter post-filter runs.
  const args = ["-m", engine.whisperModel, "-f", audioPath, "-ojf", "-of", outputPrefix, "-l", "auto", "-t", String(Math.min(8, Math.max(1, os.cpus().length))), "-np", "-nf", "-sns", "-tp", "0.0", "-nth", musicPresent ? "0.45" : "0.60"];
  if (engine.vadReady && engine.vadModel) {
    const vad = getVadSettings(sensitivity, keepAmbiguous);
    args.push("--vad", "-vm", engine.vadModel, "-vt", String(vad.threshold), "-vspd", String(vad.minSpeechDurationMs), "-vsd", String(vad.minSilenceDurationMs), "-vmsd", String(vad.maxSpeechDurationS), "-vp", String(vad.speechPadMs), "-vo", "0.10");
  }
  return args;
}

function getVadSettings(sensitivity, keepAmbiguous) {
  const base = sensitivity === "agressif"
    ? { threshold: 0.42, minSpeechDurationMs: 180, minSilenceDurationMs: 250, maxSpeechDurationS: 30, speechPadMs: 180 }
    : sensitivity === "normal"
      ? { threshold: 0.50, minSpeechDurationMs: 250, minSilenceDurationMs: 350, maxSpeechDurationS: 30, speechPadMs: 140 }
      : { threshold: 0.60, minSpeechDurationMs: 350, minSilenceDurationMs: 450, maxSpeechDurationS: 30, speechPadMs: 180 };
  if (!keepAmbiguous) return base;
  return { ...base, threshold: Math.min(0.75, base.threshold + 0.05), minSpeechDurationMs: base.minSpeechDurationMs + 50 };
}

async function removeSpeech(request) {
  let tempDir = null;
  try {
    const formData = await request.formData();
    const saved = await prepareInput(formData);
    tempDir = saved.tempDir;
    const command = resolveFfmpegCommand();
    const engine = engineStatus();
    if (!engine.ready) throw new HttpError("Le moteur local n’est pas configuré. Relancez le projet avec whisper.cpp, les modèles et inaSpeechSegmenter avant l’export vérifié.", 503);
    const media = await inspectMedia(saved.inputPath, command);
    const mode = String(formData.get("mode") || "remove-speech");
    if (mode !== "remove-speech") throw new HttpError("Ce nettoyeur conserve uniquement les passages sans parole humaine.", 400);
    if (String(formData.get("analysisVersion") || "") !== SPEECH_ANALYSIS_VERSION) {
      throw new HttpError("Cette analyse est ancienne. Relancez l’analyse de la vidéo avant l’export afin d’utiliser les timecodes précis des paroles.", 409);
    }
    const sensitivity = String(formData.get("sensitivity") || "normal");
    const keepAmbiguous = String(formData.get("keepAmbiguous") || "false") === "true";
    const mergeShortGaps = String(formData.get("mergeShortGaps") || "true") === "true";
    const manualReview = String(formData.get("manualReview") || "false") === "true";
    const speechSegments = parseSegments(String(formData.get("segments") || "[]"), media.duration);
    const nonSpeechSegments = buildNonSpeechSegments(media.duration, speechSegments);
    if (!nonSpeechSegments.length) throw new HttpError("La vidéo ne contient aucun passage sans parole humaine assez long à conserver.", 422);
    let outputPath = path.join(tempDir, "result-pass-0.mp4");
    await renderNonSpeechVideo({ command, inputPath: saved.inputPath, outputPath, nonSpeechSegments, tempDir });
    let renderedMedia = await inspectMedia(outputPath, command);
    if (media.hasAudio && !renderedMedia.hasAudio) {
      throw new HttpError("FFmpeg a produit une vidéo sans audio alors que la source en contient une. L’export est annulé pour protéger le son des passages conservés.", 500);
    }
    let verificationPasses = 0;
    // Manual review can correct false positives. Protected intervals are
    // excluded from verification because keeping them is an explicit user
    // decision; all unprotected detected speech still goes through the safety
    // passes below.
    const protectedSegments = parseSegments(String(formData.get("protectedSegments") || "[]"), media.duration);
    for (let pass = 1; pass <= EXPORT_VERIFICATION_PASSES; pass += 1) {
      const detectedSpeech = await detectSpeechSegments({
        inputPath: outputPath,
        tempDir,
        command,
        engine,
        media: renderedMedia,
        sensitivity,
        keepAmbiguous,
        mergeShortGaps,
        suffix: `verify-${pass}`,
      });
      const remainingSpeech = subtractProtectedSegments(detectedSpeech, protectedSegments);
      if (!remainingSpeech.length) break;
      const correctiveSegments = buildNonSpeechSegments(renderedMedia.duration, remainingSpeech);
      if (!correctiveSegments.length) {
        throw new HttpError("La vérification finale détecte encore de la parole, mais aucun passage assez long ne peut être conservé automatiquement.", 422);
      }
      verificationPasses = pass;
      const nextOutputPath = path.join(tempDir, `result-pass-${pass}.mp4`);
      await renderNonSpeechVideo({ command, inputPath: outputPath, outputPath: nextOutputPath, nonSpeechSegments: correctiveSegments, tempDir });
      outputPath = nextOutputPath;
      renderedMedia = await inspectMedia(outputPath, command);
      if (pass === EXPORT_VERIFICATION_PASSES) {
        const finalDetectedSpeech = await detectSpeechSegments({
          inputPath: outputPath,
          tempDir,
          command,
          engine,
          media: renderedMedia,
          sensitivity,
          keepAmbiguous,
          mergeShortGaps,
          suffix: "verify-final",
        });
        const finalSpeech = subtractProtectedSegments(finalDetectedSpeech, protectedSegments);
        if (finalSpeech.length) {
          throw new HttpError("La vérification finale détecte encore de la parole. L’export est annulé plutôt que de livrer une vidéo qui parle encore.", 422);
        }
      }
    }
    const output = await readFile(outputPath);
    if (saved.projectId) {
      const outputDirectory = path.join(projectDirectory(saved.projectId), "output");
      await mkdir(outputDirectory, { recursive: true });
      await writeFile(path.join(outputDirectory, "video-sans-paroles.mp4"), output);
      await updateProject(saved.projectId, { status: "active", outputFile: "output/video-sans-paroles.mp4" });
    }
    const verificationLabel = manualReview
      ? verificationPasses ? `manual-review-corrected-${verificationPasses}` : "manual-review-clean"
      : verificationPasses ? `corrected-${verificationPasses}` : "clean";
    return new Response(new Uint8Array(output), { headers: { "Content-Type": "video/mp4", "Content-Length": String(output.byteLength), "Content-Disposition": 'attachment; filename="video-sans-paroles.mp4"', "X-Track-Content-Export": protectedSegments.length ? "non-speech-only-with-protected-intervals" : "non-speech-only", "X-Track-Content-Audio": renderedMedia.hasAudio ? "preserved-on-kept-intervals" : "source-has-no-audio", "X-Track-Content-Verification": verificationLabel, "Cache-Control": "no-store" } });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

async function exportKdenliveTimeline(request) {
  let tempDir = null;
  try {
    const formData = await request.formData();
    const projectId = String(formData.get("projectId") || "").trim();
    if (!projectId) throw new HttpError("Un projet local est nécessaire pour exporter une timeline Kdenlive.", 400);
    const saved = await prepareInput(formData);
    tempDir = saved.tempDir;
    const project = saved.project;
    if (!project) throw new HttpError("Le projet vidéo local est introuvable.", 404);
    const requestedAnalysisVersion = String(formData.get("analysisVersion") || "").trim();
    if (!project.analysis || requestedAnalysisVersion !== SPEECH_ANALYSIS_VERSION || project.analysis.analysisVersion !== requestedAnalysisVersion) {
      throw new HttpError("Cette analyse est ancienne ou absente. Relancez l’analyse avant l’export Kdenlive.", 409);
    }
    if (String(formData.get("manualReview") || "false") !== "true") {
      throw new HttpError("Validez la timeline manuellement avant de l’exporter vers Kdenlive.", 409);
    }

    const command = resolveFfmpegCommand();
    const media = await inspectMedia(saved.inputPath, command);
    const duration = media.duration || Number(project.analysis.duration) || 0;
    if (!duration) throw new HttpError("La durée de la vidéo source est introuvable.", 422);

    const editableValue = String(formData.get("editableSegments") || "");
    const editableSegments = editableValue
      ? parseEditableSegments(editableValue, duration)
      : parseEditableSegments(JSON.stringify(project.editableSegments || []), duration);
    const removalValue = String(formData.get("segments") || "");
    const removedSegments = removalValue
      ? parseSegments(removalValue, duration)
      : editableSegments.filter((segment) => segment.review !== "keep").map(({ start, end }) => ({ start, end }));
    const keptSegments = buildNonSpeechSegments(duration, removedSegments);

    const generatedAt = new Date().toISOString();
    const sourcePath = saved.inputPath;
    const sourceName = project.sourceName || path.basename(sourcePath);
    const timelineFile = "output/timeline.otio";
    const decisionsFile = "output/decisions.json";
    const manifestFile = "output/manifest.json";
    const timeline = buildOtioTimeline({
      projectId,
      sourcePath,
      sourceName,
      duration,
      hasAudio: media.hasAudio,
      keptSegments,
      removedSegments,
      editableSegments,
      analysisVersion: requestedAnalysisVersion,
      generatedAt,
    });
    const decisions = buildTimelineDecisions({
      projectId,
      sourcePath,
      sourceName,
      duration,
      hasAudio: media.hasAudio,
      keptSegments,
      removedSegments,
      editableSegments,
      analysis: project.analysis,
      generatedAt,
    });
    const manifest = buildTimelineManifest({
      projectId,
      sourcePath,
      sourceName,
      duration,
      hasAudio: media.hasAudio,
      analysisVersion: requestedAnalysisVersion,
      generatedAt,
      timelineFile,
      decisionsFile,
    });
    const outputDirectory = path.join(projectDirectory(projectId), "output");
    await mkdir(outputDirectory, { recursive: true });
    const timelineBuffer = Buffer.from(`${JSON.stringify(timeline, null, 2)}\n`, "utf8");
    await writeFile(path.join(projectDirectory(projectId), timelineFile), timelineBuffer);
    await writeFile(path.join(projectDirectory(projectId), decisionsFile), `${JSON.stringify(decisions, null, 2)}\n`, "utf8");
    await writeFile(path.join(projectDirectory(projectId), manifestFile), `${JSON.stringify({ ...manifest, manifest_file: manifestFile }, null, 2)}\n`, "utf8");
    await updateProject(projectId, { status: "active", timelineFile, decisionsFile });

    return new Response(new Uint8Array(timelineBuffer), {
      headers: {
        "Content-Type": "application/json; charset=utf-8",
        "Content-Length": String(timelineBuffer.byteLength),
        "Content-Disposition": `attachment; filename="timeline-kdenlive-${projectId}.otio"`,
        "X-Track-Content-Export": OTIO_TIMELINE_VERSION,
        "Cache-Control": "no-store",
      },
    });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

async function renderNonSpeechVideo({ command, inputPath, outputPath, nonSpeechSegments, tempDir }) {
  const media = await inspectMedia(inputPath, command);
  const filter = buildConcatFilter(nonSpeechSegments, media.hasAudio);
  const args = ["-hide_banner", "-loglevel", "error", "-y", "-i", inputPath, "-filter_complex", filter, "-map", "[outv]"];
  if (media.hasAudio) args.push("-map", "[outa]");
  args.push("-c:v", chooseVideoCodec(command), "-preset", "veryfast", "-crf", "23");
  if (media.hasAudio) args.push("-c:a", "aac", "-b:a", "128k");
  else args.push("-an");
  args.push("-pix_fmt", "yuv420p", "-movflags", "+faststart", outputPath);
  await runCommand(command, args, tempDir);
}

function chooseVideoCodec(command) {
  const result = spawnSync(command, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true });
  const encoders = `${result.stdout || ""}\n${result.stderr || ""}`;
  return /\blibx264\b/.test(encoders) ? "libx264" : "mpeg4";
}

function parseSegments(value, duration) {
  let parsed;
  try { parsed = JSON.parse(value); } catch { throw new HttpError("La timeline d’analyse est invalide.", 400); }
  return (Array.isArray(parsed) ? parsed : []).map((segment) => ({ start: Math.max(0, Number(segment.start) || 0), end: Math.min(duration, Number(segment.end) || 0) })).filter((segment) => segment.end > segment.start).sort((a, b) => a.start - b.start);
}

function buildConcatFilter(segments, hasAudio) {
  const parts = [];
  segments.forEach((segment, index) => {
    parts.push(`[0:v]trim=start=${segment.start}:end=${segment.end},setpts=PTS-STARTPTS[v${index}]`);
    if (hasAudio) parts.push(`[0:a]atrim=start=${segment.start}:end=${segment.end},asetpts=PTS-STARTPTS[a${index}]`);
  });
  const inputs = segments.flatMap((_, index) => hasAudio ? [`[v${index}]`, `[a${index}]`] : [`[v${index}]`]).join("");
  parts.push(`${inputs}concat=n=${segments.length}:v=1:a=${hasAudio ? 1 : 0}[outv]${hasAudio ? "[outa]" : ""}`);
  return parts.join(";");
}

function parseEditableSegments(value, duration) {
  let parsed;
  try { parsed = JSON.parse(value); } catch { throw new HttpError("Les décisions de la timeline sont invalides.", 400); }
  return (Array.isArray(parsed) ? parsed : [])
    .map((segment) => ({
      id: typeof segment?.id === "string" ? segment.id : null,
      start: Math.max(0, Math.min(duration, Number(segment?.start) || 0)),
      end: Math.min(duration, Math.max(0, Number(segment?.end) || 0)),
      text: typeof segment?.text === "string" ? segment.text.slice(0, 500) : "",
      confidence: Number.isFinite(Number(segment?.confidence)) ? Number(segment.confidence) : null,
      confidenceEstimated: Boolean(segment?.confidenceEstimated),
      reason: typeof segment?.reason === "string" ? segment.reason.slice(0, 300) : null,
      review: segment?.review === "keep" ? "keep" : "remove",
    }))
    .filter((segment) => segment.end > segment.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);
}

async function serveProjectFile(projectId, kind, request) {
  const project = await readProject(projectId);
  const directory = projectDirectory(projectId);
  const filename = kind === "source" ? project.sourceFile : "output/video-sans-paroles.mp4";
  const filePath = path.join(directory, filename);
  let stats;
  try {
    stats = await stat(filePath);
  } catch (error) {
    if (error?.code === "ENOENT") throw new HttpError(kind === "source" ? "La vidéo source du projet est introuvable." : "Aucune vidéo finale n’est disponible pour ce projet.", 404);
    throw error;
  }
  if (!stats.isFile()) throw new HttpError("Le fichier vidéo du projet est invalide.", 404);

  const rangeHeader = request.headers.get("range");
  const rangeMatch = rangeHeader?.match(/^bytes=(\d*)-(\d*)$/i);
  let start = 0;
  let end = stats.size - 1;
  let status = 200;
  if (rangeHeader) {
    if (!rangeMatch || (!rangeMatch[1] && !rangeMatch[2])) {
      return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${stats.size}`, "Accept-Ranges": "bytes" } });
    }
    if (rangeMatch[1]) {
      start = Number(rangeMatch[1]);
      end = rangeMatch[2] ? Number(rangeMatch[2]) : end;
    } else {
      const suffixLength = Number(rangeMatch[2]);
      start = Math.max(0, stats.size - suffixLength);
    }
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || start >= stats.size || end < start) {
      return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${stats.size}`, "Accept-Ranges": "bytes" } });
    }
    end = Math.min(end, stats.size - 1);
    status = 206;
  }

  const contentLength = end - start + 1;
  const headers = {
    "Content-Type": kind === "source" ? project.sourceType || "video/mp4" : "video/mp4",
    "Content-Length": String(contentLength),
    "Accept-Ranges": "bytes",
    "Cache-Control": "no-store",
    ...(status === 206 ? { "Content-Range": `bytes ${start}-${end}/${stats.size}` } : {}),
  };
  if (request.method === "HEAD") return new Response(null, { status, headers });
  return new Response(Readable.toWeb(createReadStream(filePath, { start, end })), { status, headers });
}

class HttpError extends Error {
  constructor(message, status) { super(message); this.status = status; }
}

const server = createServer(async (request, response) => {
  if (request.method === "OPTIONS") {
    response.writeHead(204, { "Access-Control-Allow-Origin": request.headers.origin || "*", "Access-Control-Allow-Methods": "GET, POST, OPTIONS", "Access-Control-Allow-Headers": "Content-Type" });
    response.end();
    return;
  }
  try {
    const webRequest = toWebRequest(request);
    const pathname = new URL(request.url || "/", `http://127.0.0.1:${PORT}`).pathname;
    const projectFileMatch = pathname.match(/^\/api\/speech\/projects\/([^/]+)\/(source|output)$/);
    const projectActionMatch = pathname.match(/^\/api\/speech\/projects\/([^/]+)\/(state|reset|reference)$/);
    let result;
    if (request.method === "GET" && pathname === "/health") result = await health();
    else if (request.method === "GET" && pathname === "/api/speech/projects/latest") result = Response.json({ project: await getLatestProject() });
    else if (request.method === "POST" && pathname === "/api/speech/projects") result = Response.json({ project: await createVideoProject(await webRequest.formData()) });
    else if ((request.method === "GET" || request.method === "HEAD") && projectFileMatch) result = await serveProjectFile(decodeURIComponent(projectFileMatch[1]), projectFileMatch[2], webRequest);
    else if (request.method === "POST" && projectActionMatch && projectActionMatch[2] === "state") result = await saveProjectState(webRequest, decodeURIComponent(projectActionMatch[1]));
    else if (request.method === "POST" && projectActionMatch && projectActionMatch[2] === "reset") result = await resetProject(decodeURIComponent(projectActionMatch[1]));
    else if (request.method === "POST" && projectActionMatch && projectActionMatch[2] === "reference") result = await saveProjectReference(webRequest, decodeURIComponent(projectActionMatch[1]));
    else if (request.method === "POST" && pathname === "/api/speech/analyze") result = await analyzeSpeech(webRequest);
    else if (request.method === "POST" && pathname === "/api/speech/timeline") result = await exportKdenliveTimeline(webRequest);
    else if (request.method === "POST" && pathname === "/api/speech/remove") result = await removeSpeech(webRequest);
    else result = Response.json({ error: "Route vidéo introuvable." }, { status: 404 });
    result = addCorsHeaders(result, request.headers.origin);
    response.statusCode = result.status;
    result.headers.forEach((value, key) => response.setHeader(key, value));
    if (!result.body) {
      response.end();
    } else {
      await result.body.pipeTo(Writable.toWeb(response));
    }
  } catch (error) {
    const status = error instanceof HttpError ? error.status : 500;
    const message = error instanceof Error ? error.message : "Le traitement local a échoué.";
    if (response.headersSent) {
      response.destroy();
      return;
    }
    response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Access-Control-Allow-Origin": request.headers.origin || "*" });
    response.end(JSON.stringify({ error: message.slice(0, 1600) }));
  }
});

server.listen(PORT, "127.0.0.1", () => {
  const status = engineStatus();
  console.log(`[speech-remove] moteur local prêt sur http://127.0.0.1:${PORT} · whisper.cpp ${status.ready ? "configuré" : "à configurer"}`);
});
