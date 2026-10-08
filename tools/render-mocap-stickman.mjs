#!/usr/bin/env node
// Render the mocap Stickman scene with a deterministic, seekable HyperFrames timeline.
import { access, copyFile, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { buildMocapHyperFramesComponent } from "../app/domain/mocap-stickman-hyperframes/component.ts";
import { DEFAULT_STICKMAN_PRESET, STICKMAN_PRESETS } from "../app/domain/mocap-stickman-hyperframes/types.ts";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const WORK_DIRECTORY = path.join(PROJECT_ROOT, "work", "stickman-mocap-5s");
const PUBLIC_DIRECTORY = path.join(PROJECT_ROOT, "public", "demos");
const POSES_DIRECTORY = path.join(PUBLIC_DIRECTORY, "stickman-mocap-5s-poses");
const DATA_PATH = path.join(PROJECT_ROOT, "app", "domain", "mocap-stickman-hyperframes", "data", "stickman-mocap-5s.json");
const OUTPUT_PATH = path.join(PUBLIC_DIRECTORY, "stickman-mocap-5s.mp4");
const PREVIEW_PATH = path.join(WORK_DIRECTORY, "stickman-mocap-5s-540p.mp4");
const MANIFEST_PATH = path.join(PUBLIC_DIRECTORY, "stickman-mocap-5s.json");
const RESOURCE_REQUEST = Object.freeze({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] });
const presetArgument = process.argv.find((argument) => argument.startsWith("--preset="))?.split("=")[1] || DEFAULT_STICKMAN_PRESET;
if (!Object.hasOwn(STICKMAN_PRESETS, presetArgument)) throw new Error(`Preset stickman inconnu : ${presetArgument}`);

function run(command, args, { timeout = 10 * 60 * 1000 } = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, timeout, maxBuffer: 8 * 1024 * 1024, env: resourceLeaseEnvironment() });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${path.basename(command)} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-4000)}`);
  return result;
}

async function render() {
  await mkdir(WORK_DIRECTORY, { recursive: true });
  await mkdir(PUBLIC_DIRECTORY, { recursive: true });
  await mkdir(POSES_DIRECTORY, { recursive: true });
  run(process.execPath, [path.join(PROJECT_ROOT, "tools", "prepare-mocap-stickman.mjs")]);
  process.env.HYPERFRAMES_RENDER_WORKERS = "1";
  const data = JSON.parse(await readFile(DATA_PATH, "utf8"));
  if (data.frames?.length !== 150 || data.metadata?.outputFrames !== 150 || data.metadata?.durationSeconds !== 5) {
    throw new Error("Les données Mocap doivent contenir 150 images sur 5 secondes.");
  }

  const { createHyperFramesCompositionRender, getHyperFramesRender, getHyperFramesRenderFile, cleanupHyperFramesRender, shouldCleanupHyperFramesRender } = await import("./hyperframes-render-service.mjs");
  const { resolveRuntime } = await import("./hyperframes-native-runner.mjs");
  const runtime = resolveRuntime();
  const ffprobe = process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || path.join(path.dirname(runtime.ffmpeg), process.platform === "win32" ? "ffprobe.exe" : "ffprobe");
  await Promise.all([access(runtime.ffmpeg), access(ffprobe)]);

  const ownerId = `mocap-stickman-${presetArgument}`;
  const compositionHtml = buildMocapHyperFramesComponent(data, {
    compositionId: "mocap-stickman",
    preset: presetArgument,
    fps: 30,
    stylesheetHref: "vendor/tailwind.css",
    gsapHref: "vendor/gsap.min.js",
  });
  const queued = await createHyperFramesCompositionRender({
    projectId: ownerId,
    ownerId,
    quality: "final",
    compositionHtml,
    compositionId: "mocap-stickman",
    outputName: "stickman-mocap-5s",
    durationSeconds: data.metadata.durationSeconds,
    width: 1080,
    height: 1920,
    outputWidth: 1080,
    outputHeight: 1920,
    fps: 30,
    includeAudio: false,
    includeMp4: true,
  });
  let job = queued;
  const startedAt = Date.now();
  const deadline = Date.now() + 30 * 60 * 1000;
  try {
    while (job.status === "queued" || job.status === "running") {
      if (Date.now() >= deadline) throw new Error("Le rendu HyperFrames Mocap a dépassé le délai de 30 minutes.");
      await new Promise((resolve) => setTimeout(resolve, 400));
      job = await getHyperFramesRender(queued.jobId, ownerId);
      if (!job) throw new Error("Le service HyperFrames a perdu le rendu Mocap.");
    }
    if (job.status !== "completed" || !job.output) throw new Error(job.error || "Le rendu HyperFrames Mocap a échoué.");
    const output = await getHyperFramesRenderFile(queued.jobId, "mp4", ownerId);
    if (!output) throw new Error("Le MP4 HyperFrames Mocap terminé est absent.");
    await copyFile(output.filePath, OUTPUT_PATH);

    run(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-y", "-i", OUTPUT_PATH,
      "-vf", "scale=540:960:flags=lanczos,setsar=1", "-r", "30", "-fps_mode", "cfr", "-threads", "2",
      "-c:v", "libopenh264", "-b:v", "4M", "-pix_fmt", "yuv420p", "-an", PREVIEW_PATH]);
    for (const checkpoint of data.metadata.checkpoints) {
      const index = String(checkpoint.index).padStart(2, "0");
      const target = path.join(POSES_DIRECTORY, `pose-${index}.png`);
      run(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-y", "-i", OUTPUT_PATH,
        "-vf", `select=eq(n\\,${checkpoint.outputFrame})`, "-frames:v", "1", target], { timeout: 60_000 });
    }

    const probe = JSON.parse(run(ffprobe, ["-v", "error", "-count_frames", "-show_entries", "format=duration,size:stream=codec_name,width,height,r_frame_rate,pix_fmt,nb_read_frames", "-of", "json", OUTPUT_PATH]).stdout);
    const video = probe.streams?.find((stream) => stream.width && stream.height);
    const durationSeconds = Number(probe.format?.duration);
    if (video?.width !== 1080 || video?.height !== 1920 || video.r_frame_rate !== "30/1" || Math.abs(durationSeconds - 5) > 1 / 30 || Number(video.nb_read_frames) !== 150) {
      throw new Error(`Le MP4 HyperFrames ne respecte pas le contrat 1080×1920, 30 i/s, 150 images et 5 s (reçu ${video?.width}×${video?.height}, ${video?.r_frame_rate}, ${video?.nb_read_frames} images, ${durationSeconds} s).`);
    }
    run(runtime.ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", OUTPUT_PATH, "-map", "0:v:0", "-f", "null", "-"]);
    const outputStats = await stat(OUTPUT_PATH);
    const poses = await Promise.all(data.metadata.checkpoints.map(async (checkpoint) => {
      const index = String(checkpoint.index).padStart(2, "0");
      const image = `/demos/stickman-mocap-5s-poses/pose-${index}.png`;
      const imageStats = await stat(path.join(POSES_DIRECTORY, `pose-${index}.png`));
      if (imageStats.size < 1000) throw new Error(`L’image de contrôle ${index} est incomplète.`);
      return { ...checkpoint, image };
    }));
    const manifest = {
      title: `${data.metadata.title} · ${STICKMAN_PRESETS[presetArgument].label}`,
      preset: presetArgument,
      presetDescription: STICKMAN_PRESETS[presetArgument].description,
      type: "stickman-mocap-retargeted",
      durationSeconds: Number(durationSeconds.toFixed(3)),
      format: "9:16",
      width: video.width,
      height: video.height,
      fps: 30,
      sourceFps: data.metadata.sourceFps,
      sourceFramesUsed: [data.metadata.sourceStartFrame, data.metadata.sourceEndFrame],
      renderedFrames: Number(video.nb_read_frames),
      audio: "none",
      renderer: "HyperFrames 0.8.41 + SVG, piloté par capture de mouvement ASF/AMC",
      source: data.metadata.source,
      sourceUrl: data.metadata.sourceUrl,
      licenseStatement: data.metadata.licenseStatement,
      checkpoints: poses,
      video: "/demos/stickman-mocap-5s.mp4",
      sizeBytes: outputStats.size,
      generatedAt: new Date().toISOString(),
      renderSeconds: Number(((Date.now() - startedAt) / 1000).toFixed(1)),
    };
    await writeFile(MANIFEST_PATH, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    process.stdout.write(`${JSON.stringify({ outputPath: OUTPUT_PATH, manifestPath: MANIFEST_PATH, codec: video.codec_name, width: video.width, height: video.height, fps: video.r_frame_rate, frameCount: Number(video.nb_read_frames), durationSeconds, sizeBytes: outputStats.size, poseCount: poses.length }, null, 2)}\n`);
  } finally {
    if (shouldCleanupHyperFramesRender(job)) await cleanupHyperFramesRender(queued.jobId, ownerId).catch(() => undefined);
  }
}

await withResourceLease(RESOURCE_REQUEST, render, { onWaiting: () => process.stdout.write("En attente du budget RAM/CPU partagé…\n") });
