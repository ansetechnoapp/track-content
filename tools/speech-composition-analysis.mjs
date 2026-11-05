import { createReadStream, existsSync } from "node:fs";
import { lstat, mkdir, mkdtemp, realpath, rm, readFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { runLocalCommand } from "./local-process.mjs";
import { normalizeSegments, restrictSegmentsToInaSpeech } from "./speech-detection.mjs";
import { detectVisibleHumanSegments } from "./visual-human-detection.mjs";

export const MAX_SOURCE_BYTES = 20 * 1024 * 1024 * 1024;
const DEFAULT_COMMAND_TIMEOUT_MS = 15 * 60 * 1000;
const COMMAND_TIMEOUT_MS_VALUE = Number.parseInt(process.env.TRACK_SPEECH_TIMEOUT_MS || "", 10);
const COMMAND_TIMEOUT_MS = Number.isFinite(COMMAND_TIMEOUT_MS_VALUE) && COMMAND_TIMEOUT_MS_VALUE > 0
  ? COMMAND_TIMEOUT_MS_VALUE
  : DEFAULT_COMMAND_TIMEOUT_MS;
const DEFAULT_WHISPER_TIMEOUT_MAX_MS = 4 * 60 * 60 * 1000;
const WHISPER_TIMEOUT_MAX_MS_VALUE = Number.parseInt(process.env.TRACK_WHISPER_TIMEOUT_MAX_MS || "", 10);
const WHISPER_TIMEOUT_MAX_MS = Number.isFinite(WHISPER_TIMEOUT_MAX_MS_VALUE) && WHISPER_TIMEOUT_MAX_MS_VALUE > 0
  ? WHISPER_TIMEOUT_MAX_MS_VALUE
  : DEFAULT_WHISPER_TIMEOUT_MAX_MS;
const WHISPER_TIMEOUT_OVERRIDE_MS = Number.parseInt(process.env.TRACK_WHISPER_TIMEOUT_MS || "", 10);
const ANALYSIS_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 6144, cpuThreads: 2, locks: ["heavy-render"] });
const SENSITIVITIES = new Set(["prudent", "normal", "agressif"]);
export const DEFAULT_COMPOSITION_SPEECH_OPTIONS = Object.freeze({
  sensitivity: "normal",
  keepAmbiguous: false,
  mergeShortGaps: true,
});
const ANALYSIS_VERSION = "word-timecodes-v8-legacy-defaults";

// Keep the ordinary speech/FFmpeg command limit, but budget Whisper from the
// selected audio duration: four times real-time plus five minutes, capped at
// four hours. TRACK_WHISPER_TIMEOUT_MS can override the calculated budget.
export function whisperTimeoutMsForDuration(durationSeconds, {
  baseTimeoutMs = COMMAND_TIMEOUT_MS,
  overrideTimeoutMs = WHISPER_TIMEOUT_OVERRIDE_MS,
  maxTimeoutMs = WHISPER_TIMEOUT_MAX_MS,
  realtimeFactor = 4,
  overheadMs = 5 * 60 * 1000,
} = {}) {
  const base = Number.isFinite(baseTimeoutMs) && baseTimeoutMs > 0
    ? baseTimeoutMs
    : DEFAULT_COMMAND_TIMEOUT_MS;
  const maximum = Number.isFinite(maxTimeoutMs) && maxTimeoutMs > 0
    ? maxTimeoutMs
    : DEFAULT_WHISPER_TIMEOUT_MAX_MS;
  if (Number.isFinite(overrideTimeoutMs) && overrideTimeoutMs > 0) {
    return Math.min(overrideTimeoutMs, maximum);
  }
  const duration = Number(durationSeconds);
  const factor = Number.isFinite(realtimeFactor) && realtimeFactor > 0 ? realtimeFactor : 4;
  const overhead = Number.isFinite(overheadMs) && overheadMs >= 0 ? overheadMs : 5 * 60 * 1000;
  const scaled = Number.isFinite(duration) && duration > 0
    ? Math.ceil(duration * 1000 * factor + overhead)
    : base;
  return Math.min(maximum, Math.max(base, scaled));
}

export function resolveCompositionSpeechOptions(options = {}) {
  const sensitivity = options.sensitivity ?? DEFAULT_COMPOSITION_SPEECH_OPTIONS.sensitivity;
  const keepAmbiguous = options.keepAmbiguous ?? DEFAULT_COMPOSITION_SPEECH_OPTIONS.keepAmbiguous;
  const mergeShortGaps = options.mergeShortGaps ?? DEFAULT_COMPOSITION_SPEECH_OPTIONS.mergeShortGaps;
  if (!SENSITIVITIES.has(sensitivity)) throw new Error("Le niveau de sensibilité de l’analyse est invalide.");
  if (typeof keepAmbiguous !== "boolean" || typeof mergeShortGaps !== "boolean") {
    throw new Error("Les réglages de protection et de fusion des paroles sont invalides.");
  }
  return { sensitivity, keepAmbiguous, mergeShortGaps };
}

export function normalizeCompositionSpeechSegments(raw, duration, options = {}) {
  const resolved = resolveCompositionSpeechOptions(options);
  return normalizeSegments(
    raw,
    duration,
    resolved.sensitivity,
    true,
    resolved.keepAmbiguous,
    resolved.mergeShortGaps,
    options.hasVad === true,
  );
}

function resourceProgressCallbacks() {
  let waiting = false;
  return {
    onResourceWaiting(resources) {
      if (waiting) return;
      waiting = true;
      process.stderr.write(`En attente des ressources locales · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads.\n`);
    },
    onResourceAcquired(resources) {
      if (!waiting) return;
      waiting = false;
      process.stderr.write(`Analyse lancée · ${resources.memoryMiB} Mio RAM · ${resources.cpuThreads} threads.\n`);
    },
  };
}

function canRun(command, args = ["--help"]) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true, timeout: 5_000 });
  return !result.error && (result.status === 0 || result.status === 1);
}

async function resolveFfmpegCommand() {
  const configured = process.env.FFMPEG_BIN || process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_PATH;
  if (configured && existsSync(configured) && canRun(configured, ["-version"])) return configured;
  let optionalFfmpegLoadError = null;
  try {
    const optionalFfmpeg = await import("ffmpeg-static");
    if (optionalFfmpeg.default && canRun(optionalFfmpeg.default, ["-version"])) return optionalFfmpeg.default;
  } catch (error) {
    optionalFfmpegLoadError = error;
  }
  if (canRun("ffmpeg", ["-version"])) return "ffmpeg";
  if (optionalFfmpegLoadError && optionalFfmpegLoadError.code !== "ERR_MODULE_NOT_FOUND") {
    throw new Error("Le chargement de ffmpeg-static a échoué et FFmpeg n’est pas disponible dans le PATH.", {
      cause: optionalFfmpegLoadError,
    });
  }
  throw new Error("FFmpeg est introuvable dans le runtime local du Studio.");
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

function canRunSuccessfully(command, args) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true, timeout: 5_000 });
  return !result.error && result.status === 0;
}

function resolveInaPython() {
  const configured = process.env.INA_SPEECH_PYTHON;
  const localCandidates = [
    path.join(process.cwd(), ".venv-ina-speech", "Scripts", "python.exe"),
    path.join(process.cwd(), ".venv-ina-speech", "bin", "python"),
  ];
  const check = "import importlib.util,sys; names=('inaSpeechSegmenter','tensorflow','onnxruntime'); sys.exit(0 if all(importlib.util.find_spec(name) for name in names) else 1)";
  for (const candidate of [configured, ...localCandidates].filter(Boolean)) {
    if (existsSync(candidate) && canRunSuccessfully(candidate, ["-c", check])) return candidate;
  }
  return null;
}

function resolveInaScript() {
  const candidate = path.join(process.cwd(), "tools", "ina-speech-segmenter.py");
  return existsSync(candidate) ? candidate : null;
}

function engineStatus() {
  const whisperCommand = resolveWhisperCommand();
  const whisperModel = resolveWhisperModel();
  const vadModel = resolveVadModel();
  const inaPython = resolveInaPython();
  const inaScript = resolveInaScript();
  return {
    whisperCommand,
    whisperModel,
    vadModel,
    vadReady: Boolean(vadModel),
    inaPython,
    inaScript,
    inaReady: Boolean(inaPython && inaScript),
    ready: Boolean(whisperCommand && whisperModel),
  };
}

async function runCommand(command, args, cwd, timeoutMs = COMMAND_TIMEOUT_MS) {
  const resourceCallbacks = resourceProgressCallbacks();
  const result = await runLocalCommand(command, args, {
    cwd,
    timeoutMs,
    maxStdoutBytes: 100_000,
    maxStderrBytes: 20_000,
    resources: ANALYSIS_RESOURCES,
    ...resourceCallbacks,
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

function externalMediaPath(filePath) {
  if (process.platform !== "win32") return filePath;
  if (filePath.startsWith("\\\\?\\UNC\\")) return `\\\\${filePath.slice(8)}`;
  if (filePath.startsWith("\\\\?\\")) return filePath.slice(4);
  return filePath;
}

async function hashFile(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

function inspectMedia(inputPath, command) {
  const result = spawnSync(command, ["-hide_banner", "-i", inputPath], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 30_000,
  });
  if (result.error) throw new Error(`FFmpeg n’a pas pu lire le média : ${result.error.message}`);
  if (result.signal) throw new Error("La lecture des informations du média a été interrompue.");
  const output = `${result.stdout || ""}\n${result.stderr || ""}`;
  const durationMatch = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  const duration = durationMatch
    ? Number(durationMatch[1]) * 3_600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3])
    : 0;
  const videoMatch = output.match(/Video:.*?(\d{2,5})x(\d{2,5})/is);
  return {
    duration,
    hasVideo: /Video:/i.test(output),
    hasAudio: /Audio:/i.test(output),
    width: videoMatch ? Number(videoMatch[1]) : 0,
    height: videoMatch ? Number(videoMatch[2]) : 0,
  };
}

async function detectInaSegments({ inputPath, tempDir, command, engine }) {
  if (!engine.inaReady) return { segments: null, warning: null };
  const outputPath = path.join(tempDir, "analysis-ina.json");
  try {
    await runCommand(engine.inaPython, [
      engine.inaScript,
      "--input", inputPath,
      "--output", outputPath,
      "--ffmpeg", command,
      "--batch-size", "16",
    ], tempDir);
    const payload = JSON.parse(await readFile(outputPath, "utf8"));
    const segments = (Array.isArray(payload?.segments) ? payload.segments : [])
      .map((segment) => ({ label: String(segment?.label || ""), start: Number(segment?.start), end: Number(segment?.end) }))
      .filter((segment) => Number.isFinite(segment.start) && Number.isFinite(segment.end) && segment.end > segment.start);
    if (!segments.some((segment) => ["speech", "male", "female"].includes(segment.label.toLowerCase()))) {
      throw new Error("aucune plage de parole exploitable n’a été retournée");
    }
    return { segments, warning: null };
  } catch (error) {
    return {
      segments: null,
      warning: `inaSpeechSegmenter n’a pas pu filtrer l’audio; la transcription Whisper est conservée sans ce filtre : ${error instanceof Error ? error.message : String(error)}`,
    };
  }
}

export function applyInaSpeechFilter(confirmedSegments, inaSegments) {
  const confirmed = Array.isArray(confirmedSegments) ? confirmedSegments : [];
  if (!Array.isArray(inaSegments)) return { segments: confirmed, used: false };
  const filtered = restrictSegmentsToInaSpeech(confirmed, inaSegments);
  if (confirmed.length > 0 && filtered.length === 0) {
    return { segments: confirmed, used: false };
  }
  return { segments: filtered, used: true };
}

async function detectSpeechSegments({ inputPath, tempDir, command, engine, duration, sensitivity, keepAmbiguous, mergeShortGaps, analysisRange }) {
  const audioPath = path.join(tempDir, "analysis.wav");
  const extractArgs = ["-hide_banner", "-loglevel", "error", "-y"];
  if (analysisRange) extractArgs.push("-ss", String(analysisRange.startSeconds));
  extractArgs.push("-i", inputPath);
  if (analysisRange) extractArgs.push("-t", String(analysisRange.durationSeconds));
  extractArgs.push("-map", "0:a:0", "-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", audioPath);
  await runCommand(command, extractArgs, tempDir);

  const ina = await detectInaSegments({ inputPath: audioPath, tempDir, command, engine });
  const outputPrefix = path.join(tempDir, "analysis-transcription");
  const audioDurationSeconds = analysisRange?.durationSeconds ?? duration;
  const whisperTimeoutMs = whisperTimeoutMsForDuration(audioDurationSeconds);
  const whisperStartedAt = Date.now();
  process.stderr.write(
    `Whisper · ${(audioDurationSeconds / 60).toFixed(1)} min d’audio · délai maximal ${Math.ceil(whisperTimeoutMs / 60_000)} min.\n`,
  );
  try {
    await runCommand(engine.whisperCommand, buildWhisperArgs({
      engine,
      audioPath,
      outputPrefix,
      sensitivity,
      keepAmbiguous,
      musicPresent: true,
    }), tempDir, whisperTimeoutMs);
    process.stderr.write(`Whisper terminé en ${Math.ceil((Date.now() - whisperStartedAt) / 1000)} s.\n`);
  } catch (error) {
    const elapsedSeconds = Math.ceil((Date.now() - whisperStartedAt) / 1000);
    process.stderr.write(
      `Whisper interrompu après ${elapsedSeconds} s; budget alloué : ${Math.ceil(whisperTimeoutMs / 1000)} s.\n`,
    );
    const detail = error instanceof Error ? error.message : String(error);
    throw Object.assign(new Error(
      `${detail} Audio analysé : ${Math.round(audioDurationSeconds)} s; durée écoulée : ${elapsedSeconds} s; budget : ${Math.ceil(whisperTimeoutMs / 1000)} s.`,
      { cause: error },
    ), { code: error?.code });
  }
  const raw = JSON.parse(await readFile(`${outputPrefix}.json`, "utf8"));
  const confirmed = normalizeCompositionSpeechSegments(raw, analysisRange?.durationSeconds ?? duration, {
    sensitivity,
    keepAmbiguous,
    mergeShortGaps,
    hasVad: engine.vadReady,
  });
  const filtered = applyInaSpeechFilter(confirmed, ina.segments);
  const inaWarning = ina.warning || (ina.segments && !filtered.used
    ? "inaSpeechSegmenter n’a recoupé aucune parole confirmée; les passages Whisper sont conservés pour vérification."
    : null);
  return { segments: filtered.segments, inaUsed: filtered.used, inaWarning };
}

function buildWhisperArgs({ engine, audioPath, outputPrefix, sensitivity, keepAmbiguous, musicPresent }) {
  const args = [
    "-m", engine.whisperModel,
    "-f", audioPath,
    "-ojf",
    "-of", outputPrefix,
    "-l", "auto",
    "-t", "2",
    "-np",
    "-nf",
    "-sns",
    "-tp", "0.0",
    "-nth", musicPresent ? "0.45" : "0.60",
  ];
  if (engine.vadReady && engine.vadModel) {
    const vad = getVadSettings(sensitivity, keepAmbiguous);
    args.push(
      "--vad", "-vm", engine.vadModel,
      "-vt", String(vad.threshold),
      "-vspd", String(vad.minSpeechDurationMs),
      "-vsd", String(vad.minSilenceDurationMs),
      "-vmsd", String(vad.maxSpeechDurationS),
      "-vp", String(vad.speechPadMs),
      "-vo", "0.10",
    );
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

function normalizeVisualRanges(ranges, duration) {
  const normalized = (Array.isArray(ranges) ? ranges : [])
    .map((range) => ({
      start: Math.max(0, Math.min(duration, Number(range?.start) || 0)),
      end: Math.max(0, Math.min(duration, Number(range?.end) || 0)),
    }))
    .filter((range) => range.end > range.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);
  const merged = [];
  for (const range of normalized) {
    const previous = merged.at(-1);
    if (previous && range.start <= previous.end) previous.end = Math.max(previous.end, range.end);
    else merged.push(range);
  }
  return merged;
}

export function splitSpeechByVisualContext(speechSegments, visualRanges, duration, visualStatus) {
  const normalizedSpeech = (Array.isArray(speechSegments) ? speechSegments : [])
    .map((segment) => ({
      ...segment,
      start: Math.max(0, Math.min(duration, Number(segment?.start) || 0)),
      end: Math.max(0, Math.min(duration, Number(segment?.end) || 0)),
    }))
    .filter((segment) => segment.end > segment.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);

  if (visualStatus !== "used") {
    return normalizedSpeech.map((segment) => ({
      ...segment,
      visualContext: "unknown",
      reason: "parole confirmée · contexte visuel inconnu",
    }));
  }

  const humans = normalizeVisualRanges(visualRanges, duration);
  return normalizedSpeech.flatMap((segment) => {
    let low = 0;
    let high = humans.length;
    while (low < high) {
      const middle = (low + high) >>> 1;
      if (humans[middle].end <= segment.start) low = middle + 1;
      else high = middle;
    }

    const pieces = [];
    let cursor = segment.start;
    for (let index = low; index < humans.length && humans[index].start < segment.end; index += 1) {
      const human = humans[index];
      if (human.start > cursor) {
        pieces.push({
          ...segment,
          start: cursor,
          end: Math.min(human.start, segment.end),
          visualContext: "non-human-visible",
          reason: "parole détectée · aucune personne détectée",
        });
      }
      const humanStart = Math.max(cursor, human.start);
      const humanEnd = Math.min(segment.end, human.end);
      if (humanEnd > humanStart) {
        pieces.push({
          ...segment,
          start: humanStart,
          end: humanEnd,
          visualContext: "human-visible",
          reason: "parole détectée + humain visible",
        });
      }
      cursor = Math.max(cursor, humanEnd);
      if (cursor >= segment.end) break;
    }
    if (cursor < segment.end) {
      pieces.push({
        ...segment,
        start: cursor,
        end: segment.end,
        visualContext: "non-human-visible",
        reason: "parole détectée · aucune personne détectée",
      });
    }
    return pieces.filter((piece) => piece.end > piece.start);
  });
}

function assistantReport(key, name, status, detail) {
  return { key, name, status, detail };
}

function analysisFingerprint(sourceHash, sensitivity, keepAmbiguous, mergeShortGaps, engine) {
  return createHash("sha256").update(JSON.stringify({
    sourceHash,
    sensitivity,
    keepAmbiguous,
    mergeShortGaps,
    whisperCommand: engine.whisperCommand,
    whisperModel: engine.whisperModel,
    vadModel: engine.vadModel,
    inaPython: engine.inaPython,
    inaScript: engine.inaScript,
    analysisVersion: ANALYSIS_VERSION,
  })).digest("hex");
}

export async function analyzeCompositionSpeechFile({
  sourcePath,
  sourceSha256,
  sourceStartUs,
  sourceDurationUs,
  workingDirectory = null,
  sensitivity = DEFAULT_COMPOSITION_SPEECH_OPTIONS.sensitivity,
  keepAmbiguous = DEFAULT_COMPOSITION_SPEECH_OPTIONS.keepAmbiguous,
  mergeShortGaps = DEFAULT_COMPOSITION_SPEECH_OPTIONS.mergeShortGaps,
} = {}) {
  const requestedPath = path.resolve(String(sourcePath || ""));
  const expectedHash = String(sourceSha256 || "").toLowerCase();
  if (!path.isAbsolute(requestedPath) || !/^[a-f0-9]{64}$/.test(expectedHash)) {
    throw new Error("La source locale de l’analyse doit avoir un chemin absolu et un SHA-256 valide.");
  }
  if (!Number.isSafeInteger(sourceStartUs) || sourceStartUs < 0
      || !Number.isSafeInteger(sourceDurationUs) || sourceDurationUs <= 0) {
    throw new Error("La portion source à analyser doit être fournie en microsecondes valides.");
  }
  const speechOptions = resolveCompositionSpeechOptions({ sensitivity, keepAmbiguous, mergeShortGaps });

  const input = await lstat(requestedPath).catch((error) => {
    throw new Error(`Le média sélectionné n’est plus accessible : ${error.message}`);
  });
  if (!input.isFile() || input.isSymbolicLink() || input.size < 1 || input.size > MAX_SOURCE_BYTES) {
    throw new Error("Le média doit être un fichier vidéo local ordinaire de 1 octet à 20 Gio.");
  }
  const canonicalPath = await realpath(requestedPath);
  if ((await hashFile(canonicalPath)).toLowerCase() !== expectedHash) {
    throw new Error("Le fichier vidéo a changé depuis son ajout au montage. Actualise le média avant de l’analyser.");
  }

  const command = await resolveFfmpegCommand();
  const media = inspectMedia(externalMediaPath(canonicalPath), command);
  if (!media.hasVideo || !Number.isFinite(media.duration) || media.duration <= 0) {
    throw new Error("Le fichier source ne contient pas de vidéo exploitable.");
  }
  const startSeconds = sourceStartUs / 1_000_000;
  const requestedDurationSeconds = sourceDurationUs / 1_000_000;
  if (startSeconds >= media.duration || startSeconds + requestedDurationSeconds > media.duration + 0.5) {
    throw new Error("La portion source du clip sélectionné est invalide ou dépasse la durée réelle de la vidéo.");
  }
  const analysisRange = {
    startSeconds,
    durationSeconds: Math.min(requestedDurationSeconds, media.duration - startSeconds),
  };
  if (!Number.isFinite(analysisRange.durationSeconds) || analysisRange.durationSeconds <= 0) {
    throw new Error("La portion source du clip sélectionné est vide ou hors du fichier vidéo.");
  }

  if (!media.hasAudio) {
    const finalHash = (await hashFile(canonicalPath)).toLowerCase();
    if (finalHash !== expectedHash) throw new Error("Le fichier vidéo a changé pendant l’analyse.");
    return {
      analysisVersion: ANALYSIS_VERSION,
      sourceHash: finalHash,
      duration: media.duration,
      segments: [],
      warnings: ["Aucune piste audio exploitable : aucune parole ne peut être détectée dans le clip sélectionné. Il sera placé dans Reste."],
      assistants: [],
      visualHuman: { status: "not-needed-no-audio", sampleFps: null, sampleCount: 0, positiveCount: 0, rangeCount: 0, elapsedSeconds: 0 },
      engine: "FFmpeg",
    };
  }

  const engine = engineStatus();
  if (!engine.ready) throw new Error("Le moteur local n’est pas configuré. Vérifie whisper.cpp et ses modèles avant de relancer l’analyse.");

  const { sensitivity: sensitivityValue, keepAmbiguous: keepAmbiguousValue, mergeShortGaps: mergeShortGapsValue } = speechOptions;
  const tempDir = workingDirectory
    ? await (async () => {
      await mkdir(workingDirectory, { recursive: false });
      return workingDirectory;
    })()
    : await mkdtemp(path.join(os.tmpdir(), "track-content-composition-speech-"));
  try {
    let visualAnalysis = null;
    try {
      const sampleFps = Math.max(0.25, Math.min(2, Number(process.env.VISUAL_HUMAN_SAMPLE_FPS || 1)));
      const resourceCallbacks = resourceProgressCallbacks();
      visualAnalysis = await detectVisibleHumanSegments({
        inputPath: externalMediaPath(canonicalPath),
        tempDir,
        ffmpeg: command,
        sampleFps,
        confidence: 0.42,
        startTime: analysisRange.startSeconds,
        duration: analysisRange.durationSeconds,
        ...resourceCallbacks,
      });
    } catch (error) {
      visualAnalysis = { status: "unavailable", ranges: [], error: error instanceof Error ? error.message : String(error) };
    }

    const speechResult = await detectSpeechSegments({
      inputPath: externalMediaPath(canonicalPath),
      tempDir,
      command,
      engine,
      duration: media.duration,
      sensitivity: sensitivityValue,
      keepAmbiguous: keepAmbiguousValue,
      mergeShortGaps: mergeShortGapsValue,
      analysisRange,
    });
    const localizedSegments = splitSpeechByVisualContext(
      speechResult.segments,
      visualAnalysis?.ranges || [],
      analysisRange.durationSeconds,
      visualAnalysis?.status,
    );
    const segments = localizedSegments.map((segment) => ({
      ...segment,
      start: segment.start + analysisRange.startSeconds,
      end: segment.end + analysisRange.startSeconds,
    }));
    const finalHash = (await hashFile(canonicalPath)).toLowerCase();
    if (finalHash !== expectedHash) throw new Error("Le fichier vidéo a changé pendant l’analyse; aucun résultat ne peut être appliqué.");

    const warnings = [];
    if (speechResult.inaWarning) warnings.push(speechResult.inaWarning);
    warnings.push(visualAnalysis?.status === "used"
      ? "Chaque parole confirmée est classée selon le contexte visuel : humain visible ou absence de détection humaine. Le reste de la vidéo reste dans la troisième piste."
      : "La détection humaine n’a pas abouti. Vérifie et classe manuellement chaque passage parlé.");
    if (!engine.vadReady) warnings.push("Le modèle Silero VAD n’est pas configuré : les activités sonores non confirmées sont conservées par prudence et la précision des limites sera moins bonne.");
    if (visualAnalysis?.status !== "used") warnings.push("La détection humaine n’a pas pu être exécutée : les plages parlées sont conservées dans l’analyse, mais doivent être classées manuellement.");
    if (!segments.length) warnings.push("Aucune parole confirmée dans le clip sélectionné : toute sa durée ira dans la piste RESTE.");
    if (segments.some((segment) => ((segment.confidence || 0) < 0.65 || segment.confidenceEstimated))) {
      warnings.push("Certains segments parlés ont une confiance estimée ou modérée : vérifie la timeline avant l’export.");
    }

    const visualHuman = visualAnalysis ? {
      status: visualAnalysis.status,
      sampleFps: visualAnalysis.sampleFps || null,
      sampleCount: visualAnalysis.sampleCount || 0,
      positiveCount: visualAnalysis.positiveCount || 0,
      rangeCount: Array.isArray(visualAnalysis.ranges) ? visualAnalysis.ranges.length : 0,
      elapsedSeconds: visualAnalysis.elapsedSeconds || 0,
    } : { status: "unavailable", sampleFps: null, sampleCount: 0, positiveCount: 0, rangeCount: 0, elapsedSeconds: 0 };
    const assistants = [
      assistantReport("mediaInfo", "MediaInfo", "not-selected", "Contrôle désactivé pour analyser uniquement le clip sélectionné."),
      assistantReport("sceneDetection", "PySceneDetect", "not-selected", "Les raccords restent gérés par la détection de parole standard."),
      assistantReport(
        "visualHuman",
        "Détection humaine",
        visualAnalysis?.status === "used" ? "used" : "unavailable",
        visualAnalysis?.status === "used"
          ? `${visualHuman.rangeCount} plage${visualHuman.rangeCount > 1 ? "s" : ""} où une personne est visible · ${visualHuman.sampleCount} images échantillonnées.`
          : "Le modèle ONNX ou l’environnement CPU n’est pas disponible; classe manuellement les passages parlés.",
      ),
      assistantReport("subtitleSync", "FFsubsync", "not-selected", "Aucune vérification de sous-titres demandée."),
      assistantReport(
        "inaSpeechSegmenter",
        "inaSpeechSegmenter",
        speechResult.inaUsed ? "used" : "unavailable",
        speechResult.inaUsed
          ? "Classification parole/musique/bruit utilisée comme filtre avant la décision Whisper."
          : speechResult.inaWarning || "inaSpeechSegmenter n’est pas configuré; Whisper local reste utilisé avec ses garde-fous.",
      ),
    ];
    const engineLabel = speechResult.inaUsed ? "inaSpeechSegmenter (speech/music/noise) + " : "";
    const vadLabel = engine.vadReady ? "Silero VAD + " : "";
    return {
      analysisVersion: ANALYSIS_VERSION,
      sourceHash: finalHash,
      analysisFingerprint: analysisFingerprint(finalHash, sensitivityValue, keepAmbiguousValue, mergeShortGapsValue, engine),
      duration: media.duration,
      segments,
      warnings,
      assistants,
      visualHuman,
      engine: `${engineLabel}whisper.cpp + ${vadLabel}FFmpeg`,
    };
  } finally {
    await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
}
