#!/usr/bin/env node

import { access, readFile, rename, rm, stat } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { runLocalCommand } from "./local-process.mjs";
import { polishVoiceFile } from "./voice-polish-core.mjs";

const CLEARED_RIGHTS = new Set(["owned", "licensed", "public-domain"]);
const MAX_OUTPUT_BYTES = 400 * 1024 * 1024;

function usage() {
  console.log(`Usage:
  node tools/studio-render.mjs --manifest <plan.json> --image <image> --audio <audio> --output <video.mp4> [--subtitles <file.srt>] [--polish-audio] [--voice-source generated|recorded] [--voice-pace normal|calm|fast] [--hum auto|50|60|off] [--voice-report <file.json>] [--force]

Creates a 1080x1920 MP4 from authorized local assets. The project uses the
bundled local ffmpeg-static binary when available, with PATH ffmpeg as fallback;
no paid service or remote upload is used. With --polish-audio, the narration is
cleaned locally before it is placed in the video.`);
}

function parseArgs(argv) {
  const args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--help" || value === "-h") args.help = true;
    else if (value.startsWith("--")) args[value.slice(2)] = argv[index + 1] && !argv[index + 1].startsWith("--") ? argv[++index] : true;
  }
  return args;
}

function requiredString(value, label) {
  if (typeof value !== "string" || !value.trim()) throw new Error(`${label} est requis.`);
  return value.trim();
}

async function fileExists(filePath, label) {
  try { await access(filePath); } catch { throw new Error(`${label} est introuvable : ${filePath}`); }
}

function escapeSubtitlePath(filePath) {
  return filePath.replaceAll("\\", "/").replaceAll(":", "\\:").replaceAll("'", "'\\''");
}

function resolveFfmpegCommand() {
  const canRun = (command) => {
    const probe = spawnSync(command, ["-version"], { stdio: "ignore", windowsHide: true, timeout: 5000 });
    return !probe.error && probe.status === 0;
  };
  if (typeof ffmpegStatic === "string" && ffmpegStatic.trim() && canRun(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg")) return "ffmpeg";
  throw new Error("FFmpeg est requis. Consultez OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation gratuite et locale.");
}

function resolveVideoEncoder(command) {
  const probe = spawnSync(command, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  if (/\s+libx264\s/.test(output)) return "libx264";
  if (/\s+h264_mf\s/.test(output)) return "h264_mf";
  if (/\s+libopenh264\s/.test(output)) return "libopenh264";
  throw new Error("FFmpeg ne fournit aucun encodeur H.264 utilisable (libx264, h264_mf ou libopenh264).");
}

async function runFfmpeg(command, args) {
  const result = await runLocalCommand(command, args, {
    timeoutMs: 15 * 60 * 1000,
    maxStderrBytes: 8000,
    resources: { profile: "render", memoryMiB: 3072, cpuThreads: 2, locks: ["heavy-render"] },
  });
  if (result.code !== 0) throw new Error(`FFmpeg a échoué avec le code ${result.code ?? "inconnu"}. ${result.stderr.trim()}`);
}

function validateRenderedVideo(command, outputPath) {
  const probe = spawnSync(command, ["-hide_banner", "-i", outputPath], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  const dimensions = output.match(/Video:[^\r\n]*?(\d{3,5})x(\d{3,5})/i);
  if (!dimensions || Number(dimensions[1]) !== 1080 || Number(dimensions[2]) !== 1920) throw new Error("Le rendu produit une résolution différente de 1080×1920.");
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) { usage(); return; }

  const manifestPath = path.resolve(requiredString(args.manifest, "--manifest"));
  const imagePath = path.resolve(requiredString(args.image, "--image"));
  const audioPath = path.resolve(requiredString(args.audio, "--audio"));
  const outputPath = path.resolve(requiredString(args.output, "--output"));
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  const rights = manifest.rights ?? {};
  const rightsStatus = typeof rights.status === "string" ? rights.status : "unknown";
  const rightsNote = typeof rights.note === "string" ? rights.note.trim() : "";
  if (!CLEARED_RIGHTS.has(rightsStatus) || !rightsNote) {
    throw new Error("Rendu bloqué : le manifeste ne contient pas un statut de droits validé et une preuve ou note exploitable.");
  }
  const ffmpegCommand = resolveFfmpegCommand();
  const videoEncoder = resolveVideoEncoder(ffmpegCommand);
  await fileExists(imagePath, "L’image");
  await fileExists(audioPath, "L’audio");
  if (args.subtitles) await fileExists(path.resolve(args.subtitles), "Le fichier de sous-titres");
  if (!args.force) {
    try { await access(outputPath); throw new Error(`Le fichier de sortie existe déjà : ${outputPath}. Utilisez --force après vérification.`); } catch (error) { if (error?.code !== "ENOENT") throw error; }
  }

  const filter = args.subtitles
    ? `scale=1080:1920:force_original_aspect_ratio=decrease,pad=1080:1920:(ow-iw)/2:(oh-ih)/2,setsar=1,subtitles='${escapeSubtitlePath(path.resolve(args.subtitles))}'`
    : "scale=1080:1920:force_original_aspect_ratio=decrease,pad=1080:1920:(ow-iw)/2:(oh-ih)/2,setsar=1";
  const temporaryOutputPath = `${outputPath}.${randomUUID()}.mp4`;
  const temporaryVoicePath = args["polish-audio"] ? `${outputPath}.${randomUUID()}.voice.wav` : null;
  let renderAudioPath = audioPath;
  try {
    if (temporaryVoicePath) {
      const voiceReport = args["voice-report"] ? path.resolve(String(args["voice-report"])) : null;
      const report = await polishVoiceFile({
        inputPath: audioPath,
        outputPath: temporaryVoicePath,
        source: args["voice-source"] ?? "generated",
        pace: args["voice-pace"] ?? "normal",
        hum: args.hum ?? ((args["voice-source"] ?? "generated") === "recorded" ? "auto" : "off"),
        reportPath: voiceReport,
      });
      renderAudioPath = temporaryVoicePath;
      console.log(`Voix nettoyée avant rendu : ${report.output}`);
    }
    await runFfmpeg(ffmpegCommand, [
    "-y",
    "-loop", "1",
    "-i", imagePath,
    "-i", renderAudioPath,
    "-vf", filter,
    "-filter_threads", "2",
    "-threads:v", "2",
    "-c:v", videoEncoder,
    ...(videoEncoder === "libx264" ? ["-preset", "veryfast", "-crf", "20"] : ["-b:v", "6M"]),
    "-pix_fmt", "yuv420p",
    "-r", "30",
    "-c:a", "aac",
    "-b:a", "192k",
    "-ar", "48000",
    "-ac", "2",
    "-shortest",
    "-movflags", "+faststart",
      temporaryOutputPath,
    ]);
    const outputStats = await stat(temporaryOutputPath);
    if (!outputStats.size || outputStats.size > MAX_OUTPUT_BYTES) throw new Error("Le fichier vidéo produit dépasse la limite autorisée.");
    validateRenderedVideo(ffmpegCommand, temporaryOutputPath);
    await rm(outputPath, { force: true });
    await rename(temporaryOutputPath, outputPath);
  } finally {
    await rm(temporaryOutputPath, { force: true }).catch(() => undefined);
    if (temporaryVoicePath) await rm(temporaryVoicePath, { force: true }).catch(() => undefined);
  }
  console.log(`Vidéo créée : ${outputPath}`);
}

main().catch((error) => {
  console.error(`Erreur : ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
});
