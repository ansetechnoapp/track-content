#!/usr/bin/env node

import { access, readFile } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import { spawn, spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";

const CLEARED_RIGHTS = new Set(["owned", "licensed", "public-domain"]);

function usage() {
  console.log(`Usage:
  node tools/studio-render.mjs --manifest <plan.json> --image <image> --audio <audio> --output <video.mp4> [--subtitles <file.srt>] [--force]

Creates a 1080x1920 MP4 from authorized local assets. The project uses the
bundled local ffmpeg-static binary when available, with PATH ffmpeg as fallback;
no paid service or remote upload is used.`);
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
    const probe = spawnSync(command, ["-version"], { stdio: "ignore", windowsHide: true });
    return !probe.error && probe.status === 0;
  };
  if (typeof ffmpegStatic === "string" && ffmpegStatic.trim() && canRun(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg")) return "ffmpeg";
  throw new Error("FFmpeg est requis. Consultez OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation gratuite et locale.");
}

function runFfmpeg(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: "inherit", windowsHide: true });
    child.on("error", reject);
    child.on("exit", (code) => code === 0 ? resolve() : reject(new Error(`FFmpeg a échoué avec le code ${code ?? "inconnu"}.`)));
  });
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
  await fileExists(imagePath, "L’image");
  await fileExists(audioPath, "L’audio");
  if (args.subtitles) await fileExists(path.resolve(args.subtitles), "Le fichier de sous-titres");
  if (!args.force) {
    try { await access(outputPath); throw new Error(`Le fichier de sortie existe déjà : ${outputPath}. Utilisez --force après vérification.`); } catch (error) { if (error?.code !== "ENOENT") throw error; }
  }

  const filter = args.subtitles
    ? `scale=1080:1920:force_original_aspect_ratio=decrease,pad=1080:1920:(ow-iw)/2:(oh-ih)/2,setsar=1,subtitles='${escapeSubtitlePath(path.resolve(args.subtitles))}'`
    : "scale=1080:1920:force_original_aspect_ratio=decrease,pad=1080:1920:(ow-iw)/2:(oh-ih)/2,setsar=1";
  await runFfmpeg(ffmpegCommand, [
    "-y",
    "-loop", "1",
    "-i", imagePath,
    "-i", audioPath,
    "-vf", filter,
    "-c:v", "libx264",
    "-preset", "veryfast",
    "-pix_fmt", "yuv420p",
    "-r", "30",
    "-c:a", "aac",
    "-b:a", "192k",
    "-shortest",
    "-movflags", "+faststart",
    outputPath,
  ]);
  console.log(`Vidéo créée : ${outputPath}`);
}

main().catch((error) => {
  console.error(`Erreur : ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
});
