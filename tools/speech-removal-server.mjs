#!/usr/bin/env node

import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { Readable } from "node:stream";
import ffmpegStatic from "ffmpeg-static";
import { normalizeSegments } from "./speech-detection.mjs";

const PORT = Number.parseInt(process.env.TRACK_SPEECH_PORT || "8789", 10);
const MAX_INPUT_BYTES = 250 * 1024 * 1024;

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
  return { whisperCommand, whisperModel, vadModel, vadReady: Boolean(vadModel), ready: Boolean(whisperCommand && whisperModel) };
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
  response.headers.set("Access-Control-Expose-Headers", "Content-Disposition, Content-Length");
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
    : status.vadReady
      ? "Le moteur local est prêt avec Silero VAD."
      : "Le moteur local est prêt, mais le modèle Silero VAD manque encore.";
  return Response.json({ service: "speech-removal", ffmpeg: ffmpegReady, optionalTools: optionalToolStatus(), ...status, message });
}

async function saveUpload(formData) {
  const uploaded = formData.get("video");
  if (!(uploaded instanceof File)) throw new HttpError("Sélectionnez une vidéo locale.", 400);
  if (uploaded.size > MAX_INPUT_BYTES) throw new HttpError("La vidéo doit faire moins de 250 Mo.", 413);
  const hasVideoExtension = /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts)$/i.test(String(uploaded.name || ""));
  if (!uploaded.type.startsWith("video/") && !hasVideoExtension) throw new HttpError("Le fichier sélectionné n’est pas une vidéo.", 400);
  const tempDir = await mkdtemp(path.join(os.tmpdir(), "track-content-speech-"));
  const inputPath = path.join(tempDir, "source-video");
  await writeFile(inputPath, Buffer.from(await uploaded.arrayBuffer()));
  return { tempDir, inputPath };
}

async function saveReferenceSubtitle(formData, tempDir) {
  const uploaded = formData.get("referenceSubtitle");
  if (!(uploaded instanceof File) || uploaded.size === 0) return null;
  if (uploaded.size > 10 * 1024 * 1024) throw new HttpError("Le fichier de sous-titres doit faire moins de 10 Mo.", 413);
  if (!/\.(srt|vtt)$/i.test(String(uploaded.name || ""))) throw new HttpError("Le fichier de référence doit être un SRT ou un VTT.", 400);
  const subtitlePath = path.join(tempDir, "reference-subtitle" + (String(uploaded.name).toLowerCase().endsWith(".vtt") ? ".vtt" : ".srt"));
  await writeFile(subtitlePath, Buffer.from(await uploaded.arrayBuffer()));
  return subtitlePath;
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
    duration: Number(general.Duration || 0) / 1000,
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
    const saved = await saveUpload(formData);
    tempDir = saved.tempDir;
    const command = resolveFfmpegCommand();
    const engine = engineStatus();
    if (!engine.ready) throw new HttpError("Le moteur local n’est pas configuré. Installez whisper.cpp, téléchargez un modèle GGML gratuit, puis définissez WHISPER_CPP_BIN et WHISPER_MODEL_PATH avant de relancer le projet.", 503);
    let media = await inspectMedia(saved.inputPath, command);
    if (!media.hasAudio) throw new HttpError("Cette vidéo ne contient pas de piste audio exploitable.", 422);
    const assistantOptions = parseAssistantOptions(formData.get("assistants"));
    const referenceSubtitle = await saveReferenceSubtitle(formData, tempDir);
    const assistants = await runOptionalAssistants({ options: assistantOptions, inputPath: saved.inputPath, subtitlePath: referenceSubtitle, tempDir, media });
    media = assistants.media;

    const audioPath = path.join(tempDir, "analysis.wav");
    await runCommand(command, ["-hide_banner", "-loglevel", "error", "-y", "-i", saved.inputPath, "-vn", "-ac", "1", "-ar", "" + 16000, "-c:a", "pcm_s16le", audioPath], tempDir);
    const outputPrefix = path.join(tempDir, "transcription");
    const sensitivity = String(formData.get("sensitivity") || "prudent");
    // This tool has one safety contract: it removes confirmed human speech
    // moments only. Do not allow a client flag to weaken that protection.
    const musicPresent = true;
    const keepAmbiguous = String(formData.get("keepAmbiguous") || "true") === "true";
    const mergeShortGaps = String(formData.get("mergeShortGaps") || "true") === "true";
    // Whisper is used as a speech confirmer, not as a generic sound detector.
    // Suppressing non-speech tokens and decoder fallback reduces music/ambience
    // hallucinations before the stricter post-filter runs.
    const whisperArgs = ["-m", engine.whisperModel, "-f", audioPath, "-ojf", "-of", outputPrefix, "-l", "auto", "-t", String(Math.min(8, Math.max(1, os.cpus().length))), "-np", "-nf", "-sns", "-tp", "0.0", "-nth", musicPresent ? "0.45" : "0.60"];
    if (engine.vadReady && engine.vadModel) {
      const vad = getVadSettings(sensitivity, keepAmbiguous);
      whisperArgs.push("--vad", "-vm", engine.vadModel, "-vt", String(vad.threshold), "-vspd", String(vad.minSpeechDurationMs), "-vsd", String(vad.minSilenceDurationMs), "-vmsd", String(vad.maxSpeechDurationS), "-vp", String(vad.speechPadMs), "-vo", "0.10");
    }
    await runCommand(engine.whisperCommand, whisperArgs, tempDir);
    const raw = JSON.parse(await readFile(`${outputPrefix}.json`, "utf8"));
    let segments = normalizeSegments(raw, media.duration, sensitivity, musicPresent, keepAmbiguous, mergeShortGaps, engine.vadReady);
    if (assistants.sceneBoundaries.length) segments = snapSpeechSegmentsToScenes(segments, assistants.sceneBoundaries);
    if (assistants.subtitleSegments.length) segments = alignSegmentsWithSubtitles(segments, assistants.subtitleSegments);
    const warnings = [];
    warnings.push("Protection active : la musique, l’ambiance et les bruits ne sont retirés que lorsqu’une parole humaine est confirmée par le VAD et la transcription.");
    if (!engine.vadReady) warnings.push("Le modèle Silero VAD n’est pas configuré : les activités sonores non confirmées sont conservées par prudence et la précision des limites sera moins bonne.");
    if (!segments.length) warnings.push("Aucune parole confirmée : la vidéo sera conservée telle quelle.");
    if (segments.some((segment) => (segment.confidence || 0) < 0.65 || segment.confidenceEstimated)) warnings.push("Certains segments ont une confiance estimée ou modérée : vérifiez la timeline avant l’export.");
    return Response.json({ analysis: { duration: media.duration, segments, warnings, assistants: assistants.reports, engine: engine.vadReady ? "whisper.cpp + Silero VAD + FFmpeg" : "whisper.cpp + FFmpeg" } });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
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
    const saved = await saveUpload(formData);
    tempDir = saved.tempDir;
    const command = resolveFfmpegCommand();
    const media = await inspectMedia(saved.inputPath, command);
    const segments = parseSegments(String(formData.get("segments") || "[]"), media.duration);
    const mode = String(formData.get("mode") || "remove-speech");
    const kept = mode === "keep-speech" ? segments : complement(media.duration, segments);
    if (!kept.length) throw new HttpError(mode === "keep-speech" ? "Aucun segment parlé à conserver." : "La vidéo contient uniquement des segments parlés.", 422);
    const outputPath = path.join(tempDir, "result.mp4");
    const filter = buildConcatFilter(kept, media.hasAudio);
    const args = ["-hide_banner", "-loglevel", "error", "-y", "-i", saved.inputPath, "-filter_complex", filter, "-map", "[outv]"];
    if (media.hasAudio) args.push("-map", "[outa]");
    args.push("-c:v", chooseVideoCodec(command), "-preset", "veryfast", "-crf", "23");
    if (media.hasAudio) args.push("-c:a", "aac", "-b:a", "128k");
    else args.push("-an");
    args.push("-pix_fmt", "yuv420p", "-movflags", "+faststart", outputPath);
    await runCommand(command, args, tempDir);
    const output = await readFile(outputPath);
    return new Response(new Uint8Array(output), { headers: { "Content-Type": "video/mp4", "Content-Length": String(output.byteLength), "Content-Disposition": `attachment; filename="video-${mode}.mp4"`, "Cache-Control": "no-store" } });
  } finally {
    if (tempDir) await rm(tempDir, { recursive: true, force: true }).catch(() => undefined);
  }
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

function complement(duration, segments) {
  const result = [];
  let cursor = 0;
  for (const segment of segments) {
    if (segment.start > cursor + 0.25) result.push({ start: cursor, end: segment.start });
    cursor = Math.max(cursor, segment.end);
  }
  if (cursor < duration - 0.25) result.push({ start: cursor, end: duration });
  return result;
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
    let result;
    if (request.method === "GET" && request.url === "/health") result = await health();
    else if (request.method === "POST" && request.url === "/api/speech/analyze") result = await analyzeSpeech(webRequest);
    else if (request.method === "POST" && request.url === "/api/speech/remove") result = await removeSpeech(webRequest);
    else result = Response.json({ error: "Route vidéo introuvable." }, { status: 404 });
    result = addCorsHeaders(result, request.headers.origin);
    response.statusCode = result.status;
    result.headers.forEach((value, key) => response.setHeader(key, value));
    response.end(Buffer.from(await result.arrayBuffer()));
  } catch (error) {
    const status = error instanceof HttpError ? error.status : 500;
    const message = error instanceof Error ? error.message : "Le traitement local a échoué.";
    response.writeHead(status, { "Content-Type": "application/json; charset=utf-8", "Access-Control-Allow-Origin": request.headers.origin || "*" });
    response.end(JSON.stringify({ error: message.slice(0, 1600) }));
  }
});

server.listen(PORT, "127.0.0.1", () => {
  const status = engineStatus();
  console.log(`[speech-remove] moteur local prêt sur http://127.0.0.1:${PORT} · whisper.cpp ${status.ready ? "configuré" : "à configurer"}`);
});
