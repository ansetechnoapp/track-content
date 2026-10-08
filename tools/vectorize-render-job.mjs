#!/usr/bin/env node
// Render a Vectorize job through the shared HyperFrames service, then extract
// the nine deterministic reference poses from the finished MP4.
import { access, copyFile, mkdir, readFile, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { buildVectorizeHyperFramesComponent } from "../app/domain/vectorization-hyperframes/component.ts";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const jobId = String(process.argv[2] || "");
if (!/^[0-9a-f-]{36}$/iu.test(jobId)) throw new Error("jobId UUID requis");

const ROOT = path.resolve(process.env.TRACK_VECTORIZE_ROOT || path.join(PROJECT_ROOT, "work", "vectorize-jobs"));
const jobDirectory = path.join(ROOT, jobId);
const optimizedSvg = path.join(jobDirectory, "optimized.svg");
const outputPath = path.join(jobDirectory, "output.mp4");
const previewPath = path.join(jobDirectory, "preview-540x960.mp4");
const posesDirectory = path.join(jobDirectory, "poses");
const PYTHON = path.resolve(process.env.TRACK_VECTORIZE_PYTHON || path.join(PROJECT_ROOT, ".venv-video-tools", "Scripts", "python.exe"));
const SVG_CONVERTER = path.join(PROJECT_ROOT, "tools", "svg_to_json.py");
const POSE_SECONDS = [0, 0.625, 1.25, 1.875, 2.5, 3.125, 3.75, 4.375, 4.95];
const RESOURCE_REQUEST = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });

function run(command, args, { timeout = 10 * 60 * 1000 } = {}) {
  const result = spawnSync(command, args, {
    encoding: "utf8", windowsHide: true, timeout, maxBuffer: 8 * 1024 * 1024,
    env: resourceLeaseEnvironment(),
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`${path.basename(command)} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-2400)}`);
  }
  return result;
}

async function renderWithHyperFrames() {
  const { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile, cleanupHyperFramesRender, shouldCleanupHyperFramesRender } = await import("./hyperframes-render-service.mjs");
  const { resolveRuntime } = await import("./hyperframes-native-runner.mjs");
  const runtime = resolveRuntime();
  const ffprobe = process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH
    || path.join(path.dirname(runtime.ffmpeg), process.platform === "win32" ? "ffprobe.exe" : "ffprobe");
  await Promise.all([access(runtime.ffmpeg), access(ffprobe)]);

  const converter = run(PYTHON, [SVG_CONVERTER, optimizedSvg]);
  const tree = JSON.parse(converter.stdout.trim());
  if (!tree || tree.tag !== "svg") throw new Error("Le SVG optimisé n’a pas produit un arbre SVG exploitable.");
  const compositionHtml = buildVectorizeHyperFramesComponent(tree, {
    compositionId: "vectorize-job",
    durationFrames: 150,
    fps: 30,
    width: 1080,
    height: 1920,
    stylesheetHref: "vendor/tailwind.css",
    gsapHref: "vendor/gsap.min.js",
  });

  const ownerId = `vectorize-${jobId}`;
  const queued = await createHyperFramesCompositionRender({
    projectId: `vectorize-${jobId}`,
    ownerId,
    quality: "final",
    compositionHtml,
    compositionId: "vectorize-job",
    outputName: "vectorize-job",
    durationSeconds: 5,
    width: 1080,
    height: 1920,
    outputWidth: 1080,
    outputHeight: 1920,
    fps: 30,
    includeAudio: false,
    includeMp4: true,
  });

  let job = queued;
  const deadline = Date.now() + 30 * 60 * 1000;
  try {
    while (job.status === "queued" || job.status === "running") {
      if (Date.now() >= deadline) throw new Error("Le rendu HyperFrames Vectorize a dépassé le délai de 30 minutes.");
      await new Promise((resolve) => setTimeout(resolve, 400));
      job = await getHyperFramesRender(queued.jobId, ownerId);
      if (!job) throw new Error("Le service HyperFrames a perdu le rendu Vectorize.");
    }
    if (job.status !== "completed" || !job.output) throw new Error(job.error || "Le rendu HyperFrames Vectorize a échoué.");
    const mp4 = await getHyperFramesRenderFile(queued.jobId, "mp4", ownerId);
    if (!mp4) throw new Error("Le MP4 HyperFrames terminé est absent.");
    await copyFile(mp4.filePath, outputPath);

    run(runtime.ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-y", "-i", outputPath,
      "-vf", "scale=540:960:flags=lanczos,setsar=1", "-r", "30", "-fps_mode", "cfr",
      "-threads", "2", "-c:v", "libopenh264", "-b:v", "4M", "-pix_fmt", "yuv420p", "-an", previewPath,
    ]);

    await mkdir(posesDirectory, { recursive: true });
    for (let index = 0; index < POSE_SECONDS.length; index += 1) {
      const frame = Math.round(POSE_SECONDS[index] * 30);
      run(runtime.ffmpeg, [
        "-hide_banner", "-loglevel", "error", "-y", "-i", outputPath,
        "-vf", `select=eq(n\\,${frame})`, "-frames:v", "1", "-fps_mode", "vfr",
        path.join(posesDirectory, `pose-${index + 1}.png`),
      ], { timeout: 60_000 });
    }

    const probe = JSON.parse(run(ffprobe, [
      "-v", "error", "-show_entries", "format=duration:stream=codec_name,width,height,r_frame_rate",
      "-of", "json", outputPath,
    ]).stdout);
    const video = probe.streams?.find((stream) => stream.width && stream.height);
    if (video?.width !== 1080 || video?.height !== 1920 || video.r_frame_rate !== "30/1" || Math.abs(Number(probe.format?.duration) - 5) > 1 / 30) {
      throw new Error("Le MP4 HyperFrames ne respecte pas le contrat 1080×1920, 30 i/s, 5 s.");
    }
    run(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", outputPath, "-map", "0:v:0", "-f", "null", "-"]);
    for (let index = 1; index <= POSE_SECONDS.length; index += 1) await access(path.join(posesDirectory, `pose-${index}.png`));

    await writeFile(path.join(jobDirectory, "render.json"), JSON.stringify({
      jobId, renderer: "HyperFrames 0.8.41", codec: video.codec_name, poses: POSE_SECONDS.length,
      completedAt: new Date().toISOString(),
    }, null, 2), "utf8");
  } finally {
    if (shouldCleanupHyperFramesRender(job)) await cleanupHyperFramesRender(queued.jobId, ownerId).catch(() => undefined);
  }
}

await withResourceLease(RESOURCE_REQUEST, renderWithHyperFrames, {
  onWaiting: () => process.stdout.write("En attente du budget RAM/CPU partagé…\n"),
});
