#!/usr/bin/env node
// Render the fixed SVG animation through HyperFrames, then create the preview,
// still and machine-readable report expected by the vectorization workflow.
import { access, copyFile, mkdir, stat, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SVG_TREE } from "../backend/domain/vectorization-hyperframes/vectorization-test-svg.ts";
import { buildVectorizationTestHyperFramesComponent } from "../backend/domain/vectorization-hyperframes/component.ts";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const TEST_DIRECTORY = path.join(PROJECT_ROOT, "work", "vectorization-test");
const PREVIEW_PATH = path.join(TEST_DIRECTORY, "preview-540x960.mp4");
const OUTPUT_PATH = path.join(TEST_DIRECTORY, "output.mp4");
const STILL_PATH = path.join(TEST_DIRECTORY, "animation-frame33.png");
const REPORT_PATH = path.join(TEST_DIRECTORY, "animation_report.json");
const RESOURCE_REQUEST = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });

function run(command, args, { timeout = 10 * 60 * 1000 } = {}) {
  const result = spawnSync(command, args, {
    encoding: "utf8", windowsHide: true, timeout, maxBuffer: 8 * 1024 * 1024,
    env: resourceLeaseEnvironment(),
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${path.basename(command)} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-2400)}`);
  return result;
}

async function render() {
  await mkdir(TEST_DIRECTORY, { recursive: true });
  process.env.HYPERFRAMES_RENDER_WORKERS = "1";
  const { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile, cleanupHyperFramesRender, shouldCleanupHyperFramesRender } = await import("./hyperframes-render-service.mjs");
  const { resolveRuntime } = await import("./desktop-runtime-paths.mjs");
  const runtime = resolveRuntime();
  const ffprobe = process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH
    || path.join(path.dirname(runtime.ffmpeg), process.platform === "win32" ? "ffprobe.exe" : "ffprobe");
  await Promise.all([access(runtime.ffmpeg), access(ffprobe)]);

  const compositionHtml = buildVectorizationTestHyperFramesComponent(SVG_TREE, {
    compositionId: "vectorization-test",
    durationFrames: 150,
    fps: 30,
    width: 1080,
    height: 1920,
    stylesheetHref: "vendor/tailwind.css",
    gsapHref: "vendor/gsap.min.js",
  });
  const ownerId = "vectorization-test";
  const queued = await createHyperFramesCompositionRender({
    projectId: "vectorization-test",
    ownerId,
    quality: "final",
    compositionHtml,
    compositionId: "vectorization-test",
    outputName: "vectorization-test",
    durationSeconds: 5,
    width: 1080,
    height: 1920,
    outputWidth: 1080,
    outputHeight: 1920,
    fps: 30,
    includeAudio: false,
    includeMp4: true,
  });
  const startedAt = Date.now();
  let job = queued;
  const deadline = Date.now() + 30 * 60 * 1000;
  try {
    while (job.status === "queued" || job.status === "running") {
      if (Date.now() >= deadline) throw new Error("Le rendu HyperFrames du test a dépassé le délai de 30 minutes.");
      await new Promise((resolve) => setTimeout(resolve, 400));
      job = await getHyperFramesRender(queued.jobId, ownerId);
      if (!job) throw new Error("Le service HyperFrames a perdu le rendu du test de vectorisation.");
    }
    if (job.status !== "completed" || !job.output) throw new Error(job.error || "Le rendu HyperFrames du test a échoué.");
    const mp4 = await getHyperFramesRenderFile(queued.jobId, "mp4", ownerId);
    if (!mp4) throw new Error("Le MP4 HyperFrames terminé est absent.");
    await copyFile(mp4.filePath, OUTPUT_PATH);

    run(runtime.ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-y", "-i", OUTPUT_PATH,
      "-vf", "scale=540:960:flags=lanczos,setsar=1", "-r", "30", "-fps_mode", "cfr",
      "-threads", "2", "-c:v", "libopenh264", "-b:v", "4M", "-pix_fmt", "yuv420p", "-an", PREVIEW_PATH,
    ]);
    run(runtime.ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-y", "-i", OUTPUT_PATH,
      "-vf", "select=eq(n\\,33)", "-frames:v", "1", "-fps_mode", "vfr", STILL_PATH,
    ], { timeout: 60_000 });

    const probe = JSON.parse(run(ffprobe, [
      "-v", "error", "-show_entries", "format=duration,size,bit_rate:stream=codec_name,width,height,r_frame_rate,pix_fmt",
      "-of", "json", OUTPUT_PATH,
    ]).stdout);
    const video = probe.streams?.find((stream) => stream.width && stream.height);
    if (video?.width !== 1080 || video?.height !== 1920 || video.r_frame_rate !== "30/1" || Math.abs(Number(probe.format?.duration) - 5) > 1 / 30) {
      throw new Error("Le MP4 HyperFrames ne respecte pas le contrat 1080×1920, 30 i/s, 5 s.");
    }
    run(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", OUTPUT_PATH, "-map", "0:v:0", "-f", "null", "-"]);
    const [outputInfo, stillInfo] = await Promise.all([stat(OUTPUT_PATH), stat(STILL_PATH)]);
    if (outputInfo.size < 500_000 || stillInfo.size < 1_000) throw new Error("Les fichiers vidéo ou l’image de contrôle sont incomplets.");

    const report = {
      composition: "vectorization-test",
      renderer: "HyperFrames 0.8.41",
      render_seconds: Math.round((Date.now() - startedAt) / 100) / 10,
      preview_540x960: { path: "work/vectorization-test/preview-540x960.mp4" },
      output: {
        path: "work/vectorization-test/output.mp4",
        codec: video.codec_name,
        width: video.width,
        height: video.height,
        fps: video.r_frame_rate,
        pix_fmt: video.pix_fmt,
        duration_seconds: Number(probe.format.duration),
        bytes: outputInfo.size,
        decode_check: "ffmpeg -map 0:v:0 -f null - → aucune erreur",
      },
      still: "work/vectorization-test/animation-frame33.png",
    };
    await writeFile(REPORT_PATH, JSON.stringify(report, null, 2), "utf8");
    process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
  } finally {
    if (shouldCleanupHyperFramesRender(job)) await cleanupHyperFramesRender(queued.jobId, ownerId).catch(() => undefined);
  }
}

await withResourceLease(RESOURCE_REQUEST, render, {
  onWaiting: () => process.stdout.write("En attente du budget RAM/CPU partagé…\n"),
});
