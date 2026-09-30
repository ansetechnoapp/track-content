#!/usr/bin/env node

// Rendu réutilisable d'illustrations overlay à fond transparent.
// Lit production/overlay-manifest.json du dossier-projet, rend chaque scène via Remotion
// en ProRes 4444 (alpha) et vérifie les fichiers produits. Aucun identifiant figé.
import { bundle } from "@remotion/bundler";
import { renderMedia, selectComposition } from "@remotion/renderer";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(ROOT, "project");
const ENTRY_POINT = path.join(ROOT, "remotion", "overlay-illustrations-index.tsx");
const BUNDLE_OUTPUT = path.join(ROOT, "work", "overlay-illustrations-bundle");
const RENDERED_DIR = "production/overlay-media";
const PREVIEW_DIR = "production/overlay-preview";
const REPORT_PATH = "production/overlay-render-report.json";
const OVERLAY_RENDER_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });

function argValue(args, name, fallback = "") {
  const index = args.indexOf(name);
  return index >= 0 ? String(args[index + 1] || "").trim() : fallback;
}

function hasFlag(args, name) {
  return args.includes(name);
}

function ffprobePath() {
  return process.env.FFPROBE_PATH || "ffprobe";
}

function probeVideoBasic(filePath) {
  const result = spawnSync(
    ffprobePath(),
    [
      "-v", "error",
      "-show_entries", "format=duration:stream=codec_type,width,height,duration,avg_frame_rate,pix_fmt,codec_name",
      "-of", "json",
      filePath,
    ],
    { encoding: "utf8", windowsHide: true, timeout: 30_000 },
  );
  if (result.error) throw new Error(`ffprobe est introuvable ou inutilisable : ${result.error.message}`);
  if (result.status !== 0) throw new Error(`ffprobe n’a pas pu lire ${filePath} : ${(result.stderr || "").slice(-800)}`);
  const metadata = JSON.parse(result.stdout);
  const video = (metadata.streams || []).find((s) => s.codec_type === "video");
  if (!video) throw new Error(`Aucun flux vidéo dans ${filePath}.`);
  return {
    codec: video.codec_name,
    pixFmt: video.pix_fmt,
    width: Number(video.width),
    height: Number(video.height),
    fps: video.avg_frame_rate,
    durationSeconds: Number(video.duration || metadata.format?.duration || 0),
  };
}

async function readJsonLocal(filePath) {
  try {
    return JSON.parse(await readFile(filePath, "utf8"));
  } catch {
    return null;
  }
}

const args = process.argv.slice(2);
const localProjectId = argValue(args, "--project");
const onlyScene = Number(argValue(args, "--scene", "0") || 0);
const makePreview = hasFlag(args, "--preview");
if (!/^\d{8,}$/.test(localProjectId)) {
  console.error("Utilisation : pnpm run video:overlay-render -- --project <identifiant-dossier> [--scene <n>] [--preview]");
  process.exit(1);
}

const projectDirectory = path.join(PROJECTS_ROOT, localProjectId);
const manifestPath = path.join(projectDirectory, "production", "overlay-manifest.json");
const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
if (!Array.isArray(manifest.scenes) || !manifest.scenes.length) throw new Error("Le manifeste overlay ne contient aucune scène.");
const canvas = manifest.canvas || { width: 1920, height: 1080, fps: 30 };

// Chaque scène doit déclarer une fenêtre absolue valide sur la timeline cible.
for (const scene of manifest.scenes) {
  const { startSeconds, endSeconds } = scene;
  if (!(Number(startSeconds) >= 0) || !(Number(endSeconds) > Number(startSeconds))) {
    throw new Error(`Scène ${scene.scene} : fenêtre temporelle invalide.`);
  }
  scene.durationSeconds = Number((Number(endSeconds) - Number(startSeconds)).toFixed(3));
}

const outputDirectory = path.join(projectDirectory, RENDERED_DIR);
await mkdir(outputDirectory, { recursive: true });
const previewDirectory = path.join(projectDirectory, PREVIEW_DIR);
if (makePreview) await mkdir(previewDirectory, { recursive: true });

const rendered = [];
console.log(`[overlay-render] bundling Remotion…`);
const bundlePromise = withResourceLease(OVERLAY_RENDER_RESOURCES, () => bundle({ entryPoint: ENTRY_POINT, outDir: BUNDLE_OUTPUT }), {
  onWaiting: () => console.log("En attente du budget RAM/CPU partagé…"),
});

for (const scene of manifest.scenes) {
  if (onlyScene && Number(scene.scene) !== onlyScene) continue;
  const fileName = `overlay-${localProjectId}-scene-${String(scene.scene).padStart(2, "0")}.mov`;
  const outputPath = path.join(outputDirectory, fileName);
  console.log(`[overlay-render] scène ${scene.scene} (${scene.id}) → ${fileName}`);

  const inputProps = {
    scenes: [
      {
        scene: scene.scene,
        sceneId: scene.id,
        kind: (scene.kind || mapKind(scene)).toString(),
        label: scene.label || "",
        durationSeconds: scene.durationSeconds,
        accent: scene.palette?.accent || "#7CE7D2",
        accent2: scene.palette?.accent2 || "#A78BFA",
        ink: scene.palette?.ink || "#F8FAFC",
        beats: scene.beats || [],
        position: scene.position || "bottom",
        elements: scene.elements || defaultElements(scene),
      },
    ],
    sceneIndex: 0,
    fps: Number(canvas.fps),
    width: Number(canvas.width),
    height: Number(canvas.height),
  };

  const serveUrl = await bundlePromise;
  const composition = await withResourceLease(OVERLAY_RENDER_RESOURCES, () => selectComposition({
    serveUrl,
    id: "OverlayIllustrations",
    inputProps,
  }), { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });
  await withResourceLease(OVERLAY_RENDER_RESOURCES, () => renderMedia({
    composition,
    serveUrl,
    codec: "prores",
    proResProfile: "4444",
    imageFormat: "png",
    pixelFormat: "yuva444p10le",
    outputLocation: outputPath,
    inputProps,
    overwrite: true,
    concurrency: 1,
    chromiumOptions: { gl: "angle" },
  }), { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });

  const probe = probeVideoBasic(outputPath);
  if (!/yuva|argb|rgba/.test(probe.pixFmt)) {
    throw new Error(`Scène ${scene.scene} : rendu sans canal alpha (${probe.pixFmt}); l'incrustation masquerait la vidéo.`);
  }
  if (probe.width !== Number(canvas.width) || probe.height !== Number(canvas.height)) {
    throw new Error(`Scène ${scene.scene} : dimensions inattendues ${probe.width}x${probe.height}.`);
  }
  if (Math.abs(probe.durationSeconds - scene.durationSeconds) > 0.15) {
    throw new Error(`Scène ${scene.scene} : durée ${probe.durationSeconds}s ≠ ${scene.durationSeconds}s.`);
  }
  rendered.push({ scene: scene.scene, id: scene.id, file: fileName, ...probe, startSeconds: scene.startSeconds, endSeconds: scene.endSeconds });
  console.log(`  ✓ ${probe.codec}/${probe.pixFmt} ${probe.width}x${probe.height} ${probe.durationSeconds.toFixed(2)}s`);
}

function mapKind(scene) {
  const mapping = {
    "intro-1000-users": "counter",
    "jour-20-90": "badge",
    "schema-3-paliers": "stairs",
    "apple-validation": "status-card",
  };
  return mapping[scene.id] || "counter";
}

function defaultElements(scene) {
  const mapping = {
    "intro-1000-users": { kicker: "OBJECTIF", target: 1000, unit: "UTILISATEURS", startNumberAt: 3.0, peopleAt: 5.7 },
    "jour-20-90": { day: 20, totalDays: 90, pct: 22, stackLabel: "CHALLENGE 5K MRR", ticker: "ACQUISITION UTILISATEUR", tickerAt: 4.5 },
    "schema-3-paliers": {
      steps: [
        { label: "5", tag: "gratuit" },
        { label: "100", tag: "mixte" },
        { label: "1000+", tag: "scalable" },
      ],
      stepAt: 2.0,
      flagAt: 8.0,
      flagLabel: "1000+",
      tagsAt: 11.0,
    },
    "apple-validation": { badge: "ENVOYÉ À APPLE", status: "EN ATTENTE DE VÉRIFICATION", dayCounter: "J+5", badgeAt: 1.0, statusAt: 3.0, clocksAt: 5.0 },
  };
  return mapping[scene.id] || {};
}

// Aperçus lisibles (sur fond sombre) pour relecture humaine via l'interface.
// Échec non bloquant : un rendu .mov valide ne doit jamais être perdu parce que
// l'aperçu a échoué (par ex. FFmpeg sans libx264). On tente MP4, puis une image
// PNG de repli, puis on consigne un avertissement et on continue.
if (makePreview) {
  const ffmpeg = process.env.FFMPEG_BIN || "ffmpeg";
  for (const item of rendered) {
    const src = path.join(outputDirectory, item.file);
    const mp4Out = path.join(previewDirectory, item.file.replace(/\.mov$/, ".mp4"));
    const pngOut = path.join(previewDirectory, item.file.replace(/\.mov$/, ".png"));
    const stillAt = Math.max(0, Number(item.durationSeconds) * 0.7).toFixed(2);
    try {
      const result = await withResourceLease(OVERLAY_RENDER_RESOURCES, () => spawnSync(
        ffmpeg,
        ["-y", "-i", src, "-f", "lavfi", "-i", "color=c=0x0b1220:s=1920x1080:r=30", "-filter_complex_threads", "2", "-filter_complex", "[0:v]scale=1920:1080[ov];[1:v][ov]overlay=format=auto", "-t", String(item.durationSeconds), "-threads:v", "2", "-c:v", "libx264", "-preset", "veryfast", "-crf", "21", "-pix_fmt", "yuv420p", mp4Out],
        { encoding: "utf8", windowsHide: true, timeout: 120_000, env: resourceLeaseEnvironment() },
      ), { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });
      if (result.status !== 0) throw new Error((result.stderr || "").slice(-400));
      item.preview = path.relative(projectDirectory, mp4Out).replaceAll("\\", "/");
    } catch (mp4Error) {
      // Repli : une seule image composée ne demande pas libx264.
      try {
        const still = await withResourceLease(OVERLAY_RENDER_RESOURCES, () => spawnSync(
          ffmpeg,
          ["-y", "-ss", stillAt, "-i", src, "-f", "lavfi", "-i", "color=c=0x0b1220:s=1920x1080:r=30", "-filter_complex_threads", "2", "-filter_complex", "[1:v][0:v]overlay=format=auto", "-threads:v", "2", "-frames:v", "1", pngOut],
          { encoding: "utf8", windowsHide: true, timeout: 60_000, env: resourceLeaseEnvironment() },
        ), { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });
        if (still.status !== 0 && !existsSync(pngOut)) throw new Error((still.stderr || "").slice(-400));
        item.preview = path.relative(projectDirectory, pngOut).replaceAll("\\", "/");
        item.previewNote = `Aperçu MP4 indisponible (${String(mp4Error.message || mp4Error).slice(0, 160)}) ; image fixe de repli générée.`;
      } catch (pngError) {
        item.previewError = `Aucun aperçu possible : MP4 (${String(mp4Error.message || mp4Error).slice(0, 120)}) puis PNG (${String(pngError.message || pngError).slice(0, 120)}).`;
        console.warn(`[overlay-render] ${item.file} : ${item.previewError}`);
      }
    }
  }
}
// Fusionne avec le rapport existant : un rendu partiel (--scene N) remplace uniquement sa scène.
const reportPath = path.join(projectDirectory, REPORT_PATH);
const previousReport = await readJsonLocal(reportPath);
const merged = new Map((previousReport?.rendered || []).map((item) => [Number(item.scene), item]));
for (const item of rendered) merged.set(Number(item.scene), item);
const allScenes = [...merged.values()].sort((a, b) => Number(a.scene) - Number(b.scene));

const report = {
  generatedAt: new Date().toISOString(),
  project: localProjectId,
  draftId: manifest.draftId,
  canvas,
  rendered: allScenes,
};
await writeFile(path.join(projectDirectory, REPORT_PATH), `${JSON.stringify(report, null, 2)}\n`, "utf8");
console.log(`[overlay-render] ${rendered.length} scène(s) rendue(s), ${allScenes.length} au total. Rapport : ${REPORT_PATH}`);

// Génère le manifeste d'insertion CapCut (fichiers réellement rendus, positions absolues).
if (allScenes.length) {
  const identityText = await readFile(path.join(projectDirectory, "Info.md"), "utf8").catch(() => "");
  const match = (pattern) => identityText.match(pattern)?.[1]?.trim() || "";
  const insertionManifest = {
    schemaVersion: 1,
    localProjectId: localProjectId,
    projectId: match(/Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`/),
    draftId: manifest.draftId,
    title: match(/Titre exact du projet\s*:\s*`([^`]+)`/) || manifest.title,
    trackName: manifest.trackName,
    canvas,
    scenes: allScenes.map((item) => ({
      scene: item.scene,
      id: item.id,
      file: `${RENDERED_DIR}/${item.file}`.replaceAll("\\", "/"),
      startSeconds: item.startSeconds,
      endSeconds: item.endSeconds,
      durationSeconds: Number(item.durationSeconds.toFixed(3)),
      hasAudio: false,
    })),
  };
  const insertionPath = path.join(projectDirectory, "production", "capcut-overlay-manifest.json");
  await writeFile(insertionPath, `${JSON.stringify(insertionManifest, null, 2)}\n`, "utf8");
  console.log(`[overlay-render] manifeste d'insertion : production/capcut-overlay-manifest.json`);
}
