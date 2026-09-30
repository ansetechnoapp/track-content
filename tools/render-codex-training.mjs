#!/usr/bin/env node

import { bundle } from "@remotion/bundler";
import { renderMedia, selectComposition } from "@remotion/renderer";
import ffmpegStatic from "ffmpeg-static";
import { copyFile, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const LOCAL_PROJECT = path.join(ROOT, "project", "00000004");
const PRODUCTION = path.join(LOCAL_PROJECT, "production");
const AUDIO_OUTPUT = path.join(PRODUCTION, "audio");
const CLIP_OUTPUT = path.join(PRODUCTION, "capcut-media");
const LOW_OUTPUT = path.join(PRODUCTION, "rendered");
const PUBLIC_ROOT = path.join(ROOT, "public");
const STATIC_AUDIO = path.join(PUBLIC_ROOT, "codex-training-60s", "audio");
const PREVIEW_OUTPUT = path.join(PUBLIC_ROOT, "demos", "codex-formation-60s-preview.mp4");
const MANIFEST_OUTPUT = path.join(PRODUCTION, "capcut-manifest.json");
const ENTRY_POINT = path.join(ROOT, "remotion", "codex-training-index.tsx");
const BUNDLE_OUTPUT = path.join(ROOT, "work", "codex-training-remotion-bundle");
const PIPER = path.join(ROOT, ".venv-video-tools", "Scripts", "piper.exe");
const VOICE_ROOT = path.join(ROOT, "work", "all-tools-content-2026-09-13", "audio", "piper");
const VOICE_MODEL = path.join(VOICE_ROOT, "fr_FR-siwis-medium.onnx");
const VOICE_CONFIG = `${VOICE_MODEL}.json`;
const FPS = 30;
const RENDER_SCALE = 0.5;
const RENDER_CONCURRENCY = Math.max(1, Math.min(2, Number.parseInt(process.env.REMOTION_RENDER_CONCURRENCY || "2", 10) || 2));
const CODEX_RENDER_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 6144, cpuThreads: 3, locks: ["heavy-render"] });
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
if (refreshSceneIndex >= 0 && (!Number.isInteger(refreshScene) || refreshScene < 1 || refreshScene > 8)) {
  throw new Error("--refresh-scene attend un numéro de scène entre 1 et 8.");
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, ...options, env: resourceLeaseEnvironment(options.env || process.env) });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-5000)}`);
  return result;
}

function readWavDuration(bytes) {
  if (bytes.toString("ascii", 0, 4) !== "RIFF" || bytes.toString("ascii", 8, 12) !== "WAVE") {
    throw new Error("Piper a produit un fichier qui n’est pas un WAV valide.");
  }
  let sampleRate = 0;
  let blockAlign = 0;
  let dataBytes = 0;
  for (let offset = 12; offset + 8 <= bytes.length;) {
    const id = bytes.toString("ascii", offset, offset + 4);
    const size = bytes.readUInt32LE(offset + 4);
    if (id === "fmt " && size >= 16) {
      blockAlign = bytes.readUInt16LE(offset + 20);
      sampleRate = bytes.readUInt32LE(offset + 12);
    } else if (id === "data") {
      dataBytes = size;
      break;
    }
    offset += 8 + size + (size % 2);
  }
  if (!sampleRate || !blockAlign || !dataBytes) throw new Error("Le WAV Piper ne contient pas de durée audio lisible.");
  return dataBytes / blockAlign / sampleRate;
}

async function makeVoiceAssets() {
  const voiceDurations = [];
  await mkdir(AUDIO_OUTPUT, { recursive: true });
  await mkdir(STATIC_AUDIO, { recursive: true });
  for (const [index, scene] of SCENES.entries()) {
    const number = String(index + 1).padStart(2, "0");
    const textPath = path.join(AUDIO_OUTPUT, `voice-${number}.txt`);
    const outputPath = path.join(AUDIO_OUTPUT, `voice-${number}.wav`);
    const staticPath = path.join(STATIC_AUDIO, `voice-${number}.wav`);
    await writeFile(textPath, `${scene.voice}\n`, "utf8");
    let lengthScale = 0.96;
    let duration = 0;
    if (reuseVoice) {
      duration = readWavDuration(await readFile(outputPath));
    } else {
      for (let attempt = 0; attempt < 5; attempt += 1) {
        run(PIPER, [
          "--model", VOICE_MODEL,
          "--config", VOICE_CONFIG,
          "--input-file", textPath,
          "--output-file", outputPath,
          "--length-scale", lengthScale.toFixed(2),
          "--noise-scale", "0.62",
          "--sentence-silence", "0.08",
        ], { cwd: ROOT, timeout: 180_000 });
        duration = readWavDuration(await readFile(outputPath));
        if (duration <= scene.durationSeconds - 0.12) break;
        lengthScale = Math.max(0.64, lengthScale * 0.86);
      }
    }
    if (duration > scene.durationSeconds - 0.05) {
      throw new Error(`La narration de la scène ${number} dure ${duration.toFixed(2)} s et ne tient pas dans ${scene.durationSeconds} s.`);
    }
    await copyFile(outputPath, staticPath);
    voiceDurations.push({ scene: index + 1, durationSeconds: Number(duration.toFixed(3)), targetSeconds: scene.durationSeconds, lengthScale });
    console.log(`[voix] scène ${number}: ${duration.toFixed(2)} s / ${scene.durationSeconds} s${reuseVoice ? " (réutilisée)" : ""}`);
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
  const probe = run(ffmpeg, ["-hide_banner", "-encoders"], { timeout: 20_000 });
  const encoders = `${probe.stdout}\n${probe.stderr}`;
  if (/\blibx264\b/.test(encoders)) return "libx264";
  if (/\bh264_mf\b/.test(encoders)) return "h264_mf";
  throw new Error("Aucun encodeur H.264 adapté n’a été trouvé.");
}

function transcode1080(ffmpeg, codec, inputPath, outputPath, { startSeconds, durationSeconds } = {}) {
  const args = ["-hide_banner", "-loglevel", "error", "-y"];
  if (Number.isFinite(startSeconds)) args.push("-ss", String(startSeconds));
  args.push("-i", inputPath);
  if (Number.isFinite(durationSeconds)) args.push("-t", String(durationSeconds));
  args.push(
    "-vf", "scale=1080:1920:flags=lanczos,setsar=1",
    "-filter_threads", "2", "-r", String(FPS), "-fps_mode", "cfr", "-threads:v", "2", "-c:v", codec,
    ...(codec === "libx264" ? ["-preset", "fast", "-crf", "18"] : ["-b:v", "8M"]),
    "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-ar", "48000", "-ac", "2",
    "-movflags", "+faststart", outputPath,
  );
  run(ffmpeg, args, { cwd: ROOT, timeout: 600_000 });
}

function inspectVideo(ffmpeg, filePath, expectedDuration) {
  const probe = spawnSync(ffmpeg, ["-hide_banner", "-i", filePath], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  if (probe.error) throw probe.error;
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  const dimensions = output.match(/Video:[^\r\n]*?(\d{3,5})x(\d{3,5})/i);
  const duration = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  if (!dimensions || Number(dimensions[1]) !== 1080 || Number(dimensions[2]) !== 1920) {
    throw new Error(`Résolution inattendue dans ${path.basename(filePath)} (1080×1920 attendu).`);
  }
  if (!/Audio:/i.test(output)) throw new Error(`La piste de narration manque dans ${path.basename(filePath)}.`);
  if (!duration) throw new Error(`La durée de ${path.basename(filePath)} est introuvable.`);
  const seconds = Number(duration[1]) * 3600 + Number(duration[2]) * 60 + Number(duration[3]);
  if (Math.abs(seconds - expectedDuration) > 0.15) {
    throw new Error(`${path.basename(filePath)} dure ${seconds.toFixed(3)} s au lieu de ${expectedDuration} s.`);
  }
  run(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", filePath, "-map", "0:v:0", "-frames:v", "1", "-f", "null", "-"], { timeout: 60_000 });
  const info = spawnSync("ffprobe", ["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=r_frame_rate", "-of", "default=noprint_wrappers=1:nokey=1", filePath], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  if (!info.error && info.status === 0 && String(info.stdout).trim() !== "30/1") {
    throw new Error(`${path.basename(filePath)} n’est pas à 30 i/s.`);
  }
  return { width: Number(dimensions[1]), height: Number(dimensions[2]), durationSeconds: Number(seconds.toFixed(3)), fps: 30, hasAudio: true };
}

async function main() {
  for (const filePath of [PIPER, VOICE_MODEL, VOICE_CONFIG, ENTRY_POINT]) {
    await stat(filePath).catch(() => { throw new Error(`Ressource installée introuvable : ${filePath}`); });
  }
  const totalDuration = SCENES.reduce((sum, scene) => sum + scene.durationSeconds, 0);
  if (SCENES.length !== 8 || totalDuration !== 60) throw new Error("Le plan doit comporter huit scènes pour une durée exacte de 60 secondes.");
  await Promise.all([mkdir(CLIP_OUTPUT, { recursive: true }), mkdir(LOW_OUTPUT, { recursive: true }), mkdir(path.dirname(PREVIEW_OUTPUT), { recursive: true }), mkdir(path.dirname(BUNDLE_OUTPUT), { recursive: true })]);
  const voiceDurations = await makeVoiceAssets();

  console.log("[rendu] préparation de la composition Remotion...");
  const serveUrl = await bundle({ entryPoint: ENTRY_POINT, outDir: BUNDLE_OUTPUT, publicDir: PUBLIC_ROOT });
  const composition = await selectComposition({ serveUrl, id: "CodexTraining", inputProps: {} });
  const renderOptions = {
    composition,
    serveUrl,
    codec: "h264",
    scale: RENDER_SCALE,
    overwrite: true,
    concurrency: RENDER_CONCURRENCY,
    videoBitrate: "4M",
    audioCodec: "aac",
    audioBitrate: "160k",
    chromiumOptions: { gl: "angle" },
  };
  const lowPreview = path.join(LOW_OUTPUT, "codex-training-preview-540p.mp4");
  console.log("[rendu] animation complète : 60 secondes, 540p de calcul...");
  await renderMedia({ ...renderOptions, outputLocation: lowPreview });

  const ffmpeg = resolveFfmpeg();
  const codec = chooseCodec(ffmpeg);
  console.log("[conversion] aperçu 1080×1920...");
  transcode1080(ffmpeg, codec, lowPreview, PREVIEW_OUTPUT);
  inspectVideo(ffmpeg, PREVIEW_OUTPUT, totalDuration);

  const clips = [];
  let fromFrame = 0;
  const refreshedManifest = refreshScene ? await readFile(MANIFEST_OUTPUT, "utf8").then((value) => JSON.parse(value)).catch(() => null) : null;
  for (const [index, scene] of SCENES.entries()) {
    const number = String(index + 1).padStart(2, "0");
    const frameCount = scene.durationSeconds * FPS;
    const clipName = `codex-formation-scene-${number}.mp4`;
    const clipPath = path.join(CLIP_OUTPUT, clipName);
    const previousClip = refreshedManifest?.clips?.find((clip) => Number(clip.scene) === index + 1);
    const existingClip = await stat(clipPath).catch(() => null);
    const shouldRender = !refreshScene || index + 1 === refreshScene || !previousClip || !existingClip?.isFile();
    if (shouldRender) {
      console.log(`[extraction] scène ${number}/08 depuis le rendu complet, ${scene.durationSeconds} s...`);
      console.log(`[conversion] scène ${number} en 1080×1920...`);
      transcode1080(ffmpeg, codec, lowPreview, clipPath, {
        startSeconds: fromFrame / FPS,
        durationSeconds: scene.durationSeconds,
      });
    } else {
      console.log(`[rendu] scène ${number}/08 : fichier conservé, contrôle en cours...`);
    }
    const media = inspectVideo(ffmpeg, clipPath, scene.durationSeconds);
    clips.push({
      scene: index + 1,
      title: scene.title,
      durationSeconds: scene.durationSeconds,
      file: `production/capcut-media/${clipName}`,
      fileName: clipName,
      width: media.width,
      height: media.height,
      fps: media.fps,
      hasAudio: media.hasAudio,
      voiceDurationSeconds: voiceDurations[index].durationSeconds,
    });
    fromFrame += frameCount;
  }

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
    renderer: "Remotion vector animation; CapCut performs the final timeline edit",
    narration: "Piper local fr_FR-siwis-medium",
    clips,
    preview: path.relative(LOCAL_PROJECT, PREVIEW_OUTPUT).replaceAll("\\", "/"),
    generatedAt: new Date().toISOString(),
  };
  await writeFile(MANIFEST_OUTPUT, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  const previewSize = (await stat(PREVIEW_OUTPUT)).size;
  console.log(JSON.stringify({
    project: LOCAL_PROJECT,
    preview: PREVIEW_OUTPUT,
    previewSizeBytes: previewSize,
    manifest: MANIFEST_OUTPUT,
    width: 1080,
    height: 1920,
    fps: FPS,
    durationSeconds: totalDuration,
    clips: clips.length,
    trackName: TRACK_NAME,
  }, null, 2));
}

await withResourceLease(CODEX_RENDER_RESOURCES, () => main(), {
  onWaiting: () => console.log("En attente du budget RAM/CPU partagé…"),
});
