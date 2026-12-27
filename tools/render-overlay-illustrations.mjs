#!/usr/bin/env node

// Render transparent, manifest-driven HyperFrames overlays as ProRes 4444.
import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import ffmpegStatic from "ffmpeg-static";
import { buildOverlayHyperFramesComponent } from "../backend/domain/overlay-illustrations-hyperframes/component.ts";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { overlayPreviewCodecArgs, selectOverlayPreviewCodec } from "./overlay-preview-encoding.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const PROJECTS_ROOT = path.join(ROOT, "project");
const RENDERED_DIR = "production/overlay-media";
const PREVIEW_DIR = "production/overlay-preview";
const REPORT_PATH = "production/overlay-render-report.json";
const RENDER_RESOURCES = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });

function argValue(args, name, fallback = "") {
  const index = args.indexOf(name);
  return index >= 0 ? String(args[index + 1] || "").trim() : fallback;
}

function hasFlag(args, name) { return args.includes(name); }

function ffprobePath() { return process.env.FFPROBE_PATH || "ffprobe"; }

function previewFfmpegPath() {
  const configured = String(process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_BIN || "").trim();
  if (configured) return configured;
  return ffmpegStatic || (process.platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
}

function inspectPreviewEncoder(ffmpeg) {
  const result = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 10_000,
    env: resourceLeaseEnvironment(),
  });
  if (result.error) throw new Error(`FFmpeg ne peut pas être interrogé : ${result.error.message}`);
  if (result.status !== 0) throw new Error(`FFmpeg n’a pas pu lister ses encodeurs : ${(result.stderr || "").slice(-400)}`);
  const encoder = selectOverlayPreviewCodec(`${result.stdout || ""}\n${result.stderr || ""}`);
  if (!encoder) throw new Error("Aucun encodeur vidéo compatible pour l’aperçu (libx264, libopenh264, h264_mf ou mpeg4).");
  return encoder;
}

function probeVideoBasic(filePath) {
  const result = spawnSync(ffprobePath(), [
    "-v", "error", "-show_entries", "format=duration:stream=codec_type,width,height,duration,avg_frame_rate,pix_fmt,codec_name",
    "-of", "json", filePath,
  ], { encoding: "utf8", windowsHide: true, timeout: 30_000, env: resourceLeaseEnvironment() });
  if (result.error) throw new Error(`ffprobe est introuvable ou inutilisable : ${result.error.message}`);
  if (result.status !== 0) throw new Error(`ffprobe n’a pas pu lire ${filePath} : ${(result.stderr || "").slice(-800)}`);
  const metadata = JSON.parse(result.stdout);
  const video = (metadata.streams || []).find((stream) => stream.codec_type === "video");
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
  try { return JSON.parse(await readFile(filePath, "utf8")); } catch { return null; }
}

function mapKind(scene) {
  const mapping = {
    "intro-1000-users": "counter",
    "jour-20-90": "badge",
    "schema-3-paliers": "stairs",
    "apple-validation": "status-card",
  };
  const explicit = String(scene.kind || "").toLowerCase();
  const aliases = { "statuscard": "status-card", "status-card": "status-card", "comparebars": "compare-bars", "statbig": "stat-big" };
  const kind = aliases[explicit.replace(/[ _]/gu, "")] || aliases[explicit] || explicit;
  const resolved = kind || mapping[scene.id] || "counter";
  if (!new Set(["counter", "badge", "stairs", "status-card", "compare-bars", "stat-big"]).has(resolved)) {
    throw new Error(`Type d’overlay inconnu pour la scène ${scene.scene} : ${resolved}`);
  }
  return resolved;
}

function defaultElements(scene) {
  const mapping = {
    "intro-1000-users": { kicker: "OBJECTIF", target: 1000, unit: "UTILISATEURS", startNumberAt: 3.0, peopleAt: 5.7 },
    "jour-20-90": { day: 20, totalDays: 90, pct: 22, stackLabel: "CHALLENGE 5K MRR", ticker: "ACQUISITION UTILISATEUR", tickerAt: 4.5 },
    "schema-3-paliers": { steps: [{ label: "5", tag: "gratuit" }, { label: "100", tag: "mixte" }, { label: "1000+", tag: "scalable" }], stepAt: 2.0, flagAt: 8.0, flagLabel: "1000+", tagsAt: 11.0 },
    "apple-validation": { badge: "ENVOYÉ À APPLE", status: "EN ATTENTE DE VÉRIFICATION", dayCounter: "J+5", badgeAt: 1.0, statusAt: 3.0, clocksAt: 5.0 },
  };
  return mapping[scene.id] || {};
}

async function renderOverlay({ manifest, scene, projectId, width, height, fps, targetDirectory }) {
  const outputName = `overlay-${projectId}-scene-${String(scene.scene).padStart(2, "0")}`;
  const outputPath = path.join(targetDirectory, `${outputName}.mov`);
  const sceneData = {
    scene: Number(scene.scene),
    sceneId: String(scene.id || `scene-${scene.scene}`),
    kind: mapKind(scene),
    label: String(scene.label || ""),
    durationSeconds: Number(scene.durationSeconds),
    accent: scene.palette?.accent || "#7CE7D2",
    accent2: scene.palette?.accent2 || "#A78BFA",
    ink: scene.palette?.ink || "#F8FAFC",
    beats: Array.isArray(scene.beats) ? scene.beats : [],
    position: String(scene.position || "bottom"),
    elements: scene.elements || defaultElements(scene),
  };
  const compositionHtml = buildOverlayHyperFramesComponent({
    scene: sceneData,
    width,
    height,
    fps,
    stylesheetHref: "vendor/tailwind.css",
    gsapHref: "vendor/gsap.min.js",
  });
  const { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile, cleanupHyperFramesRender, shouldCleanupHyperFramesRender } = await import("./hyperframes-render-service.mjs");
  const ownerId = `overlay-${projectId}-${scene.scene}`;
  const queued = await createHyperFramesCompositionRender({
    projectId: ownerId,
    ownerId,
    quality: "final",
    compositionHtml,
    compositionId: "overlay-illustration",
    outputName,
    outputFormat: "mov",
    durationSeconds: scene.durationSeconds,
    width,
    height,
    outputWidth: width,
    outputHeight: height,
    fps,
    includeAudio: false,
    includeMp4: false,
    checkContrast: false,
  });
  let job = queued;
  const deadline = Date.now() + 30 * 60 * 1000;
  try {
    while (job.status === "queued" || job.status === "running") {
      if (Date.now() >= deadline) throw new Error(`Le rendu HyperFrames de la scène ${scene.scene} a dépassé 30 minutes.`);
      await new Promise((resolve) => setTimeout(resolve, 400));
      job = await getHyperFramesRender(queued.jobId, ownerId);
      if (!job) throw new Error("Le service HyperFrames a perdu le rendu overlay.");
    }
    if (job.status !== "completed") throw new Error(job.error || `Le rendu HyperFrames de la scène ${scene.scene} a échoué.`);
    const rendered = await getHyperFramesRenderFile(queued.jobId, "mov", ownerId);
    if (!rendered) throw new Error(`Le MOV alpha HyperFrames de la scène ${scene.scene} est absent.`);
    await mkdir(targetDirectory, { recursive: true });
    await copyFile(rendered.filePath, outputPath);
    const probe = probeVideoBasic(outputPath);
    if (!/yuva|argb|rgba/iu.test(probe.pixFmt)) throw new Error(`Scène ${scene.scene} : rendu sans canal alpha (${probe.pixFmt}); l’incrustation masquerait la vidéo.`);
    if (probe.width !== width || probe.height !== height) throw new Error(`Scène ${scene.scene} : dimensions inattendues ${probe.width}×${probe.height}.`);
    if (Math.abs(probe.durationSeconds - scene.durationSeconds) > 1 / fps) throw new Error(`Scène ${scene.scene} : durée ${probe.durationSeconds}s ≠ ${scene.durationSeconds}s.`);
    return { scene: scene.scene, id: scene.id, file: path.basename(outputPath), ...probe, startSeconds: scene.startSeconds, endSeconds: scene.endSeconds };
  } finally {
    if (shouldCleanupHyperFramesRender(job)) await cleanupHyperFramesRender(queued.jobId, ownerId).catch(() => undefined);
  }
}

const args = process.argv.slice(2);
const projectId = argValue(args, "--project");
const onlyScene = Number(argValue(args, "--scene", "0") || 0);
const makePreview = hasFlag(args, "--preview");
const outputOverride = argValue(args, "--output-dir");
if (!/^\d{8,}$/u.test(projectId)) {
  console.error("Utilisation : pnpm run video:overlay-render -- --project <identifiant-dossier> [--scene <n>] [--preview] [--output-dir work/<audit>]");
  process.exit(1);
}
const projectDirectory = path.join(PROJECTS_ROOT, projectId);
const manifestPath = path.join(projectDirectory, "production", "overlay-manifest.json");
const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
if (!Array.isArray(manifest.scenes) || !manifest.scenes.length) throw new Error("Le manifeste overlay ne contient aucune scène.");
const canvas = manifest.canvas || { width: 1920, height: 1080, fps: 30 };
for (const scene of manifest.scenes) {
  const { startSeconds, endSeconds } = scene;
  if (!(Number(startSeconds) >= 0) || !(Number(endSeconds) > Number(startSeconds))) throw new Error(`Scène ${scene.scene} : fenêtre temporelle invalide.`);
  scene.durationSeconds = Number((Number(endSeconds) - Number(startSeconds)).toFixed(3));
}
let outputRoot = projectDirectory;
if (outputOverride) {
  outputRoot = path.resolve(ROOT, outputOverride);
  const relative = path.relative(path.join(ROOT, "work"), outputRoot);
  if (!relative || relative.startsWith(`..${path.sep}`) || relative === ".." || path.isAbsolute(relative)) {
    throw new Error("--output-dir doit rester dans work/ pour que les rendus d’audit ne touchent pas aux productions.");
  }
}
const renderedDirectory = path.join(outputRoot, RENDERED_DIR);
const previewDirectory = path.join(outputRoot, PREVIEW_DIR);
await mkdir(renderedDirectory, { recursive: true });
if (makePreview) await mkdir(previewDirectory, { recursive: true });

const rendered = [];
const previewFfmpeg = makePreview ? previewFfmpegPath() : "";
let previewEncoder = "";
let previewEncoderError = "";
if (makePreview) {
  try {
    previewEncoder = inspectPreviewEncoder(previewFfmpeg);
    console.log(`[overlay-render] Encodeur d’aperçu : ${previewEncoder}`);
  } catch (error) {
    previewEncoderError = error instanceof Error ? error.message : String(error);
    console.warn(`[overlay-render] ${previewEncoderError} ; tentative de repli PNG.`);
  }
}
for (const scene of manifest.scenes) {
  if (onlyScene && Number(scene.scene) !== onlyScene) continue;
  console.log(`[overlay-render] HyperFrames · scène ${scene.scene} (${scene.id})`);
  rendered.push(await renderOverlay({ manifest, scene, projectId, width: Number(canvas.width), height: Number(canvas.height), fps: Number(canvas.fps), targetDirectory: renderedDirectory }));
  console.log(`  ✓ ${rendered.at(-1).codec}/${rendered.at(-1).pixFmt} ${rendered.at(-1).width}×${rendered.at(-1).height} ${rendered.at(-1).durationSeconds.toFixed(2)}s`);
}

if (makePreview) {
  for (const item of rendered) {
    const src = path.join(renderedDirectory, item.file);
    const mp4Out = path.join(previewDirectory, item.file.replace(/\.mov$/u, ".mp4"));
    const pngOut = path.join(previewDirectory, item.file.replace(/\.mov$/u, ".png"));
    const stillAt = Math.max(0, Number(item.durationSeconds) * 0.7).toFixed(2);
    try {
      if (!previewEncoder) throw new Error(previewEncoderError || "Aucun encodeur vidéo compatible pour l’aperçu.");
      const result = await withResourceLease(RENDER_RESOURCES, () => spawnSync(previewFfmpeg,
        ["-y", "-i", src, "-f", "lavfi", "-i", `color=c=0x0b1220:s=${canvas.width}x${canvas.height}:r=${canvas.fps}`, "-filter_complex_threads", "0", "-filter_complex", `[0:v]scale=${canvas.width}:${canvas.height}[ov];[1:v][ov]overlay=format=auto`, "-t", String(item.durationSeconds), "-threads:v", "0", ...overlayPreviewCodecArgs(previewEncoder), mp4Out],
        { encoding: "utf8", windowsHide: true, timeout: 120_000, env: resourceLeaseEnvironment() }), { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });
      if (result.status !== 0) throw new Error((result.stderr || "").slice(-400));
      item.preview = path.relative(outputRoot, mp4Out).replaceAll("\\", "/");
    } catch (mp4Error) {
      try {
        const still = await withResourceLease(RENDER_RESOURCES, () => spawnSync(previewFfmpeg,
          ["-y", "-ss", stillAt, "-i", src, "-f", "lavfi", "-i", `color=c=0x0b1220:s=${canvas.width}x${canvas.height}:r=${canvas.fps}`, "-filter_complex_threads", "0", "-filter_complex", "[1:v][0:v]overlay=format=auto", "-threads:v", "0", "-frames:v", "1", pngOut],
          { encoding: "utf8", windowsHide: true, timeout: 60_000, env: resourceLeaseEnvironment() }), { onWaiting: () => console.log("En attente du budget RAM/CPU partagé…") });
        if (still.status !== 0 && !existsSync(pngOut)) throw new Error((still.stderr || "").slice(-400));
        item.preview = path.relative(outputRoot, pngOut).replaceAll("\\", "/");
        item.previewNote = `Aperçu MP4 indisponible (${String(mp4Error.message || mp4Error).slice(0, 160)}) ; image fixe de repli générée.`;
      } catch (pngError) {
        item.previewError = `Aucun aperçu possible : MP4 (${String(mp4Error.message || mp4Error).slice(0, 120)}) puis PNG (${String(pngError.message || pngError).slice(0, 120)}).`;
        console.warn(`[overlay-render] ${item.file} : ${item.previewError}`);
      }
    }
  }
}

const reportPath = path.join(outputRoot, REPORT_PATH);
const previousReport = await readJsonLocal(reportPath);
const merged = new Map((previousReport?.rendered || []).map((item) => [Number(item.scene), item]));
for (const item of rendered) merged.set(Number(item.scene), item);
const allScenes = [...merged.values()].sort((a, b) => Number(a.scene) - Number(b.scene));
const report = { generatedAt: new Date().toISOString(), project: projectId, draftId: manifest.draftId, canvas, rendered: allScenes };
await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, "utf8");
console.log(`[overlay-render] ${rendered.length} scène(s) rendue(s), ${allScenes.length} au total. Rapport : ${path.relative(outputRoot, reportPath).replaceAll("\\", "/")}`);

if (!outputOverride && allScenes.length) {
  const identityText = await readFile(path.join(projectDirectory, "Info.md"), "utf8").catch(() => "");
  const match = (pattern) => identityText.match(pattern)?.[1]?.trim() || "";
  const insertionManifest = {
    schemaVersion: 1,
    localProjectId: projectId,
    projectId: match(/Identifiant Studio \(`projectId`\)\s*:\s*`([^`]+)`/),
    draftId: manifest.draftId,
    title: match(/Titre exact du projet\s*:\s*`([^`]+)`/) || manifest.title,
    trackName: manifest.trackName,
    canvas,
    scenes: allScenes.map((item) => ({ scene: item.scene, id: item.id, file: `${RENDERED_DIR}/${item.file}`.replaceAll("\\", "/"), startSeconds: item.startSeconds, endSeconds: item.endSeconds, durationSeconds: Number(item.durationSeconds.toFixed(3)), hasAudio: false })),
  };
  await writeFile(path.join(projectDirectory, "production", "capcut-overlay-manifest.json"), `${JSON.stringify(insertionManifest, null, 2)}\n`, "utf8");
}
