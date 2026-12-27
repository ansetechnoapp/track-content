#!/usr/bin/env node

// Aperçu composé réutilisable : superpose les MOV alpha du manifeste overlay
// sur la vidéo source du brouillon CapCut, aux positions absolues.
// Chaque illustration est positionnée par son horodatage et incrustée dans une
// seule commande FFmpeg, avec un seul encodage de la vidéo finale.
import { execFileSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { readFileSync, statSync, rmSync, mkdirSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { demosDirectory } from "./desktop-root.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));

function argValue(args, name, fallback = "") {
  const index = args.indexOf(name);
  return index >= 0 ? String(args[index + 1] || "").trim() : fallback;
}

function run(args, label) {
  try {
    execFileSync(ffmpegStatic, args, {
      stdio: ["ignore", "ignore", "ignore"],
      timeout: 900_000,
      env: resourceLeaseEnvironment(),
      windowsHide: true,
    });
  } catch (error) {
    throw new Error(`FFmpeg a échoué (${label}) : ${(error.stderr || error.message || "").toString().slice(-1200)}`);
  }
}

const args = process.argv.slice(2);
const localProjectId = argValue(args, "--project");
if (!/^\d{8,}$/.test(localProjectId)) {
  console.error("Utilisation : node tools/compose-overlay-preview.mjs --project <identifiant> [--source <mp4>] [--out <mp4>] [--limit <secondes>] [--keep-workdir]");
  process.exit(1);
}

const projectDirectory = path.join(ROOT, "project", localProjectId);
const manifest = JSON.parse(readFileSync(path.join(projectDirectory, "production", "capcut-overlay-manifest.json"), "utf8"));
const draftRoot = argValue(args, "--draft-root", `C:/Users/kevin/AppData/Local/CapCut/User Data/Projects/com.lveditor.draft/${manifest.title}`);
const draft = JSON.parse(readFileSync(path.join(draftRoot, "draft_content.json"), "utf8"));
const sourcePath = argValue(args, "--source", (draft.materials.videos || []).find((v) => Number(v.width) > 0)?.path || "");
if (!sourcePath) throw new Error("Vidéo source introuvable dans le brouillon CapCut.");
const outputPath = argValue(args, "--out", path.join(demosDirectory(ROOT), `${localProjectId}-overlay-preview.mp4`));
const limit = Number(argValue(args, "--limit", "15") || 0);

const canvas = manifest.canvas || { width: 1920, height: 1080, fps: 30 };
const totalDuration = Number(argValue(args, "--duration", String(draft.duration / 1_000_000)) || 0);
if (!(totalDuration > 0)) throw new Error("Durée du brouillon illisible.");
const outputDuration = limit > 0 ? Math.min(limit, totalDuration) : totalDuration;

const workDir = path.join(os.tmpdir(), `overlay-compose-${localProjectId}-${Date.now()}`);
mkdirSync(workDir, { recursive: true });
const cleanup = () => { if (!args.includes("--keep-workdir")) rmSync(workDir, { recursive: true, force: true }); };
try {
  const videoArgs = ["-threads:v", "0", "-c:v", "libopenh264", "-b:v", "8M", "-pix_fmt", "yuv420p"];
  const audioArgs = ["-c:a", "aac", "-b:a", "128k", "-ar", "44100", "-ac", "2"];
  const scaleFilter = `scale=${canvas.width}:${canvas.height},fps=${canvas.fps},setsar=1`;

  // Les sources overlay sont horodatées dans le graphe et incrustées sur la
  // vidéo de fond en une seule passe d'encodage. Les intervalles sans scène
  // restent naturellement visibles; eof_action=pass laisse continuer le fond.
  const ffmpegArgs = ["-y", "-i", sourcePath];
  const filters = [`[0:v]${scaleFilter}[base]`];
  const scenes = [...manifest.scenes].sort((a, b) => Number(a.startSeconds) - Number(b.startSeconds));
  let currentVideo = "base";
  let renderedCount = 0;
  for (const scene of scenes) {
    const start = Number(scene.startSeconds);
    const end = Number(scene.endSeconds) || start + Number(scene.durationSeconds);
    if (!(end > 0) || start >= outputDuration) continue;

    const mediaPath = path.join(projectDirectory, scene.file);
    if (!statSync(mediaPath).isFile()) throw new Error(`Média overlay absent : ${mediaPath}`);
    ffmpegArgs.push("-i", mediaPath);
    renderedCount += 1;
    const inputIndex = renderedCount;
    const overlayLabel = `overlay${renderedCount}`;
    const nextVideo = `video${renderedCount}`;
    filters.push(`[${inputIndex}:v]setpts=PTS-STARTPTS+${start}/TB[${overlayLabel}]`);
    filters.push(`[${currentVideo}][${overlayLabel}]overlay=0:0:format=auto:eof_action=pass:shortest=0[${nextVideo}]`);
    currentVideo = nextVideo;
    console.log(`  scène ${scene.scene} (${start.toFixed(2)}s → ${Math.min(end, outputDuration).toFixed(2)}s)`);
  }

  // Une unique commande filtre et encode la vidéo entière; l'audio reste celui
  // du brouillon. Le fichier final est temporaire jusqu'à la réussite complète.
  const finalPath = path.join(workDir, "final.mp4");
  ffmpegArgs.push("-filter_complex_threads", "0", "-filter_complex", filters.join(";"), "-map", `[${currentVideo}]`, "-map", "0:a?", "-t", String(outputDuration), "-r", String(canvas.fps), "-fps_mode", "cfr", ...videoArgs, ...audioArgs, finalPath);
  await withResourceLease({ profile: "render", memoryMiB: 4096, cpuThreads: 3, locks: ["heavy-render"] }, () => run(ffmpegArgs, "composition en une passe"), {
    onWaiting: () => console.log("En attente du budget RAM/CPU partagé…"),
  });
  rmSync(outputPath, { force: true });
  const { renameSync } = await import("node:fs");
  renameSync(finalPath, outputPath);
  console.log(`aperçu composé : ${outputPath}`);
} finally {
  cleanup();
}
