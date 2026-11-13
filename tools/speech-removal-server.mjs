#!/usr/bin/env node

import { existsSync } from "node:fs";
import { appendFile, copyFile, cp, mkdir, mkdtemp, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createHash, randomUUID, timingSafeEqual } from "node:crypto";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { createReadStream, createWriteStream } from "node:fs";
import { Readable, Writable } from "node:stream";
import { pipeline } from "node:stream/promises";
import ffmpegStatic from "ffmpeg-static";
import { runLocalCommand } from "./local-process.mjs";
import { applyLocalCors, isAllowedOrigin, localCorsHeaders } from "./local-security.mjs";
import { isClientResponseClosed } from "./http-response-lifecycle.mjs";
import { normalizeSegments, restrictSegmentsToInaSpeech } from "./speech-detection.mjs";
import { buildNonSpeechSegments } from "./speech-segment-operations.mjs";
import { detectVisibleHumanSegments, visualHumanStatus } from "./visual-human-detection.mjs";
import { buildCompactSrt, buildHandoffReadme, createZip } from "./handoff-export.mjs";
import { buildPremiereEdl, buildPremiereXml } from "./premiere-handoff-export.mjs";
import { buildOtioTimeline, buildTimelineDecisions, buildTimelineManifest, OTIO_TIMELINE_VERSION } from "./otio-timeline.mjs";
import { capcutProjectSummary, defaultCapcutRoots, discoverCapcutProjects, findCapcutMedia, mapSourceRangesToTimelines, matchSourceToCapcut, normalizePath } from "./capcut-project-service.mjs";
import { capcutMediaStream, capcutSourceEncodingChecked } from "./capcut-media-source.mjs";
import { inspectCapcutProject, resolveCapcutCutPreview, summarizeCapcutControlAudit } from "./capcut-control-service.mjs";
import { exportVectorizeToCapcutTrack, listCapcutDraftImages, readCapcutDraftImage } from "./capcut-track-export-service.mjs";
import { createVectorizeJob, createVectorizeSource, getVectorizeJob, getVectorizeJobFile, listVectorizeJobs } from "./vectorize-service.mjs";
import { cloneSpeechCapcutProject, createComparisonCapcutProject, createEmptyCapcutProject as createEmptyCapcutDraft, createSpeechCapcutProject, findLatestComparisonSource, importComparisonAudio, importComparisonIntroMotion, importComparisonSource } from "./capcut-comparison-service.mjs";
import { buildTtsToneFilter, edgeTtsProsodyArgs, resolveTtsSettings } from "./tts-controls.mjs";
import { detectTtsLanguage } from "./tts-language-detection.mjs";
import { TTS_DEFAULT_VOICE_KEY, TTS_FORBIDDEN_VOICE_KEYS, TTS_LANGUAGE_KEYS, TTS_LANGUAGE_PROFILES, TTS_VOICE_KEYS } from "./tts-voice-catalog.mjs";
import { VOICE_HUMS, VOICE_PACES, VOICE_SOURCES, polishVoiceFile } from "./voice-polish-core.mjs";
import { buildWordSrt, validateWordCues, wordTimingAudit } from "./word-subtitles.mjs";
import { countTtsWords } from "./tts-text-audit.mjs";
import { applyCapcutVoiceSync, preflightCapcutVoiceSync } from "./capcut-voice-sync-service.mjs";
import { applyCapcutCaptionConversion, preflightCapcutCaptionConversion } from "./capcut-caption-conversion-service.mjs";
import { createFrameAnimationSession, createFrameAnimationRender, getFrameAnimationRender, getFrameAnimationSession, hydrateFrameAnimationJobs, inspectFrameAnimationProject, insertFrameAnimationRender, readFrameAnimationFrame, readFrameAnimationOutput } from "./capcut-frame-animation-service.mjs";
import { acknowledgeVisualVariationWatcher, applyHorizontalMirror, configureVisualVariationWatcher, createVisualVariationRender, getVisualVariationRender, getVisualVariationWatcher, hydrateVisualVariationJobs, hydrateVisualVariationWatchers, inspectVisualVariationProject, readVisualVariationOutput } from "./capcut-visual-variation-service.mjs";
import { createCompilationJob, getCompilationJob, hydrateCompilationJobs } from "./capcut-compilation-service.mjs";
import {
  cancelCapcutExport,
  CapcutExportError,
  getCapcutExportFile,
  getCapcutCaptionHandoff,
  getCapcutReuseManifest,
  preflightCapcutReuse,
  getCapcutExportJob,
  getLatestCapcutExportJob,
  preflightCapcutExport,
  startCapcutExport,
} from "./capcut-export-service.mjs";
import {
  audacityAdapterFor,
  discoverAudacityProjects,
  preflightAudacityLink,
  probeAudacityCapabilities,
  readAudacityProjectWithGuard,
} from "./audacity-gateway.mjs";
import {
  approveAudacityRun,
  audacityPipelineSnapshot,
  audacityPipelineRoot,
  configureAudacityWatcher,
  getAudacityRun,
  hydrateAudacityPipeline,
  listAudacityRunFiles,
  pipelineEventBus,
  pipelineStatus,
  readAudacityRunFile,
  setAudacityWatcherEnabled,
  stopAudacityWatcherLoop,
} from "./audacity-pipeline-service.mjs";
import { applyAudacityRunToCapcut } from "./audacity-capcut-apply.mjs";
import { bindSpeechJobOwner, speechJobBelongsTo } from "./speech-job-ownership.mjs";

import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

initializeWorktreeRuntime();
const PORT = Number.parseInt(process.env.TRACK_SPEECH_PORT || "8789", 10);
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const MAX_VOICE_INPUT_BYTES = 100 * 1024 * 1024;
const MAX_TTS_CHARACTERS = 20000;
const MAX_REQUEST_BYTES = MAX_INPUT_BYTES + 16 * 1024 * 1024;
const VIDEO_FILE_EXTENSIONS = /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts|mts|m2ts)$/i;
const MAX_JSON_BYTES = 2 * 1024 * 1024;
const VECTORIZE_IMAGE_MAX_BYTES = 10 * 1024 * 1024;
const VECTORIZE_IMAGE_MAX_SIDE = 8_000;
const VECTORIZE_IMAGE_MAX_PIXELS = 24_000_000;
const VECTORIZE_IMAGE_LIMIT_MESSAGE = "Limites Vectorize : 10 Mio, 8 000 px par côté et 24 millions de pixels maximum.";
const MAX_PROJECT_JSON_BYTES = 8 * 1024 * 1024;
const ANALYSIS_SESSION_TTL_MS = 24 * 60 * 60 * 1000;
const TTS_JOB_TTL_MS = Number.parseInt(process.env.TRACK_TTS_TTL_MS || String(24 * 60 * 60 * 1000), 10);
const COMMAND_TIMEOUT_MS = Number.parseInt(process.env.TRACK_SPEECH_TIMEOUT_MS || String(15 * 60 * 1000), 10);
const TTS_COMMAND_TIMEOUT_MS = Number.parseInt(process.env.TRACK_TTS_TIMEOUT_MS || String(5 * 60 * 1000), 10);
const TTS_RESOURCE_WAIT_TIMEOUT_MS = Number.parseInt(process.env.TRACK_TTS_RESOURCE_WAIT_TIMEOUT_MS || "30000", 10);
const TTS_PROCESS_RESOURCES = Object.freeze({ profile: "speech-inference", memoryMiB: 256, cpuThreads: 1, locks: [] });
const TTS_API_VERSION = "word-sync-v3";
const SPEECH_ANALYSIS_VERSION = "word-timecodes-v6-visual-context-speech-only";
const SPEECH_WORK_ROOT = process.env.TRACK_SPEECH_WORK_ROOT?.trim()
  ? path.resolve(process.env.TRACK_SPEECH_WORK_ROOT)
  : process.env.TRACK_CONTENT_DESKTOP_DATA_DIR?.trim()
    ? path.join(path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR), "speech")
    : path.join(process.cwd(), "work");
const PROJECTS_ROOT = path.join(SPEECH_WORK_ROOT, "speech-projects");
const VOICE_POLISH_ROOT = path.join(SPEECH_WORK_ROOT, "voice-polish");
const TTS_ROOT = path.join(SPEECH_WORK_ROOT, "tts");
const CAPCUT_CONTROL_ROOT = path.join(SPEECH_WORK_ROOT, "capcut-control");
const CAPCUT_COMPARISON_LOG_FILE = path.join(CAPCUT_CONTROL_ROOT, "comparison-creation.log");
const CAPCUT_SPEECH_STATE_ROOT = path.join(CAPCUT_CONTROL_ROOT, "speech-state");
const CAPCUT_ANALYSIS_SESSION_ROOT = path.join(CAPCUT_CONTROL_ROOT, "analysis-sessions");
const CAPCUT_CONTROL_HISTORY_FILE = path.join(CAPCUT_CONTROL_ROOT, "history.json");
const ACTIVE_PROJECT_FILE = path.join(PROJECTS_ROOT, "active-project.json");

async function logComparisonEvent(event) {
  const line = `${JSON.stringify({ at: new Date().toISOString(), ...event })}\n`;
  try {
    await mkdir(CAPCUT_CONTROL_ROOT, { recursive: true });
    await appendFile(CAPCUT_COMPARISON_LOG_FILE, line, "utf8");
  } catch (error) {
    console.error("[speech-remove] journal CapCut inaccessible", error);
  }
}
const PROJECT_ID_PATTERN = /^speech-[a-z0-9-]+$/;
const ANALYSIS_SESSION_ID_PATTERN = /^analysis-[a-f0-9-]{36}$/;
const VOICE_JOB_ID_PATTERN = /^voice-[a-f0-9-]{36}$/;
const TTS_JOB_ID_PATTERN = /^tts-[a-f0-9-]{36}$/;
const DEFAULT_PROJECT_ASSISTANTS = { mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false };
const CAPCUT_SPEECH_STATE_KEYS = new Set([
  "analysis", "editableSegments", "reviewApproved", "reviewFingerprint", "sourceMediaId", "sensitivity", "keepAmbiguous", "mergeShortGaps", "processingProfile", "assistants", "referenceSubtitle", "capcutLastPreflight", "capcutLastRun", "capcutLastRestore", "stateRevision", "originDraftId", "originProjectPath", "automationMode",
]);
const EXPORT_FORMATS = new Set(["zip", "kdenlive-otio", "portable-otio", "otioz", "premiere-xml", "edl", "preview-mp4", "subtitles-srt", "decisions-json", "manifest-json"]);
const SENSITIVITIES = new Set(["prudent", "normal", "agressif"]);
const PROJECT_STATE_KEYS = new Set([
  "analysis", "editableSegments", "reviewApproved", "sensitivity", "keepAmbiguous", "mergeShortGaps", "processingProfile", "assistants",
  "referenceSubtitle", "timelineFile", "decisionsFile", "handoffFile", "status", "projectName", "capcutPath", "capcutLastPreflight", "capcutLastRun", "capcutLastRestore", "stateRevision",
]);
const projectLocks = new Map();
const capcutControlLocks = new Map();
const activeProjectJobs = new Set();
const projectSizeCache = new Map();
const analysisSessionCreationLocks = new Map();
let healthCache = { expiresAt: 0, status: 503, body: "" };
let activeProjectPointerWrite = Promise.resolve();
let capcutControlHistoryWrite = Promise.resolve();
let ttsRunnerCache;

// --- Contrat d'entrée image Vectorize (fonction pure, sans décodage/rendu)
function inspectVectorizeImageBytes(bytes, mimeType) {
  const invalid = (status, error) => ({ ok: false, status, error });
  const supported = new Set(["image/png", "image/jpeg", "image/webp"]);
  if (!Buffer.isBuffer(bytes) || bytes.length === 0) {
    return invalid(400, "Le fichier source n’est pas une image lisible.");
  }
  if (bytes.length > VECTORIZE_IMAGE_MAX_BYTES) {
    return invalid(413, `L’image dépasse la taille maximale de 10 Mio. ${VECTORIZE_IMAGE_LIMIT_MESSAGE}`);
  }
  if (!supported.has(mimeType)) {
    return invalid(415, "Format d’image non pris en charge : PNG, JPEG ou WebP attendu.");
  }

  let width = 0;
  let height = 0;
  let detectedMime = "";
  if (bytes.length >= 24 && bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))) {
    detectedMime = "image/png";
    if (bytes.readUInt32BE(8) === 13 && bytes.toString("ascii", 12, 16) === "IHDR") {
      width = bytes.readUInt32BE(16);
      height = bytes.readUInt32BE(20);
    }
  } else if (bytes.length >= 4 && bytes[0] === 0xff && bytes[1] === 0xd8) {
    detectedMime = "image/jpeg";
    const startOfFrame = new Set([0xc0, 0xc1, 0xc2, 0xc3, 0xc5, 0xc6, 0xc7, 0xc9, 0xca, 0xcb, 0xcd, 0xce, 0xcf]);
    let offset = 2;
    while (offset < bytes.length) {
      if (bytes[offset] !== 0xff) break;
      while (bytes[offset] === 0xff) offset += 1;
      const marker = bytes[offset++];
      if (marker === 0xda || marker === 0xd9) break;
      if (marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) continue;
      if (offset + 2 > bytes.length) break;
      const segmentLength = bytes.readUInt16BE(offset);
      if (segmentLength < 2 || offset + segmentLength > bytes.length) break;
      if (startOfFrame.has(marker) && segmentLength >= 7) {
        height = bytes.readUInt16BE(offset + 3);
        width = bytes.readUInt16BE(offset + 5);
        break;
      }
      offset += segmentLength;
    }
  } else if (bytes.length >= 30 && bytes.toString("ascii", 0, 4) === "RIFF" && bytes.toString("ascii", 8, 12) === "WEBP") {
    detectedMime = "image/webp";
    const riffEnd = Math.min(bytes.length, bytes.readUInt32LE(4) + 8);
    let offset = 12;
    while (offset + 8 <= riffEnd) {
      const chunkName = bytes.toString("ascii", offset, offset + 4);
      const chunkSize = bytes.readUInt32LE(offset + 4);
      const dataOffset = offset + 8;
      if (dataOffset + chunkSize > riffEnd) break;
      if (chunkName === "VP8X" && chunkSize >= 10) {
        width = 1 + bytes[dataOffset + 4] + (bytes[dataOffset + 5] << 8) + (bytes[dataOffset + 6] << 16);
        height = 1 + bytes[dataOffset + 7] + (bytes[dataOffset + 8] << 8) + (bytes[dataOffset + 9] << 16);
      } else if (chunkName === "VP8 " && chunkSize >= 10
        && bytes[dataOffset + 3] === 0x9d && bytes[dataOffset + 4] === 0x01 && bytes[dataOffset + 5] === 0x2a) {
        width = bytes.readUInt16LE(dataOffset + 6) & 0x3fff;
        height = bytes.readUInt16LE(dataOffset + 8) & 0x3fff;
      } else if (chunkName === "VP8L" && chunkSize >= 5 && bytes[dataOffset] === 0x2f) {
        const packed = bytes.readUInt32LE(dataOffset + 1);
        width = (packed & 0x3fff) + 1;
        height = ((packed >>> 14) & 0x3fff) + 1;
      }
      if (width > 0 && height > 0) break;
      offset = dataOffset + chunkSize + (chunkSize & 1);
    }
  }

  if (!detectedMime) return invalid(400, "Le contenu de l’image est invalide ou son format ne peut pas être reconnu.");
  if (detectedMime !== mimeType) return invalid(400, "Le type MIME annoncé ne correspond pas au contenu réel de l’image.");
  if (!Number.isInteger(width) || !Number.isInteger(height) || width < 1 || height < 1) {
    return invalid(400, "Les dimensions de l’image ne peuvent pas être lues dans son en-tête.");
  }
  if (width > VECTORIZE_IMAGE_MAX_SIDE || height > VECTORIZE_IMAGE_MAX_SIDE
    || width * height > VECTORIZE_IMAGE_MAX_PIXELS) {
    return invalid(413, `Image trop grande (${width} × ${height} px). ${VECTORIZE_IMAGE_LIMIT_MESSAGE}`);
  }
  return { ok: true, width, height, bytes: bytes.length, mimeType };
}
// --- Fin du contrat d'entrée image Vectorize

function resolveFfmpegCommand() {
  const configured = process.env.FFMPEG_BIN;
  if (configured && existsSync(configured) && canRun(configured, ["-version"])) return configured;
  if (ffmpegStatic && existsSync(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg", ["-version"])) return "ffmpeg";
  throw new Error("FFmpeg est introuvable. Installez-le localement ou réinstallez les dépendances du projet.");
}

function canRun(command, args = ["--help"]) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true, timeout: 5000 });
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

function resolveTtsPython() {
  if (ttsRunnerCache !== undefined) return ttsRunnerCache;
  const configured = process.env.TTS_PYTHON;
  const localCandidates = [
    path.join(process.cwd(), ".venv-tts", "Scripts", "python.exe"),
    path.join(process.cwd(), ".venv-tts", "bin", "python"),
  ];
  for (const candidate of [configured, ...localCandidates].filter(Boolean)) {
    if (existsSync(candidate) && canRunTts(candidate, ["-m", "edge_tts", "--version"])) {
      ttsRunnerCache = { command: candidate, prefix: [] };
      return ttsRunnerCache;
    }
  }
  if (canRunTts("python", ["-m", "edge_tts", "--version"])) {
    ttsRunnerCache = { command: "python", prefix: [] };
    return ttsRunnerCache;
  }
  if (canRunTts("py", ["-3", "-m", "edge_tts", "--version"])) {
    ttsRunnerCache = { command: "py", prefix: ["-3"] };
    return ttsRunnerCache;
  }
  ttsRunnerCache = null;
  return ttsRunnerCache;
}

function resolveInaScript() {
  const script = path.join(process.cwd(), "tools", "ina-speech-segmenter.py");
  return existsSync(script) ? script : null;
}

function canRunSuccessfully(command, args = ["--help"]) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true, timeout: 5000 });
  return !result.error && result.status === 0;
}

function canRunTts(command, args) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true, timeout: 30000 });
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

function resolveCapcutRunner() {
  const configured = process.env.CAPCUT_PYTHON;
  const localCandidates = [
    path.join(process.cwd(), ".venv-video-tools", "Scripts", "python.exe"),
    path.join(process.cwd(), ".venv-video-tools", "bin", "python"),
  ];
  for (const candidate of [configured, ...localCandidates].filter(Boolean)) {
    if (existsSync(candidate) && canRunSuccessfully(candidate, ["-c", "import sys; print(sys.version)"])) return { command: candidate, prefix: [] };
  }
  if (canRunSuccessfully("python", ["-c", "import sys; print(sys.version)"])) return { command: "python", prefix: [] };
  if (canRunSuccessfully("py", ["-3", "-c", "import sys; print(sys.version)"])) return { command: "py", prefix: ["-3"] };
  return null;
}

function resolveCapcutScript() {
  const script = path.join(process.cwd(), "tools", "capcut_split.py");
  return existsSync(script) ? script : null;
}

function optionalToolStatus() {
  return {
    mediaInfo: Boolean(resolveMediaInfoCommand()),
    sceneDetection: Boolean(resolveSceneRunner()),
    visualHuman: visualHumanStatus().ready,
    subtitleSync: Boolean(resolveFfsubsyncRunner()),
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

async function runCommand(command, args, cwd, options = {}) {
  const result = await runLocalCommand(command, args, {
    cwd,
    timeoutMs: options.timeoutMs || COMMAND_TIMEOUT_MS,
    signal: options.signal,
    maxStdoutBytes: 100000,
    maxStderrBytes: 20000,
    resources: options.resources || { profile: "render", memoryMiB: 6144, cpuThreads: 2, locks: ["heavy-render", "capcut-write"] },
    waitTimeoutMs: options.waitTimeoutMs,
  });
  if (result.code !== 0) {
    const error = new Error(`${command} a échoué (${result.code ?? "code inconnu"}). ${result.stderr.trim()}`);
    error.stdout = result.stdout;
    error.stderr = result.stderr;
    error.code = result.code;
    throw error;
  }
  return result;
}

function toWebRequest(request) {
  const body = request.method === "GET" || request.method === "HEAD" ? undefined : Readable.toWeb(request);
  return new Request(`http://127.0.0.1:${PORT}${request.url || "/"}`, { method: request.method, headers: request.headers, body, duplex: "half" });
}

function addCorsHeaders(response, origin) {
  return applyLocalCors(response, { get: (name) => name === "origin" ? origin : null }, "GET, POST, OPTIONS", "Content-Disposition, Content-Length, X-Track-Content-Verification, X-Track-Content-Export");
}

function legacySpeechMigrationResponse() {
  return Response.json({
    error: "Les espaces speech autonomes ont été supprimés. Utilisez la bibliothèque CapCut réelle.",
    code: "CAPCUT_MIGRATION_REQUIRED",
  }, { status: 410 });
}

function capcutExportMigrationResponse() {
  return Response.json({
    error: "L’export MP4 CapCut a été retiré. Utilisez le rapport de réutilisation, le manifeste JSON ou le SRT.",
    code: "CAPCUT_REUSE_REQUIRED",
  }, { status: 410 });
}

// ——— Passerelle Audacity + pipeline audio —————————————————————————————————

async function audacityHealth() {
  try {
    const status = await probeAudacityCapabilities();
    return Response.json({ ready: true, service: "audacity", ...status });
  } catch (error) {
    return Response.json({ ready: false, service: "audacity", error: error instanceof Error ? error.message : "Audacity indisponible." }, { status: 200 });
  }
}

async function audacityProjects() {
  const extraRoots = [process.env.AUDACITY_EXTRA_PROJECTS_DIR || ""].filter(Boolean);
  const projects = await discoverAudacityProjects(extraRoots);
  return Response.json({ projects });
}

async function audacityProjectInfo(projectId, requestUrl) {
  const projectPath = requestUrl.searchParams.get("projectPath") || "";
  const adapterVersion = requestUrl.searchParams.get("appVersion") || "3.7.x";
  const expectedFingerprint = requestUrl.searchParams.get("fingerprint") || "";
  if (!projectPath) throw new HttpError("Un chemin de projet .aup3 est requis.", 400);
  const info = await readAudacityProjectWithGuard({ projectPath, expectedFingerprint, adapterVersion });
  return Response.json({ project: info });
}

async function audacityLinkPreflight(request) {
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("Requête de préflight invalide.", 400); }
  const projectPath = String(payload?.projectPath || "").trim();
  const title = String(payload?.title || "").trim();
  if (!projectPath || !title) throw new HttpError("Le chemin .aup3 et le titre Studio exact sont requis.", 400);
  const preflight = await preflightAudacityLink({ projectPath, expectedTitle: title, expectedFingerprint: String(payload?.fingerprint || ""), adapterVersion: String(payload?.appVersion || "3.7.x") });
  return Response.json(preflight);
}

async function audacityExport(request) {
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("Requête d'export invalide.", 400); }
  const projectPath = String(payload?.projectPath || "").trim();
  const takeId = String(payload?.takeId || "manual").replace(/[^a-zA-Z0-9-]/g, "").slice(0, 60) || "manual";
  const format = payload?.format === "flac" ? "flac" : "wav";
  if (!projectPath) throw new HttpError("Un chemin de projet .aup3 est requis.", 400);
  const adapter = audacityAdapterFor(String(payload?.appVersion || "3.7.x"));
  const outputDirectory = path.join(audacityPipelineRoot(), String(payload?.projectId || "manuel").replace(/[^a-zA-Z0-9-]/g, ""), takeId, "exports");
  await mkdir(outputDirectory, { recursive: true });
  const outputPath = path.join(outputDirectory, `selection-${Date.now()}.${format}`);
  const result = await adapter.exportSelection({ projectPath, outputPath, trackName: String(payload?.trackName || ""), format });
  return Response.json({ export: result });
}

async function audacityWatcherCreate(request) {
  assertNativePipelineAuthorization(request);
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("Requête de surveillance invalide.", 400); }
  const watcher = await configureAudacityWatcher({
    projectId: String(payload?.projectId || ""),
    projectPath: String(payload?.projectPath || ""),
    title: String(payload?.title || ""),
    fingerprint: String(payload?.fingerprint || ""),
    appVersion: String(payload?.appVersion || "3.7.x"),
    selectedTrackId: String(payload?.selectedTrackId || ""),
    selectedTrackName: String(payload?.selectedTrackName || ""),
    watcherEnabled: payload?.watcherEnabled === undefined ? true : Boolean(payload.watcherEnabled),
    snapshot: payload?.snapshot || null,
  });
  return Response.json({ watcher }, { status: 201 });
}

async function audacityWatcherState(request, projectId) {
  assertNativePipelineAuthorization(request);
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("Requête de surveillance invalide.", 400); }
  if (typeof payload?.enabled !== "boolean") throw new HttpError("Le champ enabled doit être booléen.", 400);
  const watcher = await setAudacityWatcherEnabled(decodeURIComponent(projectId), payload.enabled);
  return Response.json({ watcher });
}

function assertNativePipelineAuthorization(request) {
  if (process.env.TRACK_AUDACITY_PIPELINE_SERVICE !== "1") return;
  const expected = String(process.env.TRACK_AUDACITY_PIPELINE_TOKEN || "");
  const authorization = typeof request.headers?.get === "function"
    ? request.headers.get("authorization")
    : request.headers?.authorization;
  const supplied = String(authorization || "").replace(/^Bearer\s+/i, "");
  const expectedBytes = Buffer.from(expected);
  const suppliedBytes = Buffer.from(supplied);
  if (!expected || expectedBytes.length !== suppliedBytes.length || !timingSafeEqual(expectedBytes, suppliedBytes)) {
    throw new HttpError("Jeton local du service Audacity invalide.", 403);
  }
}

async function nativeAudacityServiceStatus(request) {
  assertNativePipelineAuthorization(request);
  await hydrateAudacityPipeline({ startWatcher: false });
  return Response.json({ format: "track-content-audacity-service-status-v1", schemaVersion: 1, ...await audacityPipelineSnapshot() });
}

async function nativeAudacityServiceStop(request) {
  assertNativePipelineAuthorization(request);
  const snapshot = await audacityPipelineSnapshot();
  if (snapshot.activeRunIds.length) throw new HttpError(`Le service ne peut pas s’arrêter pendant un traitement audio (${snapshot.activeRunIds.join(", ")}).`, 409);
  if (snapshot.watchers.some((watcher) => watcher.watcherEnabled)) throw new HttpError("Désactive toutes les surveillances Audacity avant d’arrêter le service.", 409);
  const result = Response.json({ format: "track-content-audacity-service-stop-v1", schemaVersion: 1, stopping: true });
  setTimeout(() => {
    stopAudacityWatcherLoop();
    server.close(() => process.exit(0));
    server.closeIdleConnections?.();
  }, 100);
  return result;
}

async function audioPipelineStatus(request) {
  assertNativePipelineAuthorization(request);
  await hydrateAudacityPipeline({ startWatcher: false });
  const projectId = requestUrl(request).searchParams.get("projectId") || "";
  return Response.json({ ...pipelineStatus(projectId), worktreeId: process.env.TRACK_WORKTREE_ID || null });
}

async function audioPipelineEvents(request) {
  assertNativePipelineAuthorization(request);
  const projectId = requestUrl(request).searchParams.get("projectId") || "";
  const encoder = new TextEncoder();
  const bus = pipelineEventBus();
  const stream = new ReadableStream({
    start(controller) {
      const send = (event) => {
        try { controller.enqueue(encoder.encode(`data: ${JSON.stringify(event)}\n\n`)); } catch { /* flux fermé */ }
      };
      send({ type: "connected", projectId, at: new Date().toISOString() });
      const listener = (event) => {
        if (projectId && event.projectId !== projectId) return;
        send(event);
      };
      bus.on("event", listener);
      const closeTimer = setTimeout(() => {
        bus.off("event", listener);
        try { controller.close(); } catch { /* déjà fermé */ }
      }, 10 * 60 * 1000);
      closeTimer.unref?.();
    },
  });
  return new Response(stream, { headers: { "Content-Type": "text/event-stream", "Cache-Control": "no-store", Connection: "keep-alive" } });
}

function requestUrl(request) {
  return new URL(request.url || "http://127.0.0.1/", "http://127.0.0.1");
}

async function audioPipelineApprove(request, runId) {
  assertNativePipelineAuthorization(request);
  let payload;
  try { payload = await request.json(); } catch { payload = {}; }
  const run = await approveAudacityRun(decodeURIComponent(runId), {
    variantProfile: payload?.variantProfile ? String(payload.variantProfile) : null,
    audioApproved: Boolean(payload?.audioApproved),
    transcriptionApproved: Boolean(payload?.transcriptionApproved),
  });
  return Response.json({ run });
}

async function audioPipelineCapcutApply(request, runId) {
  assertNativePipelineAuthorization(request);
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("Requête d'écriture CapCut invalide.", 400); }
  const result = await applyAudacityRunToCapcut({
    runId: decodeURIComponent(runId),
    projectId: String(payload?.projectId || ""),
    title: String(payload?.title || ""),
    draftId: String(payload?.draftId || ""),
    variantProfile: String(payload?.variantProfile || ""),
  });
  return Response.json({ result });
}

async function audioPipelineRunFile(runId, kind, request) {
  assertNativePipelineAuthorization(request);
  const resolved = readAudacityRunFile(decodeURIComponent(runId), decodeURIComponent(kind));
  if (!resolved) throw new HttpError("Fichier du run introuvable.", 404);
  const stats = await stat(resolved.file);
  const download = new URL(request.url || "http://127.0.0.1/", "http://127.0.0.1").searchParams.get("download") === "1";
  const headers = {
    "Content-Type": resolved.mime,
    "Content-Length": String(stats.size),
    "Cache-Control": "no-store",
    "Content-Disposition": `${download ? "attachment" : "inline"}; filename="${encodeURIComponent(resolved.name)}"`,
  };
  if (request.method === "HEAD") return new Response(null, { status: 200, headers });
  return new Response(Readable.toWeb(createReadStream(resolved.file)), { status: 200, headers });
}

async function audioPipelineRunFiles(runId, request) {
  assertNativePipelineAuthorization(request);
  const files = await listAudacityRunFiles(decodeURIComponent(runId));
  if (!files) throw new HttpError("Le run audio est introuvable.", 404);
  return Response.json({ files });
}

async function audioPipelineRun(runId, request) {
  assertNativePipelineAuthorization(request);
  const run = await getAudacityRun(decodeURIComponent(runId));
  if (!run) throw new HttpError("Le run audio est introuvable.", 404);
  return Response.json({ run });
}

function liveness() {
  return Response.json({
    service: "speech-removal",
    worktreeId: process.env.TRACK_WORKTREE_ID || null,
    processReady: true,
    capabilities: ["capcut.project-inventory.v1"],
  }, { headers: { "Cache-Control": "no-store" } });
}

async function health() {
  if (Date.now() < healthCache.expiresAt) return new Response(healthCache.body, { status: healthCache.status, headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" } });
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
  const responseStatus = status.ready && ffmpegReady ? 200 : 503;
  const body = JSON.stringify({ service: "speech-removal", worktreeId: process.env.TRACK_WORKTREE_ID || null, ffmpeg: ffmpegReady, optionalTools: optionalToolStatus(), analysisVersion: SPEECH_ANALYSIS_VERSION, ...status, message });
  healthCache = { expiresAt: Date.now() + 5000, status: responseStatus, body };
  return new Response(body, { status: responseStatus, headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "no-store" } });
}

function validateUploadedVideo(uploaded) {
  if (!(uploaded instanceof File)) throw new HttpError("Sélectionnez une vidéo locale.", 400);
  if (uploaded.size > MAX_INPUT_BYTES) throw new HttpError("La vidéo doit faire moins de 250 Mo.", 413);
  const hasVideoExtension = /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts)$/i.test(String(uploaded.name || ""));
  if (!uploaded.type.startsWith("video/") && !hasVideoExtension) throw new HttpError("Le fichier sélectionné n’est pas une vidéo.", 400);
}

function validateUploadedAudio(uploaded) {
  if (!(uploaded instanceof File)) throw new HttpError("Sélectionnez un fichier audio.", 400);
  if (uploaded.size === 0) throw new HttpError("Le fichier audio est vide.", 400);
  if (uploaded.size > MAX_VOICE_INPUT_BYTES) throw new HttpError("La voix doit faire moins de 100 Mo.", 413);
  const hasAudioExtension = /\.(wav|mp3|m4a|mp4|flac|ogg|opus|aac|webm)$/i.test(String(uploaded.name || ""));
  if (!String(uploaded.type || "").startsWith("audio/") && !hasAudioExtension) throw new HttpError("Le fichier sélectionné n’est pas un audio reconnu.", 400);
}

function voiceJobDirectory(jobId) {
  if (!VOICE_JOB_ID_PATTERN.test(jobId)) throw new HttpError("Identifiant de traitement vocal invalide.", 400);
  return path.join(VOICE_POLISH_ROOT, jobId);
}

function ttsJobDirectory(jobId) {
  if (!TTS_JOB_ID_PATTERN.test(jobId)) throw new HttpError("Identifiant de génération vocale invalide.", 400);
  return path.join(TTS_ROOT, jobId);
}

function requireSpeechOwner(request) {
  const owner = String(request.headers.get("x-track-owner") || "").trim();
  if (!owner) throw new HttpError("Utilisateur requis pour accéder aux résultats vocaux.", 401);
  return owner;
}

async function requireOwnedSpeechJob(directory, owner) {
  if (!await speechJobBelongsTo(directory, owner)) {
    throw new HttpError("Résultat vocal introuvable.", 404);
  }
}

function ttsLanguage(value) {
  const key = String(value || "auto");
  if (key !== "auto" && !TTS_LANGUAGE_KEYS.has(key)) throw new HttpError("Langue invalide : choisissez une langue proposée.", 400);
  return key;
}

function ttsVoice(value, language, text) {
  const voiceKey = String(value || TTS_DEFAULT_VOICE_KEY);
  if (!TTS_VOICE_KEYS.has(voiceKey)) throw new HttpError("Voix invalide : choisissez une voix proposée.", 400);
  const requestedLanguage = ttsLanguage(language);
  const detection = requestedLanguage === "auto" ? detectTtsLanguage(text) : { language: requestedLanguage, confidence: "manual" };
  if (["denise", "ariane", "charline"].includes(voiceKey) && detection.language !== "fr") throw new HttpError(`La voix ${voiceKey} est disponible uniquement pour le français. Choisissez Français (France) ou Détection automatique.`, 400);
  const profile = TTS_LANGUAGE_PROFILES[detection.language] || TTS_LANGUAGE_PROFILES.fr;
  const selectedVoice = profile.voices[voiceKey];
  if (!selectedVoice) throw new HttpError("Cette voix n’est pas disponible pour la langue choisie.", 400);
  return {
    key: voiceKey,
    ...selectedVoice,
    language: profile.key,
    languageLabel: profile.label,
    languageConfidence: detection.confidence,
    languageSource: requestedLanguage === "auto" ? "auto" : "manual",
  };
}

function ttsSettings(value) {
  try {
    return resolveTtsSettings(value);
  } catch (error) {
    throw new HttpError(error instanceof Error ? error.message : "Réglages de voix invalides.", 400);
  }
}

function buildTtsTextAudit(text) {
  const normalized = String(text || "");
  return {
    characterCount: [...normalized].length,
    wordCount: countTtsWords(normalized),
    paragraphCount: normalized.split(/\n+/u).filter((paragraph) => paragraph.trim()).length,
    textHash: createHash("sha256").update(normalized, "utf8").digest("hex"),
  };
}

async function buildTtsAudioAudit(filePath) {
  const stats = await stat(filePath);
  if (!stats.isFile() || stats.size <= 0) throw new Error("Le moteur vocal a produit un fichier audio vide.");
  const media = await inspectMedia(filePath, resolveFfmpegCommand());
  if (!media.hasAudio || !media.duration) throw new Error("Le moteur vocal a produit un audio illisible ou sans durée.");
  return {
    byteCount: stats.size,
    durationSeconds: Number(media.duration.toFixed(3)),
  };
}

async function readWordCueMetadata(filePath, durationSeconds, expectedWordCount = 0) {
  let parsed;
  try {
    parsed = JSON.parse(await readFile(filePath, "utf8"));
  } catch {
    throw new Error("Le moteur vocal n’a pas produit les métadonnées mot par mot.");
  }
  const cues = validateWordCues(parsed, Math.round(Number(durationSeconds) * 1_000_000));
  if (!cues.length) throw new Error("Le moteur vocal n’a fourni aucun timecode mot par mot.");
  if (expectedWordCount > 0 && cues.length !== expectedWordCount) throw new Error(`Le moteur vocal a fourni ${cues.length} mots horodatés au lieu des ${expectedWordCount} mots du texte.`);
  return { cues, audit: wordTimingAudit(cues, durationSeconds), textAudit: parsed?.textAudit || null };
}

async function readStoredTtsWordCount(ttsJobId, sourceCuePath) {
  let metadata = null;
  try { metadata = JSON.parse(await readFile(sourceCuePath, "utf8")); } catch { /* fallback below for legacy jobs */ }
  const persistedCount = Number(metadata?.textAudit?.wordCount);
  if (Number.isSafeInteger(persistedCount) && persistedCount > 0) return persistedCount;
  try {
    const sourceText = await readFile(path.join(ttsJobDirectory(ttsJobId), "narration.txt"), "utf8");
    const legacyCount = buildTtsTextAudit(sourceText).wordCount;
    if (legacyCount > 0) return legacyCount;
  } catch { /* generated jobs now remove the raw text after the response */ }
  throw new Error("L’audit du texte source est introuvable pour cette narration. Regénère la voix complète avant le nettoyage.");
}

function voiceSource(value) {
  const source = String(value || "generated");
  if (!VOICE_SOURCES.has(source)) throw new HttpError("Profil vocal invalide : generated ou recorded.", 400);
  return source;
}

function voicePace(value) {
  const pace = String(value || "normal");
  if (!VOICE_PACES.has(pace)) throw new HttpError("Cadence invalide : normal, calm ou fast.", 400);
  return pace;
}

function voiceHum(value, source) {
  const hum = String(value || (source === "recorded" ? "auto" : "off"));
  if (!VOICE_HUMS.has(hum)) throw new HttpError("Réglage de ronflette invalide : auto, 50, 60 ou off.", 400);
  return hum;
}

async function polishVoice(request) {
  const owner = requireSpeechOwner(request);
  const formData = await request.formData();
  const uploaded = formData.get("audio");
  validateUploadedAudio(uploaded);
  const source = voiceSource(formData.get("source"));
  const pace = voicePace(formData.get("pace"));
  const hum = voiceHum(formData.get("hum"), source);
  const declip = String(formData.get("declip") || "false") === "true";
  const ttsJobId = String(formData.get("ttsJobId") || "").trim();
  const jobId = `voice-${randomUUID()}`;
  const jobDirectory = voiceJobDirectory(jobId);
  const inputTempDirectory = await mkdtemp(path.join(os.tmpdir(), "track-content-voice-upload-"));
  const inputPath = path.join(inputTempDirectory, "source" + (path.extname(String(uploaded.name || "")) || ".audio"));
  const outputPath = path.join(jobDirectory, "voice-propre.wav");
  const reportPath = path.join(jobDirectory, "report.json");
  const subtitlePath = path.join(jobDirectory, "narration-mot-par-mot.srt");
  const wordCuePath = path.join(jobDirectory, "word-cues.json");

  try {
    await mkdir(jobDirectory, { recursive: true });
    await bindSpeechJobOwner(jobDirectory, owner);
    await pipeline(Readable.fromWeb(uploaded.stream()), createWriteStream(inputPath));
    const report = await polishVoiceFile({ inputPath, outputPath, source, pace, hum, declip, force: true });
    const publicReport = { ...report, input: String(uploaded.name || "audio"), output: "voice-propre.wav", ffmpeg: "FFmpeg local" };
    await writeFile(reportPath, `${JSON.stringify(publicReport, null, 2)}\n`, "utf8");
    let sync = null;
    let syncSkipped = null;
    if (source === "generated" && pace === "normal" && TTS_JOB_ID_PATTERN.test(ttsJobId)) {
      const sourceDirectory = ttsJobDirectory(ttsJobId);
      const sourceAudioPath = path.join(sourceDirectory, "narration.mp3");
      const sourceCuePath = path.join(sourceDirectory, "word-cues.json");
      if (!await speechJobBelongsTo(sourceDirectory, owner) || !existsSync(sourceAudioPath) || !existsSync(sourceCuePath)) {
        syncSkipped = { reason: "source introuvable", message: "La narration source est absente ou inaccessible pour ce compte ; les timecodes mot par mot n’ont pas pu être conservés." };
      } else {
        const [uploadedHash, generatedHash] = await Promise.all([hashFile(inputPath), hashFile(sourceAudioPath)]);
        if (uploadedHash !== generatedHash) {
          syncSkipped = { reason: "audio d’une autre narration", message: "Le fichier envoyé ne correspond pas à la narration générée référencée ; les timecodes mot par mot n’ont pas été appliqués." };
        } else {
          const outputDuration = (await buildTtsAudioAudit(outputPath)).durationSeconds;
          const sourceDuration = (await buildTtsAudioAudit(sourceAudioPath)).durationSeconds;
          const durationDeltaSeconds = Math.abs(outputDuration - sourceDuration);
          if (durationDeltaSeconds > 0.05) throw new Error("Le nettoyage a modifié la durée de la narration de plus de 50 ms ; les timecodes mot par mot ne peuvent pas être conservés.");
          const expectedWordCount = await readStoredTtsWordCount(ttsJobId, sourceCuePath);
          const sourceTiming = await readWordCueMetadata(sourceCuePath, outputDuration, expectedWordCount);
          const cues = sourceTiming.cues;
          await writeFile(wordCuePath, `${JSON.stringify({ cues }, null, 2)}\n`, "utf8");
          await writeFile(subtitlePath, `${buildWordSrt(cues)}\n`, "utf8");
          sync = { ttsJobId, cues, audit: wordTimingAudit(cues, outputDuration), durationDeltaSeconds: Number(durationDeltaSeconds.toFixed(3)), audioDurationSeconds: outputDuration };
        }
      }
    } else if (source === "generated" && TTS_JOB_ID_PATTERN.test(ttsJobId) && pace !== "normal") {
      syncSkipped = { reason: "cadence modifiée", message: "La cadence a été modifiée pendant le nettoyage ; les timecodes mot par mot ne peuvent pas rester exacts." };
    } else if (source === "generated" && !TTS_JOB_ID_PATTERN.test(ttsJobId)) {
      syncSkipped = { reason: "narration d’origine inconnue", message: "Cette version a été nettoyée sans référence à sa narration générée ; les timecodes mot par mot ne sont pas disponibles." };
    }
    return Response.json({
      jobId,
      audioUrl: `/api/speech/voice-polish/${jobId}/audio`,
      reportUrl: `/api/speech/voice-polish/${jobId}/report`,
      report: publicReport,
      ...(sync ? { subtitleUrl: `/api/speech/voice-polish/${jobId}/subtitles`, subtitleDownloadName: "narration-mot-par-mot.srt", wordCues: sync.cues, wordTimingAudit: sync.audit, sync } : { syncSkipped }),
    });
  } catch (error) {
    await rm(jobDirectory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  } finally {
    await rm(inputTempDirectory, { recursive: true, force: true }).catch(() => undefined);
  }
}

function voicePolishHealth() {
  try {
    const command = resolveFfmpegCommand();
    return Response.json({ ready: true, service: "voice-polish", engine: "FFmpeg local", command: path.basename(command) });
  } catch (error) {
    return Response.json({ ready: false, service: "voice-polish", error: error instanceof Error ? error.message : "FFmpeg indisponible." }, { status: 503 });
  }
}

function ttsHealth() {
  const runner = resolveTtsPython();
  return Response.json({
    ready: Boolean(runner),
    service: "tts",
    engine: "edge-tts",
    apiVersion: TTS_API_VERSION,
    supportsFullTextAudit: true,
    supportsWordTiming: true,
    supportsAuditionPartialTiming: true,
    supportsEngineIdentity: true,
    languages: Object.values(TTS_LANGUAGE_PROFILES).map((profile) => ({
      key: profile.key,
      label: profile.label,
      locale: profile.locale,
      voices: Object.entries(profile.voices)
        .filter(([key]) => !TTS_FORBIDDEN_VOICE_KEYS.has(key))
        .map(([key, voice]) => ({ key, label: voice.label })),
    })),
    testedOn: "2026-09-13",
    ...(runner ? {} : { error: "Le moteur de synthèse vocale est indisponible." }),
  }, { status: runner ? 200 : 503 });
}

async function generateTts(request) {
  const owner = requireSpeechOwner(request);
  let payload;
  try {
    payload = await request.json();
  } catch {
    throw new HttpError("Le texte de narration est invalide.", 400);
  }
  const rawText = typeof payload?.text === "string" ? payload.text : "";
  const text = rawText.replace(/\r\n/g, "\n").trim();
  const textAudit = buildTtsTextAudit(text);
  const characterCount = textAudit.characterCount;
  if (!text) throw new HttpError("Collez un texte avant de générer la voix.", 400);
  if (characterCount > MAX_TTS_CHARACTERS) throw new HttpError(`Le texte doit faire moins de ${MAX_TTS_CHARACTERS.toLocaleString("fr-FR")} caractères.`, 413);
  const voice = ttsVoice(payload?.voice, payload?.language, text);
  const settings = ttsSettings(payload?.settings);
  const auditionOnly = payload?.purpose === "voice-audition";
  const runner = resolveTtsPython();
  if (!runner) throw new HttpError("Le moteur de synthèse vocale est indisponible. Vérifiez l’environnement TTS local.", 503);

  const jobId = `tts-${randomUUID()}`;
  const jobDirectory = ttsJobDirectory(jobId);
  const textPath = path.join(jobDirectory, "narration.txt");
  const rawOutputPath = path.join(jobDirectory, "narration-source.mp3");
  const outputPath = path.join(jobDirectory, "narration.mp3");
  const wordCuePath = path.join(jobDirectory, "word-cues.json");
  const subtitlePath = path.join(jobDirectory, "narration-mot-par-mot.srt");
  try {
    await mkdir(jobDirectory, { recursive: true });
    await bindSpeechJobOwner(jobDirectory, owner);
    await writeFile(textPath, text, "utf8");
    const wordSyncScript = path.join(process.cwd(), "tools", "edge-tts-word-sync.py");
    if (!existsSync(wordSyncScript)) throw new Error("Le module local de synchronisation mot par mot est introuvable.");
    await runCommand(runner.command, [
      ...runner.prefix,
      wordSyncScript,
      "--file", textPath,
      "--voice", voice.id,
      ...edgeTtsProsodyArgs(settings),
      "--write-media", rawOutputPath,
      "--write-metadata", wordCuePath,
    ], process.cwd(), {
      timeoutMs: TTS_COMMAND_TIMEOUT_MS,
      waitTimeoutMs: TTS_RESOURCE_WAIT_TIMEOUT_MS,
      resources: TTS_PROCESS_RESOURCES,
    });
    const toneFilter = buildTtsToneFilter(settings);
    if (toneFilter) {
      await runCommand(resolveFfmpegCommand(), [
        "-hide_banner", "-loglevel", "error", "-y",
        "-i", rawOutputPath,
        "-vn",
        "-af", toneFilter,
        "-c:a", "libmp3lame", "-q:a", "2",
        outputPath,
      ], process.cwd(), {
        timeoutMs: TTS_COMMAND_TIMEOUT_MS,
        waitTimeoutMs: TTS_RESOURCE_WAIT_TIMEOUT_MS,
        resources: TTS_PROCESS_RESOURCES,
      });
    } else {
      await rename(rawOutputPath, outputPath);
    }
    const audioAudit = await buildTtsAudioAudit(outputPath);
    const wordTiming = await readWordCueMetadata(wordCuePath, audioAudit.durationSeconds, auditionOnly ? 0 : textAudit.wordCount);
    // Keep only the counters/hash needed by the generated-voice cleanup path;
    // the raw narration text is removed in finally for privacy and retention.
    await writeFile(wordCuePath, `${JSON.stringify({ cues: wordTiming.cues, textAudit }, null, 2)}\n`, "utf8");
    await writeFile(subtitlePath, `${buildWordSrt(wordTiming.cues)}\n`, "utf8");
    return Response.json({
      jobId,
      engine: "edge-tts",
      audioUrl: `/api/speech/tts/${jobId}/audio`,
      downloadName: `narration-${voice.language}-${voice.key}.mp3`,
      voice: voice.key,
      voiceLabel: voice.label,
      language: voice.language,
      languageLabel: voice.languageLabel,
      languageConfidence: voice.languageConfidence,
      languageSource: voice.languageSource,
      characterCount,
      textAudit,
      audioAudit,
      wordCues: wordTiming.cues,
      wordTimingAudit: wordTiming.audit,
      wordTimingPolicy: auditionOnly ? "audition-only-partial-allowed" : "strict",
      subtitleUrl: `/api/speech/tts/${jobId}/subtitles`,
      subtitleDownloadName: `narration-${voice.language}-${voice.key}-mot-par-mot.srt`,
      settings,
    });
  } catch (error) {
    await rm(jobDirectory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  } finally {
    await rm(textPath, { force: true }).catch(() => undefined);
    await rm(rawOutputPath, { force: true }).catch(() => undefined);
  }
}

function projectDirectory(projectId) {
  if (!PROJECT_ID_PATTERN.test(projectId)) throw new HttpError("Identifiant de projet invalide.", 400);
  return path.join(PROJECTS_ROOT, projectId);
}

async function ensureProjectStore() {
  await mkdir(PROJECTS_ROOT, { recursive: true });
}

async function ensureCapcutSpeechStateStore() {
  await mkdir(CAPCUT_SPEECH_STATE_ROOT, { recursive: true });
}

async function ensureCapcutAnalysisSessionStore() {
  await mkdir(CAPCUT_ANALYSIS_SESSION_ROOT, { recursive: true });
}

function analysisSessionDirectory(sessionId) {
  if (!ANALYSIS_SESSION_ID_PATTERN.test(String(sessionId || ""))) throw new HttpError("Session d’analyse invalide.", 400);
  return path.join(CAPCUT_ANALYSIS_SESSION_ROOT, String(sessionId));
}

function analysisSessionMetadataPath(sessionId) {
  return path.join(analysisSessionDirectory(sessionId), "session.json");
}

async function readAnalysisSession(sessionId) {
  const directory = analysisSessionDirectory(sessionId);
  let parsed;
  try {
    parsed = JSON.parse(await readFile(path.join(directory, "session.json"), "utf8"));
  } catch (error) {
    if (error?.code === "ENOENT") throw new HttpError("La session d’analyse est introuvable ou expirée.", 404);
    if (error instanceof SyntaxError) throw new HttpError("La session d’analyse est corrompue.", 409);
    throw error;
  }
  const createdAt = Date.parse(String(parsed?.createdAt || ""));
  if (!createdAt || Date.now() - createdAt > ANALYSIS_SESSION_TTL_MS) {
    await rm(directory, { recursive: true, force: true }).catch(() => undefined);
    throw new HttpError("La session d’analyse a expiré. Importez à nouveau la vidéo.", 410);
  }
  return { ...parsed, sessionId, directory, sourcePath: path.join(directory, "source-video") };
}

async function writeAnalysisSession(session) {
  const directory = analysisSessionDirectory(session.sessionId);
  await mkdir(directory, { recursive: true });
  const target = analysisSessionMetadataPath(session.sessionId);
  const temporary = `${target}.${randomUUID()}.tmp`;
  const payload = JSON.stringify({ ...session, directory: undefined, sourcePath: undefined }, null, 2);
  if (Buffer.byteLength(payload, "utf8") > MAX_PROJECT_JSON_BYTES) throw new HttpError("La session d’analyse dépasse la taille maximale autorisée.", 413);
  try {
    await writeFile(temporary, `${payload}\n`, "utf8");
    await rename(temporary, target);
  } finally {
    await rm(temporary, { force: true }).catch(() => undefined);
  }
  return session;
}

async function cleanupAnalysisSessions() {
  await ensureCapcutAnalysisSessionStore();
  let entries = [];
  try { entries = await readdir(CAPCUT_ANALYSIS_SESSION_ROOT, { withFileTypes: true }); } catch { return; }
  for (const entry of entries) {
    if (!entry.isDirectory() || !ANALYSIS_SESSION_ID_PATTERN.test(entry.name)) continue;
    try { await readAnalysisSession(entry.name); } catch (error) {
      if (error instanceof HttpError && [404, 410].includes(error.status)) continue;
    }
  }
}

// Les narrations générées ne sont plus modifiées après la réponse : le temps de
// création du dossier reste donc une datation fiable pour purger work/tts.
// Passé le TTL, « Nettoyer cette version » perdra la sync mot par mot (le
// serveur l’explique alors explicitement via syncSkipped « source introuvable »).
async function cleanupTtsJobs() {
  await mkdir(TTS_ROOT, { recursive: true });
  let entries = [];
  try { entries = await readdir(TTS_ROOT, { withFileTypes: true }); } catch { return; }
  const now = Date.now();
  for (const entry of entries) {
    if (!entry.isDirectory() || !TTS_JOB_ID_PATTERN.test(entry.name)) continue;
    const directory = path.join(TTS_ROOT, entry.name);
    try {
      const stats = await stat(directory);
      const createdAtMs = Number(stats.birthtimeMs) || Number(stats.mtimeMs) || 0;
      if (createdAtMs && now - createdAtMs > TTS_JOB_TTL_MS) {
        await rm(directory, { recursive: true, force: true }).catch(() => undefined);
      }
    } catch { /* dossier supprimé en parallèle */ }
  }
}

async function withAnalysisSessionCreationLock(sessionId, work) {
  const previous = analysisSessionCreationLocks.get(sessionId) || Promise.resolve();
  let release;
  const current = new Promise((resolve) => { release = resolve; });
  analysisSessionCreationLocks.set(sessionId, current);
  await previous;
  try {
    return await work();
  } finally {
    release();
    if (analysisSessionCreationLocks.get(sessionId) === current) analysisSessionCreationLocks.delete(sessionId);
  }
}

function capcutSpeechStateFile(draftId) {
  const safeId = createHash("sha256").update(String(draftId || "")).digest("hex").slice(0, 40);
  return path.join(CAPCUT_SPEECH_STATE_ROOT, `${safeId}.json`);
}

function defaultCapcutSpeechState(project) {
  const now = new Date().toISOString();
  return {
    draftId: String(project.draftId || ""),
    projectPath: String(project.projectPath || ""),
    capcutPath: String(project.projectPath || ""),
    projectName: String(project.name || "Projet CapCut"),
    sourceMediaId: null,
    sourcePath: "",
    sourceName: "",
    sourceType: "video/mp4",
    createdAt: now,
    updatedAt: now,
    analysis: null,
    editableSegments: [],
    reviewApproved: false,
    reviewFingerprint: null,
    stateRevision: 0,
    sensitivity: "normal",
    keepAmbiguous: false,
    mergeShortGaps: true,
    processingProfile: "automatique",
    automationMode: "original-protected",
    assistants: { ...DEFAULT_PROJECT_ASSISTANTS },
    referenceSubtitle: null,
    capcutLastPreflight: null,
    capcutLastRun: null,
    capcutLastRestore: null,
    capcutHistory: [],
  };
}

async function readCapcutSpeechState(draftId) {
  try {
    const parsed = JSON.parse(await readFile(capcutSpeechStateFile(draftId), "utf8"));
    // A hashed filename is not an integrity guarantee. Refuse malformed or
    // cross-draft state so a damaged file can be replaced by the default state
    // for the exact CapCut draft on the next read.
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed) || String(parsed.draftId || "") !== String(draftId || "")) return null;
    return parsed;
  } catch (error) {
    // A truncated JSON file is recoverable: callers intentionally recreate the
    // untouched state instead of exposing a 500 or reusing stale data.
    if (error?.code === "ENOENT" || error instanceof SyntaxError) return null;
    throw error;
  }
}

async function writeCapcutSpeechState(state) {
  await ensureCapcutSpeechStateStore();
  const target = capcutSpeechStateFile(state.draftId);
  const temporary = `${target}.${randomUUID()}.tmp`;
  const serialized = `${JSON.stringify(state, null, 2)}\n`;
  if (Buffer.byteLength(serialized, "utf8") > MAX_PROJECT_JSON_BYTES) throw new HttpError("L’état CapCut dépasse la taille maximale autorisée.", 413);
  try {
    await writeFile(temporary, serialized, "utf8");
    await rename(temporary, target);
  } finally {
    await rm(temporary, { force: true }).catch(() => undefined);
  }
  return state;
}

async function updateCapcutSpeechState(draftId, changes) {
  const project = await capcutProjectByDraftId(draftId);
  const current = (await readCapcutSpeechState(project.draftId)) || defaultCapcutSpeechState(project);
  const next = { ...current, ...changes, draftId: project.draftId, projectPath: project.projectPath, projectName: project.name, updatedAt: new Date().toISOString() };
  return writeCapcutSpeechState(next);
}

async function capcutProjectByDraftId(draftId) {
  const requested = String(draftId || "").trim();
  if (!requested) throw new HttpError("Un identifiant de brouillon CapCut est nécessaire.", 400);
  const projects = (await discoverCapcutProjects()).filter((project) => String(project.draftId || "").trim());
  const matches = projects.filter((project) => String(project.draftId || "") === requested);
  if (matches.length > 1) throw new HttpError("Plusieurs dossiers CapCut portent ce draftId. Corrigez le registre CapCut avant toute opération.", 409);
  const selected = matches[0];
  if (!selected) throw new HttpError("Le brouillon CapCut demandé est introuvable ou a été déplacé.", 404);
  return selected;
}

function capcutMediaById(project, mediaId) {
  return findCapcutMedia(project, mediaId);
}

function capcutMediaByUniquePath(project, sourcePath) {
  const requested = normalizePath(sourcePath);
  if (!requested) return null;
  const matches = (Array.isArray(project.materials) ? project.materials : []).filter((material) => normalizePath(material?.path) === requested);
  if (matches.length > 1) throw new HttpError("Plusieurs médias CapCut correspondent à l’ancien chemin source. Sélectionnez explicitement la vidéo à traiter.", 409);
  return matches[0] || null;
}

async function resolveCapcutSpeechSource(project, state, requestedMediaId = null, { required = false } = {}) {
  const sourceMediaId = String(requestedMediaId || state?.sourceMediaId || "").trim();
  let material = capcutMediaById(project, sourceMediaId);
  if (!material && !sourceMediaId && state?.sourcePath) material = capcutMediaByUniquePath(project, state.sourcePath);
  if (!material || !material.path || !existsSync(material.path)) {
    if (required) throw new HttpError("Sélectionnez une vidéo locale du brouillon CapCut avant de continuer.", 409);
    return null;
  }
  return { material, sourceMediaId: String(material.mediaId || sourceMediaId), sourcePath: String(material.path) };
}

async function capcutSpeechContext(draftId, requestedMediaId = null, { requireSource = false } = {}) {
  const project = await capcutProjectByDraftId(draftId);
  let state = await readCapcutSpeechState(project.draftId);
  if (!state) state = await writeCapcutSpeechState(defaultCapcutSpeechState(project));
  const resolved = await resolveCapcutSpeechSource(project, state, requestedMediaId, { required: requireSource });
  if (resolved && (state.sourceMediaId !== resolved.sourceMediaId || state.sourcePath !== resolved.sourcePath || state.projectPath !== project.projectPath || state.projectName !== project.name)) {
    state = await updateCapcutSpeechState(project.draftId, { sourceMediaId: resolved.sourceMediaId, sourcePath: resolved.sourcePath, sourceName: path.basename(resolved.sourcePath) });
  }
  if (resolved && state.analysis && !state.analysis.sourceMediaId) {
    state = await updateCapcutSpeechState(project.draftId, {
      sourceMediaId: resolved.sourceMediaId,
      analysis: { ...state.analysis, sourceMediaId: resolved.sourceMediaId },
    });
  } else if (resolved && state.analysis?.sourceMediaId && String(state.analysis.sourceMediaId) !== resolved.sourceMediaId) {
    const analysisMaterial = capcutMediaById(project, state.analysis.sourceMediaId);
    if (analysisMaterial?.mediaId === resolved.sourceMediaId) {
      state = await updateCapcutSpeechState(project.draftId, {
        sourceMediaId: resolved.sourceMediaId,
        analysis: { ...state.analysis, sourceMediaId: resolved.sourceMediaId },
      });
    }
  }
  const media = resolved ? await inspectMedia(resolved.sourcePath, resolveFfmpegCommand()) : null;
  return {
    project: state,
    capcutProject: project,
    inputPath: resolved?.sourcePath || "",
    sourceMediaId: resolved?.sourceMediaId || null,
    media,
    capcutProjects: await discoverCapcutProjects(),
    match: { confident: Boolean(resolved), best: resolved ? { project, material: resolved.material } : null, candidates: [] },
  };
}

async function capcutSpeechSummary(project) {
  const state = await readCapcutSpeechState(project.draftId);
  const history = Array.isArray(state?.capcutHistory) ? state.capcutHistory : [];
  const applied = history.filter((entry) => entry?.type === "apply" && entry?.status === "verified");
  const lastRun = state?.capcutLastRun || applied.at(-1) || null;
  return {
    ...capcutProjectSummary(project),
    speechStatus: applied.length ? "modified" : state?.analysis ? "analyzed" : "untouched",
    speechStateAvailable: Boolean(state),
    speechOperationCount: applied.length,
    speechLastOperationAt: lastRun?.at || null,
    speechLastOperationMode: lastRun?.mode || (state?.capcutLastRun?.operation === "separate" ? "separate" : state?.capcutLastRun ? "remove" : null),
  };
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
  const write = activeProjectPointerWrite.then(async () => {
    const temporary = `${ACTIVE_PROJECT_FILE}.${randomUUID()}.tmp`;
    try {
      await writeFile(temporary, JSON.stringify({ projectId, updatedAt: new Date().toISOString() }, null, 2), "utf8");
      await rename(temporary, ACTIVE_PROJECT_FILE);
    } finally {
      await rm(temporary, { force: true }).catch(() => undefined);
    }
  });
  activeProjectPointerWrite = write.catch(() => undefined);
  await write;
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
  const target = path.join(directory, "project.json");
  const temporary = `${target}.${randomUUID()}.tmp`;
  const serialized = `${JSON.stringify(project, null, 2)}\n`;
  if (Buffer.byteLength(serialized, "utf8") > MAX_PROJECT_JSON_BYTES) throw new HttpError("L’état du projet dépasse la taille maximale autorisée.", 413);
  try {
    await writeFile(temporary, serialized, "utf8");
    await rename(temporary, target);
  } finally {
    await rm(temporary, { force: true }).catch(() => undefined);
  }
  return project;
}

async function writeFileAtomic(target, data, encoding) {
  const temporary = `${target}.${randomUUID()}.tmp`;
  try {
    await writeFile(temporary, data, encoding);
    await rename(temporary, target);
  } finally {
    await rm(temporary, { force: true }).catch(() => undefined);
  }
}

function projectFilePath(projectId, filename) {
  const root = path.resolve(projectDirectory(projectId));
  const candidate = path.resolve(root, String(filename || ""));
  if (candidate !== root && !candidate.startsWith(`${root}${path.sep}`)) throw new HttpError("Chemin de fichier de projet invalide.", 400);
  return candidate;
}

function validateProjectChanges(changes) {
  if (!changes || typeof changes !== "object" || Array.isArray(changes)) throw new HttpError("L’état du projet est invalide.", 400);
  const unknownKeys = Object.keys(changes).filter((key) => !PROJECT_STATE_KEYS.has(key));
  if (unknownKeys.length) throw new HttpError(`Champ d’état non autorisé : ${unknownKeys[0]}.`, 400);
  if (Object.prototype.hasOwnProperty.call(changes, "reviewApproved") && typeof changes.reviewApproved !== "boolean") throw new HttpError("La validation de la timeline est invalide.", 400);
  if (Object.prototype.hasOwnProperty.call(changes, "stateRevision") && (!Number.isSafeInteger(Number(changes.stateRevision)) || Number(changes.stateRevision) < 0)) throw new HttpError("La version d’état du projet est invalide.", 400);
  if (Object.prototype.hasOwnProperty.call(changes, "sensitivity") && !SENSITIVITIES.has(String(changes.sensitivity))) throw new HttpError("Le niveau de sensibilité est invalide.", 400);
  if (Array.isArray(changes.editableSegments) && changes.editableSegments.length > 5000) throw new HttpError("La timeline contient trop de segments.", 413);
  for (const key of ["analysis", "editableSegments", "assistants", "capcutLastPreflight", "capcutLastRun", "capcutLastRestore"]) {
    if (Object.prototype.hasOwnProperty.call(changes, key) && changes[key] !== null) {
      const size = Buffer.byteLength(JSON.stringify(changes[key]), "utf8");
      if (size > MAX_PROJECT_JSON_BYTES) throw new HttpError(`Le champ ${key} dépasse la taille maximale autorisée.`, 413);
    }
  }
}

function acquireProjectJob(projectId, label) {
  if (activeProjectJobs.has(projectId)) throw new HttpError(`Une opération ${label} est déjà en cours pour ce projet.`, 409);
  activeProjectJobs.add(projectId);
  return () => activeProjectJobs.delete(projectId);
}

async function withProjectJob(projectId, label, task) {
  const release = acquireProjectJob(projectId, label);
  try {
    return await task();
  } finally {
    release();
  }
}

function projectNameFromUpload(uploaded) {
  const sourceName = String(uploaded?.name || "").trim();
  const parsedName = path.parse(sourceName).name.trim();
  return (parsedName || "Projet CapCut").slice(0, 120);
}

async function projectDirectorySize(directory) {
  let total = 0;
  let entries = [];
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch {
    return 0;
  }
  for (const entry of entries) {
    const entryPath = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      total += await projectDirectorySize(entryPath);
      continue;
    }
    try {
      total += (await stat(entryPath)).size;
    } catch {
      // A file can disappear while the local library is being refreshed.
    }
  }
  return total;
}

function projectWorkflowStatus(project, sourceAvailable) {
  if (project.status === "reset") return "archived";
  if (!sourceAvailable) return "missing-source";
  return project.analysis ? "analyzed" : "imported";
}

async function projectMetadata(project) {
  const capcutPath = typeof project.capcutPath === "string" ? project.capcutPath : "";
  const sourceAvailable = Boolean(project.sourceFile && existsSync(projectFilePath(project.projectId, project.sourceFile)));
  const cachedSize = projectSizeCache.get(project.projectId);
  const storageBytes = cachedSize?.updatedAt === project.updatedAt
    ? cachedSize.bytes
    : await projectDirectorySize(projectDirectory(project.projectId));
  if (!cachedSize || cachedSize.updatedAt !== project.updatedAt) projectSizeCache.set(project.projectId, { updatedAt: project.updatedAt, bytes: storageBytes });
  return {
    ...project,
    projectName: project.projectName || projectNameFromUpload({ name: project.sourceName }),
    capcutPath,
    sourceAvailable,
    capcutPathAvailable: Boolean(capcutPath && existsSync(capcutPath)),
    storageBytes,
    workflowStatus: projectWorkflowStatus(project, sourceAvailable),
  };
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

function historyEntryFromLastRun(lastRun) {
  return {
    id: randomUUID(),
    type: "apply",
    operationId: lastRun.operationId || randomUUID(),
    mode: lastRun.operation === "separate" ? "separate" : "remove",
    at: lastRun.at || new Date().toISOString(),
    status: "verified",
    backup: lastRun.backup || "",
    timelineFingerprintBefore: lastRun.timelineFingerprintBefore || "",
    timelineFingerprintAfter: lastRun.timelineFingerprintAfter || "",
    originalDurationUs: Number(lastRun.originalDurationUs || 0),
    newDurationUs: Number(lastRun.newDurationUs || 0),
    markedDurationUs: Number(lastRun.markedDurationUs || lastRun.removedDurationUs || 0),
    createdTrackCount: Number(lastRun.createdTrackCount || 0),
    rangeCount: Array.isArray(lastRun.removedRangesUs) ? lastRun.removedRangesUs.length : 0,
  };
}

async function updateProject(projectId, changes, { activate = false, restore = false } = {}) {
  validateProjectChanges(changes);
  return withProjectLock(projectId, async () => {
    const project = await readProject(projectId);
    const requestedRevision = Number(changes.stateRevision);
    if (Number.isSafeInteger(requestedRevision) && requestedRevision <= Number(project.stateRevision || 0)) return project;
    if (project.status === "reset" && changes.status !== "reset" && !restore) {
      throw new HttpError("Ce projet a été réinitialisé. Importez une nouvelle vidéo pour continuer.", 409);
    }
    if (changes.capcutLastRun === null && project.capcutLastRun) {
      const history = Array.isArray(project.capcutHistory) ? project.capcutHistory : [];
      const operationId = project.capcutLastRun.operationId || "";
      if (!operationId || !history.some((entry) => entry?.operationId === operationId && entry?.type === "apply")) {
        project.capcutHistory = [...history, historyEntryFromLastRun(project.capcutLastRun)].slice(-100);
      }
    }
    for (const key of PROJECT_STATE_KEYS) {
      if (!Object.prototype.hasOwnProperty.call(changes, key)) continue;
      if (key === "referenceSubtitle" && changes[key] && project.referenceSubtitle?.file && !changes[key].file) {
        project[key] = { ...project.referenceSubtitle, ...changes[key] };
      } else if (key === "projectName") {
        project[key] = String(changes[key] || "Projet CapCut").trim().slice(0, 120) || "Projet CapCut";
      } else if (key === "capcutPath") {
        project[key] = String(changes[key] || "").trim().slice(0, 500);
      } else {
        project[key] = changes[key];
      }
    }
    if (Object.prototype.hasOwnProperty.call(changes, "reviewApproved")) {
      project.reviewApproved = changes.reviewApproved === true;
      project.reviewFingerprint = project.reviewApproved ? buildDecisionFingerprint(project.editableSegments) : null;
    }
    if (Object.prototype.hasOwnProperty.call(changes, "editableSegments") && changes.reviewApproved !== true) {
      project.reviewApproved = false;
      project.reviewFingerprint = null;
    }
    project.updatedAt = new Date().toISOString();
    const savedProject = await writeProject(project);
    if (activate && savedProject.status !== "reset") await writeActiveProjectId(savedProject.projectId);
    return savedProject;
  });
}

async function getProject(projectId) {
  const project = await readProject(projectId);
  if (project.status === "reset") return null;
  return projectMetadata(project);
}

async function activateProject(projectId) {
  const project = await getProject(projectId);
  if (!project) throw new HttpError("Ce projet a été archivé.", 404);
  await writeActiveProjectId(project.projectId);
  return project;
}

async function restoreProject(projectId) {
  const project = await readProject(projectId);
  if (project.status !== "reset") return Response.json({ project: await projectMetadata(project) });
  const restored = await updateProject(projectId, { status: "active" }, { activate: true, restore: true });
  return Response.json({ project: await projectMetadata(restored) });
}

async function deleteProject(projectId) {
  await readProject(projectId);
  const directory = projectDirectory(projectId);
  await rm(directory, { recursive: true, force: true });
  projectSizeCache.delete(projectId);
  const activeProjectId = await readActiveProjectId();
  if (activeProjectId === projectId) {
    const nextProject = await findNewestProject({ excludeProjectId: projectId });
    await writeActiveProjectId(nextProject?.projectId || null);
  }
  return Response.json({ projectId, deleted: true });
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

async function saveProjectState(request, projectId) {
  const contentLength = Number(request.headers.get("content-length") || 0);
  if (Number.isFinite(contentLength) && contentLength > MAX_JSON_BYTES) throw new HttpError("L’état du projet dépasse la limite autorisée.", 413);
  let payload;
  try {
    payload = await request.json();
  } catch {
    throw new HttpError("L’état du projet est invalide.", 400);
  }
  validateProjectChanges(payload);
  const project = await updateProject(projectId, payload, { activate: true });
  return Response.json({ project });
}

async function resetProject(projectId) {
  await readProject(projectId);
  const reset = await updateProject(projectId, {
    status: "reset",
    analysis: null,
    editableSegments: [],
    reviewApproved: false,
    reviewFingerprint: null,
    timelineFile: null,
    decisionsFile: null,
    handoffFile: null,
  });
  const activeProjectId = await readActiveProjectId();
  if (activeProjectId === projectId || activeProjectId === undefined) {
    const nextProject = await findNewestProject({ excludeProjectId: projectId });
    await writeActiveProjectId(nextProject?.projectId || null);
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
  await pipeline(Readable.fromWeb(uploaded.stream()), createWriteStream(path.join(directory, referenceFile)));
  const project = await updateProject(projectId, {
    referenceSubtitle: { name: String(uploaded.name), size: uploaded.size, lastModified: uploaded.lastModified, type: String(uploaded.type || ""), file: referenceFile },
    status: "active",
  }, { activate: true });
  return Response.json({ project });
}

async function capcutContext(projectId) {
  const project = await readProject(projectId);
  if (project.status === "reset") throw new HttpError("Ce projet a été archivé.", 404);
  const inputPath = projectFilePath(projectId, project.sourceFile);
  if (!existsSync(inputPath)) throw new HttpError("La vidéo source du projet est introuvable.", 404);
  const command = resolveFfmpegCommand();
  const media = await inspectMedia(inputPath, command);
  const capcutProjects = await discoverCapcutProjects();
  const match = matchSourceToCapcut({
    name: project.sourceName,
    duration: media.duration,
  }, capcutProjects);
  return { project, inputPath, media, capcutProjects, match };
}

function assertCurrentAnalysis(project) {
  if (!project.analysis || project.analysis.analysisVersion !== SPEECH_ANALYSIS_VERSION) {
    throw new HttpError("Cette analyse CapCut est ancienne ou absente. Relancez l’analyse avant de continuer.", 409);
  }
}

async function assertCurrentSpeechAnalysis(context) {
  assertCurrentAnalysis(context.project);
  if (!context.sourceMediaId || String(context.project.analysis?.sourceMediaId || "") !== String(context.sourceMediaId)) {
    throw new HttpError("L’analyse ne correspond plus à la vidéo sélectionnée. Sélectionnez la vidéo puis relancez l’analyse.", 409);
  }
  const expectedHash = String(context.project.analysis?.sourceHash || "");
  if (!expectedHash) throw new HttpError("Cette analyse ne contient pas d’empreinte du rush. Relancez l’analyse avant de continuer.", 409);
  const currentHash = await hashFile(context.inputPath);
  if (currentHash !== expectedHash) throw new HttpError("Le rush lié au brouillon CapCut a changé depuis l’analyse. L’analyse a été invalidée; relancez-la avant toute écriture.", 409);
}

function selectCapcutProject(context, requestedPath, requiredDraftId = null) {
  if (requiredDraftId) {
    const selected = context.capcutProjects.find((candidate) => String(candidate.draftId || "") === String(requiredDraftId));
    if (!selected) throw new HttpError("Le brouillon CapCut sélectionné n’a pas été découvert dans le dossier CapCut local.", 409);
    if (requestedPath && normalizePath(requestedPath) !== normalizePath(selected.projectPath)) throw new HttpError("Le chemin demandé ne correspond pas au draftId CapCut sélectionné.", 409);
    return selected;
  }
  const requested = normalizePath(requestedPath || context.project.capcutPath);
  if (requested) {
    const selected = context.capcutProjects.find((candidate) => normalizePath(candidate.projectPath) === requested);
    if (!selected) throw new HttpError("Le brouillon CapCut demandé n’a pas été découvert dans le dossier CapCut local.", 409);
    if (requiredDraftId && String(selected.draftId || "") !== String(requiredDraftId)) throw new HttpError("Le chemin demandé ne correspond pas au draftId CapCut sélectionné.", 409);
    return selected;
  }
  if (context.match.confident && context.match.best?.project) {
    if (requiredDraftId && String(context.match.best.project.draftId || "") !== String(requiredDraftId)) throw new HttpError("Le brouillon CapCut sélectionné ne correspond pas au draftId demandé.", 409);
    return context.match.best.project;
  }
  throw new HttpError("Plusieurs brouillons CapCut correspondent ou aucune correspondance fiable n’a été trouvée. Choisissez un brouillon dans la liste locale.", 409);
}

function selectCapcutMaterial(project, sourceName, sourceDuration, preferredPath = "", sourceMediaId = "") {
  if (sourceMediaId) {
    const selected = capcutMediaById(project, sourceMediaId);
    if (!selected) throw new HttpError("La vidéo sélectionnée n’appartient plus au brouillon CapCut.", 409);
    if (!selected.path || !existsSync(selected.path)) throw new HttpError("La vidéo sélectionnée est introuvable sur le disque local.", 404);
    return selected;
  }
  const preferred = normalizePath(preferredPath);
  const name = String(sourceName || "").toLowerCase();
  const exact = project.materials.filter((material) => preferred && normalizePath(material.path) === preferred);
  if (exact.length === 1) return exact[0];
  const nameMatches = project.materials.filter((material) => normalizePath(material.path).split("\\").at(-1) === name || String(material.name || "").toLowerCase() === name);
  if (nameMatches.length === 1) return nameMatches[0];
  const durationMatches = project.materials.filter((material) => Number(material.duration) > 0 && Math.abs(Number(material.duration) - Number(sourceDuration || 0)) <= 1.2);
  if (durationMatches.length === 1) return durationMatches[0];
  if (project.materials.length === 1) return project.materials[0];
  throw new HttpError("Plusieurs médias CapCut correspondent à ce rush. Sélectionnez un brouillon contenant une correspondance exacte.", 409);
}

function isSpeechSegment(segment) {
  if (Array.isArray(segment?.sources)) return segment.sources.includes("speech");
  if (segment?.kind === "speech") return true;
  return Boolean(String(segment?.text || "").trim());
}

function projectRemovalSegments(project, duration) {
  const editable = Array.isArray(project.editableSegments) ? project.editableSegments : [];
  const analysis = Array.isArray(project.analysis?.segments) ? project.analysis.segments : [];
  const source = editable.length
    ? editable.filter((segment) => segment?.review !== "keep" && isSpeechSegment(segment))
    : analysis.filter(isSpeechSegment);
  return source.map((segment) => ({
    start: Math.max(0, Math.min(duration, Number(segment?.start) || 0)),
    end: Math.max(0, Math.min(duration, Number(segment?.end) || 0)),
    visualContext: ["human-visible", "non-human-visible", "unknown"].includes(segment?.visualContext) ? segment.visualContext : "unknown",
  })).filter((segment) => segment.end > segment.start).sort((a, b) => a.start - b.start);
}

function splitSpeechByVisualContext(speechSegments, visualRanges, duration, visualStatus) {
  const normalizedSpeech = (Array.isArray(speechSegments) ? speechSegments : [])
    .map((segment) => ({
      ...segment,
      start: Math.max(0, Math.min(duration, Number(segment?.start) || 0)),
      end: Math.max(0, Math.min(duration, Number(segment?.end) || 0)),
    }))
    .filter((segment) => segment.end > segment.start);
  if (visualStatus !== "used") {
    return normalizedSpeech.map((segment) => ({
      ...segment,
      visualContext: "unknown",
      reason: "parole confirmée · contexte visuel inconnu",
    }));
  }
  const humanRanges = (Array.isArray(visualRanges) ? visualRanges : [])
    .map((range) => ({ start: Math.max(0, Math.min(duration, Number(range?.start) || 0)), end: Math.max(0, Math.min(duration, Number(range?.end) || 0)) }))
    .filter((range) => range.end > range.start);
  return normalizedSpeech.flatMap((segment) => {
    const boundaries = [...new Set([
      segment.start,
      segment.end,
      ...humanRanges.flatMap((range) => [range.start, range.end]).filter((point) => point > segment.start && point < segment.end),
    ])].sort((a, b) => a - b);
    const pieces = [];
    for (let index = 0; index < boundaries.length - 1; index += 1) {
      const start = boundaries[index];
      const end = boundaries[index + 1];
      if (end <= start) continue;
      const humanVisible = humanRanges.some((range) => range.start < end && range.end > start);
      pieces.push({
        ...segment,
        start,
        end,
        visualContext: humanVisible ? "human-visible" : "non-human-visible",
        reason: humanVisible ? "parole détectée + humain visible" : "parole détectée + non humain visible",
      });
    }
    return pieces;
  });
}

function capcutCategoryRanges(sourceProject, capcutProject, sourceSegments, materialPath) {
  if (!sourceSegments.length) return [];
  const missingContext = sourceSegments.some((segment) => !["human-visible", "non-human-visible"].includes(segment.visualContext));
  const reviewedContext = process.env.TRACK_SPEECH_NATIVE_WORKER === "1"
    && sourceProject.analysis?.visualHuman?.status === "reviewed"
    && sourceProject.analysis?.visualHuman?.source === "desktop-confirmed-review";
  if ((sourceProject.analysis?.visualHuman?.status !== "used" && !reviewedContext) || missingContext) {
    throw new HttpError("La classification humain visible / non humain visible est indisponible. Relancez l’analyse avec la détection visuelle locale prête avant de séparer en trois pistes.", 409);
  }
  const ranges = ["human-visible", "non-human-visible"].flatMap((visualContext) => {
    const category = visualContext === "human-visible" ? "speech-human" : "speech-non-human";
    return mapSourceRangesToTimelines(
      capcutProject,
      sourceSegments.filter((segment) => segment.visualContext === visualContext),
      materialPath,
    ).ranges.map((range) => ({ ...range, category }));
  });
  const ordered = ranges.sort((a, b) => a.start - b.start || a.end - b.end || a.category.localeCompare(b.category));
  for (let index = 0; index < ordered.length; index += 1) {
    for (let next = index + 1; next < ordered.length && ordered[next].start < ordered[index].end; next += 1) {
      if (ordered[index].category !== ordered[next].category && Math.min(ordered[index].end, ordered[next].end) > Math.max(ordered[index].start, ordered[next].start)) {
        throw new HttpError("Deux occurrences du média produisent des catégories visuelles contradictoires au même moment de la timeline. Le preflight est bloqué pour éviter une séparation ambiguë.", 409);
      }
    }
  }
  const merged = [];
  for (const range of ordered) {
    const previous = merged.at(-1);
    if (previous && previous.category === range.category && range.start <= previous.end + 0.001) previous.end = Math.max(previous.end, range.end);
    else merged.push({ ...range });
  }
  return merged;
}

function capcutSegmentArgument(segments) {
  return segments.map((segment) => `${segment.start.toFixed(6)}-${segment.end.toFixed(6)}`).join(",");
}

function capcutOperationMode(value) {
  return value === "remove" ? "remove" : "separate";
}

async function runCapcutOperation(operation, projectPath, segments, apply = false, requireCapcutClosed = false, categoryRanges = null) {
  const runner = resolveCapcutRunner();
  const script = resolveCapcutScript();
  if (!runner || !script) throw new HttpError("Python ou l’adaptateur CapCut local est introuvable.", 503);
  const args = [
    ...runner.prefix,
    script,
    operation,
    projectPath,
    "--segments",
    capcutSegmentArgument(segments),
    "--json",
  ];
  if (Array.isArray(categoryRanges)) args.push("--categories", JSON.stringify(categoryRanges));
  if (operation === "separate" && process.env.TRACK_SPEECH_NATIVE_WORKER === "1") args.push("--preserve-original-tracks");
  if (apply) args.push("--apply");
  if (requireCapcutClosed) args.push("--require-capcut-closed");
  try {
    const result = await runCommand(runner.command, args, process.cwd(), {
      resources: { profile: "write", memoryMiB: 512, cpuThreads: 1, locks: ["capcut-write"] },
    });
    return JSON.parse(result.stdout);
  } catch (error) {
    let details = null;
    try { details = error?.stdout ? JSON.parse(error.stdout) : null; } catch { details = null; }
    const failedChecks = Array.isArray(details?.preflight?.checks)
      ? details.preflight.checks.filter((check) => check && check.passed === false).map((check) => check.detail).slice(0, 3)
      : [];
    throw new HttpError(
      details?.preflight?.ok === false
        ? `Le preflight CapCut a refusé l’opération. ${failedChecks.join(" ")}`
        : error instanceof Error ? error.message : "L’opération CapCut locale a échoué.",
      422,
      details,
    );
  }
}

async function runCapcutRestore(projectPath, backupPath) {
  const runner = resolveCapcutRunner();
  const script = resolveCapcutScript();
  if (!runner || !script) throw new HttpError("Python ou l’adaptateur CapCut local est introuvable.", 503);
  const args = [
    ...runner.prefix,
    script,
    "restore",
    projectPath,
    "--backup",
    backupPath,
    "--apply",
    "--require-capcut-closed",
    "--json",
  ];
  try {
    const result = await runCommand(runner.command, args, process.cwd());
    return JSON.parse(result.stdout);
  } catch (error) {
    let details = null;
    try { details = error?.stdout ? JSON.parse(error.stdout) : null; } catch { details = null; }
    throw new HttpError(
      error instanceof Error ? error.message : "La restauration CapCut locale a échoué.",
      422,
      details,
    );
  }
}

function resolveCapcutTransitionsScript() {
  const script = path.join(process.cwd(), "tools", "capcut_transitions_all.py");
  return existsSync(script) ? script : null;
}

async function runCapcutTransitionsCommand(command, projectPath, options = {}) {
  const runner = resolveCapcutRunner();
  const script = resolveCapcutTransitionsScript();
  if (!runner || !script) throw new HttpError("Python ou le script des transitions CapCut est introuvable.", 503);
  try {
    const args = [...runner.prefix, script, command, projectPath];
    if (command === "apply" && Array.isArray(options.transitionSequence) && options.transitionSequence.length) {
      args.push("--transition-sequence", JSON.stringify(options.transitionSequence));
    } else if (command === "apply" && options.transitionSlug) {
      args.push("--transition", String(options.transitionSlug));
    }
    args.push("--json");
    const result = await runCommand(runner.command, args, process.cwd());
    return JSON.parse(result.stdout);
  } catch (error) {
    let details = null;
    try { details = error?.stdout ? JSON.parse(error.stdout) : null; } catch { details = null; }
    throw new HttpError(
      details?.error || (error instanceof Error ? error.message : "L’opération des transitions CapCut a échoué."),
      422,
      details,
    );
  }
}

async function readCapcutControlHistory() {
  try {
    const parsed = JSON.parse(await readFile(CAPCUT_CONTROL_HISTORY_FILE, "utf8"));
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

async function appendCapcutControlHistory(entry) {
  const operation = capcutControlHistoryWrite.then(async () => {
    await mkdir(CAPCUT_CONTROL_ROOT, { recursive: true });
    const history = await readCapcutControlHistory();
    const next = [...history, { id: randomUUID(), ...entry }].slice(-100);
    await writeFileAtomic(CAPCUT_CONTROL_HISTORY_FILE, `${JSON.stringify(next, null, 2)}\n`, "utf8");
    return next.at(-1);
  });
  capcutControlHistoryWrite = operation.catch(() => undefined);
  return operation;
}

async function withCapcutControlLock(projectPath, callback) {
  const key = normalizePath(projectPath);
  const previous = capcutControlLocks.get(key) || Promise.resolve();
  let release;
  const gate = new Promise((resolve) => { release = resolve; });
  const queued = previous.then(() => gate);
  capcutControlLocks.set(key, queued);
  await previous;
  try {
    return await callback();
  } finally {
    release();
    if (capcutControlLocks.get(key) === queued) capcutControlLocks.delete(key);
  }
}

async function managedCapcutProject(projectPath = "") {
  const projects = await discoverCapcutProjects();
  const requested = normalizePath(projectPath);
  const selected = (requested ? projects.find((project) => normalizePath(project.projectPath) === requested) : null)
    || projects[0];
  if (!selected) throw new HttpError("Aucun brouillon CapCut local n’a été détecté.", 404);
  return selected;
}

async function capcutControlProjects() {
  // A draft without a stable id cannot be safely addressed by this tool. Keep
  // it out of the actionable library rather than falling back to its name or
  // path and risking an accidental cross-project write.
  const projects = (await discoverCapcutProjects()).filter((project) => String(project.draftId || "").trim());
  // Keep the picker fast. A full audit hashes every timeline mirror and checks
  // the CapCut process; that work belongs to /audit for the selected project.
  const summaries = await Promise.all(projects.map(capcutSpeechSummary));
  // An empty list is only actionable when at least one configured CapCut root
  // exists. This prevents a temporary/unconfigured local service from being
  // interpreted as an external deletion by the Studio reconciliation.
  const inventoryReady = defaultCapcutRoots().some((root) => existsSync(root));
  return Response.json({
    projects: summaries,
    defaultProject: summaries[0]?.projectPath || "",
    inventoryReady,
    checkedAt: new Date().toISOString(),
  });
}

async function createEmptyCapcutProject(request) {
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("La demande de création CapCut est invalide.", 400); }
  const rawTitle = String(payload?.title || "");
  const title = rawTitle.trim();
  if (!title) throw new HttpError("Le titre du projet CapCut est obligatoire.", 400);
  if (title !== rawTitle) throw new HttpError("Le titre CapCut ne doit pas contenir d’espace au début ou à la fin.", 400);
  if (title.length > 120) throw new HttpError("Le titre exact du projet CapCut ne peut pas dépasser 120 caractères.", 400);
  const requestId = String(payload?.requestId || "").trim();
  if (requestId && (requestId.length > 160 || !/^[a-zA-Z0-9_.:-]+$/.test(requestId))) {
    throw new HttpError("La clé de reprise CapCut est invalide.", 400);
  }
  const result = await createEmptyCapcutDraft({ title, launch: payload?.launch === true, requestId });
  return Response.json({ project: result }, { status: 201 });
}

async function capcutSpeechStateResponse(draftId) {
  const project = await capcutProjectByDraftId(draftId);
  const state = (await readCapcutSpeechState(project.draftId)) || await writeCapcutSpeechState(defaultCapcutSpeechState(project));
  const media = project.materials || [];
  const selectedMedia = state.sourceMediaId ? capcutMediaById(project, state.sourceMediaId) : null;
  const history = Array.isArray(state.capcutHistory) ? state.capcutHistory : [];
  return Response.json({
    project: capcutProjectSummary(project),
    state,
    media,
    selectedMedia,
    analysis: state.analysis || null,
    history,
    lastOperation: state.capcutLastRun || history.filter((entry) => entry?.type === "apply").at(-1) || null,
  });
}

async function saveCapcutSpeechState(request, draftId) {
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("L’état CapCut est invalide.", 400); }
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) throw new HttpError("L’état CapCut est invalide.", 400);
  const unknown = Object.keys(payload).filter((key) => !CAPCUT_SPEECH_STATE_KEYS.has(key));
  if (unknown.length) throw new HttpError(`Champ d’état CapCut non autorisé : ${unknown[0]}.`, 400);
  if (Object.prototype.hasOwnProperty.call(payload, "stateRevision") && (!Number.isSafeInteger(Number(payload.stateRevision)) || Number(payload.stateRevision) < 0)) throw new HttpError("La version d’état CapCut est invalide.", 400);
  if (Object.prototype.hasOwnProperty.call(payload, "sensitivity") && !SENSITIVITIES.has(String(payload.sensitivity))) throw new HttpError("Le niveau de sensibilité est invalide.", 400);
  for (const key of ["reviewApproved", "keepAmbiguous", "mergeShortGaps"]) {
    if (Object.prototype.hasOwnProperty.call(payload, key) && typeof payload[key] !== "boolean") throw new HttpError(`Le champ ${key} doit être booléen.`, 400);
  }
  if (Object.prototype.hasOwnProperty.call(payload, "editableSegments") && !Array.isArray(payload.editableSegments)) throw new HttpError("Les segments éditables sont invalides.", 400);
  for (const key of ["analysis", "editableSegments", "assistants", "capcutLastPreflight", "capcutLastRun", "capcutLastRestore"]) {
    if (!Object.prototype.hasOwnProperty.call(payload, key) || payload[key] === null) continue;
    if (Buffer.byteLength(JSON.stringify(payload[key]), "utf8") > MAX_PROJECT_JSON_BYTES) throw new HttpError(`Le champ ${key} dépasse la taille maximale autorisée.`, 413);
  }
  const project = await capcutProjectByDraftId(draftId);
  if (Object.prototype.hasOwnProperty.call(payload, "sourceMediaId")) {
    const sourceMediaId = String(payload.sourceMediaId || "").trim();
    const material = capcutMediaById(project, sourceMediaId);
    if (!material || !material.path || !existsSync(material.path)) throw new HttpError("La vidéo sélectionnée n’appartient pas au brouillon ou est introuvable.", 409);
    payload = {
      ...payload,
      sourceMediaId: String(material.mediaId),
      sourcePath: String(material.path),
      sourceName: String(material.name || path.basename(material.path)),
      analysis: null,
      editableSegments: [],
      reviewApproved: false,
      reviewFingerprint: null,
      capcutLastPreflight: null,
      capcutLastRun: null,
    };
  }
  return withCapcutControlLock(project.projectPath, async () => {
    const current = (await readCapcutSpeechState(project.draftId)) || defaultCapcutSpeechState(project);
    const requestedRevision = Number(payload.stateRevision);
    if (Number.isSafeInteger(requestedRevision) && requestedRevision <= Number(current.stateRevision || 0)) return Response.json({ project: capcutProjectSummary(project), state: current });
    const state = await updateCapcutSpeechState(draftId, payload);
    return Response.json({ project: capcutProjectSummary(project), state });
  });
}

async function createCapcutAnalysisSession(request) {
  const formData = await request.formData();
  const uploaded = formData.get("video");
  validateUploadedVideo(uploaded);
  if (uploaded.size > MAX_INPUT_BYTES) throw new HttpError("La vidéo doit faire moins de 250 Mo.", 413);
  await cleanupAnalysisSessions();
  await ensureCapcutAnalysisSessionStore();
  const sessionId = `analysis-${randomUUID()}`;
  const directory = analysisSessionDirectory(sessionId);
  await mkdir(directory, { recursive: true });
  const sourcePath = path.join(directory, "source-video");
  try {
    await pipeline(Readable.fromWeb(uploaded.stream()), createWriteStream(sourcePath));
    const media = await inspectMedia(sourcePath, resolveFfmpegCommand());
    if (!media.hasVideo || !media.duration) throw new HttpError("La vidéo importée ne peut pas être décodée ou sa durée est introuvable.", 422);
    const session = {
      sessionId,
      sourceName: String(uploaded.name || "rush-video"),
      sourceSize: Number(uploaded.size || 0),
      createdAt: new Date().toISOString(),
      updatedAt: new Date().toISOString(),
      media: { duration: media.duration, width: media.width, height: media.height, hasAudio: media.hasAudio },
      analysis: null,
      createdDraft: null,
    };
    await writeAnalysisSession(session);
    return Response.json({ session: { ...session, sourceUrl: `/api/capcut/control/analysis-sessions/${encodeURIComponent(sessionId)}/source` } });
  } catch (error) {
    await rm(directory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

async function analyzeCapcutAnalysisSession(request, sessionId) {
  const session = await readAnalysisSession(sessionId);
  if (session.createdDraft?.draftId && session.analysis) return Response.json({ analysis: session.analysis, session: { ...session, sourceUrl: `/api/capcut/control/analysis-sessions/${encodeURIComponent(sessionId)}/source` } });
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  const formData = new FormData();
  formData.set("sensitivity", String(payload.sensitivity || "normal"));
  formData.set("keepAmbiguous", String(payload.keepAmbiguous !== false));
  formData.set("mergeShortGaps", String(payload.mergeShortGaps !== false));
  formData.set("assistants", JSON.stringify({ mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false }));
  const response = await analyzeSpeechForm(formData, { sessionDirectory: session.directory });
  const result = await response.json();
  if (!response.ok || !result?.analysis) return Response.json(result, { status: response.status });
  const next = { ...session, analysis: result.analysis, updatedAt: new Date().toISOString() };
  await writeAnalysisSession(next);
  return Response.json({ analysis: result.analysis, session: { ...next, sourceUrl: `/api/capcut/control/analysis-sessions/${encodeURIComponent(sessionId)}/source` } });
}

async function createCapcutDraftFromAnalysisSession(request, sessionId) {
  return withAnalysisSessionCreationLock(sessionId, () => createCapcutDraftFromAnalysisSessionUnlocked(request, sessionId));
}

async function createCapcutDraftFromAnalysisSessionUnlocked(request, sessionId) {
  const session = await readAnalysisSession(sessionId);
  if (session.createdDraft?.draftId) {
    const project = await capcutProjectByDraftId(session.createdDraft.draftId);
    let state = await readCapcutSpeechState(project.draftId);
    if (!state?.analysis && session.analysis) {
      const sourceMediaId = String(session.createdDraft.sourceMediaId || "");
      state = await writeCapcutSpeechState({
        ...defaultCapcutSpeechState(project),
        sourceMediaId,
        sourcePath: String(session.createdDraft.sourcePath || ""),
        sourceName: String(session.sourceName || ""),
        analysis: { ...session.analysis, sourceMediaId },
        editableSegments: (session.analysis.segments || []).map((segment) => ({ ...segment, review: "remove" })),
      });
    }
    state ||= defaultCapcutSpeechState(project);
    await rm(session.sourcePath, { force: true }).catch(() => undefined);
    return Response.json({ project: capcutProjectSummary(project), state, result: session.createdDraft, idempotent: true });
  }
  if (!session.analysis) throw new HttpError("Analysez la session avant de créer le brouillon CapCut.", 409);
  const payload = typeof request.json === "function" ? await request.json().catch(() => ({})) : {};
  const rawTitle = String(payload?.title || session.sourceName || "Projet paroles et humains");
  const title = rawTitle.trim();
  if (!title) throw new HttpError("Le titre du projet CapCut est obligatoire.", 400);
  if (title !== rawTitle) throw new HttpError("Le titre CapCut ne doit pas être modifié automatiquement : retire les espaces au début ou à la fin.", 400);
  if (title.length > 120) throw new HttpError("Le titre exact du projet CapCut ne peut pas dépasser 120 caractères.", 400);
  const result = await createSpeechCapcutProject({ sourcePath: session.sourcePath, title, launch: false });
  const project = await capcutProjectByDraftId(result.draftId);
  const matches = (Array.isArray(project.materials) ? project.materials : [])
    .filter((candidate) => normalizePath(candidate.path) === normalizePath(result.sourcePath));
  if (matches.length > 1) throw new HttpError("Le brouillon créé contient plusieurs médias identiques. La sélection explicite est requise avant de poursuivre.", 409);
  const media = matches[0];
  if (!media?.mediaId) throw new HttpError("Le brouillon CapCut créé ne contient pas le média source identifiable.", 500);
  const analysis = { ...session.analysis, sourceMediaId: String(media.mediaId) };
  const next = { ...result, sourceMediaId: String(media.mediaId) };
  // Persist the idempotency result before the Studio state write. If the
  // second write fails, retrying the same session can recover the state
  // without creating a second CapCut draft.
  await writeAnalysisSession({ ...session, analysis, createdDraft: next, updatedAt: new Date().toISOString() });
  const state = await writeCapcutSpeechState({
    ...defaultCapcutSpeechState(project),
    sourceMediaId: String(media.mediaId),
    sourcePath: String(media.path),
    sourceName: String(media.name || session.sourceName),
    analysis,
    editableSegments: (analysis.segments || []).map((segment) => ({ ...segment, review: "remove" })),
    sensitivity: String(payload?.sensitivity || "normal"),
    keepAmbiguous: payload?.keepAmbiguous !== false,
    mergeShortGaps: payload?.mergeShortGaps !== false,
    automationMode: "new-project",
  });
  // Never delete a CapCut draft automatically after creation. Only the
  // temporary uploaded source is removed after the draft is safely recorded.
  await rm(session.sourcePath, { force: true }).catch(() => undefined);
  return Response.json({ project: capcutProjectSummary(project), state, result: next, idempotent: false });
}

async function prepareCapcutSpeechWorkingCopy(request, draftId) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  if (payload?.confirm !== true) throw new HttpError("Confirmez explicitement la création de la copie de travail CapCut.", 400);
  const rawTitle = String(payload?.title || "");
  const title = rawTitle.trim();
  if (!title) throw new HttpError("Le titre exact de la copie de travail CapCut est obligatoire.", 400);
  if (title !== rawTitle) throw new HttpError("Le titre de la copie CapCut ne doit pas être modifié automatiquement : retire les espaces au début ou à la fin.", 400);
  if (title.length > 120) throw new HttpError("Le titre exact de la copie CapCut ne peut pas dépasser 120 caractères.", 400);

  const sourceProject = await capcutProjectByDraftId(draftId);
  return withCapcutControlLock(sourceProject.projectPath, async () => {
    const context = await capcutSpeechContext(draftId, payload?.sourceMediaId || null, { requireSource: true });
    await assertCurrentSpeechAnalysis(context);
    const copy = await cloneSpeechCapcutProject({ sourceProjectPath: sourceProject.projectPath, title });
    try {
      const copiedProject = await capcutProjectByDraftId(copy.draftId);
      const copiedMedia = capcutMediaById(copiedProject, context.sourceMediaId)
        || capcutMediaByUniquePath(copiedProject, context.inputPath);
      if (!copiedMedia?.mediaId || !copiedMedia.path || !existsSync(copiedMedia.path)) {
        throw new HttpError("La copie CapCut ne contient plus le média source identifiable.", 500);
      }
      const copiedAnalysis = { ...context.project.analysis, sourceMediaId: String(copiedMedia.mediaId) };
      const copiedState = await writeCapcutSpeechState({
        ...defaultCapcutSpeechState(copiedProject),
        sourceMediaId: String(copiedMedia.mediaId),
        sourcePath: String(copiedMedia.path),
        sourceName: String(copiedMedia.name || context.project.sourceName),
        analysis: copiedAnalysis,
        editableSegments: Array.isArray(context.project.editableSegments) && context.project.editableSegments.length
          ? context.project.editableSegments.map((segment) => ({ ...segment }))
          : (copiedAnalysis.segments || []).map((segment) => ({ ...segment, review: "remove" })),
        sensitivity: context.project.sensitivity,
        keepAmbiguous: Boolean(context.project.keepAmbiguous),
        mergeShortGaps: context.project.mergeShortGaps !== false,
        processingProfile: context.project.processingProfile || "automatique",
        assistants: context.project.assistants || { ...DEFAULT_PROJECT_ASSISTANTS },
        originDraftId: String(sourceProject.draftId || draftId),
        originProjectPath: sourceProject.projectPath,
        automationMode: "working-copy",
      });
      return Response.json({
        project: capcutProjectSummary(copiedProject),
        state: copiedState,
        sourceMediaId: String(copiedMedia.mediaId),
        sourceProject: capcutProjectSummary(sourceProject),
        copy: {
          draftId: copy.draftId,
          projectPath: copy.projectPath,
          title,
          sourceDraftId: sourceProject.draftId,
          rootMetadataBackup: copy.rootMetadataBackup,
        },
      });
    } catch (error) {
      await rm(copy.projectPath, { recursive: true, force: true }).catch(() => undefined);
      if (copy.rootMetadataBackup) {
        const rootMetaPath = path.join(path.dirname(copy.projectPath), "root_meta_info.json");
        await cp(copy.rootMetadataBackup, rootMetaPath, { force: true }).catch(() => undefined);
        await rm(copy.rootMetadataBackup, { force: true }).catch(() => undefined);
      }
      throw error;
    }
  });
}

async function serveCapcutAnalysisSessionSource(sessionId, request) {
  const session = await readAnalysisSession(sessionId);
  let stats;
  try { stats = await stat(session.sourcePath); } catch { throw new HttpError("La vidéo de la session est introuvable.", 404); }
  if (!stats.isFile()) throw new HttpError("La vidéo de la session est invalide.", 404);
  const type = path.extname(session.sourceName).toLowerCase() === ".webm" ? "video/webm" : "video/mp4";
  return new Response(request.method === "HEAD" ? null : Readable.toWeb(createReadStream(session.sourcePath)), {
    headers: { "Content-Type": type, "Content-Length": String(stats.size), "Content-Disposition": "inline", "Cache-Control": "no-store" },
  });
}

async function capcutCapturesMediaList(draftId) {
  const project = await capcutProjectByDraftId(draftId);
  const materials = Array.isArray(project.materials) ? project.materials : [];
  const media = await Promise.all(materials
    .filter((material) => String(material?.mediaId || "")
      && String(material?.path || "")
      && VIDEO_FILE_EXTENSIONS.test(String(material.path || "")))
    .map(async (material) => ({
      mediaId: String(material.mediaId || ""),
      path: String(material.path || ""),
      fileName: String(material.fileName || material.name || "Média sans nom"),
      name: String(material.name || ""),
      duration: Number(material.duration) || 0,
      width: Number(material.width) || 0,
      height: Number(material.height) || 0,
      materialIds: Array.isArray(material.materialIds) ? material.materialIds.map(String) : [],
      occurrenceCount: Number(material.occurrenceCount) || 0,
      trackIndexes: Array.isArray(material.trackIndexes) ? material.trackIndexes.map(Number) : [],
      occurrences: Array.isArray(material.occurrences) ? material.occurrences : [],
      sourceEncoding: await capcutSourceEncodingChecked(String(material.path || "")),
    })));
  return Response.json({ draftId: project.draftId, name: project.name, media, checkedAt: new Date().toISOString() });
}

function capcutSourceContentType(filePath, encoding) {
  if (encoding === "capcut-xor-encrypted") return "video/mp4";
  return path.extname(filePath).toLowerCase() === ".webm" ? "video/webm" : "video/mp4";
}

async function serveCapcutCapturesSource(draftId, request) {
  const project = await capcutProjectByDraftId(draftId);
  const requestedMediaId = new URL(request.url).searchParams.get("mediaId") || "";
  const material = capcutMediaById(project, requestedMediaId);
  if (!material) throw new HttpError("Sélectionne une vidéo du projet CapCut avant de lancer les captures.", 409);
  if (!material.path || !existsSync(material.path)) throw new HttpError("Le média du brouillon CapCut est introuvable.", 404);
  let mediaStats;
  try { mediaStats = await stat(material.path); } catch { throw new HttpError("Le média du brouillon CapCut est introuvable.", 404); }
  if (!mediaStats.isFile()) throw new HttpError("Le média du brouillon CapCut est invalide.", 404);
  const encoding = await capcutSourceEncodingChecked(material.path);
  return new Response(request.method === "HEAD" ? null : Readable.toWeb(capcutMediaStream(material.path, encoding)), {
    headers: { "Content-Type": capcutSourceContentType(material.path, encoding), "Content-Length": String(mediaStats.size), "Content-Disposition": "inline", "Cache-Control": "no-store", "X-Source-Encoding": encoding },
  });
}

async function serveCapcutSpeechSource(draftId, request) {
  const project = await capcutProjectByDraftId(draftId);
  const state = await readCapcutSpeechState(project.draftId);
  const mediaId = new URL(request.url).searchParams.get("mediaId") || state?.sourceMediaId || "";
  const resolved = await resolveCapcutSpeechSource(project, state, mediaId, { required: true });
  const filePath = resolved.sourcePath;
  let stats;
  try { stats = await stat(filePath); } catch { throw new HttpError("Le média du brouillon CapCut est introuvable.", 404); }
  if (!stats.isFile()) throw new HttpError("Le média du brouillon CapCut est invalide.", 404);
  const encoding = await capcutSourceEncodingChecked(filePath);
  return new Response(request.method === "HEAD" ? null : Readable.toWeb(capcutMediaStream(filePath, encoding)), {
    headers: { "Content-Type": capcutSourceContentType(filePath, encoding), "Content-Length": String(stats.size), "Content-Disposition": "inline", "Cache-Control": "no-store", "X-Source-Encoding": encoding },
  });
}

async function capcutControlAudit(projectPath) {
  const project = await managedCapcutProject(projectPath);
  const audit = await inspectCapcutProject(project.projectPath, project);
  const history = (await readCapcutControlHistory()).filter((entry) => normalizePath(entry.projectPath) === normalizePath(project.projectPath)).slice(-20).reverse();
  return Response.json({ audit, summary: summarizeCapcutControlAudit(audit), history });
}

async function capcutControlApply(request) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  if (payload?.confirm !== true) throw new HttpError("Confirmez explicitement l’écriture des transitions dans le brouillon CapCut.", 400);
  const transitionSlug = String(payload?.transitionSlug || "").trim();
  const hasTransitionSequence = Array.isArray(payload?.transitionSequence);
  const transitionSequence = hasTransitionSequence
    ? payload.transitionSequence.map((slug) => String(slug || "").trim()).filter(Boolean)
    : [];
  if (hasTransitionSequence && !transitionSequence.length) throw new HttpError("Le template de transitions est vide.", 400);
  if (transitionSequence.length > 24) throw new HttpError("Un template ne peut pas contenir plus de 24 étapes.", 400);
  if (transitionSlug && transitionSequence.length) throw new HttpError("Choisissez une transition unique ou un template, pas les deux.", 400);
  const project = await managedCapcutProject(payload?.projectPath);
  return withCapcutControlLock(project.projectPath, async () => {
    const before = await inspectCapcutProject(project.projectPath, project);
    if (!before.capcut.detectable) throw new HttpError("La détection du processus CapCut est indisponible; aucune écriture ne sera tentée.", 503);
    if (before.capcut.open) throw new HttpError("CapCut est encore ouvert; fermez-le avant toute écriture.", 409);
    if (!before.mirrorsInSync) throw new HttpError("Les miroirs de timeline ne sont pas synchronisés; aucune écriture ne sera tentée.", 409);
    if (!before.aligned) throw new HttpError("Les deux pistes vidéo ne sont pas alignées; aucune écriture ne sera tentée.", 409);
    if (before.videoTrackCount !== 2) throw new HttpError("Cette écriture contrôlée exige exactement deux pistes vidéo alignées.", 409);
    if (before.cutCount < 1) throw new HttpError("Aucun raccord exploitable n’a été détecté dans ce brouillon.", 409);
    const result = await runCapcutTransitionsCommand("apply", project.projectPath, { transitionSlug, transitionSequence });
    const audit = await inspectCapcutProject(project.projectPath, project);
    const operationId = randomUUID();
    const entry = await appendCapcutControlHistory({
      operationId,
      type: "transitions-apply",
      status: "verified",
      at: new Date().toISOString(),
      projectPath: project.projectPath,
      backup: String(result?.backup || ""),
      before: summarizeCapcutControlAudit(before),
      after: summarizeCapcutControlAudit(audit),
      command: transitionSequence.length
        ? `capcut_transitions_all.py apply --transition-sequence ${JSON.stringify(transitionSequence)}`
        : transitionSlug ? `capcut_transitions_all.py apply --transition ${transitionSlug}` : "capcut_transitions_all.py apply",
    });
    const history = (await readCapcutControlHistory()).filter((item) => normalizePath(item.projectPath) === normalizePath(project.projectPath)).slice(-20).reverse();
    return Response.json({ operationId, result, audit, history, historyEntry: entry });
  });
}

async function capcutControlRemoveAll(request) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  if (payload?.confirm !== true) throw new HttpError("Confirmez explicitement le retrait de toutes les transitions du brouillon CapCut.", 400);
  const project = await managedCapcutProject(payload?.projectPath);
  return withCapcutControlLock(project.projectPath, async () => {
    const before = await inspectCapcutProject(project.projectPath, project);
    if (!before.capcut.detectable) throw new HttpError("La détection du processus CapCut est indisponible; aucune écriture ne sera tentée.", 503);
    if (before.capcut.open) throw new HttpError("CapCut est encore ouvert; fermez-le avant toute écriture.", 409);
    if (!before.mirrorsInSync) throw new HttpError("Les miroirs de timeline ne sont pas synchronisés; aucune écriture ne sera tentée.", 409);
    const result = await runCapcutTransitionsCommand("remove-all", project.projectPath);
    const audit = await inspectCapcutProject(project.projectPath, project);
    const operationId = randomUUID();
    const entry = await appendCapcutControlHistory({
      operationId,
      type: "transitions-remove-all",
      status: "verified",
      at: new Date().toISOString(),
      projectPath: project.projectPath,
      backup: String(result?.backup || ""),
      before: summarizeCapcutControlAudit(before),
      after: summarizeCapcutControlAudit(audit),
      command: "capcut_transitions_all.py remove-all",
    });
    const history = (await readCapcutControlHistory()).filter((item) => normalizePath(item.projectPath) === normalizePath(project.projectPath)).slice(-20).reverse();
    return Response.json({ operationId, result, audit, history, historyEntry: entry });
  });
}

async function capcutControlRestore(request) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  if (payload?.confirm !== true) throw new HttpError("Confirmez explicitement la restauration du brouillon CapCut.", 400);
  const project = await managedCapcutProject(payload?.projectPath);
  const backup = String(payload?.backup || "").trim();
  if (!backup) throw new HttpError("Sélectionnez une sauvegarde locale à restaurer.", 400);
  const history = await readCapcutControlHistory();
  const known = history.some((entry) => normalizePath(entry.projectPath) === normalizePath(project.projectPath) && normalizePath(entry.backup) === normalizePath(backup));
  if (!known) throw new HttpError("Cette sauvegarde ne fait pas partie de l’historique local du projet.", 403);
  return withCapcutControlLock(project.projectPath, async () => {
    const result = await runCapcutRestore(project.projectPath, backup);
    const audit = await inspectCapcutProject(project.projectPath, project);
    const operationId = randomUUID();
    await appendCapcutControlHistory({
      operationId,
      type: "transitions-restore",
      status: "verified",
      at: new Date().toISOString(),
      projectPath: project.projectPath,
      backup,
      after: summarizeCapcutControlAudit(audit),
      command: "capcut_split.py restore",
    });
    return Response.json({ operationId, result, audit, history: (await readCapcutControlHistory()).filter((item) => normalizePath(item.projectPath) === normalizePath(project.projectPath)).slice(-20).reverse() });
  });
}

async function capcutControlPreview(requestUrl) {
  const project = await managedCapcutProject(requestUrl.searchParams.get("projectPath") || "");
  const preview = await resolveCapcutCutPreview(
    project.projectPath,
    requestUrl.searchParams.get("cut") || "",
    requestUrl.searchParams.get("side") || "",
    requestUrl.searchParams.get("trackIndex"),
  );
  const temporaryDirectory = await mkdtemp(path.join(os.tmpdir(), "track-content-capcut-preview-"));
  const outputPath = path.join(temporaryDirectory, "preview.jpg");
  try {
    const command = resolveFfmpegCommand();
    await runCommand(command, [
      "-hide_banner", "-loglevel", "error", "-y",
      "-ss", preview.timestamp.toFixed(3), "-i", preview.filePath,
      "-frames:v", "1", "-vf", "scale=360:-2", "-q:v", "3", outputPath,
    ], process.cwd(), { timeoutMs: 30_000 });
    const image = await readFile(outputPath);
    return new Response(new Uint8Array(image), {
      headers: {
        "Content-Type": "image/jpeg",
        "Cache-Control": "private, max-age=120",
        "X-Track-Content-Preview": `${preview.boundary}:${preview.side}:${preview.trackIndex}`,
      },
    });
  } finally {
    await rm(temporaryDirectory, { recursive: true, force: true }).catch(() => undefined);
  }
}

async function importCapcutComparisonSource(request) {
  const formData = await request.formData();
  const uploaded = formData.get("file");
  const role = String(formData.get("role") || "");
  validateUploadedVideo(uploaded);
  if (uploaded.size === 0) throw new HttpError("La vidéo sélectionnée est vide.", 400);
  let imported = null;
  try {
    imported = await importComparisonSource(uploaded, role);
    const media = await inspectMedia(imported.path, resolveFfmpegCommand());
    if (!media.hasVideo || !media.duration) throw new HttpError("La vidéo importée ne peut pas être décodée ou sa durée est introuvable.", 422);
    return Response.json({ source: { ...imported, durationSeconds: media.duration, width: media.width, height: media.height, hasAudio: media.hasAudio } });
  } catch (error) {
    if (imported?.path) await rm(imported.path, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function findCapcutComparisonSource(requestUrl) {
  const role = requestUrl.searchParams.get("role") || "";
  const imported = await findLatestComparisonSource(role, requestUrl.searchParams.get("fileName") || "");
  if (!imported) throw new HttpError("Aucun fichier local copié ne correspond à cette source.", 404);
  const media = await inspectMedia(imported.path, resolveFfmpegCommand());
  if (!media.hasVideo || !media.duration) throw new HttpError("Le fichier local retrouvé ne peut pas être décodé.", 422);
  return Response.json({ source: { ...imported, durationSeconds: media.duration, width: media.width, height: media.height, hasAudio: media.hasAudio } });
}

async function importCapcutComparisonAudio(request) {
  const formData = await request.formData();
  const uploaded = formData.get("file");
  validateUploadedAudio(uploaded);
  const imported = await importComparisonAudio(uploaded);
  const media = await inspectMedia(imported.path, resolveFfmpegCommand());
  if (!media.hasAudio || !media.duration) throw new HttpError("Le fichier audio importé ne peut pas être décodé ou sa durée est introuvable.", 422);
  return Response.json({ audio: { ...imported, durationSeconds: media.duration, hasAudio: media.hasAudio } });
}

async function importCapcutComparisonIntroMotion(request) {
  const formData = await request.formData();
  const uploaded = formData.get("file");
  validateUploadedVideo(uploaded);
  if (uploaded.size === 0) throw new HttpError("La vidéo d’intro motion est vide.", 400);
  const imported = await importComparisonIntroMotion(uploaded);
  const media = await inspectMedia(imported.path, resolveFfmpegCommand());
  if (!media.hasVideo || !media.duration) throw new HttpError("La vidéo d’intro motion ne peut pas être décodée ou sa durée est introuvable.", 422);
  return Response.json({ introMotion: { ...imported, durationSeconds: media.duration, width: media.width, height: media.height, hasAudio: media.hasAudio } });
}

function capcutComparisonErrorStatus(message) {
  if (/CapCut est ouvert|clé de création CapCut/i.test(message)) return 409;
  if (/timeline du comparatif|plan CapCut|sources doivent être différentes|chemin local|vidéo locale|fichier audio|modèle CapCut/i.test(message)) return 422;
  return 500;
}

async function createCapcutComparison(request) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  if (!payload?.comparison || typeof payload.comparison !== "object") throw new HttpError("Les données du comparatif sont manquantes.", 400);
  const rawTitle = typeof payload.title === "string" ? payload.title : "Comparatif de constructions";
  const title = rawTitle.trim();
  if (!title) throw new HttpError("Le titre du projet CapCut est obligatoire.", 400);
  if (title !== rawTitle) throw new HttpError("Le titre CapCut ne doit pas être modifié automatiquement : retire les espaces au début ou à la fin.", 400);
  if (title.length > 120) throw new HttpError("Le titre exact du projet CapCut ne peut pas dépasser 120 caractères.", 400);
  const requestId = typeof payload.requestId === "string" ? payload.requestId.trim() : "";
  if (requestId && (requestId.length > 160 || !/^[a-zA-Z0-9_.:-]+$/.test(requestId))) {
    throw new HttpError("La clé de reprise CapCut est invalide. Recharge la page puis réessaie.", 400);
  }
  const startedAt = Date.now();
  await logComparisonEvent({ event: "start", route: "/api/capcut/comparison/create", requestId: requestId || null, title });
  console.info(`[speech-remove] POST /api/capcut/comparison/create start requestId=${requestId || "none"} title=${JSON.stringify(title)}`);
  let result;
  try {
    result = await createComparisonCapcutProject({
      comparison: payload.comparison,
      title,
      launch: payload.launch !== false,
      requestId,
    });
  } catch (error) {
    const message = error instanceof Error ? error.message : "Le traitement local du comparatif a échoué.";
    await logComparisonEvent({ event: "failed", route: "/api/capcut/comparison/create", requestId: requestId || null, title, status: capcutComparisonErrorStatus(message), durationMs: Date.now() - startedAt, message });
    console.info(`[speech-remove] POST /api/capcut/comparison/create failed requestId=${requestId || "none"} durationMs=${Date.now() - startedAt} message=${JSON.stringify(message)}`);
    if (/^CapCut est ouvert|clé de création CapCut/i.test(message)) throw new HttpError(message, 409);
    if (/timeline du comparatif|plan CapCut|sources doivent être différentes|chemin local|vidéo locale|fichier audio|modèle CapCut/i.test(message)) throw new HttpError(message, 422);
    throw error;
  }
  await logComparisonEvent({ event: "done", route: "/api/capcut/comparison/create", requestId: requestId || null, title, draftId: result?.draftId || null, projectPath: result?.projectPath || null, status: 200, durationMs: Date.now() - startedAt });
  console.info(`[speech-remove] POST /api/capcut/comparison/create done requestId=${requestId || "none"} draftId=${result?.draftId || "none"} durationMs=${Date.now() - startedAt}`);
  return Response.json({ result, requestId: requestId || null });
}

function capcutTimelineFingerprint(result) {
  return String(
    result?.timeline_fingerprint
      || result?.preflight?.timeline_fingerprint
      || result?.timeline_fingerprint_before
      || "",
  );
}

function capcutAfterFingerprint(result) {
  return String(result?.timeline_fingerprint_after || "");
}

function capcutHistoryEntryFromPreflight({ operationId, mode, projectPath, result, externalChange }) {
  const plan = result?.preflight?.plan || {};
  return {
    type: "preflight",
    operationId,
    mode,
    projectPath,
    at: new Date().toISOString(),
    status: result?.preflight?.ok === false ? "rejected" : "ready",
    externalChange: Boolean(externalChange),
    timelineFingerprint: capcutTimelineFingerprint(result),
    markedDurationUs: Number(plan.marked_duration_us || result?.marked_duration_us || 0),
    categoryLabels: Array.isArray(plan.category_labels) ? plan.category_labels : [],
    categoryCount: Number(plan.category_count || 0),
    rangeCount: Array.isArray(plan.removed_ranges_us) ? plan.removed_ranges_us.length : 0,
  };
}

function capcutHistoryEntryFromApply({ operationId, mode, projectPath, result }) {
  return {
    type: "apply",
    operationId,
    mode,
    projectPath,
    at: new Date().toISOString(),
    status: "verified",
    backup: result?.backup || "",
    timelineFingerprintBefore: String(result?.timeline_fingerprint_before || result?.preflight?.timeline_fingerprint || ""),
    timelineFingerprintAfter: capcutAfterFingerprint(result),
    originalDurationUs: Number(result?.original_duration_us || 0),
    newDurationUs: Number(result?.new_duration_us || 0),
    markedDurationUs: Number(result?.marked_duration_us || 0),
    createdTrackCount: Number(result?.created_track_count || 0),
    categoryLabels: Array.isArray(result?.category_labels) ? result.category_labels : [],
    categoryCount: Number(result?.category_count || 0),
    rangeCount: Array.isArray(result?.removed_ranges_us) ? result.removed_ranges_us.length : 0,
  };
}

async function discoverCapcutForProject(projectId) {
  const context = await capcutContext(projectId);
  return Response.json({
    source: { name: context.project.sourceName, duration: context.media.duration },
    match: {
      confident: context.match.confident,
      best: context.match.best ? {
        projectPath: context.match.best.project.projectPath,
        name: context.match.best.project.name,
        score: context.match.best.score,
        reasons: context.match.best.reasons,
      } : null,
      candidates: context.match.candidates.map((candidate) => ({
        projectPath: candidate.project.projectPath,
        name: candidate.project.name,
        duration: candidate.project.duration,
        appVersion: candidate.project.appVersion,
        schemaVersion: candidate.project.schemaVersion,
        score: candidate.score,
        reasons: candidate.reasons,
        tracks: candidate.project.tracks,
      })),
    },
    projects: context.capcutProjects.map(capcutProjectSummary),
  });
}

async function appendCapcutHistory(projectId, entry) {
  return withProjectLock(projectId, async () => {
    const project = await readProject(projectId);
    const history = Array.isArray(project.capcutHistory) ? project.capcutHistory : [];
    project.capcutHistory = [
      ...history,
      { id: randomUUID(), ...entry },
    ].slice(-100);
    project.updatedAt = new Date().toISOString();
    return writeProject(project);
  });
}

async function preflightCapcut(request, projectId) {
  return withProjectJob(projectId, "de contrôle CapCut", () => preflightCapcutUnlocked(request, projectId));
}

async function preflightCapcutSpeech(request, draftId) {
  const project = await capcutProjectByDraftId(draftId);
  return withCapcutControlLock(project.projectPath, () => preflightCapcutUnlocked(request, null, draftId));
}

async function preflightCapcutUnlocked(request, projectId, speechDraftId = null) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  const mode = capcutOperationMode(payload?.mode);
  const context = speechDraftId ? await capcutSpeechContext(speechDraftId, null, { requireSource: true }) : await capcutContext(projectId);
  if (speechDraftId) {
    if (payload?.sourceMediaId && String(payload.sourceMediaId) !== String(context.sourceMediaId)) throw new HttpError("Le média demandé ne correspond plus au média enregistré dans l’analyse. Relancez la sélection et l’analyse.", 409);
    await assertCurrentSpeechAnalysis(context);
  }
  else assertCurrentAnalysis(context.project);
  const selected = selectCapcutProject(context, payload?.capcutPath, speechDraftId);
  const sourceSegments = projectRemovalSegments(context.project, context.media.duration);
  if (!sourceSegments.length && mode === "remove") throw new HttpError("Aucun segment parlé à retirer n’est disponible.", 422);
  const preferredMaterialPath = context.match.best?.project?.projectPath && normalizePath(context.match.best.project.projectPath) === normalizePath(selected.projectPath)
    ? context.match.best.material?.path || ""
    : "";
  const material = selectCapcutMaterial(selected, context.project.sourceName, context.media.duration, preferredMaterialPath, speechDraftId ? context.sourceMediaId : "");
  const mapping = mapSourceRangesToTimelines(selected, sourceSegments, material?.path || "");
  const segments = mapping.ranges;
  if (!segments.length && (mode === "remove" || sourceSegments.length)) throw new HttpError("Aucun segment parlé de la source ne correspond à la piste vidéo du brouillon CapCut sélectionné.", 422);
  const categoryRanges = mode === "separate" ? capcutCategoryRanges(context.project, selected, sourceSegments, material?.path || "") : null;
  const result = await runCapcutOperation(mode, selected.projectPath, segments, false, true, categoryRanges);
  const operationId = String(payload?.operationId || randomUUID());
  const timelineFingerprint = capcutTimelineFingerprint(result);
  const previousAfterFingerprint = String(context.project.capcutLastRun?.timelineFingerprintAfter || "");
  const externalChange = Boolean(previousAfterFingerprint && timelineFingerprint && previousAfterFingerprint !== timelineFingerprint);
  const preflightRecord = {
    at: new Date().toISOString(),
    operationId,
    mode,
    projectPath: selected.projectPath,
    timelineFingerprint,
    externalChange,
    result,
  };
  const historyEntry = capcutHistoryEntryFromPreflight({ operationId, mode, projectPath: selected.projectPath, result, externalChange });
  let state;
  if (speechDraftId) {
    state = await updateCapcutSpeechState(speechDraftId, { capcutPath: selected.projectPath, capcutLastPreflight: preflightRecord, capcutHistory: [...(Array.isArray(context.project.capcutHistory) ? context.project.capcutHistory : []), historyEntry].slice(-100) });
    await appendCapcutControlHistory({ tool: "speech-human", draftId: speechDraftId, ...historyEntry });
  } else {
    await updateProject(projectId, { capcutPath: selected.projectPath, capcutLastPreflight: preflightRecord }, { activate: true });
    await appendCapcutHistory(projectId, historyEntry);
    state = await readProject(projectId);
  }
  return Response.json({ mode, operationId, externalChange, project: selected, state, sourceSegments, segments, mapping, result });
}

async function applyCapcut(request, projectId) {
  return withProjectJob(projectId, "d’écriture CapCut", () => applyCapcutUnlocked(request, projectId));
}

async function applyCapcutSpeech(request, draftId) {
  const project = await capcutProjectByDraftId(draftId);
  return withCapcutControlLock(project.projectPath, () => applyCapcutUnlocked(request, null, draftId));
}

async function applyCapcutUnlocked(request, projectId, speechDraftId = null) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  if (payload?.confirm !== true) throw new HttpError("Confirmez explicitement l’écriture dans le brouillon CapCut.", 400);
  const mode = capcutOperationMode(payload?.mode);
  const context = speechDraftId ? await capcutSpeechContext(speechDraftId, null, { requireSource: true }) : await capcutContext(projectId);
  if (speechDraftId) {
    if (!["working-copy", "new-project"].includes(String(context.project.automationMode || "original-protected"))) {
      throw new HttpError("Le projet CapCut original est protégé. Créez d’abord une copie de travail avant toute écriture.", 409);
    }
    if (payload?.sourceMediaId && String(payload.sourceMediaId) !== String(context.sourceMediaId)) throw new HttpError("Le média demandé ne correspond plus au média enregistré dans l’analyse. Relancez le contrôle avant l’écriture.", 409);
    await assertCurrentSpeechAnalysis(context);
  }
  else assertCurrentAnalysis(context.project);
  const selected = selectCapcutProject(context, payload?.capcutPath, speechDraftId);
  const previousPreflight = context.project.capcutLastPreflight;
  const operationId = String(payload?.operationId || previousPreflight?.operationId || randomUUID());
  if (!previousPreflight || previousPreflight.mode !== mode || normalizePath(previousPreflight.projectPath) !== normalizePath(selected.projectPath)) {
    throw new HttpError("Le contrôle CapCut n’est plus disponible pour ce mode et ce brouillon. Relancez le contrôle avant l’écriture.", 409);
  }
  const sourceSegments = projectRemovalSegments(context.project, context.media.duration);
  if (!sourceSegments.length && mode === "remove") throw new HttpError("Aucun segment parlé à retirer n’est disponible.", 422);
  const preferredMaterialPath = context.match.best?.project?.projectPath && normalizePath(context.match.best.project.projectPath) === normalizePath(selected.projectPath)
    ? context.match.best.material?.path || ""
    : "";
  const material = selectCapcutMaterial(selected, context.project.sourceName, context.media.duration, preferredMaterialPath, speechDraftId ? context.sourceMediaId : "");
  const mapping = mapSourceRangesToTimelines(selected, sourceSegments, material?.path || "");
  const segments = mapping.ranges;
  if (!segments.length && (mode === "remove" || sourceSegments.length)) throw new HttpError("Aucun segment parlé de la source ne correspond à la piste vidéo du brouillon CapCut sélectionné.", 422);
  if (payload?.operationId && String(payload.operationId) !== String(previousPreflight.operationId || "")) {
    throw new HttpError("Le contrôle CapCut ne correspond plus à cette opération. Relancez le contrôle avant l’écriture.", 409);
  }
  const categoryRanges = mode === "separate" ? capcutCategoryRanges(context.project, selected, sourceSegments, material?.path || "") : null;
  const currentPreflight = await runCapcutOperation(mode, selected.projectPath, segments, false, true, categoryRanges);
  const currentFingerprint = capcutTimelineFingerprint(currentPreflight);
  if (!previousPreflight.timelineFingerprint || !currentFingerprint || previousPreflight.timelineFingerprint !== currentFingerprint) {
    throw new HttpError("Le projet CapCut a changé depuis le dernier contrôle. Aucun fichier n’a été écrit; relancez le contrôle.", 409, {
      expectedTimelineFingerprint: previousPreflight.timelineFingerprint || null,
      currentTimelineFingerprint: currentFingerprint || null,
    });
  }
  const result = await runCapcutOperation(mode, selected.projectPath, segments, true, false, categoryRanges);
  const lastRun = {
    at: new Date().toISOString(),
    operationId,
    operation: mode === "separate" ? "separate" : "remove-ripple",
    projectPath: selected.projectPath,
    backup: result.backup,
    originalDurationUs: result.original_duration_us,
    newDurationUs: result.new_duration_us,
    removedDurationUs: result.removed_duration_us,
    markedDurationUs: result.marked_duration_us,
    removedRangesUs: result.removed_ranges_us,
    createdTrackCount: result.created_track_count,
    categoryLabels: result.category_labels,
    categoryCount: result.category_count,
    categoryDurationUs: result.category_duration_us,
    timelineFilesUpdated: result.timeline_files_updated,
    timelineFingerprintBefore: result.timeline_fingerprint_before,
    timelineFingerprintAfter: result.timeline_fingerprint_after,
  };
  const historyEntry = capcutHistoryEntryFromApply({ operationId, mode, projectPath: selected.projectPath, result });
  let state;
  if (speechDraftId) {
    state = await updateCapcutSpeechState(speechDraftId, { capcutPath: selected.projectPath, capcutLastRun: lastRun, capcutLastPreflight: null, capcutHistory: [...(Array.isArray(context.project.capcutHistory) ? context.project.capcutHistory : []), historyEntry].slice(-100) });
    await appendCapcutControlHistory({ tool: "speech-human", draftId: speechDraftId, ...historyEntry });
  } else {
    await updateProject(projectId, { capcutPath: selected.projectPath, capcutLastRun: lastRun }, { activate: true });
    await appendCapcutHistory(projectId, historyEntry);
    state = await readProject(projectId);
  }
  return Response.json({ mode, operationId, project: selected, state, sourceSegments, segments, mapping, result });
}

function capcutKnownBackups(project) {
  const values = [
    project.capcutLastRun?.backup,
    project.capcutLastRestore?.backup,
    ...(Array.isArray(project.capcutHistory) ? project.capcutHistory.map((entry) => entry?.backup) : []),
  ];
  return new Set(values.filter(Boolean).map((value) => normalizePath(value)));
}

async function restoreCapcut(request, projectId) {
  return withProjectJob(projectId, "de restauration CapCut", () => restoreCapcutUnlocked(request, projectId));
}

async function restoreCapcutSpeech(request, draftId) {
  const project = await capcutProjectByDraftId(draftId);
  return withCapcutControlLock(project.projectPath, () => restoreCapcutUnlocked(request, null, draftId));
}

async function restoreCapcutUnlocked(request, projectId, speechDraftId = null) {
  let payload = {};
  try { payload = await request.json(); } catch { payload = {}; }
  if (payload?.confirm !== true) throw new HttpError("Confirmez explicitement la restauration de la sauvegarde CapCut.", 400);
  const speechContext = speechDraftId ? await capcutSpeechContext(speechDraftId, null, { requireSource: true }) : null;
  const project = speechContext ? speechContext.project : await readProject(projectId);
  if (!speechDraftId && project.status === "reset") throw new HttpError("Ce projet a été archivé.", 404);
  const requestedCapcutPath = String(payload?.capcutPath || "").trim();
  if (speechContext && requestedCapcutPath && normalizePath(requestedCapcutPath) !== normalizePath(speechContext.capcutProject.projectPath)) throw new HttpError("Le chemin de restauration ne correspond pas au brouillon CapCut sélectionné.", 409);
  const capcutPath = speechContext ? speechContext.capcutProject.projectPath : String(requestedCapcutPath || project.capcutPath || "").trim();
  const backup = String(payload?.backup || project.capcutLastRun?.backup || "").trim();
  if (!capcutPath || !backup) throw new HttpError("Aucune sauvegarde CapCut connue n’est disponible pour ce projet.", 409);
  if (!capcutKnownBackups(project).has(normalizePath(backup))) {
    throw new HttpError("Cette sauvegarde ne correspond pas à l’historique local de ce projet.", 403);
  }
  const result = await runCapcutRestore(capcutPath, backup);
  const operationId = randomUUID();
  const lastRestore = {
    at: new Date().toISOString(),
    operationId,
    projectPath: capcutPath,
    backup: result.backup,
    timelineFingerprintBefore: result.timeline_fingerprint_before,
    timelineFingerprintAfter: result.timeline_fingerprint_after,
  };
  const restoreEntry = {
    type: "restore",
    operationId,
    mode: "restore",
    projectPath: capcutPath,
    at: new Date().toISOString(),
    status: "verified",
    backup: result.backup,
    timelineFingerprintBefore: result.timeline_fingerprint_before,
    timelineFingerprintAfter: result.timeline_fingerprint_after,
  };
  let state;
  if (speechDraftId) {
    state = await updateCapcutSpeechState(speechDraftId, { capcutPath, capcutLastPreflight: null, capcutLastRun: null, capcutLastRestore: lastRestore, capcutHistory: [...(Array.isArray(project.capcutHistory) ? project.capcutHistory : []), restoreEntry].slice(-100) });
    await appendCapcutControlHistory({ tool: "speech-human", draftId: speechDraftId, ...restoreEntry });
  } else {
    await updateProject(projectId, { capcutPath, capcutLastPreflight: null, capcutLastRun: null, capcutLastRestore: lastRestore }, { activate: true });
    await appendCapcutHistory(projectId, restoreEntry);
    state = await readProject(projectId);
  }
  return Response.json({ operationId, ...(speechDraftId ? { project: await capcutProjectByDraftId(speechDraftId) } : {}), state, result });
}

async function prepareInput(formData) {
  const projectId = String(formData.get("projectId") || "").trim();
  if (!projectId) return { ...(await saveUpload(formData)), projectId: null, project: null };
  const project = await readProject(projectId);
  if (project.status === "reset") throw new HttpError("Ce projet a été réinitialisé. Importez une nouvelle vidéo pour continuer.", 409);
  const inputPath = projectFilePath(projectId, project.sourceFile);
  if (!existsSync(inputPath)) throw new HttpError("La vidéo source du projet est introuvable.", 404);
  return { tempDir: await mkdtemp(path.join(os.tmpdir(), "track-content-speech-")), inputPath, projectId, project };
}

async function saveUpload(formData) {
  const uploaded = formData.get("video");
  validateUploadedVideo(uploaded);
  const tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-speech-"));
  const inputPath = path.join(tempDir, "source-video");
  try {
    await pipeline(Readable.fromWeb(uploaded.stream()), createWriteStream(inputPath));
    return { tempDir, inputPath };
  } catch (error) {
    await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

async function saveReferenceSubtitle(formData, tempDir, project = null) {
  const uploaded = formData.get("referenceSubtitle");
  if (uploaded instanceof File && uploaded.size > 0) {
    if (uploaded.size > 10 * 1024 * 1024) throw new HttpError("Le fichier de sous-titres doit faire moins de 10 Mo.", 413);
    if (!/\.(srt|vtt)$/i.test(String(uploaded.name || ""))) throw new HttpError("Le fichier de référence doit être un SRT ou un VTT.", 400);
    const subtitlePath = path.join(tempDir, "reference-subtitle" + (String(uploaded.name).toLowerCase().endsWith(".vtt") ? ".vtt" : ".srt"));
    await pipeline(Readable.fromWeb(uploaded.stream()), createWriteStream(subtitlePath));
    return subtitlePath;
  }
  if (project?.referenceSubtitle?.file) {
    const storedPath = projectFilePath(project.projectId, project.referenceSubtitle.file);
    if (existsSync(storedPath)) {
      const subtitlePath = path.join(tempDir, `reference-subtitle${path.extname(storedPath)}`);
      await copyFile(storedPath, subtitlePath);
      return subtitlePath;
    }
  }
  return null;
}

function parseAssistantOptions(value, { subtitleProvided = false } = {}) {
  let parsed = {};
  try { parsed = JSON.parse(String(value || "{}")); } catch { parsed = {}; }
  return {
    // These checks are part of the automatic analysis contract. The client
    // cannot disable them; unavailable executables simply fall back safely.
    mediaInfo: true,
    sceneDetection: true,
    visualHuman: true,
    subtitleSync: subtitleProvided || Boolean(parsed?.subtitleSync),
  };
}

function assistantReport(key, name, status, detail) {
  return { key, name, status, detail };
}

async function runAutomationAssistants({ options, inputPath, subtitlePath, tempDir, media, resources, analysisRange }) {
  const reports = [];
  let updatedMedia = media;
  let sceneBoundaries = [];
  let subtitleSegments = [];
  let visualRanges = [];
  let visualAnalysis = null;

  if (!options.mediaInfo) {
    reports.push(assistantReport("mediaInfo", "MediaInfo", "not-selected", "Contrôle désactivé pour garder l’analyse rapide."));
  } else {
    const command = resolveMediaInfoCommand();
    if (!command) reports.push(assistantReport("mediaInfo", "MediaInfo", "unavailable", "Commande introuvable ; l’inspection FFmpeg reste utilisée."));
    else {
      try {
        const result = await runCommand(command, ["--Output=JSON", inputPath], tempDir, { resources });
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
        sceneBoundaries = await detectScenes(inputPath, tempDir, runner, resources);
        reports.push(assistantReport("sceneDetection", "PySceneDetect", "used", `${sceneBoundaries.length} changement${sceneBoundaries.length > 1 ? "s" : ""} de plan utilisé${sceneBoundaries.length > 1 ? "s" : ""} pour sécuriser les raccords.`));
      } catch (error) {
        reports.push(assistantReport("sceneDetection", "PySceneDetect", "unavailable", `Détection impossible ; les limites Whisper sont conservées (${shortError(error)}).`));
      }
    }
  }

  if (!options.visualHuman) {
    reports.push(assistantReport("visualHuman", "Détection humaine", "not-selected", "La présence humaine n’est pas recherchée."));
  } else {
    try {
      const sampleFps = Math.max(0.25, Math.min(2, Number(process.env.VISUAL_HUMAN_SAMPLE_FPS || 1)));
      visualAnalysis = await detectVisibleHumanSegments({
        inputPath,
        tempDir,
        ffmpeg: resolveFfmpegCommand(),
        sampleFps,
        confidence: 0.42,
        startTime: analysisRange?.startSeconds ?? 0,
        duration: analysisRange?.durationSeconds ?? null,
      });
      visualRanges = visualAnalysis.ranges || [];
      if (visualAnalysis.status === "used") {
        reports.push(assistantReport(
          "visualHuman",
          "Détection humaine",
          "used",
          `${visualRanges.length} plage${visualRanges.length > 1 ? "s" : ""} où une personne est visible · ${visualAnalysis.sampleCount} images échantillonnées · ${Number(visualAnalysis.elapsedSeconds || 0).toFixed(1)} s.`,
        ));
      } else {
        reports.push(assistantReport("visualHuman", "Détection humaine", "unavailable", "Modèle ONNX ou environnement CPU introuvable ; les seules paroles confirmées seront retirées."));
      }
    } catch (error) {
      reports.push(assistantReport("visualHuman", "Détection humaine", "unavailable", `Détection impossible ; les paroles confirmées restent utilisables (${shortError(error)}).`));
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
        await runCommand(runner.command, args, tempDir, { resources });
        subtitleSegments = parseSubtitleSegments(await readFile(syncedPath, "utf8"));
        reports.push(assistantReport("subtitleSync", "FFsubsync", "used", `${subtitleSegments.length} plage${subtitleSegments.length > 1 ? "s" : ""} synchronisée${subtitleSegments.length > 1 ? "s" : ""} pour contrôler les segments ambigus.`));
      } catch (error) {
        reports.push(assistantReport("subtitleSync", "FFsubsync", "unavailable", `Synchronisation impossible ; la transcription locale reste utilisée (${shortError(error)}).`));
      }
    }
  }

  return { reports, media: updatedMedia, sceneBoundaries, subtitleSegments, visualRanges, visualAnalysis };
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

async function detectScenes(inputPath, tempDir, runner, resources) {
  if (runner.mode === "python") {
    const script = "import json,sys; from scenedetect import detect, ContentDetector; scenes=detect(sys.argv[1], ContentDetector(), show_progress=False); print(json.dumps([[float(a.get_seconds()), float(b.get_seconds())] for a,b in scenes]))";
    const result = await runCommand(runner.command, ["-c", script, inputPath], tempDir, { resources });
    return normalizeScenePairs(JSON.parse(result.stdout.trim().split(/\r?\n/).filter(Boolean).at(-1) || "[]"));
  }
  const outputDir = path.join(tempDir, "pyscenedetect");
  await mkdir(outputDir, { recursive: true });
  await runCommand(runner.command, ["-i", inputPath, "-o", outputDir, "detect-content", "list-scenes"], tempDir, { resources });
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

async function hashFile(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

function buildAnalysisFingerprint(sourceHash, settings, engine) {
  return createHash("sha256")
    .update(JSON.stringify({ sourceHash, settings, engine, analysisVersion: SPEECH_ANALYSIS_VERSION }))
    .digest("hex");
}

function buildDecisionFingerprint(segments) {
  return createHash("sha256")
    .update(JSON.stringify((Array.isArray(segments) ? segments : []).map((segment) => ({
      start: Number(segment?.start) || 0,
      end: Number(segment?.end) || 0,
      review: segment?.review === "keep" ? "keep" : "remove",
    }))))
    .digest("hex");
}

function buildRemovalFingerprint(segments) {
  return createHash("sha256")
    .update(JSON.stringify((Array.isArray(segments) ? segments : []).map((segment) => ({
      start: Number(segment?.start) || 0,
      end: Number(segment?.end) || 0,
    }))))
    .digest("hex");
}

async function inspectMedia(inputPath, command) {
  const result = spawnSync(command, ["-hide_banner", "-i", inputPath], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  const output = `${result.stdout || ""}\n${result.stderr || ""}`;
  const durationMatch = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  const duration = durationMatch ? Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3]) : 0;
  const videoMatch = output.match(/Video:.*?(\d{2,5})x(\d{2,5})/is);
  return { duration, hasVideo: /Video:/i.test(output), hasAudio: /Audio:/i.test(output), width: videoMatch ? Number(videoMatch[1]) : 0, height: videoMatch ? Number(videoMatch[2]) : 0 };
}

function choosePreviewCodec(command) {
  const result = spawnSync(command, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  const encoders = `${result.stdout || ""}\n${result.stderr || ""}`;
  if (/\blibx264\b/.test(encoders)) return "libx264";
  if (/\bh264_mf\b/.test(encoders)) return "h264_mf";
  return "mpeg4";
}

function finiteNumber(value, fallback = 0) {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
}

function compactNumber(value) {
  return Number(finiteNumber(value).toFixed(6));
}

function buildPreviewFilter(keptSegments, hasAudio) {
  const intervals = keptSegments.map((segment) => ({ start: compactNumber(segment.start), end: compactNumber(segment.end) }));
  const videoLabels = [];
  const audioLabels = [];
  const chains = [];
  intervals.forEach((interval, index) => {
    const videoLabel = `v${index}`;
    chains.push(`[0:v]trim=start=${interval.start}:end=${interval.end},setpts=PTS-STARTPTS[${videoLabel}]`);
    videoLabels.push(`[${videoLabel}]`);
    if (hasAudio) {
      const audioLabel = `a${index}`;
      chains.push(`[0:a]atrim=start=${interval.start}:end=${interval.end},asetpts=PTS-STARTPTS[${audioLabel}]`);
      audioLabels.push(`[${audioLabel}]`);
    }
  });
  const concatInputs = intervals.map((_, index) => `${videoLabels[index]}${hasAudio ? audioLabels[index] : ""}`).join("");
  chains.push(`${concatInputs}concat=n=${intervals.length}:v=1:a=${hasAudio ? 1 : 0}[vout]${hasAudio ? "[aout]" : ""}`);
  return chains.join(";");
}

async function renderHandoffPreview({ command, inputPath, outputPath, keptSegments, hasAudio, cwd }) {
  if (!keptSegments.length) return false;
  const codec = choosePreviewCodec(command);
  const filter = buildPreviewFilter(keptSegments, hasAudio);
  const args = ["-hide_banner", "-loglevel", "error", "-y", "-i", inputPath, "-filter_complex", filter, "-map", "[vout]"];
  if (hasAudio) args.push("-map", "[aout]");
  args.push("-c:v", codec, ...(codec === "libx264" ? ["-crf", "24"] : ["-b:v", "4M"]), "-pix_fmt", "yuv420p");
  if (codec === "libx264") args.push("-preset", "ultrafast");
  if (hasAudio) args.push("-c:a", "aac", "-b:a", "128k");
  args.push("-movflags", "+faststart", outputPath);
  await runCommand(command, args, cwd);
  return true;
}

function bundleMediaName(sourcePath) {
  const extension = path.extname(sourcePath).toLowerCase() || ".mp4";
  return `source${extension}`;
}

async function analyzeSpeech(request) {
  const formData = await request.formData();
  const draftId = String(formData.get("draftId") || "").trim();
  if (draftId) {
    const sourceMediaId = String(formData.get("sourceMediaId") || "").trim();
    if (!sourceMediaId) throw new HttpError("Sélectionnez une vidéo du brouillon CapCut avant l’analyse.", 409);
    const project = await capcutProjectByDraftId(draftId);
    return withCapcutControlLock(project.projectPath, () => analyzeSpeechForm(formData, { draftId, sourceMediaId }));
  }
  throw new HttpError("Cette analyse autonome est désactivée. Sélectionnez d’abord un brouillon CapCut réel.", 410);
}

async function analyzeSpeechForm(formData, {
  draftId = null,
  sourceMediaId = null,
  sessionDirectory = null,
  sourcePath = null,
  workingDirectory = null,
  allowNoAudio = false,
  sourceRange = null,
} = {}) {
  let tempDir = null;
  try {
    const saved = draftId
      ? await (async () => {
        const context = await capcutSpeechContext(draftId, sourceMediaId, { requireSource: true });
        tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-capcut-speech-"));
        return { tempDir, inputPath: context.inputPath, projectId: null, project: null, speechState: context.project, capcutProject: context.capcutProject, draftId, sourceMediaId: context.sourceMediaId };
      })()
      : sourcePath
        ? {
          tempDir: workingDirectory
            ? await (async () => {
              await mkdir(workingDirectory, { recursive: false });
              return workingDirectory;
            })()
            : await mkdtemp(path.join(os.tmpdir(), "track-content-composition-speech-")),
          inputPath: sourcePath,
          projectId: null,
          project: null,
          speechState: null,
          capcutProject: null,
          draftId: null,
          sourceMediaId: null,
        }
      : sessionDirectory
        ? { tempDir: await mkdtemp(path.join(os.tmpdir(), "track-content-capcut-session-analysis-")), inputPath: path.join(sessionDirectory, "source-video"), projectId: null, project: null, speechState: null, capcutProject: null, draftId: null, sourceMediaId: null }
        : await prepareInput(formData);
    tempDir = saved.tempDir;
    const command = resolveFfmpegCommand();
    const engine = engineStatus();
    let media = await inspectMedia(saved.inputPath, command);
    if (!media.hasVideo || !Number.isFinite(media.duration) || media.duration <= 0) {
      throw new HttpError("Le fichier source ne contient pas de vidéo exploitable.", 422);
    }
    let analysisRange = null;
    if (sourceRange) {
      const startSeconds = Number(sourceRange.startSeconds);
      const requestedDurationSeconds = Number(sourceRange.durationSeconds);
      if (!Number.isFinite(startSeconds) || startSeconds < 0
          || !Number.isFinite(requestedDurationSeconds) || requestedDurationSeconds <= 0
          || startSeconds >= media.duration) {
        throw new HttpError("La portion source du clip sélectionné est invalide ou vide.", 422);
      }
      if (startSeconds + requestedDurationSeconds > media.duration + 0.5) {
        throw new HttpError("La portion source du clip dépasse la durée réelle de la vidéo.", 422);
      }
      analysisRange = {
        startSeconds,
        durationSeconds: Math.min(requestedDurationSeconds, media.duration - startSeconds),
      };
    }
    if (!media.hasAudio) {
      if (!allowNoAudio) throw new HttpError("Cette vidéo ne contient pas de piste audio exploitable.", 422);
      const sourceHash = await hashFile(saved.inputPath);
      return Response.json({ analysis: {
        analysisVersion: SPEECH_ANALYSIS_VERSION,
        sourceHash,
        duration: media.duration,
        segments: [],
        warnings: [analysisRange
          ? "Aucune piste audio exploitable : aucune parole ne peut être détectée dans le clip sélectionné. Il sera placé dans Reste."
          : "Aucune piste audio exploitable : aucune parole ne peut être détectée. Le clip entier sera classé dans Reste."],
        assistants: [],
        visualHuman: { status: "not-needed-no-audio", sampleFps: null, sampleCount: 0, positiveCount: 0, rangeCount: 0, elapsedSeconds: 0 },
        engine: "FFmpeg",
      } });
    }
    if (!engine.ready) throw new HttpError("Le moteur local n’est pas configuré. Vérifiez whisper.cpp et ses modèles avant de relancer l’analyse.", 503);
    const referenceSubtitle = await saveReferenceSubtitle(formData, tempDir, saved.project);
    const assistantOptions = sourceRange
      ? { mediaInfo: false, sceneDetection: false, visualHuman: true, subtitleSync: false }
      : parseAssistantOptions(formData.get("assistants"), { subtitleProvided: Boolean(referenceSubtitle) });
    const analysisResources = sourcePath
      ? { profile: "render", memoryMiB: 6144, cpuThreads: 2, locks: ["heavy-render"] }
      : undefined;
    const assistants = await runAutomationAssistants({ options: assistantOptions, inputPath: saved.inputPath, subtitlePath: referenceSubtitle, tempDir, media, resources: analysisResources, analysisRange });
    media = assistants.media;

    const sensitivity = String(formData.get("sensitivity") || "prudent");
    if (!SENSITIVITIES.has(sensitivity)) throw new HttpError("Le niveau de sensibilité est invalide.", 400);
    // The three-track plan classifies confirmed speech by visual context.
    // Visual-only intervals are not speech and therefore belong to RESTE.
    const keepAmbiguous = String(formData.get("keepAmbiguous") || "true") === "true";
    const mergeShortGaps = String(formData.get("mergeShortGaps") || "true") === "true";
    let speechSegments = await detectSpeechSegments({
      inputPath: saved.inputPath,
      tempDir,
      command,
      engine,
      media,
      sensitivity,
      keepAmbiguous,
      mergeShortGaps,
      suffix: "analysis",
      resources: analysisResources,
      analysisRange,
    });
    if (assistants.sceneBoundaries.length) speechSegments = snapSpeechSegmentsToScenes(speechSegments, assistants.sceneBoundaries);
    if (assistants.subtitleSegments.length) speechSegments = alignSegmentsWithSubtitles(speechSegments, assistants.subtitleSegments);
    const localizedSegments = splitSpeechByVisualContext(
      speechSegments,
      assistants.visualRanges,
      analysisRange?.durationSeconds ?? media.duration,
      assistants.visualAnalysis?.status,
    );
    const segments = analysisRange
      ? localizedSegments.map((segment) => ({
        ...segment,
        start: segment.start + analysisRange.startSeconds,
        end: segment.end + analysisRange.startSeconds,
      }))
      : localizedSegments;
    const warnings = [];
    warnings.push(assistants.visualAnalysis?.status === "used"
      ? "Chaque parole confirmée est classée selon le contexte visuel : humain visible ou absence de détection humaine. Le reste de la vidéo reste dans la troisième piste."
      : engine.inaReady
        ? "Détection humaine indisponible : le mode trois pistes restera bloqué jusqu’à une nouvelle analyse visuelle."
        : "Détection humaine et inaSpeechSegmenter indisponibles : le mode trois pistes restera bloqué jusqu’à une nouvelle analyse visuelle.");
    if (!engine.vadReady) warnings.push("Le modèle Silero VAD n’est pas configuré : les activités sonores non confirmées sont conservées par prudence et la précision des limites sera moins bonne.");
    if (assistants.visualAnalysis?.status !== "used") warnings.push("La détection humaine n’a pas pu être exécutée : les plages parlées sont conservées dans l’analyse, mais ne peuvent pas être classées en trois pistes.");
    if (!segments.length) warnings.push(analysisRange
      ? "Aucune parole confirmée dans le clip sélectionné : toute sa durée ira dans la piste RESTE."
      : "Aucune parole confirmée : toute la vidéo sera placée dans la piste RESTE.");
    if (segments.some((segment) => ((segment.confidence || 0) < 0.65 || segment.confidenceEstimated))) warnings.push("Certains segments parlés ont une confiance estimée ou modérée : vérifiez la timeline avant l’export.");
    const reports = [...assistants.reports, engine.inaReady
      ? assistantReport("inaSpeechSegmenter", "inaSpeechSegmenter", "used", "Classification parole/musique/bruit utilisée comme filtre avant la décision Whisper.")
      : assistantReport("inaSpeechSegmenter", "inaSpeechSegmenter", "unavailable", "Environnement Python 3.13 CPU indisponible ; le moteur existant reste utilisé sans ce filtre.")];
    const engineLabel = engine.inaReady ? "inaSpeechSegmenter (speech/music/noise) + " : "";
    const vadLabel = engine.vadReady ? "Silero VAD + " : "";
    const requestSignature = String(formData.get("requestSignature") || "").trim();
    const sourceHash = await hashFile(saved.inputPath);
    const analysisFingerprint = buildAnalysisFingerprint(sourceHash, {
      sensitivity,
      keepAmbiguous,
      mergeShortGaps,
      assistants: assistantOptions,
    }, {
      whisperCommand: engine.whisperCommand,
      whisperModel: engine.whisperModel,
      vadModel: engine.vadModel,
      inaPython: engine.inaPython,
      inaScript: engine.inaScript,
    });
    const analysis = {
      analysisVersion: SPEECH_ANALYSIS_VERSION,
      ...(saved.sourceMediaId ? { sourceMediaId: saved.sourceMediaId } : {}),
      ...(requestSignature ? { requestSignature } : {}),
      sourceHash,
      analysisFingerprint,
      duration: media.duration,
      segments,
      warnings,
      assistants: reports,
      visualHuman: assistants.visualAnalysis ? {
        status: assistants.visualAnalysis.status,
        sampleFps: assistants.visualAnalysis.sampleFps || null,
        sampleCount: assistants.visualAnalysis.sampleCount || 0,
        positiveCount: assistants.visualAnalysis.positiveCount || 0,
        rangeCount: assistants.visualRanges.length,
        elapsedSeconds: assistants.visualAnalysis.elapsedSeconds || 0,
      } : { status: "unavailable", sampleFps: null, sampleCount: 0, positiveCount: 0, rangeCount: 0, elapsedSeconds: 0 },
      engine: `${engineLabel}whisper.cpp + ${vadLabel}FFmpeg`,
    };
    if (saved.projectId) {
      await updateProject(saved.projectId, {
        status: "active",
        analysis,
        editableSegments: segments.map((segment) => ({ ...segment, review: "remove" })),
        reviewApproved: false,
        sensitivity,
        keepAmbiguous,
        mergeShortGaps,
        assistants: assistantOptions,
        capcutLastPreflight: null,
        capcutLastRun: null,
      });
    } else if (saved.draftId) {
      await updateCapcutSpeechState(saved.draftId, {
        sourceMediaId: saved.sourceMediaId,
        sourcePath: saved.inputPath,
        sourceName: path.basename(saved.inputPath),
        analysis,
        editableSegments: segments.map((segment) => ({ ...segment, review: "remove" })),
        reviewApproved: false,
        reviewFingerprint: null,
        sensitivity,
        keepAmbiguous,
        mergeShortGaps,
        assistants: assistantOptions,
        capcutLastPreflight: null,
        capcutLastRun: null,
      });
    }
    return Response.json({ analysis });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

// Keep the existing server export available to callers while the Desktop
// runner imports the isolated local analyzer directly, without loading any
// CapCut service or development-only ffmpeg-static dependency.
export { analyzeCompositionSpeechFile } from "./speech-composition-analysis.mjs";

async function detectInaSegments({ inputPath, tempDir, command, engine, suffix, resources }) {
  if (!engine.inaReady || !engine.inaPython || !engine.inaScript) {
    return null;
  }
  const outputPath = path.join(tempDir, `${suffix}-ina.json`);
  try {
    await runCommand(engine.inaPython, [engine.inaScript, "--input", inputPath, "--output", outputPath, "--ffmpeg", command, "--batch-size", "16"], tempDir, { resources });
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

async function detectSpeechSegments({ inputPath, tempDir, command, engine, media, sensitivity, keepAmbiguous, mergeShortGaps, suffix, resources, analysisRange }) {
  if (!media.hasAudio) return [];
  const audioPath = path.join(tempDir, `${suffix}.wav`);
  const extractArgs = ["-hide_banner", "-loglevel", "error", "-y"];
  if (analysisRange) extractArgs.push("-ss", String(analysisRange.startSeconds));
  extractArgs.push("-i", inputPath);
  if (analysisRange) extractArgs.push("-t", String(analysisRange.durationSeconds));
  extractArgs.push("-map", "0:a:0", "-vn", "-ac", "1", "-ar", "" + 16000, "-c:a", "pcm_s16le", audioPath);
  await runCommand(command, extractArgs, tempDir, { resources });
  const inaSegments = await detectInaSegments({ inputPath: audioPath, tempDir, command, engine, suffix, resources });
  const outputPrefix = path.join(tempDir, `${suffix}-transcription`);
  const musicPresent = true;
  await runCommand(engine.whisperCommand, buildWhisperArgs({ engine, audioPath, outputPrefix, sensitivity, keepAmbiguous, musicPresent }), tempDir, { resources });
  const raw = JSON.parse(await readFile(`${outputPrefix}.json`, "utf8"));
  const confirmedSpeech = normalizeSegments(raw, analysisRange?.durationSeconds ?? media.duration, sensitivity, musicPresent, keepAmbiguous, mergeShortGaps, engine.vadReady);
  return inaSegments ? restrictSegmentsToInaSpeech(confirmedSpeech, inaSegments) : confirmedSpeech;
}

function buildWhisperArgs({ engine, audioPath, outputPrefix, sensitivity, keepAmbiguous, musicPresent }) {
  // Whisper is used as a speech confirmer, not as a generic sound detector.
  // Suppressing non-speech tokens and decoder fallback reduces music/ambience
  // hallucinations before the stricter post-filter runs.
  const args = ["-m", engine.whisperModel, "-f", audioPath, "-ojf", "-of", outputPrefix, "-l", "auto", "-t", "2", "-np", "-nf", "-sns", "-tp", "0.0", "-nth", musicPresent ? "0.45" : "0.60"];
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

async function exportTimelinePack(request) {
  const formData = await request.formData();
  const projectId = String(formData.get("projectId") || "").trim();
  if (!projectId) throw new HttpError("Un projet local est nécessaire pour exporter le pack de montage.", 400);
  return withProjectJob(projectId, "d’export", () => exportTimelinePackForm(formData));
}

async function exportTimelinePackForm(formData) {
  let tempDir = null;
  try {
    const projectId = String(formData.get("projectId") || "").trim();
    if (!projectId) throw new HttpError("Un projet local est nécessaire pour exporter le pack de montage.", 400);
    const exportFormat = String(formData.get("exportFormat") || "zip").trim();
    if (!EXPORT_FORMATS.has(exportFormat)) throw new HttpError("Le format d’export demandé est inconnu.", 400);
    const saved = await prepareInput(formData);
    tempDir = saved.tempDir;
    const project = saved.project;
    if (!project) throw new HttpError("Le projet vidéo local est introuvable.", 404);
    const requestedAnalysisVersion = String(formData.get("analysisVersion") || "").trim();
    if (!project.analysis || requestedAnalysisVersion !== SPEECH_ANALYSIS_VERSION || project.analysis.analysisVersion !== requestedAnalysisVersion) {
      throw new HttpError("Cette analyse est ancienne ou absente. Relancez l’analyse avant l’export.", 409);
    }
    if (String(formData.get("manualReview") || "false") !== "true") {
      throw new HttpError("Validez la timeline manuellement avant l’export.", 409);
    }
    if (project.reviewApproved !== true) throw new HttpError("La validation de la timeline n’est pas enregistrée côté serveur.", 409);

    const command = resolveFfmpegCommand();
    const media = await inspectMedia(saved.inputPath, command);
    const duration = media.duration || Number(project.analysis.duration) || 0;
    if (!duration) throw new HttpError("La durée de la vidéo source est introuvable.", 422);

    const editableValue = String(formData.get("editableSegments") || "");
    const editableSegments = editableValue
      ? parseEditableSegments(editableValue, duration)
      : parseEditableSegments(JSON.stringify(project.editableSegments || []), duration);
    const analysisFingerprint = String(formData.get("analysisFingerprint") || "").trim();
    if (!analysisFingerprint || analysisFingerprint !== String(project.analysis.analysisFingerprint || "")) {
      throw new HttpError("L’analyse affichée ne correspond plus à celle du projet. Relancez l’analyse.", 409);
    }
    const sourceHash = await hashFile(saved.inputPath);
    if (!project.analysis.sourceHash || sourceHash !== project.analysis.sourceHash) {
      throw new HttpError("Le rush source a changé depuis l’analyse. Relancez l’analyse avant l’export.", 409);
    }
    if (!project.reviewFingerprint || buildDecisionFingerprint(editableSegments) !== project.reviewFingerprint) {
      throw new HttpError("Les décisions exportées ne correspondent pas à la validation enregistrée. Validez à nouveau la timeline.", 409);
    }
    const approvedRemovedSegments = editableSegments
      .filter((segment) => segment.review !== "keep")
      .map(({ start, end }) => ({ start, end }));
    const removalValue = String(formData.get("segments") || "");
    if (removalValue) {
      const requestedRemovedSegments = parseSegments(removalValue, duration);
      if (buildRemovalFingerprint(requestedRemovedSegments) !== buildRemovalFingerprint(approvedRemovedSegments)) {
        throw new HttpError("Les segments à supprimer ne correspondent pas aux décisions validées. Validez à nouveau la timeline.", 409);
      }
    }
    const removedSegments = approvedRemovedSegments;
    const keptSegments = buildNonSpeechSegments(duration, removedSegments);

    const generatedAt = new Date().toISOString();
    const sourcePath = saved.inputPath;
    const sourceName = project.sourceName || path.basename(sourcePath);
    const timelineFile = "output/timeline.otio";
    const decisionsFile = "output/decisions.json";
    const manifestFile = "output/manifest.json";
    const outputDirectory = path.join(projectDirectory(projectId), "output");
    const handoffDirectory = path.join(outputDirectory, "handoff");
    const handoffMediaDirectory = path.join(handoffDirectory, "media");
    const handoffMediaName = bundleMediaName(sourcePath);
    const handoffMediaPath = path.join(handoffMediaDirectory, handoffMediaName);
    const handoffTimelineFile = "output/handoff/timeline.otio";
    const handoffOtiozFile = "output/handoff/timeline.otioz";
    const handoffPreviewFile = "output/handoff/preview.mp4";
    const handoffSubtitlesFile = "output/handoff/subtitles.srt";
    const handoffZipFile = "output/handoff.zip";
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
      timelineLabel: "Kdenlive",
    });
    const portableTimeline = buildOtioTimeline({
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
      mediaReferencePath: `media/${handoffMediaName}`,
      timelineLabel: "portable · Resolve · Premiere · Avid",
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
      handoff: {
        profiles: [
          { key: "kdenlive", editor: "Kdenlive", timeline_file: timelineFile, media_policy: "chemin absolu local" },
          { key: "portable-professional", editor: "DaVinci Resolve / Premiere Pro 26.3+ / Avid Media Composer 2025.6+", timeline_file: handoffTimelineFile, otioz_file: handoffOtiozFile, media_policy: "média source inclus dans le dossier handoff/media" },
          { key: "practical-preview", editor: "Movavi / PowerDirector / VideoStudio / CapCut", preview_file: handoffPreviewFile, subtitles_file: handoffSubtitlesFile, media_policy: "MP4 aplati + SRT" },
        ],
      },
    });
    await mkdir(outputDirectory, { recursive: true });
    await mkdir(handoffMediaDirectory, { recursive: true });
    await copyFile(sourcePath, handoffMediaPath);
    const timelineBuffer = Buffer.from(`${JSON.stringify(timeline, null, 2)}\n`, "utf8");
    const portableTimelineBuffer = Buffer.from(`${JSON.stringify(portableTimeline, null, 2)}\n`, "utf8");
    const decisionsBuffer = Buffer.from(`${JSON.stringify(decisions, null, 2)}\n`, "utf8");
    const referenceSubtitlePath = project.referenceSubtitle?.file
      ? projectFilePath(projectId, project.referenceSubtitle.file)
      : null;
    const referenceSubtitleContent = referenceSubtitlePath && existsSync(referenceSubtitlePath)
      ? await readFile(referenceSubtitlePath, "utf8")
      : "";
    const subtitlesBuffer = Buffer.from(`${buildCompactSrt({ referenceContent: referenceSubtitleContent, analysisSegments: editableSegments, keptSegments })}\n`, "utf8");
    const premiereXmlBuffer = Buffer.from(buildPremiereXml({ sourcePath: handoffMediaPath, sourceName: handoffMediaName, duration, keptSegments }), "utf8");
    const edlBuffer = Buffer.from(buildPremiereEdl({ sourceName: handoffMediaName, keptSegments }), "utf8");
    const previewPath = projectFilePath(projectId, handoffPreviewFile);
    await rm(previewPath, { force: true }).catch(() => undefined);
    const previewTemporaryPath = path.join(handoffDirectory, `preview-${randomUUID()}.mp4`);
    let previewCreated = false;
    try {
      previewCreated = await renderHandoffPreview({
        command,
        inputPath: sourcePath,
        outputPath: previewTemporaryPath,
        keptSegments,
        hasAudio: media.hasAudio,
        cwd: handoffDirectory,
      });
      if (previewCreated) await rename(previewTemporaryPath, previewPath);
    } finally {
      await rm(previewTemporaryPath, { force: true }).catch(() => undefined);
    }
    const handoffManifest = {
      ...manifest,
      timeline_file: "timeline.otio",
      decisions_file: "decisions.json",
      manifest_file: "manifest.json",
      handoff: {
        ...manifest.handoff,
        pack_root: ".",
        profiles: [
          { key: "kdenlive", editor: "Kdenlive", timeline_file: "timeline-kdenlive.otio", media_policy: "chemin absolu local du projet original" },
          { key: "portable-professional", editor: "DaVinci Resolve / Premiere Pro 26.3+ / Avid Media Composer 2025.6+", timeline_file: "timeline.otio", otioz_file: "timeline.otioz", media_policy: "média source inclus dans media/" },
          { key: "premiere-legacy", editor: "Premiere Pro 2023 et versions anciennes", xml_file: "timeline-premiere.xml", edl_file: "timeline.edl", media_policy: "XML avec vidéo/audio ; EDL de secours avec coupes A/V" },
          { key: "practical-preview", editor: "Movavi / PowerDirector / VideoStudio / CapCut", preview_file: previewCreated ? "preview.mp4" : null, subtitles_file: "subtitles.srt", media_policy: "MP4 aplati + SRT" },
        ],
        media_file: `media/${handoffMediaName}`,
        preview_file: previewCreated ? "preview.mp4" : null,
        subtitles_file: "subtitles.srt",
        otioz_file: "timeline.otioz",
        notes: [
          "timeline.otio est la timeline portable avec média relatif.",
          "timeline.otioz suit la structure OTIOZ 1.0.0 et contient le média source.",
          "preview.mp4 est un aperçu des passages conservés ; ajoutez les titres, effets et réglages finaux dans l’éditeur choisi.",
          referenceSubtitleContent ? "subtitles.srt provient du fichier de référence, recalé sur les passages conservés." : "subtitles.srt est généré à partir des décisions conservées ; il peut être vide si toutes les paroles sont supprimées.",
        ],
      },
    };
    const handoffManifestBuffer = Buffer.from(`${JSON.stringify(handoffManifest, null, 2)}\n`, "utf8");
    const readmeBuffer = Buffer.from(buildHandoffReadme({
      projectId,
      sourceName,
      files: [
        "timeline-kdenlive.otio",
        "timeline.otio",
          "timeline.otioz",
          "timeline-premiere.xml",
          "timeline.edl",
        "preview.mp4",
        "subtitles.srt",
        "manifest.json",
        "decisions.json",
        `media/${handoffMediaName}`,
      ],
    }), "utf8");
    const sourceBuffer = await readFile(handoffMediaPath);
    const previewBuffer = previewCreated ? await readFile(previewPath) : null;
    const otiozBuffer = createZip([
      { name: "version.txt", data: "1.0.0\n" },
      { name: "content.otio", data: portableTimelineBuffer },
      { name: `media/${handoffMediaName}`, data: sourceBuffer, compress: false },
    ]);
    const handoffZipBuffer = createZip([
      { name: "timeline-kdenlive.otio", data: timelineBuffer },
      { name: "timeline.otio", data: portableTimelineBuffer },
      { name: "timeline.otioz", data: otiozBuffer, compress: false },
      { name: "timeline-premiere.xml", data: premiereXmlBuffer },
      { name: "timeline.edl", data: edlBuffer },
      { name: "decisions.json", data: decisionsBuffer },
      { name: "manifest.json", data: handoffManifestBuffer },
      { name: "subtitles.srt", data: subtitlesBuffer },
      { name: "README.md", data: readmeBuffer },
      { name: `media/${handoffMediaName}`, data: sourceBuffer, compress: false },
      ...(previewBuffer ? [{ name: "preview.mp4", data: previewBuffer, compress: false }] : []),
    ]);
    await writeFileAtomic(projectFilePath(projectId, timelineFile), timelineBuffer);
    await writeFileAtomic(projectFilePath(projectId, decisionsFile), decisionsBuffer);
    await writeFileAtomic(projectFilePath(projectId, manifestFile), `${JSON.stringify({ ...manifest, manifest_file: manifestFile }, null, 2)}\n`, "utf8");
    await writeFileAtomic(path.join(handoffDirectory, "timeline.otio"), portableTimelineBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "timeline-kdenlive.otio"), timelineBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "timeline.otioz"), otiozBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "timeline-premiere.xml"), premiereXmlBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "timeline.edl"), edlBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "decisions.json"), decisionsBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "manifest.json"), handoffManifestBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "subtitles.srt"), subtitlesBuffer);
    await writeFileAtomic(path.join(handoffDirectory, "README.md"), readmeBuffer);
    await writeFileAtomic(path.join(outputDirectory, "handoff.zip"), handoffZipBuffer);
    await updateProject(projectId, { status: "active", timelineFile, decisionsFile, handoffFile: handoffZipFile });

    const exportArtifacts = {
      zip: { data: handoffZipBuffer, contentType: "application/zip", filename: `montage-${projectId}.zip` },
      "kdenlive-otio": { data: timelineBuffer, contentType: "application/json", filename: `timeline-kdenlive-${projectId}.otio` },
      "portable-otio": { data: portableTimelineBuffer, contentType: "application/json", filename: `timeline-portable-${projectId}.otio` },
      otioz: { data: otiozBuffer, contentType: "application/zip", filename: `timeline-${projectId}.otioz` },
      "premiere-xml": { data: premiereXmlBuffer, contentType: "application/xml", filename: `timeline-premiere-${projectId}.xml` },
      edl: { data: edlBuffer, contentType: "text/plain; charset=utf-8", filename: `timeline-${projectId}.edl` },
      "preview-mp4": { data: previewBuffer, contentType: "video/mp4", filename: `preview-${projectId}.mp4` },
      "subtitles-srt": { data: subtitlesBuffer, contentType: "application/x-subrip; charset=utf-8", filename: `subtitles-${projectId}.srt` },
      "decisions-json": { data: decisionsBuffer, contentType: "application/json", filename: `decisions-${projectId}.json` },
      "manifest-json": { data: handoffManifestBuffer, contentType: "application/json", filename: `manifest-${projectId}.json` },
    }[exportFormat];
    if (!exportArtifacts?.data) throw new HttpError("L’aperçu MP4 n’a pas pu être généré pour cet export.", 422);

    return new Response(new Uint8Array(exportArtifacts.data), {
      headers: {
        "Content-Type": exportArtifacts.contentType,
        "Content-Length": String(exportArtifacts.data.byteLength),
        "Content-Disposition": `attachment; filename="${exportArtifacts.filename}"`,
        "X-Track-Content-Export": OTIO_TIMELINE_VERSION,
        "Cache-Control": "no-store",
      },
    });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}

function parseSegments(value, duration) {
  let parsed;
  try { parsed = JSON.parse(value); } catch { throw new HttpError("La timeline d’analyse est invalide.", 400); }
  return (Array.isArray(parsed) ? parsed : []).map((segment) => ({ start: Math.max(0, Number(segment.start) || 0), end: Math.min(duration, Number(segment.end) || 0) })).filter((segment) => segment.end > segment.start).sort((a, b) => a.start - b.start);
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
          visualContext: ["human-visible", "non-human-visible", "unknown"].includes(segment?.visualContext) ? segment.visualContext : "unknown",
          review: segment?.review === "keep" ? "keep" : "remove",
    }))
    .filter((segment) => segment.end > segment.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);
}

async function serveProjectFile(projectId, request) {
  const project = await readProject(projectId);
  const filename = project.sourceFile;
  const filePath = projectFilePath(projectId, filename);
  let stats;
  try {
    stats = await stat(filePath);
  } catch (error) {
    if (error?.code === "ENOENT") throw new HttpError("La vidéo source du projet est introuvable.", 404);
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
    "Content-Type": /^video\/[a-z0-9.+-]+$/i.test(String(project.sourceType || "")) ? project.sourceType : "video/mp4",
    "Content-Length": String(contentLength),
    "Accept-Ranges": "bytes",
    "Cache-Control": "no-store",
    ...(status === 206 ? { "Content-Range": `bytes ${start}-${end}/${stats.size}` } : {}),
  };
  if (request.method === "HEAD") return new Response(null, { status, headers });
  return new Response(Readable.toWeb(createReadStream(filePath, { start, end })), { status, headers });
}

async function capcutVoiceSyncAction(request, draftId, action) {
  const owner = requireSpeechOwner(request);
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("La requête de synchronisation CapCut est invalide.", 400); }
  const title = String(payload?.title || "");
  const voiceJobId = String(payload?.voiceJobId || "");
  if (!VOICE_JOB_ID_PATTERN.test(voiceJobId)) throw new HttpError("Le traitement vocal est introuvable.", 400);
  const voiceDirectory = voiceJobDirectory(voiceJobId);
  await requireOwnedSpeechJob(voiceDirectory, owner);
  const audioPath = path.join(voiceDirectory, "voice-propre.wav");
  const cuePath = path.join(voiceDirectory, "word-cues.json");
  let audioDurationSeconds;
  try {
    audioDurationSeconds = (await buildTtsAudioAudit(audioPath)).durationSeconds;
  } catch {
    throw new HttpError("Le fichier de voix propre est introuvable ou illisible ; aucune écriture CapCut n’a été effectuée.", 409);
  }
  let metadata;
  try { metadata = JSON.parse(await readFile(cuePath, "utf8")); } catch { throw new HttpError("Ce résultat vocal ne contient pas de timecodes mot par mot. Garde la cadence normale puis relance le nettoyage.", 409); }
  const cues = validateWordCues(metadata);
  if (!cues.length) throw new HttpError("Ce résultat vocal ne contient aucun timecode mot par mot exploitable. Relance le nettoyage avec une narration générée à cadence normale.", 409);
  const requestedOffsetSeconds = Number(payload?.offsetSeconds);
  const offsetUs = Number.isFinite(requestedOffsetSeconds) ? Math.max(0, Math.round(requestedOffsetSeconds * 1_000_000)) : 0;
  const options = { draftId: decodeURIComponent(draftId), title, cues, audioPath, audioDurationSeconds, offsetUs, operationId: String(payload?.operationId || "") };
  try {
    if (action === "preflight") return Response.json(await preflightCapcutVoiceSync(options));
    const result = await applyCapcutVoiceSync({ ...options, operationId: String(payload?.operationId || "") });
    await appendCapcutControlHistory({ type: "voice-sync", status: "verified", projectPath: result.result.projectPath, draftId: result.result.draftId, sourceDraftId: result.result.protectedSourceDraftId, operationId: result.operationId, textSegmentCount: result.result.textSegmentCount, audioTrackCount: result.result.audioTrackCount, safeCopy: true });
    return Response.json(result);
  } catch (error) {
    throw new HttpError(error instanceof Error ? error.message : "La synchronisation CapCut a échoué.", 409);
  }
}

async function capcutExportPreflight(requestUrl, draftId) {
  try {
    const preflight = await preflightCapcutExport(decodeURIComponent(draftId), {
      resolution: requestUrl.searchParams.get("resolution") || "1080p",
      quality: requestUrl.searchParams.get("quality") || "standard",
      mode: requestUrl.searchParams.get("mode") || "strict",
    });
    return Response.json({ preflight }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "Le pré-contrôle de l’export CapCut a échoué.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

async function capcutReuseReport(draftId) {
  try {
    const report = await preflightCapcutReuse(decodeURIComponent(draftId));
    return Response.json({ report }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "L’analyse de réutilisation CapCut a échoué.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

async function capcutCaptionConversionPreflight(draftId) {
  try {
    const preflight = await preflightCapcutCaptionConversion(decodeURIComponent(draftId));
    return Response.json({ preflight }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "Le pré-contrôle des légendes CapCut a échoué.",
      409,
    );
  }
}

async function capcutCaptionConversionApply(request, draftId) {
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("La demande de conversion CapCut est invalide.", 400); }
  const requestedDraftId = decodeURIComponent(draftId);
  const project = await capcutProjectByDraftId(requestedDraftId);
  return withCapcutControlLock(project.projectPath, async () => {
    try {
      const result = await applyCapcutCaptionConversion({
        draftId: requestedDraftId,
        operationId: String(payload?.operationId || ""),
      });
      await appendCapcutControlHistory({
        type: "caption-track-append",
        status: "verified",
        projectPath: result.target.projectPath,
        draftId: result.target.draftId,
        operationId: result.operationId,
        trackId: result.track.id,
        captionSegmentCount: result.conversion.captionSegmentCount,
        inPlace: true,
        existingTracksUntouched: result.conversion.audit.existingTracksUntouched,
        existingTracksPreserved: result.conversion.audit.existingTracksPreserved,
        sourceCaptionSegmentsHidden: result.conversion.audit.sourceCaptionSegmentsHidden,
        proMarkersCleared: result.conversion.audit.proMarkersCleared,
      });
      return Response.json({ result }, { headers: { "Cache-Control": "no-store" } });
    } catch (error) {
      throw new HttpError(
        error instanceof Error ? error.message : "L’ajout de la piste de légendes CapCut a échoué.",
        409,
      );
    }
  });
}

async function serveCapcutReuseManifest(draftId) {
  try {
    const handoff = await getCapcutReuseManifest(decodeURIComponent(draftId));
    const fileName = `${String(handoff.name || "projet-capcut")
      .normalize("NFKD")
      .replace(/[\u0300-\u036f]/g, "")
      .replace(/[^a-z0-9_-]+/gi, "-")
      .replace(/^-+|-+$/g, "") || "projet-capcut"}-manifeste.json`;
    return new Response(handoff.json, {
      headers: {
        "Content-Type": "application/json; charset=utf-8",
        "Content-Disposition": `attachment; filename="${fileName}"`,
        "Cache-Control": "no-store",
      },
    });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "Le manifeste CapCut est indisponible.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

async function serveCapcutCaptionHandoff(draftId) {
  try {
    const handoff = await getCapcutCaptionHandoff(decodeURIComponent(draftId));
    const fileName = `${String(handoff.name || "projet-capcut")
      .normalize("NFKD")
      .replace(/[\u0300-\u036f]/g, "")
      .replace(/[^a-z0-9_-]+/gi, "-")
      .replace(/^-+|-+$/g, "") || "projet-capcut"}-sous-titres.srt`;
    return new Response(handoff.srt, {
      headers: {
        "Content-Type": "application/x-subrip; charset=utf-8",
        "Content-Disposition": `attachment; filename="${fileName}"`,
        "Cache-Control": "no-store",
        "X-CapCut-Caption-Count": String(handoff.captionCount),
        "X-CapCut-Handoff-Warning": encodeURIComponent(handoff.warning),
      },
    });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "Le fichier SRT local est indisponible.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

async function capcutExportLatest(requestUrl, draftId) {
  try {
    const job = await getLatestCapcutExportJob(decodeURIComponent(draftId), {
      resolution: requestUrl.searchParams.get("resolution") || "1080p",
      quality: requestUrl.searchParams.get("quality") || "standard",
      mode: requestUrl.searchParams.get("mode") || "strict",
    });
    return Response.json({ job }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "Le dernier export CapCut est indisponible.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

async function capcutExportStart(request, draftId) {
  let payload;
  try { payload = await request.json(); } catch { throw new HttpError("Les réglages d’export sont invalides.", 400); }
  try {
    const job = await startCapcutExport(decodeURIComponent(draftId), {
      resolution: String(payload?.resolution || "1080p"),
      quality: String(payload?.quality || "standard"),
      mode: String(payload?.mode || "strict"),
      rightsConfirmed: payload?.rightsConfirmed === true,
    });
    return Response.json({ job }, { status: job.status === "queued" ? 202 : 200, headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "L’export CapCut local n’a pas pu démarrer.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

function capcutExportJobResponse(jobId) {
  try {
    return Response.json({ job: getCapcutExportJob(decodeURIComponent(jobId)) }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "Le statut de l’export est indisponible.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

async function capcutExportCancel(jobId) {
  try {
    return Response.json({ job: await cancelCapcutExport(decodeURIComponent(jobId)) }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "L’export n’a pas pu être annulé.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
}

async function serveCapcutExportFile(jobId, request) {
  let file;
  try {
    file = getCapcutExportFile(decodeURIComponent(jobId));
  } catch (error) {
    throw new HttpError(
      error instanceof Error ? error.message : "Le fichier d’export est indisponible.",
      error instanceof CapcutExportError ? error.status : 500,
    );
  }
  const stats = await stat(file.path);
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
      start = Math.max(0, stats.size - Number(rangeMatch[2]));
    }
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 0 || start >= stats.size || end < start) {
      return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${stats.size}`, "Accept-Ranges": "bytes" } });
    }
    end = Math.min(end, stats.size - 1);
    status = 206;
  }
  const downloadRequested = new URL(request.url).searchParams.get("download") === "1";
  const headers = {
    "Content-Type": "video/mp4",
    "Content-Length": String(end - start + 1),
    "Content-Disposition": `${downloadRequested ? "attachment" : "inline"}; filename="${file.fileName.replaceAll('"', "")}"`,
    "Accept-Ranges": "bytes",
    "Cache-Control": "no-store",
    ...(status === 206 ? { "Content-Range": `bytes ${start}-${end}/${stats.size}` } : {}),
  };
  if (request.method === "HEAD") return new Response(null, { status, headers });
  return new Response(Readable.toWeb(createReadStream(file.path, { start, end })), { status, headers });
}

async function serveVoicePolishJob(jobId, kind, request) {
  const directory = voiceJobDirectory(jobId);
  await requireOwnedSpeechJob(directory, requireSpeechOwner(request));
  if (kind === "report") {
    if (request.method !== "GET") return new Response(null, { status: 405 });
    try {
      const report = JSON.parse(await readFile(path.join(directory, "report.json"), "utf8"));
      return Response.json(report, { headers: { "Cache-Control": "no-store" } });
    } catch (error) {
      if (error?.code === "ENOENT") throw new HttpError("Le rapport vocal est introuvable.", 404);
      throw error;
    }
  }
  if (kind === "subtitles") {
    const subtitlePath = path.join(directory, "narration-mot-par-mot.srt");
    try {
      const content = await readFile(subtitlePath, "utf8");
      return new Response(request.method === "HEAD" ? null : content, {
        headers: { "Content-Type": "application/x-subrip; charset=utf-8", "Content-Disposition": "attachment; filename=\"narration-mot-par-mot.srt\"", "Cache-Control": "no-store" },
      });
    } catch (error) {
      if (error?.code === "ENOENT") throw new HttpError("Les sous-titres mot par mot sont introuvables.", 404);
      throw error;
    }
  }
  const filePath = path.join(directory, "voice-propre.wav");
  let stats;
  try { stats = await stat(filePath); } catch (error) {
    if (error?.code === "ENOENT") throw new HttpError("Le résultat vocal est introuvable.", 404);
    throw error;
  }
  if (!stats.isFile()) throw new HttpError("Le résultat vocal est invalide.", 404);
  return new Response(request.method === "HEAD" ? null : Readable.toWeb(createReadStream(filePath)), {
    headers: {
      "Content-Type": "audio/wav",
      "Content-Length": String(stats.size),
      "Content-Disposition": "inline; filename=\"voix-propre.wav\"",
      "Cache-Control": "no-store",
    },
  });
}

async function serveTtsJob(jobId, kind, request) {
  const directory = ttsJobDirectory(jobId);
  await requireOwnedSpeechJob(directory, requireSpeechOwner(request));
  if (kind === "subtitles") {
    const subtitlePath = path.join(directory, "narration-mot-par-mot.srt");
    try {
      const content = await readFile(subtitlePath, "utf8");
      return new Response(request.method === "HEAD" ? null : content, {
        headers: { "Content-Type": "application/x-subrip; charset=utf-8", "Content-Disposition": "attachment; filename=\"narration-mot-par-mot.srt\"", "Cache-Control": "no-store" },
      });
    } catch (error) {
      if (error?.code === "ENOENT") throw new HttpError("Les sous-titres mot par mot sont introuvables.", 404);
      throw error;
    }
  }
  const filePath = path.join(directory, "narration.mp3");
  let stats;
  try { stats = await stat(filePath); } catch (error) {
    if (error?.code === "ENOENT") throw new HttpError("La narration générée est introuvable.", 404);
    throw error;
  }
  if (!stats.isFile()) throw new HttpError("Le résultat audio est invalide.", 404);
  return new Response(request.method === "HEAD" ? null : Readable.toWeb(createReadStream(filePath)), {
    headers: {
      "Content-Type": "audio/mpeg",
      "Content-Length": String(stats.size),
      "Content-Disposition": "inline; filename=\"narration.mp3\"",
      "Cache-Control": "no-store",
    },
  });
}

// Kept only as a migration-era implementation reference. The public timeline
// endpoint is guarded with CAPCUT_MIGRATION_REQUIRED below, so it cannot create
// or export an autonomous speech workspace anymore.
void exportTimelinePack;

class HttpError extends Error {
  constructor(message, status, details = null) { super(message); this.status = status; this.details = details; }
}

async function frameAnimationGuard(task) {
  try { return await task(); } catch (error) {
    if (error instanceof HttpError) throw error;
    const message = error instanceof Error ? error.message : "Le traitement d’animation a échoué.";
    // Service errors caused by the submitted draft/media/template are client
    // errors, not opaque HTTP 500 responses. Keep actual FFmpeg/programming
    // failures as 500 so they remain diagnosable in the server log.
    if (/FFmpeg a échoué|ReferenceError|TypeError|SyntaxError|ENOENT|spawn/i.test(message)) throw error;
    const status = /introuvable|illisible|n'est plus disponible|source.*disponible/i.test(message) ? 404 : 422;
    throw new HttpError(message, status);
  }
}

async function serveFrameAnimationFrame(sessionId, frameId, method = "GET") {
  const file = await readFrameAnimationFrame(sessionId, frameId);
  if (!file) return Response.json({ error: "Capture introuvable." }, { status: 404 });
  const stream = Readable.toWeb(createReadStream(file.filePath));
  const headers = { "Content-Type": file.contentType, "Cache-Control": "no-store" };
  if (method === "HEAD") return new Response(null, { headers });
  return new Response(stream, { headers });
}

async function serveFrameAnimationOutput(renderId, fileName, method = "GET") {
  const file = await readFrameAnimationOutput(renderId, fileName);
  if (!file) return Response.json({ error: "Vidéo générée introuvable." }, { status: 404 });
  const stream = Readable.toWeb(createReadStream(file.filePath));
  const headers = { "Content-Type": file.contentType, "Content-Disposition": `inline; filename="${file.fileName.replace(/"/g, "")}"`, "Cache-Control": "no-store" };
  if (method === "HEAD") return new Response(null, { headers });
  return new Response(stream, { headers });
}

const server = createServer(async (request, response) => {
  if (!isAllowedOrigin(request.headers)) {
    response.writeHead(403, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "GET, POST, DELETE, OPTIONS") });
    response.end(JSON.stringify({ error: "Origine locale non autorisée." }));
    return;
  }
  if (request.method === "OPTIONS") {
    response.writeHead(204, localCorsHeaders(request.headers, "GET, POST, DELETE, OPTIONS"));
    response.end();
    return;
  }
  try {
    const requestUrl = new URL(request.url || "/", `http://127.0.0.1:${PORT}`);
    const pathname = requestUrl.pathname;
    const contentLength = Number(request.headers["content-length"] || 0);
    const requestIsJson = String(request.headers["content-type"] || "").toLowerCase().includes("application/json");
    const requestLimit = requestIsJson ? MAX_JSON_BYTES : MAX_REQUEST_BYTES;
    if (Number.isFinite(contentLength) && contentLength > requestLimit) throw new HttpError("La requête dépasse la limite autorisée.", 413);
    const webRequest = toWebRequest(request);
    const projectFileMatch = pathname.match(/^\/api\/speech\/projects\/([^/]+)\/source$/);
    const voicePolishJobMatch = pathname.match(/^\/api\/speech\/voice-polish\/([^/]+)\/(audio|report|subtitles)$/);
    const ttsJobMatch = pathname.match(/^\/api\/speech\/tts\/([^/]+)\/(audio|subtitles)$/);
    const projectCapcutActionMatch = pathname.match(/^\/api\/speech\/projects\/([^/]+)\/capcut\/(discover|preflight|apply|restore)$/);
    const capcutSpeechProjectMatch = pathname.match(/^\/api\/capcut\/control\/projects\/([^/]+)\/speech(?:\/(source))?$/);
    const capcutCapturesMediaMatch = pathname.match(/^\/api\/capcut\/control\/projects\/([^/]+)\/captures\/media$/);
    const capcutCapturesSourceMatch = pathname.match(/^\/api\/capcut\/control\/projects\/([^/]+)\/captures\/source$/);
    const capcutSpeechActionMatch = pathname.match(/^\/api\/capcut\/control\/projects\/([^/]+)\/speech\/(state|preflight|apply|restore|prepare-copy)$/);
    const capcutVoiceSyncActionMatch = pathname.match(/^\/api\/capcut\/control\/projects\/([^/]+)\/voice-sync\/(preflight|apply)$/);
    const capcutCaptionConversionPreflightMatch = pathname.match(/^\/api\/capcut\/caption-conversion\/projects\/([^/]+)\/preflight$/);
    const capcutCaptionConversionApplyMatch = pathname.match(/^\/api\/capcut\/caption-conversion\/projects\/([^/]+)\/apply$/);
    const frameAnimationProjectMatch = pathname.match(/^\/api\/capcut\/frame-animation\/projects\/([^/]+)$/);
    const frameAnimationSessionMatch = pathname.match(/^\/api\/capcut\/frame-animation\/sessions\/([^/]+)$/);
    const frameAnimationSessionCreateMatch = pathname === "/api/capcut/frame-animation/sessions";
    const frameAnimationFrameMatch = pathname.match(/^\/api\/capcut\/frame-animation\/sessions\/([^/]+)\/frames\/([^/]+)$/);
    const frameAnimationRenderCreateMatch = pathname.match(/^\/api\/capcut\/frame-animation\/sessions\/([^/]+)\/renders$/);
    const frameAnimationRenderMatch = pathname.match(/^\/api\/capcut\/frame-animation\/renders\/([^/]+)$/);
    const frameAnimationInsertMatch = pathname.match(/^\/api\/capcut\/frame-animation\/renders\/([^/]+)\/insert$/);
    const frameAnimationOutputMatch = pathname.match(/^\/api\/capcut\/frame-animation\/renders\/([^/]+)\/output$/);
    const compilationJobCreateMatch = pathname === "/api/capcut/compilation/jobs";
    const compilationJobMatch = pathname.match(/^\/api\/capcut\/compilation\/jobs\/([^/]+)$/);
    const visualVariationProjectMatch = pathname.match(/^\/api\/capcut\/visual-variation\/projects\/([^/]+)$/);
    const visualVariationMirrorMatch = pathname.match(/^\/api\/capcut\/visual-variation\/projects\/([^/]+)\/mirror$/);
    const visualVariationRenderCreateMatch = pathname.match(/^\/api\/capcut\/visual-variation\/projects\/([^/]+)\/renders$/);
    const visualVariationWatcherMatch = pathname.match(/^\/api\/capcut\/visual-variation\/watchers\/([^/]+)$/);
    const visualVariationWatcherCreateMatch = pathname === "/api/capcut/visual-variation/watchers";
    const visualVariationRenderMatch = pathname.match(/^\/api\/capcut\/visual-variation\/renders\/([^/]+)$/);
    const visualVariationOutputMatch = pathname.match(/^\/api\/capcut\/visual-variation\/renders\/([^/]+)\/output$/);
    const capcutExportPreflightMatch = pathname.match(/^\/api\/capcut\/export\/projects\/([^/]+)\/preflight$/);
    const capcutExportCaptionsMatch = pathname.match(/^\/api\/capcut\/export\/projects\/([^/]+)\/captions\.srt$/);
    const capcutReuseReportMatch = pathname.match(/^\/api\/capcut\/reuse\/projects\/([^/]+)\/report$/);
    const capcutReuseCaptionsMatch = pathname.match(/^\/api\/capcut\/reuse\/projects\/([^/]+)\/captions\.srt$/);
    const capcutReuseManifestMatch = pathname.match(/^\/api\/capcut\/reuse\/projects\/([^/]+)\/manifest\.json$/);
    const capcutExportLatestMatch = pathname.match(/^\/api\/capcut\/export\/projects\/([^/]+)\/jobs\/latest$/);
    const capcutExportStartMatch = pathname.match(/^\/api\/capcut\/export\/projects\/([^/]+)\/jobs$/);
    const capcutExportFileMatch = pathname.match(/^\/api\/capcut\/export\/jobs\/([^/]+)\/file$/);
    const capcutExportJobMatch = pathname.match(/^\/api\/capcut\/export\/jobs\/([^/]+)$/);
    const vectorizeTrackExportMatch = pathname.match(/^\/api\/capcut\/vectorize\/projects\/([^/]+)\/export-track$/);
    const vectorizeDraftImagesMatch = pathname.match(/^\/api\/capcut\/vectorize\/projects\/([^/]+)\/images$/);
    const vectorizeSourceCapcutMatch = pathname.match(/^\/api\/capcut\/vectorize\/projects\/([^/]+)\/source$/);
    const vectorizeJobsMatch = pathname === "/api/capcut/vectorize/jobs";
    const vectorizeJobMatch = pathname.match(/^\/api\/capcut\/vectorize\/jobs\/([^/]+)$/);
    const vectorizeJobFileMatch = pathname.match(/^\/api\/capcut\/vectorize\/jobs\/([^/]+)\/file$/);
    const capcutExportLegacyRoute = pathname === "/api/capcut/export" || pathname.startsWith("/api/capcut/export/");
    const capcutAnalysisSessionMatch = pathname.match(/^\/api\/capcut\/control\/analysis-sessions\/([^/]+)\/(analyze|create-draft|source)$/);
    const capcutControlActionMatch = pathname.match(/^\/api\/capcut\/control\/transitions\/(apply|restore|remove-all)$/);
    const capcutComparisonActionMatch = pathname.match(/^\/api\/capcut\/comparison\/(create|source|audio|intro-motion)$/);
    const projectActionMatch = pathname.match(/^\/api\/speech\/projects\/([^/]+)\/(state|reset|reference|restore)$/);
    const projectActivationMatch = pathname.match(/^\/api\/speech\/projects\/([^/]+)\/activate$/);
    const projectDetailMatch = pathname.match(/^\/api\/speech\/projects\/([^/]+)$/);
    const audacityPipelineRunMatch = pathname.match(/^\/api\/audio-pipeline\/runs\/([^/]+)$/);
    const audacityPipelineApproveMatch = pathname.match(/^\/api\/audio-pipeline\/runs\/([^/]+)\/approve$/);
    const audacityPipelineCapcutMatch = pathname.match(/^\/api\/audio-pipeline\/runs\/([^/]+)\/capcut\/apply$/);
    const audacityPipelineFileMatch = pathname.match(/^\/api\/audio-pipeline\/runs\/([^/]+)\/file\/([^/]+)$/);
    const audacityPipelineFilesMatch = pathname.match(/^\/api\/audio-pipeline\/runs\/([^/]+)\/files$/);
    const audacityWatcherStateMatch = pathname.match(/^\/api\/audacity\/watchers\/([^/]+)\/state$/);
    const legacySpeechProjectRoute = Boolean(projectFileMatch || projectCapcutActionMatch || projectActionMatch || projectActivationMatch || projectDetailMatch);
    let result;
    if (request.method === "GET" && pathname === "/health/liveness") result = liveness();
    else if (request.method === "GET" && pathname === "/health") result = await health();
    else if (request.method === "GET" && pathname === "/api/speech/voice-polish/health") result = voicePolishHealth();
    else if (request.method === "GET" && pathname === "/api/speech/tts/health") result = ttsHealth();
    else if (request.method === "GET" && pathname === "/api/speech/projects") result = Response.json({ error: "Les espaces speech autonomes ont été supprimés. Utilisez la bibliothèque CapCut réelle.", code: "CAPCUT_MIGRATION_REQUIRED" }, { status: 410 });
    else if (request.method === "GET" && pathname === "/api/capcut/control/projects") result = await capcutControlProjects();
    else if (request.method === "POST" && pathname === "/api/capcut/control/projects/create-empty") result = await createEmptyCapcutProject(webRequest);
    else if (request.method === "GET" && frameAnimationProjectMatch) result = await frameAnimationGuard(async () => Response.json({ report: await inspectFrameAnimationProject(decodeURIComponent(frameAnimationProjectMatch[1])) }));
    else if (request.method === "POST" && compilationJobCreateMatch) result = await frameAnimationGuard(async () => Response.json({ job: await createCompilationJob(await webRequest.json()) }, { status: 202 }));
    else if (request.method === "GET" && compilationJobMatch) {
      const job = getCompilationJob(decodeURIComponent(compilationJobMatch[1]));
      result = job ? Response.json({ job }) : Response.json({ error: "Compilation introuvable." }, { status: 404 });
    }
    else if (request.method === "POST" && frameAnimationSessionCreateMatch) result = await frameAnimationGuard(async () => Response.json({ session: await createFrameAnimationSession(await webRequest.json()) }));
    else if (request.method === "GET" && frameAnimationSessionMatch) {
      const session = getFrameAnimationSession(decodeURIComponent(frameAnimationSessionMatch[1]));
      result = session ? Response.json({ session }) : Response.json({ error: "Session de captures introuvable." }, { status: 404 });
    }
    else if ((request.method === "GET" || request.method === "HEAD") && frameAnimationFrameMatch) result = await serveFrameAnimationFrame(decodeURIComponent(frameAnimationFrameMatch[1]), decodeURIComponent(frameAnimationFrameMatch[2]), request.method);
    else if (request.method === "POST" && frameAnimationRenderCreateMatch) result = await frameAnimationGuard(async () => Response.json({ render: await createFrameAnimationRender(decodeURIComponent(frameAnimationRenderCreateMatch[1]), await webRequest.json()) }));
    else if (request.method === "GET" && frameAnimationRenderMatch) {
      const render = getFrameAnimationRender(decodeURIComponent(frameAnimationRenderMatch[1]));
      result = render ? Response.json({ render }) : Response.json({ error: "Rendu introuvable." }, { status: 404 });
    }
    else if (request.method === "POST" && frameAnimationInsertMatch) result = await frameAnimationGuard(async () => Response.json({ result: await insertFrameAnimationRender(decodeURIComponent(frameAnimationInsertMatch[1]), await webRequest.json()) }));
    else if ((request.method === "GET" || request.method === "HEAD") && frameAnimationOutputMatch) result = await serveFrameAnimationOutput(decodeURIComponent(frameAnimationOutputMatch[1]), requestUrl.searchParams.get("file") || "", request.method);
    else if (request.method === "GET" && visualVariationProjectMatch) result = await frameAnimationGuard(async () => {
      if (!requestUrl.searchParams.get("projectId")) throw new Error("Le projet Studio est obligatoire pour lire cet outil.");
      return Response.json({ report: await inspectVisualVariationProject(decodeURIComponent(visualVariationProjectMatch[1])) });
    });
    else if (request.method === "POST" && visualVariationMirrorMatch) result = await frameAnimationGuard(async () => Response.json({ result: await applyHorizontalMirror({ draftId: decodeURIComponent(visualVariationMirrorMatch[1]), ...(await webRequest.json()) }) }));
    else if (request.method === "POST" && visualVariationRenderCreateMatch) result = await frameAnimationGuard(async () => Response.json({ render: await createVisualVariationRender(decodeURIComponent(visualVariationRenderCreateMatch[1]), await webRequest.json()) }));
    else if (request.method === "GET" && visualVariationWatcherMatch) result = Response.json({ watcher: await getVisualVariationWatcher(decodeURIComponent(visualVariationWatcherMatch[1])) });
    else if (request.method === "POST" && visualVariationWatcherCreateMatch) result = await frameAnimationGuard(async () => Response.json({ watcher: await configureVisualVariationWatcher(await webRequest.json()) }));
    else if (request.method === "POST" && visualVariationWatcherMatch) result = await frameAnimationGuard(async () => Response.json({ watcher: await acknowledgeVisualVariationWatcher(decodeURIComponent(visualVariationWatcherMatch[1]), String((await webRequest.json()).draftId || "")) }));
    else if (request.method === "GET" && visualVariationRenderMatch) {
      const render = getVisualVariationRender(decodeURIComponent(visualVariationRenderMatch[1]));
      result = render ? Response.json({ render }) : Response.json({ error: "Rendu de variation introuvable." }, { status: 404 });
    }
    else if ((request.method === "GET" || request.method === "HEAD") && visualVariationOutputMatch) {
      const output = await readVisualVariationOutput(decodeURIComponent(visualVariationOutputMatch[1]), requestUrl.searchParams.get("file") || "");
      if (!output) result = Response.json({ error: "Fichier de variation introuvable." }, { status: 404 });
      else result = new Response(request.method === "HEAD" ? null : Readable.toWeb(createReadStream(output.path)), { headers: { "Content-Type": output.contentType, "Content-Length": String(output.sizeBytes), "Content-Disposition": requestUrl.searchParams.get("download") === "1" ? `attachment; filename="${output.fileName}"` : `inline; filename="${output.fileName}"`, "Cache-Control": "no-store" } });
    }
    else if (request.method === "GET" && capcutCaptionConversionPreflightMatch) result = await capcutCaptionConversionPreflight(capcutCaptionConversionPreflightMatch[1]);
    else if (request.method === "POST" && capcutCaptionConversionApplyMatch) result = await capcutCaptionConversionApply(webRequest, capcutCaptionConversionApplyMatch[1]);
    else if (request.method === "GET" && capcutReuseReportMatch) result = await capcutReuseReport(capcutReuseReportMatch[1]);
    else if (request.method === "GET" && capcutReuseCaptionsMatch) result = await serveCapcutCaptionHandoff(capcutReuseCaptionsMatch[1]);
    else if (request.method === "GET" && capcutReuseManifestMatch) result = await serveCapcutReuseManifest(capcutReuseManifestMatch[1]);
    else if (capcutExportLegacyRoute) result = capcutExportMigrationResponse();
    else if (request.method === "GET" && capcutExportPreflightMatch) result = await capcutExportPreflight(requestUrl, capcutExportPreflightMatch[1]);
    else if (request.method === "GET" && capcutExportCaptionsMatch) result = await serveCapcutCaptionHandoff(capcutExportCaptionsMatch[1]);
    else if (request.method === "GET" && capcutExportLatestMatch) result = await capcutExportLatest(requestUrl, capcutExportLatestMatch[1]);
    else if (request.method === "POST" && capcutExportStartMatch) result = await capcutExportStart(webRequest, capcutExportStartMatch[1]);
    else if (request.method === "GET" && capcutExportJobMatch) result = capcutExportJobResponse(capcutExportJobMatch[1]);
    else if (request.method === "DELETE" && capcutExportJobMatch) result = await capcutExportCancel(capcutExportJobMatch[1]);
    else if ((request.method === "GET" || request.method === "HEAD") && capcutExportFileMatch) result = await serveCapcutExportFile(capcutExportFileMatch[1], webRequest);
    else if (request.method === "GET" && vectorizeDraftImagesMatch) result = Response.json(await listCapcutDraftImages(decodeURIComponent(vectorizeDraftImagesMatch[1])), { headers: { "Cache-Control": "no-store, no-cache, must-revalidate", Pragma: "no-cache" } });
    else if (request.method === "POST" && vectorizeSourceCapcutMatch) {
      const payload = await webRequest.json().catch(() => ({}));
      const ownerUserId = String(request.headers["x-track-owner"] || "").trim();
      const projectId = String(payload.projectId || "").trim();
      const mediaId = String(payload.mediaId || "").trim();
      if (!ownerUserId || !projectId || !mediaId) throw new HttpError("Projet, utilisateur et ressource CapCut requis.", 400);
      let sourceImage;
      try {
        sourceImage = await readCapcutDraftImage(decodeURIComponent(vectorizeSourceCapcutMatch[1]), mediaId);
      } catch (error) {
        if (error?.code === "VECTORIZE_IMAGE_TOO_LARGE") {
          throw new HttpError(`L’image dépasse la taille maximale de 10 Mio. ${VECTORIZE_IMAGE_LIMIT_MESSAGE}`, 413);
        }
        throw error;
      }
      const { image, bytes, mimeType } = sourceImage;
      const imageInspection = inspectVectorizeImageBytes(bytes, mimeType);
      if (!imageInspection.ok) throw new HttpError(imageInspection.error, imageInspection.status);
      const source = await createVectorizeSource({
        projectId,
        ownerId: ownerUserId,
        dataUrl: `data:${mimeType};base64,${bytes.toString("base64")}`,
        fileName: image.fileName || "image-capcut",
      });
      result = Response.json({ source }, { status: 201, headers: { "Cache-Control": "no-store" } });
    }
    else if (request.method === "POST" && vectorizeJobsMatch) {
      const payload = await webRequest.json().catch(() => ({}));
      const ownerId = String(request.headers["x-track-owner"] || "").trim();
      if (!ownerId) throw new HttpError("Utilisateur requis pour créer le job de vectorisation.", 400);
      result = Response.json({ job: await createVectorizeJob({ ...payload, ownerId }) }, { status: 202, headers: { "Cache-Control": "no-store" } });
    }
    else if (request.method === "GET" && vectorizeJobsMatch) {
      const ownerId = String(request.headers["x-track-owner"] || "").trim();
      if (!ownerId) throw new HttpError("Utilisateur requis pour lire les jobs de vectorisation.", 400);
      result = Response.json({ jobs: await listVectorizeJobs({ ownerId, projectId: requestUrl.searchParams.get("projectId") || "" }) }, { headers: { "Cache-Control": "no-store" } });
    }
    else if (request.method === "GET" && vectorizeJobFileMatch) {
      const ownerId = String(request.headers["x-track-owner"] || "").trim();
      if (!ownerId) throw new HttpError("Utilisateur requis pour lire le fichier de vectorisation.", 400);
      const file = await getVectorizeJobFile(decodeURIComponent(vectorizeJobFileMatch[1]), requestUrl.searchParams.get("name") || "", ownerId);
      if (!file) result = Response.json({ error: "Fichier de vectorisation indisponible." }, { status: 404 });
      else result = new Response(request.method === "HEAD" ? null : Readable.toWeb(createReadStream(file.filePath)), { headers: { "Content-Type": file.contentType, "Content-Length": String(file.size), "Content-Disposition": `inline; filename="${file.fileName}"`, "Cache-Control": "private, max-age=3600" } });
    }
    else if (request.method === "GET" && vectorizeJobMatch) {
      const ownerId = String(request.headers["x-track-owner"] || "").trim();
      if (!ownerId) throw new HttpError("Utilisateur requis pour lire le job de vectorisation.", 400);
      const job = await getVectorizeJob(decodeURIComponent(vectorizeJobMatch[1]), ownerId);
      result = job ? Response.json({ job }, { headers: { "Cache-Control": "no-store" } }) : Response.json({ error: "Job de vectorisation introuvable." }, { status: 404 });
    }
    else if (request.method === "POST" && vectorizeTrackExportMatch) {
      // écriture de timeline : seul le propriétaire du job vectorize peut exporter
      const payload = await webRequest.json().catch(() => ({}));
      const ownerHeader = String(request.headers["x-track-owner"] || "");
      result = Response.json({ result: await exportVectorizeToCapcutTrack({ ...payload, draftId: decodeURIComponent(vectorizeTrackExportMatch[1]), ownerUserId: ownerHeader }) });
    }
    else if (request.method === "GET" && pathname === "/api/capcut/control/audit") result = await capcutControlAudit(requestUrl.searchParams.get("projectPath") || "");
    else if (request.method === "GET" && pathname === "/api/capcut/control/preview") result = await capcutControlPreview(requestUrl);
    else if (request.method === "GET" && pathname === "/api/capcut/control/history") {
      const project = await managedCapcutProject(requestUrl.searchParams.get("projectPath") || "");
      result = Response.json({ history: (await readCapcutControlHistory()).filter((entry) => normalizePath(entry.projectPath) === normalizePath(project.projectPath)).slice(-20).reverse() });
    }
    else if (request.method === "POST" && capcutControlActionMatch && capcutControlActionMatch[1] === "apply") result = await capcutControlApply(webRequest);
    else if (request.method === "POST" && capcutControlActionMatch && capcutControlActionMatch[1] === "remove-all") result = await capcutControlRemoveAll(webRequest);
    else if (request.method === "POST" && capcutControlActionMatch && capcutControlActionMatch[1] === "restore") result = await capcutControlRestore(webRequest);
    else if (request.method === "GET" && capcutComparisonActionMatch && capcutComparisonActionMatch[1] === "source") result = await findCapcutComparisonSource(requestUrl);
    else if (request.method === "POST" && capcutComparisonActionMatch && capcutComparisonActionMatch[1] === "source") result = await importCapcutComparisonSource(webRequest);
    else if (request.method === "POST" && capcutComparisonActionMatch && capcutComparisonActionMatch[1] === "audio") result = await importCapcutComparisonAudio(webRequest);
    else if (request.method === "POST" && capcutComparisonActionMatch && capcutComparisonActionMatch[1] === "intro-motion") result = await importCapcutComparisonIntroMotion(webRequest);
    else if (request.method === "POST" && capcutComparisonActionMatch && capcutComparisonActionMatch[1] === "create") result = await createCapcutComparison(webRequest);
    else if (request.method === "GET" && pathname === "/api/speech/projects/latest") result = Response.json({ error: "Les espaces speech autonomes ont été supprimés. Utilisez la bibliothèque CapCut réelle.", code: "CAPCUT_MIGRATION_REQUIRED" }, { status: 410 });
    else if (request.method === "POST" && pathname === "/api/speech/projects") result = Response.json({ error: "Cette route autonome est désactivée. Sélectionnez ou créez un brouillon CapCut réel depuis /api/capcut/control/projects.", code: "CAPCUT_MIGRATION_REQUIRED" }, { status: 410 });
    else if (request.method === "POST" && pathname === "/api/capcut/control/projects/speech-create") result = Response.json({ error: "Importez et validez d’abord la vidéo dans une session temporaire.", code: "CAPCUT_MIGRATION_REQUIRED" }, { status: 410 });
    else if (request.method === "POST" && pathname === "/api/capcut/control/analysis-sessions") result = await createCapcutAnalysisSession(webRequest);
    else if (request.method === "POST" && capcutAnalysisSessionMatch && capcutAnalysisSessionMatch[2] === "analyze") result = await analyzeCapcutAnalysisSession(webRequest, decodeURIComponent(capcutAnalysisSessionMatch[1]));
    else if (request.method === "POST" && capcutAnalysisSessionMatch && capcutAnalysisSessionMatch[2] === "create-draft") result = await createCapcutDraftFromAnalysisSession(webRequest, decodeURIComponent(capcutAnalysisSessionMatch[1]));
    else if ((request.method === "GET" || request.method === "HEAD") && capcutAnalysisSessionMatch && capcutAnalysisSessionMatch[2] === "source") result = await serveCapcutAnalysisSessionSource(decodeURIComponent(capcutAnalysisSessionMatch[1]), webRequest);
    else if (request.method === "POST" && pathname === "/api/speech/voice-polish") result = await polishVoice(webRequest);
    else if ((request.method === "GET" || request.method === "HEAD") && voicePolishJobMatch) result = await serveVoicePolishJob(decodeURIComponent(voicePolishJobMatch[1]), voicePolishJobMatch[2], webRequest);
    else if (request.method === "POST" && pathname === "/api/speech/tts") result = await generateTts(webRequest);
    else if ((request.method === "GET" || request.method === "HEAD") && ttsJobMatch) result = await serveTtsJob(decodeURIComponent(ttsJobMatch[1]), ttsJobMatch[2], webRequest);
    else if (legacySpeechProjectRoute) result = legacySpeechMigrationResponse();
    else if ((request.method === "GET" || request.method === "HEAD") && projectFileMatch) result = await serveProjectFile(decodeURIComponent(projectFileMatch[1]), webRequest);
    else if (request.method === "GET" && projectDetailMatch) result = Response.json({ project: await getProject(decodeURIComponent(projectDetailMatch[1])) });
    else if (request.method === "DELETE" && projectDetailMatch) result = await deleteProject(decodeURIComponent(projectDetailMatch[1]));
    else if (request.method === "POST" && projectActivationMatch) result = Response.json({ project: await activateProject(decodeURIComponent(projectActivationMatch[1])) });
    else if (request.method === "GET" && projectCapcutActionMatch && projectCapcutActionMatch[2] === "discover") result = await discoverCapcutForProject(decodeURIComponent(projectCapcutActionMatch[1]));
    else if (request.method === "POST" && projectCapcutActionMatch && projectCapcutActionMatch[2] === "preflight") result = await preflightCapcut(webRequest, decodeURIComponent(projectCapcutActionMatch[1]));
    else if (request.method === "POST" && projectCapcutActionMatch && projectCapcutActionMatch[2] === "apply") result = await applyCapcut(webRequest, decodeURIComponent(projectCapcutActionMatch[1]));
    else if (request.method === "POST" && projectCapcutActionMatch && projectCapcutActionMatch[2] === "restore") result = await restoreCapcut(webRequest, decodeURIComponent(projectCapcutActionMatch[1]));
    else if (request.method === "GET" && capcutCapturesMediaMatch) result = await capcutCapturesMediaList(decodeURIComponent(capcutCapturesMediaMatch[1]));
    else if ((request.method === "GET" || request.method === "HEAD") && capcutCapturesSourceMatch) result = await serveCapcutCapturesSource(decodeURIComponent(capcutCapturesSourceMatch[1]), webRequest);
    else if ((request.method === "GET" || request.method === "HEAD") && capcutSpeechProjectMatch && capcutSpeechProjectMatch[2] === "source") result = await serveCapcutSpeechSource(decodeURIComponent(capcutSpeechProjectMatch[1]), webRequest);
    else if (request.method === "GET" && capcutSpeechProjectMatch) result = await capcutSpeechStateResponse(decodeURIComponent(capcutSpeechProjectMatch[1]));
    else if (request.method === "POST" && capcutSpeechActionMatch && capcutSpeechActionMatch[2] === "state") result = await saveCapcutSpeechState(webRequest, decodeURIComponent(capcutSpeechActionMatch[1]));
    else if (request.method === "POST" && capcutSpeechActionMatch && capcutSpeechActionMatch[2] === "prepare-copy") result = await prepareCapcutSpeechWorkingCopy(webRequest, decodeURIComponent(capcutSpeechActionMatch[1]));
    else if (request.method === "POST" && capcutSpeechActionMatch && capcutSpeechActionMatch[2] === "preflight") result = await preflightCapcutSpeech(webRequest, decodeURIComponent(capcutSpeechActionMatch[1]));
    else if (request.method === "POST" && capcutSpeechActionMatch && capcutSpeechActionMatch[2] === "apply") result = await applyCapcutSpeech(webRequest, decodeURIComponent(capcutSpeechActionMatch[1]));
    else if (request.method === "POST" && capcutSpeechActionMatch && capcutSpeechActionMatch[2] === "restore") result = await restoreCapcutSpeech(webRequest, decodeURIComponent(capcutSpeechActionMatch[1]));
    else if (request.method === "POST" && capcutVoiceSyncActionMatch) result = await capcutVoiceSyncAction(webRequest, capcutVoiceSyncActionMatch[1], capcutVoiceSyncActionMatch[2]);
    else if (request.method === "POST" && projectActionMatch && projectActionMatch[2] === "state") result = await saveProjectState(webRequest, decodeURIComponent(projectActionMatch[1]));
    else if (request.method === "POST" && projectActionMatch && projectActionMatch[2] === "reset") result = await resetProject(decodeURIComponent(projectActionMatch[1]));
    else if (request.method === "POST" && projectActionMatch && projectActionMatch[2] === "restore") result = await restoreProject(decodeURIComponent(projectActionMatch[1]));
    else if (request.method === "POST" && projectActionMatch && projectActionMatch[2] === "reference") result = await saveProjectReference(webRequest, decodeURIComponent(projectActionMatch[1]));
    else if (request.method === "POST" && pathname === "/api/speech/analyze") result = await analyzeSpeech(webRequest);
    else if (request.method === "POST" && pathname === "/api/speech/timeline") result = legacySpeechMigrationResponse();
    else if (request.method === "GET" && pathname === "/api/audacity/health") result = await audacityHealth();
    else if (request.method === "GET" && pathname === "/api/audacity/projects") result = await audacityProjects();
    else if (request.method === "GET" && pathname === "/api/audacity/projects/info") result = await audacityProjectInfo("info", requestUrl);
    else if (request.method === "POST" && pathname === "/api/audacity/link/preflight") result = await audacityLinkPreflight(webRequest);
    else if (request.method === "POST" && pathname === "/api/audacity/projects/export") result = await audacityExport(webRequest);
    else if (request.method === "POST" && pathname === "/api/audacity/watchers") result = await audacityWatcherCreate(webRequest);
    else if (request.method === "POST" && audacityWatcherStateMatch) result = await audacityWatcherState(webRequest, audacityWatcherStateMatch[1]);
    else if (request.method === "GET" && pathname === "/api/native/audacity/service-status") result = await nativeAudacityServiceStatus(webRequest);
    else if (request.method === "POST" && pathname === "/api/native/audacity/service-stop") result = await nativeAudacityServiceStop(webRequest);
    else if (request.method === "GET" && pathname === "/api/audio-pipeline/status") result = await audioPipelineStatus(webRequest);
    else if (request.method === "GET" && pathname === "/api/audio-pipeline/events") result = await audioPipelineEvents(webRequest);
    else if (request.method === "POST" && audacityPipelineApproveMatch) result = await audioPipelineApprove(webRequest, audacityPipelineApproveMatch[1]);
    else if (request.method === "POST" && audacityPipelineCapcutMatch) result = await audioPipelineCapcutApply(webRequest, audacityPipelineCapcutMatch[1]);
    else if ((request.method === "GET" || request.method === "HEAD") && audacityPipelineFileMatch) result = await audioPipelineRunFile(audacityPipelineFileMatch[1], audacityPipelineFileMatch[2], webRequest);
    else if (request.method === "GET" && audacityPipelineFilesMatch) result = await audioPipelineRunFiles(audacityPipelineFilesMatch[1], webRequest);
    else if (request.method === "GET" && audacityPipelineRunMatch) result = await audioPipelineRun(audacityPipelineRunMatch[1], webRequest);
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
    if (isClientResponseClosed(request, response)) return;
    const status = error instanceof HttpError ? error.status : 500;
    const message = error instanceof Error ? error.message : "Le traitement local a échoué.";
    const logPath = String(request.url || "/").split("?", 1)[0];
    console.error(`[speech-remove] ${request.method} ${logPath} -> ${status}: ${message}`);
    if (!(error instanceof HttpError)) console.error(error);
    if (response.headersSent) {
      response.destroy();
      return;
    }
    response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", ...localCorsHeaders(request.headers, "GET, POST, DELETE, OPTIONS") });
    response.end(JSON.stringify({ error: message.slice(0, 1600), ...(error instanceof HttpError && error.details ? { details: error.details } : {}) }));
  }
});

if (process.argv[1]
  && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url))) {
  server.listen(PORT, "127.0.0.1", () => {
  if (process.env.TRACK_AUDACITY_PIPELINE_SERVICE === "1") {
    void hydrateAudacityPipeline().catch((error) => console.error("[speech-remove] restauration du service natif Audacity impossible", error));
  }
  if (process.env.TRACK_SPEECH_NATIVE_WORKER !== "1") {
    void hydrateFrameAnimationJobs().catch((error) => console.error("[speech-remove] restauration des jobs frame-animation impossible", error));
    void hydrateCompilationJobs().catch((error) => console.error("[speech-remove] restauration des compilations impossible", error));
    void hydrateVisualVariationJobs().catch((error) => console.error("[speech-remove] restauration des jobs de variation impossible", error));
    void hydrateVisualVariationWatchers().catch((error) => console.error("[speech-remove] restauration de la surveillance visuelle impossible", error));
    void hydrateAudacityPipeline().catch((error) => console.error("[speech-remove] restauration de la surveillance Audacity impossible", error));
    void cleanupAnalysisSessions().catch((error) => console.error("[speech-remove] nettoyage des sessions d’analyse impossible", error));
    void cleanupTtsJobs().catch((error) => console.error("[speech-remove] nettoyage des narrations générées impossible", error));
    const ttsCleanupTimer = setInterval(() => { void cleanupTtsJobs().catch((error) => console.error("[speech-remove] nettoyage des narrations générées impossible", error)); }, 60 * 60 * 1000);
    ttsCleanupTimer.unref();
  }
  let status;
  try { status = engineStatus(); } catch { status = { ready: false }; }
  console.log(`[speech-remove] moteur local prêt sur http://127.0.0.1:${PORT} · whisper.cpp ${status.ready ? "configuré" : "à configurer"}`);
  });
}
