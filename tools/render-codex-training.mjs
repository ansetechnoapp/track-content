#!/usr/bin/env node

import { buildCodexTrainingHyperFramesComponent } from "../backend/domain/codex-training-hyperframes/component.ts";
import { CODEX_TRAINING_HYPERFRAMES } from "../backend/domain/codex-training-hyperframes/types.ts";
import ffmpegStatic from "ffmpeg-static";
import { copyFile, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { demosDirectory } from "./desktop-root.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const LOCAL_PROJECT = path.join(ROOT, "project", "00000004");
const PRODUCTION = path.join(LOCAL_PROJECT, "production");
const PUBLIC_ROOT = demosDirectory(ROOT);
const STATIC_AUDIO = path.join(PUBLIC_ROOT, "codex-training-60s", "audio");
const PIPER = path.join(ROOT, ".venv-video-tools", "Scripts", "piper.exe");
const VOICE_ROOT = path.join(ROOT, "work", "all-tools-content-2026-09-13", "audio", "piper");
const VOICE_MODEL = path.join(VOICE_ROOT, "fr_FR-siwis-medium.onnx");
const VOICE_CONFIG = `${VOICE_MODEL}.json`;
const FPS = CODEX_TRAINING_HYPERFRAMES.fps;
const SCENES = [
  { title: "Un projet qui bloque ?", voice: "Une tâche bloque ton projet ? Codex explore le code, propose des changements concrets et t’aide à avancer.", durationSeconds: 8 },
  { title: "Ouvre le bon projet", voice: "Ouvre d’abord le bon projet ou dossier. Ajoute le contexte utile et indique où Codex doit concentrer ses recherches.", durationSeconds: 8 },
  { title: "Explique ce que tu veux", voice: "Décris le résultat attendu, le problème rencontré et les limites à respecter. Ajoute un exemple ou le fichier utile.", durationSeconds: 8 },
  { title: "Planifie avant d’agir", voice: "Pour une tâche complexe, demande un plan. Relis les étapes, ajuste le périmètre, puis lance le travail.", durationSeconds: 8 },
  { title: "Examine, puis avance", voice: "Codex examine les fichiers concernés et prépare les changements selon tes consignes. Tu peux demander une proposition sans modification.", durationSeconds: 8 },
  { title: "Ajuste avec précision", voice: "Pour corriger le résultat, précise quoi changer, quoi conserver et ce qu’il faut ignorer. Une correction ciblée suffit.", durationSeconds: 8 },
  { title: "Relis les changements", voice: "Parcours le résumé et le diff. Vérifie les fichiers modifiés, puis demande une explication sur les points importants.", durationSeconds: 8 },
  { title: "Tu gardes la main", voice: "Vérifie, décide, ajuste. Tu gardes la main.", durationSeconds: 4 },
];
const TRACK_NAME = "Track Content · Codex · Formation 60 s";
const ARGS = process.argv.slice(2);
const refreshSceneIndex = ARGS.indexOf("--refresh-scene");
const refreshScene = refreshSceneIndex >= 0 ? Number(ARGS[refreshSceneIndex + 1]) : 0;
const reuseVoice = ARGS.includes("--reuse-voice");
const outputDirIndex = ARGS.indexOf("--output-dir");
const outputOverride = outputDirIndex >= 0 ? String(ARGS[outputDirIndex + 1] || "").trim() : "";
if (refreshSceneIndex >= 0 && (!Number.isInteger(refreshScene) || refreshScene < 1 || refreshScene > 8)) throw new Error("--refresh-scene attend un numéro de scène entre 1 et 8.");
if (outputDirIndex >= 0 && !outputOverride) throw new Error("--output-dir attend un dossier situé sous work/.");

const validationRun = Boolean(outputOverride);
const OUTPUT_ROOT = outputOverride ? path.resolve(ROOT, outputOverride) : PRODUCTION;
if (outputOverride) {
  const relative = path.relative(path.join(ROOT, "work"), OUTPUT_ROOT);
  if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("--output-dir doit rester dans work/ afin de garder l’audit séparé des livrables de production.");
  }
}
const AUDIO_OUTPUT = path.join(OUTPUT_ROOT, "audio");
const CLIP_OUTPUT = path.join(OUTPUT_ROOT, "capcut-media");
const LOW_OUTPUT = path.join(OUTPUT_ROOT, "rendered");
const HYPERFRAMES_RENDER_TIMEOUT_MS = 70 * 60 * 1000;
const PREVIEW_OUTPUT = validationRun
  ? path.join(OUTPUT_ROOT, "codex-formation-60s-preview.mp4")
  : path.join(PUBLIC_ROOT, "codex-formation-60s-preview.mp4");
const MANIFEST_OUTPUT = path.join(OUTPUT_ROOT, "capcut-manifest.json");
const RENDERED_WEBM = validationRun
  ? path.join(OUTPUT_ROOT, "codex-training-hyperframes-render.webm")
  : path.join(ROOT, "work", "codex-training-hyperframes-render.webm");
const RESOURCE_REQUEST = Object.freeze({ profile: "render", memoryMiB: 2304, cpuThreads: 3, locks: ["heavy-render"] });

function run(command, args, { timeout = 10 * 60 * 1000, cwd = ROOT } = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, timeout, maxBuffer: 8 * 1024 * 1024, cwd, env: resourceLeaseEnvironment() });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${path.basename(command)} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-5000)}`);
  return result;
}

function readWavDuration(bytes) {
  if (bytes.toString("ascii", 0, 4) !== "RIFF" || bytes.toString("ascii", 8, 12) !== "WAVE") throw new Error("Le fichier voix n’est pas un WAV valide.");
  let sampleRate = 0;
  let blockAlign = 0;
  let dataBytes = 0;
  for (let offset = 12; offset + 8 <= bytes.length;) {
    const id = bytes.toString("ascii", offset, offset + 4);
    const size = bytes.readUInt32LE(offset + 4);
    if (id === "fmt " && size >= 16) { blockAlign = bytes.readUInt16LE(offset + 20); sampleRate = bytes.readUInt32LE(offset + 12); }
    else if (id === "data") { dataBytes = size; break; }
    offset += 8 + size + (size % 2);
  }
  if (!sampleRate || !blockAlign || !dataBytes) throw new Error("Le WAV ne contient pas de durée audio lisible.");
  return dataBytes / blockAlign / sampleRate;
}

async function makeVoiceAssets() {
  const voiceDurations = [];
  await mkdir(AUDIO_OUTPUT, { recursive: true });
  if (!validationRun) await mkdir(STATIC_AUDIO, { recursive: true });
  for (const [index, scene] of SCENES.entries()) {
    const number = String(index + 1).padStart(2, "0");
    const textPath = path.join(AUDIO_OUTPUT, `voice-${number}.txt`);
    const outputPath = path.join(AUDIO_OUTPUT, `voice-${number}.wav`);
    const originalPath = path.join(PRODUCTION, "audio", `voice-${number}.wav`);
    const staticPath = path.join(STATIC_AUDIO, `voice-${number}.wav`);
    await writeFile(textPath, `${scene.voice}\n`, "utf8");
    let lengthScale = 0.96;
    let duration = 0;
    if (reuseVoice || validationRun) {
      const bytes = await readFile(originalPath);
      duration = readWavDuration(bytes);
      if (path.resolve(originalPath) !== path.resolve(outputPath)) await copyFile(originalPath, outputPath);
    } else {
      for (let attempt = 0; attempt < 5; attempt += 1) {
        run(PIPER, ["--model", VOICE_MODEL, "--config", VOICE_CONFIG, "--input-file", textPath, "--output-file", outputPath, "--length-scale", lengthScale.toFixed(2), "--noise-scale", "0.62", "--sentence-silence", "0.08"], { timeout: 180_000 });
        duration = readWavDuration(await readFile(outputPath));
        if (duration <= scene.durationSeconds - 0.12) break;
        lengthScale = Math.max(0.64, lengthScale * 0.86);
      }
    }
    if (duration > scene.durationSeconds - 0.05) throw new Error(`La narration de la scène ${number} dure ${duration.toFixed(2)} s et ne tient pas dans ${scene.durationSeconds} s.`);
    if (!validationRun) await copyFile(outputPath, staticPath);
    voiceDurations.push({ scene: index + 1, durationSeconds: Number(duration.toFixed(3)), targetSeconds: scene.durationSeconds, lengthScale });
    console.log(`[voix] scène ${number}: ${duration.toFixed(2)} s / ${scene.durationSeconds} s${reuseVoice || validationRun ? " (réutilisée)" : ""}`);
  }
  await writeFile(path.join(AUDIO_OUTPUT, "narration-complete.md"), [
    "# Narration — Formation Codex en une minute",
    "",
    ...SCENES.map((scene, index) => `## ${String(index + 1).padStart(2, "0")} · ${scene.title}\n\n${scene.voice}`),
    "",
  ].join("\n"), "utf8");
  return voiceDurations;
}

function resolveFfmpeg() {
  const candidate = ffmpegStatic || "ffmpeg";
  run(candidate, ["-version"], { timeout: 10_000 });
  return candidate;
}

function chooseCodec(ffmpeg) {
  const encoders = run(ffmpeg, ["-hide_banner", "-encoders"], { timeout: 20_000 });
  const output = `${encoders.stdout}\n${encoders.stderr}`;
  if (/\blibx264\b/u.test(output)) return { name: "libx264", quality: ["-preset", "fast", "-crf", "18"] };
  if (/\bh264_mf\b/u.test(output)) return { name: "h264_mf", quality: ["-b:v", "8M"] };
  throw new Error("Aucun encodeur H.264 adapté n’a été trouvé.");
}

function renderPreviewWithVoice(ffmpeg, codec, inputPath, outputPath, voiceDurations) {
  const args = ["-hide_banner", "-loglevel", "error", "-y", "-i", inputPath];
  for (let index = 0; index < SCENES.length; index += 1) args.push("-i", path.join(AUDIO_OUTPUT, `voice-${String(index + 1).padStart(2, "0")}.wav`));
  const filters = voiceDurations.map((voice, index) => {
    const delay = Math.round(SCENES.slice(0, index).reduce((sum, scene) => sum + scene.durationSeconds, 0) * 1000);
    return `[${index + 1}:a]volume=0.92,adelay=${delay}|${delay}[voice${index}]`;
  });
  filters.push(`${voiceDurations.map((_, index) => `[voice${index}]`).join("")}amix=inputs=${voiceDurations.length}:duration=longest:normalize=0,apad=whole_dur=60[audio]`);
  args.push("-filter_complex", filters.join(";"), "-map", "0:v:0", "-map", "[audio]", "-vf", "scale=1080:1920:flags=lanczos,setsar=1", "-filter_threads", "2", "-r", String(FPS), "-fps_mode", "cfr", "-threads:v", "2", "-c:v", codec.name, ...codec.quality, "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-ar", "48000", "-ac", "2", "-t", "60", "-movflags", "+faststart", outputPath);
  run(ffmpeg, args, { timeout: 600_000 });
}

function transcodeClip(ffmpeg, codec, inputPath, outputPath, startSeconds, durationSeconds) {
  run(ffmpeg, ["-hide_banner", "-loglevel", "error", "-y", "-ss", String(startSeconds), "-i", inputPath, "-t", String(durationSeconds), "-vf", "scale=1080:1920:flags=lanczos,setsar=1", "-filter_threads", "2", "-r", String(FPS), "-fps_mode", "cfr", "-threads:v", "2", "-c:v", codec.name, ...codec.quality, "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart", outputPath], { timeout: 600_000 });
}

function inspectVideo(ffmpeg, filePath, expectedDuration) {
  const probe = spawnSync(ffmpeg, ["-hide_banner", "-i", filePath], { encoding: "utf8", windowsHide: true, timeout: 30_000, env: resourceLeaseEnvironment() });
  if (probe.error) throw probe.error;
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  const dimensions = output.match(/Video:[^\r\n]*?(\d{3,5})x(\d{3,5})/iu);
  const duration = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/u);
  if (!dimensions || Number(dimensions[1]) !== 1080 || Number(dimensions[2]) !== 1920) throw new Error(`Résolution inattendue dans ${path.basename(filePath)} (1080×1920 attendu).`);
  if (!/Audio:/iu.test(output)) throw new Error(`La piste de narration manque dans ${path.basename(filePath)}.`);
  if (!duration) throw new Error(`La durée de ${path.basename(filePath)} est introuvable.`);
  const seconds = Number(duration[1]) * 3600 + Number(duration[2]) * 60 + Number(duration[3]);
  if (Math.abs(seconds - expectedDuration) > 0.15) throw new Error(`${path.basename(filePath)} dure ${seconds.toFixed(3)} s au lieu de ${expectedDuration} s.`);
  return { width: Number(dimensions[1]), height: Number(dimensions[2]), durationSeconds: Number(seconds.toFixed(3)), fps: FPS, hasAudio: true };
}

async function renderHyperFrames() {
  const compositionHtml = buildCodexTrainingHyperFramesComponent({ stylesheetHref: "vendor/tailwind.css", gsapHref: "vendor/gsap.min.js" });
  const { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile, cleanupHyperFramesRender, shouldCleanupHyperFramesRender } = await import("./hyperframes-render-service.mjs");
  const ownerId = "codex-training-hyperframes";
  const queued = await createHyperFramesCompositionRender({
    projectId: ownerId,
    ownerId,
    quality: "final",
    compositionHtml,
    compositionId: CODEX_TRAINING_HYPERFRAMES.compositionId,
    outputName: "codex-training-60s",
    outputFormat: "webm",
    durationSeconds: CODEX_TRAINING_HYPERFRAMES.durationSeconds,
    width: CODEX_TRAINING_HYPERFRAMES.width,
    height: CODEX_TRAINING_HYPERFRAMES.height,
    outputWidth: CODEX_TRAINING_HYPERFRAMES.width,
    outputHeight: CODEX_TRAINING_HYPERFRAMES.height,
    fps: FPS,
    includeAudio: false,
    includeMp4: false,
  });
  let job = queued;
  const queueDeadline = Date.now() + 35 * 60 * 1000;
  const overallDeadline = Date.now() + 90 * 60 * 1000;
  let renderDeadline = null;
  try {
    while (job.status === "queued" || job.status === "running") {
      const now = Date.now();
      if (now >= overallDeadline) throw new Error("Le rendu HyperFrames Codex a dépassé le délai global de 90 minutes.");
      if (job.status === "queued" && now >= queueDeadline) throw new Error("Le rendu HyperFrames Codex a attendu plus de 35 minutes le bail de ressources partagé.");
      if (job.status === "running" && /^(?:Rendu des images|Encodage\b)/u.test(job.phase || "") && renderDeadline === null) renderDeadline = now + HYPERFRAMES_RENDER_TIMEOUT_MS;
      if (renderDeadline !== null && now >= renderDeadline) throw new Error(`Le rendu HyperFrames Codex a dépassé le délai de ${HYPERFRAMES_RENDER_TIMEOUT_MS / 60_000} minutes après sa première image.`);
      await new Promise((resolve) => setTimeout(resolve, 400));
      job = await getHyperFramesRender(queued.jobId, ownerId);
      if (!job) throw new Error("Le service HyperFrames a perdu le rendu Codex.");
    }
    if (job.status !== "completed") throw new Error(job.error || "Le rendu HyperFrames Codex a échoué.");
    const rendered = await getHyperFramesRenderFile(queued.jobId, "webm", ownerId);
    if (!rendered) throw new Error("Le WebM HyperFrames Codex terminé est absent.");
    await mkdir(path.dirname(RENDERED_WEBM), { recursive: true });
    await copyFile(rendered.filePath, RENDERED_WEBM);
  } finally {
    if (shouldCleanupHyperFramesRender(job)) await cleanupHyperFramesRender(queued.jobId, ownerId).catch(() => undefined);
  }
}

async function main() {
  const totalDuration = SCENES.reduce((sum, scene) => sum + scene.durationSeconds, 0);
  if (SCENES.length !== 8 || totalDuration !== CODEX_TRAINING_HYPERFRAMES.durationSeconds) throw new Error("La formation doit comporter huit scènes pour une durée exacte de 60 secondes.");
  await Promise.all([mkdir(CLIP_OUTPUT, { recursive: true }), mkdir(LOW_OUTPUT, { recursive: true }), mkdir(path.dirname(PREVIEW_OUTPUT), { recursive: true }), mkdir(path.dirname(MANIFEST_OUTPUT), { recursive: true })]);
  const voiceDurations = await withResourceLease({ profile: "render", memoryMiB: 2304, cpuThreads: 2, locks: ["heavy-render"] }, makeVoiceAssets, { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });
  await renderHyperFrames();
  const ffmpeg = resolveFfmpeg();
  const codec = chooseCodec(ffmpeg);
  console.log("[conversion] aperçu HyperFrames 1080×1920 avec narration synchronisée...");
  await withResourceLease(RESOURCE_REQUEST, () => renderPreviewWithVoice(ffmpeg, codec, RENDERED_WEBM, PREVIEW_OUTPUT, voiceDurations), { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });
  const previewInfo = inspectVideo(ffmpeg, PREVIEW_OUTPUT, totalDuration);

  const clips = [];
  let fromFrame = 0;
  const refreshedManifest = refreshScene ? await readFile(MANIFEST_OUTPUT, "utf8").then((value) => JSON.parse(value)).catch(() => null) : null;
  await withResourceLease(RESOURCE_REQUEST, async () => {
    for (const [index, scene] of SCENES.entries()) {
      const number = String(index + 1).padStart(2, "0");
      const frameCount = scene.durationSeconds * FPS;
      const clipName = `codex-formation-scene-${number}.mp4`;
      const clipPath = path.join(CLIP_OUTPUT, clipName);
      const previousClip = refreshedManifest?.clips?.find((clip) => Number(clip.scene) === index + 1);
      const existingClip = await stat(clipPath).catch(() => null);
      const shouldRender = !refreshScene || index + 1 === refreshScene || !previousClip || !existingClip?.isFile();
      if (shouldRender) {
        console.log(`[extraction] scène ${number}/08 depuis HyperFrames, ${scene.durationSeconds} s...`);
        transcodeClip(ffmpeg, codec, PREVIEW_OUTPUT, clipPath, fromFrame / FPS, scene.durationSeconds);
      }
      const media = inspectVideo(ffmpeg, clipPath, scene.durationSeconds);
      clips.push({ scene: index + 1, title: scene.title, durationSeconds: scene.durationSeconds, file: path.relative(LOCAL_PROJECT, clipPath).replaceAll("\\", "/"), fileName: clipName, width: media.width, height: media.height, fps: media.fps, hasAudio: media.hasAudio, voiceDurationSeconds: voiceDurations[index].durationSeconds });
      fromFrame += frameCount;
    }
  }, { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });

  const manifest = {
    schema: 1,
    localProjectId: "00000004",
    projectId: "projet-d68a16ea-7372-4d4e-aaef-eb17a6561668",
    draftId: "FB9D2FFD-4FD3-48BF-8838-41C894F49AEA",
    title: "Formation Codex — prise en main en 1 minute",
    trackName: TRACK_NAME,
    format: "9:16",
    width: 1080,
    height: 1920,
    fps: FPS,
    durationSeconds: totalDuration,
    renderer: "HyperFrames HTML/CSS/GSAP; CapCut performs the final timeline edit",
    narration: "Piper local fr_FR-siwis-medium (assets réutilisés)",
    clips,
    preview: path.relative(LOCAL_PROJECT, PREVIEW_OUTPUT).replaceAll("\\", "/"),
    generatedAt: new Date().toISOString(),
  };
  await writeFile(MANIFEST_OUTPUT, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  const previewSize = (await stat(PREVIEW_OUTPUT)).size;
  process.stdout.write(`${JSON.stringify({ outputRoot: OUTPUT_ROOT, preview: PREVIEW_OUTPUT, previewSizeBytes: previewSize, manifest: MANIFEST_OUTPUT, ...previewInfo, clips: clips.length, trackName: TRACK_NAME, validationRun }, null, 2)}\n`);
}

await main();
