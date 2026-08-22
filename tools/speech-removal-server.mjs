#!/usr/bin/env node

import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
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
  return Response.json({ service: "speech-removal", ffmpeg: ffmpegReady, ...status, message });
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
    const media = await inspectMedia(saved.inputPath, command);
    if (!media.hasAudio) throw new HttpError("Cette vidéo ne contient pas de piste audio exploitable.", 422);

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
    const segments = normalizeSegments(raw, media.duration, sensitivity, musicPresent, keepAmbiguous, mergeShortGaps, engine.vadReady);
    const warnings = [];
    warnings.push("Protection active : la musique, l’ambiance et les bruits ne sont retirés que lorsqu’une parole humaine est confirmée par le VAD et la transcription.");
    if (!engine.vadReady) warnings.push("Le modèle Silero VAD n’est pas configuré : les activités sonores non confirmées sont conservées par prudence et la précision des limites sera moins bonne.");
    if (!segments.length) warnings.push("Aucune parole confirmée : la vidéo sera conservée telle quelle.");
    if (segments.some((segment) => (segment.confidence || 0) < 0.65 || segment.confidenceEstimated)) warnings.push("Certains segments ont une confiance estimée ou modérée : vérifiez la timeline avant l’export.");
    return Response.json({ analysis: { duration: media.duration, segments, warnings, engine: engine.vadReady ? "whisper.cpp + Silero VAD + FFmpeg" : "whisper.cpp + FFmpeg" } });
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
