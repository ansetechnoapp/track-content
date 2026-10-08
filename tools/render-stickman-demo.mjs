#!/usr/bin/env node

// Render the fixed Stickman Demo from its seekable HyperFrames HTML/CSS/GSAP source.
import { copyFile, mkdir, stat, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { buildStickmanDemoHyperFramesComponent } from "../app/domain/stickman-demo-hyperframes/component.ts";
import { STICKMAN_DEMO_HYPERFRAMES } from "../app/domain/stickman-demo-hyperframes/types.ts";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const DEMO_DIRECTORY = path.join(PROJECT_ROOT, "public", "demos");
const WORK_DIRECTORY = path.join(PROJECT_ROOT, "work", "stickman-demo");
const RESOURCE_REQUEST = Object.freeze({ profile: "render", memoryMiB: 2304, cpuThreads: 3, locks: ["heavy-render"] });
const FFMPEG_TIMEOUT_MS = 30 * 60 * 1000;
const HYPERFRAMES_RENDER_TIMEOUT_MS = 70 * 60 * 1000;
const args = process.argv.slice(2);

function argValue(name) {
  const index = args.indexOf(name);
  return index >= 0 ? String(args[index + 1] || "").trim() : "";
}

function run(command, commandArgs, { timeout = FFMPEG_TIMEOUT_MS } = {}) {
  const result = spawnSync(command, commandArgs, { encoding: "utf8", windowsHide: true, timeout, maxBuffer: 8 * 1024 * 1024, env: resourceLeaseEnvironment() });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${path.basename(command)} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-4000)}`);
  return result;
}

function chooseCodec(ffmpeg) {
  const output = run(ffmpeg, ["-hide_banner", "-encoders"]).stdout;
  if (/\blibx264\b/u.test(output)) return { name: "libx264", args: ["-preset", "medium", "-crf", "18"] };
  if (/\bh264_mf\b/u.test(output)) return { name: "h264_mf", args: ["-b:v", "8M"] };
  throw new Error("Aucun encodeur H.264 compatible n’a été trouvé pour le rendu stickman.");
}

function inspectVideo(ffprobe, ffmpeg, filePath) {
  const metadata = JSON.parse(run(ffprobe, ["-v", "error", "-count_frames", "-show_entries", "format=duration,size:stream=codec_name,width,height,r_frame_rate,pix_fmt,nb_read_frames", "-of", "json", filePath]).stdout);
  const video = metadata.streams?.find((stream) => stream.width && stream.height);
  const durationSeconds = Number(metadata.format?.duration);
  const frameCount = Number(video?.nb_read_frames);
  if (video?.width !== 1080 || video?.height !== 1920 || video.r_frame_rate !== "30/1" || Math.abs(durationSeconds - STICKMAN_DEMO_HYPERFRAMES.durationSeconds) > 1 / 30 || frameCount !== STICKMAN_DEMO_HYPERFRAMES.frameCount) {
    throw new Error(`Le MP4 stickman ne respecte pas le contrat 1080×1920, 30 i/s, 1 800 images et 60 s (reçu ${video?.width}×${video?.height}, ${video?.r_frame_rate}, ${frameCount} images, ${durationSeconds} s).`);
  }
  run(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", filePath, "-map", "0:v:0", "-f", "null", "-"]);
  return { width: video.width, height: video.height, fps: 30, durationSeconds: Number(durationSeconds.toFixed(3)), frameCount, codec: video.codec_name, pixFmt: video.pix_fmt };
}

function resolveOutputDirectory() {
  const override = argValue("--output-dir");
  if (!override) return DEMO_DIRECTORY;
  const target = path.resolve(PROJECT_ROOT, override);
  const relative = path.relative(path.join(PROJECT_ROOT, "work"), target);
  if (!relative || relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error("--output-dir doit être situé dans work/ pour les rendus de validation.");
  }
  return target;
}

async function render() {
  const outputDirectory = resolveOutputDirectory();
  const validationRun = Boolean(argValue("--output-dir"));
  const outputPath = path.join(outputDirectory, "stickman-productivite-60s-v2.mp4");
  const manifestPath = path.join(outputDirectory, "stickman-productivite-60s-v2.json");
  const webmPath = validationRun
    ? path.join(outputDirectory, "stickman-productivite-60s-hyperframes.webm")
    : path.join(WORK_DIRECTORY, "stickman-productivite-60s-hyperframes.webm");
  await Promise.all([mkdir(outputDirectory, { recursive: true }), mkdir(WORK_DIRECTORY, { recursive: true })]);

  const { resolveRuntime } = await import("./hyperframes-native-runner.mjs");
  const runtime = resolveRuntime();
  const ffprobe = process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || path.join(path.dirname(runtime.ffmpeg), process.platform === "win32" ? "ffprobe.exe" : "ffprobe");
  await Promise.all([stat(runtime.ffmpeg), stat(runtime.browser), stat(ffprobe)]);

  const compositionHtml = buildStickmanDemoHyperFramesComponent({ stylesheetHref: "vendor/tailwind.css", gsapHref: "vendor/gsap.min.js" });
  const { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile, cleanupHyperFramesRender, shouldCleanupHyperFramesRender } = await import("./hyperframes-render-service.mjs");
  const ownerId = "stickman-demo-hyperframes";
  const queued = await createHyperFramesCompositionRender({
    projectId: ownerId,
    ownerId,
    quality: "final",
    compositionHtml,
    compositionId: STICKMAN_DEMO_HYPERFRAMES.compositionId,
    outputName: "stickman-productivite-60s",
    outputFormat: "webm",
    durationSeconds: STICKMAN_DEMO_HYPERFRAMES.durationSeconds,
    width: STICKMAN_DEMO_HYPERFRAMES.width,
    height: STICKMAN_DEMO_HYPERFRAMES.height,
    outputWidth: STICKMAN_DEMO_HYPERFRAMES.width,
    outputHeight: STICKMAN_DEMO_HYPERFRAMES.height,
    fps: STICKMAN_DEMO_HYPERFRAMES.fps,
    includeAudio: false,
    includeMp4: false,
  });
  let job = queued;
  const queueDeadline = Date.now() + 35 * 60 * 1000;
  let renderStarted = null;
  let renderDeadline = null;
  try {
    while (job.status === "queued" || job.status === "running") {
      const now = Date.now();
      if (job.status === "queued" && now >= queueDeadline) throw new Error("Le rendu HyperFrames Stickman a attendu plus de 35 minutes le bail de ressources partagé.");
      if (job.status === "running" && renderDeadline && now >= renderDeadline) throw new Error(`Le rendu HyperFrames Stickman a dépassé le délai de ${HYPERFRAMES_RENDER_TIMEOUT_MS / 60_000} minutes après son démarrage.`);
      if (job.status === "running" && renderStarted === null) {
        renderStarted = now;
        renderDeadline = now + HYPERFRAMES_RENDER_TIMEOUT_MS;
      }
      await new Promise((resolve) => setTimeout(resolve, 400));
      job = await getHyperFramesRender(queued.jobId, ownerId);
      if (!job) throw new Error("Le service HyperFrames a perdu le rendu Stickman.");
    }
    if (job.status !== "completed") throw new Error(job.error || "Le rendu HyperFrames Stickman a échoué.");
    const rendered = await getHyperFramesRenderFile(queued.jobId, "webm", ownerId);
    if (!rendered) throw new Error("Le WebM HyperFrames Stickman terminé est absent.");
    await copyFile(rendered.filePath, webmPath);

    const encoder = chooseCodec(runtime.ffmpeg);
    await withResourceLease(RESOURCE_REQUEST, () => run(runtime.ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-y", "-i", webmPath,
      "-vf", "scale=1080:1920:flags=lanczos,setsar=1",
      "-r", "30", "-fps_mode", "cfr", "-threads", "2", "-c:v", encoder.name,
      ...encoder.args, "-pix_fmt", "yuv420p", "-an", "-movflags", "+faststart", outputPath,
    ]), { onWaiting: () => process.stdout.write("En attente du budget RAM/CPU partagé…\n") });

    const info = inspectVideo(ffprobe, runtime.ffmpeg, outputPath);
    const outputStats = await stat(outputPath);
    const manifest = {
      title: "Le stickman qui voulait devenir productif · V2 mouvement",
      type: "animation-vectorielle-stickman",
      durationSeconds: info.durationSeconds,
      format: "9:16",
      width: info.width,
      height: info.height,
      fps: info.fps,
      audio: "none",
      renderer: "HyperFrames 0.8.41 + HTML/CSS/GSAP",
      scenes: [
        [0, 6, "Objectif du jour"], [6, 14, "Planifier"], [14, 23, "Optimiser"], [23, 32, "Pause stratégique"],
        [32, 41, "Dans sa tête"], [41, 49, "Retour à la réalité"], [49, 57, "Ranger le bureau"], [57, 60, "Bilan"],
      ].map(([start, end, name]) => ({ startSeconds: start, endSeconds: end, name })),
      file: path.relative(PROJECT_ROOT, outputPath).replaceAll("\\", "/"),
      sizeBytes: outputStats.size,
      generatedAt: new Date().toISOString(),
      renderSeconds: renderStarted === null ? null : Number(((Date.now() - renderStarted) / 1000).toFixed(1)),
    };
    await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    process.stdout.write(`${JSON.stringify({ outputPath, manifestPath, ...info, sizeBytes: outputStats.size, validationRun }, null, 2)}\n`);
  } finally {
    // Keep failed jobs in work/ so the CLI error, phase and trace survive for diagnosis.
    // Successful validation outputs are disposable and can still be cleaned immediately.
    if (shouldCleanupHyperFramesRender(job)) await cleanupHyperFramesRender(queued.jobId, ownerId).catch(() => undefined);
  }
}

await render();
