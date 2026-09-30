#!/usr/bin/env node

import { bundle } from "@remotion/bundler";
import { renderMedia, renderStill, selectComposition } from "@remotion/renderer";
import { mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { DEFAULT_STICKMAN_PRESET, STICKMAN_PRESETS } from "../remotion/stickman-template.ts";

const projectRoot = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const workDirectory = path.join(projectRoot, "work", "stickman-mocap-5s");
const publicDirectory = path.join(projectRoot, "public", "demos");
const posesDirectory = path.join(publicDirectory, "stickman-mocap-5s-poses");
const entryPoint = path.join(projectRoot, "remotion", "mocap-stickman-index.tsx");
const dataPath = path.join(projectRoot, "remotion", "data", "stickman-mocap-5s.json");
const lowResolutionPath = path.join(workDirectory, "stickman-mocap-5s-540p.mp4");
const outputPath = path.join(publicDirectory, "stickman-mocap-5s.mp4");
const manifestPath = path.join(publicDirectory, "stickman-mocap-5s.json");
const bundleDirectory = path.join(workDirectory, "bundle");
const presetArgument = process.argv.find((argument) => argument.startsWith("--preset="))?.split("=")[1] || DEFAULT_STICKMAN_PRESET;
if (!STICKMAN_PRESETS[presetArgument]) throw new Error(`Preset stickman inconnu : ${presetArgument}`);
const inputProps = { preset: presetArgument };

function run(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, env: resourceLeaseEnvironment() });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-5000)}`);
  return result;
}

function resolveFfmpeg() {
  return ffmpegStatic || "ffmpeg";
}

function chooseEncoder(ffmpeg) {
  const result = run(ffmpeg, ["-hide_banner", "-encoders"]);
  const encoders = `${result.stdout}\n${result.stderr}`;
  if (/\blibx264\b/.test(encoders)) return { name: "libx264", args: ["-preset", "medium", "-crf", "18"] };
  if (/\blibopenh264\b/.test(encoders)) return { name: "libopenh264", args: ["-b:v", "10M"] };
  if (/\bh264_qsv\b/.test(encoders)) return { name: "h264_qsv", args: ["-global_quality", "20"] };
  if (/\bh264_mf\b/.test(encoders)) return { name: "h264_mf", args: ["-b:v", "10M"] };
  return { name: "mpeg4", args: ["-q:v", "2"] };
}

function inspectVideo(ffmpeg, filePath) {
  const result = run("ffprobe", ["-v", "error", "-show_entries", "format=duration,size", "-show_entries", "stream=codec_name,width,height,r_frame_rate,pix_fmt", "-of", "json", filePath]);
  const payload = JSON.parse(result.stdout);
  const video = payload.streams.find((stream) => stream.width && stream.height);
  const durationSeconds = Number(payload.format.duration);
  if (!video || video.width !== 1080 || video.height !== 1920) throw new Error("La vidéo finale n’est pas en 1080×1920.");
  if (Math.abs(durationSeconds - 5) > 0.08) throw new Error(`La durée produite est ${durationSeconds.toFixed(3)} s au lieu de 5 s.`);
  run(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", filePath, "-map", "0:v:0", "-frames:v", "1", "-f", "null", "-"]);
  return { codec: video.codec_name, width: video.width, height: video.height, fps: video.r_frame_rate, pixelFormat: video.pix_fmt, durationSeconds };
}

async function main() {
await mkdir(workDirectory, { recursive: true });
await mkdir(publicDirectory, { recursive: true });
await mkdir(posesDirectory, { recursive: true });

console.log("[mocap] préparation des 150 images et des 9 poses clés...");
run(process.execPath, [path.join(projectRoot, "tools", "prepare-mocap-stickman.mjs")]);
const mocap = JSON.parse(await readFile(dataPath, "utf8"));

if (!process.argv.includes("--reuse-render")) {
  console.log("[mocap] bundle Remotion...");
  const serveUrl = await bundle({ entryPoint, outDir: bundleDirectory, webpackOverride: (config) => config });
  const composition = await selectComposition({ serveUrl, id: "MocapStickman5s", inputProps });

  console.log("[mocap] rendu MP4 540×960...");
  await renderMedia({
    composition,
    serveUrl,
    codec: "h264",
    outputLocation: lowResolutionPath,
    inputProps,
    scale: 0.5,
    overwrite: true,
    chromiumOptions: { gl: "angle" },
    videoBitrate: "6M",
  });

  console.log("[mocap] rendu des 9 poses clés...");
  for (const checkpoint of mocap.metadata.checkpoints) {
    const lowPath = path.join(workDirectory, `pose-${String(checkpoint.index).padStart(2, "0")}-540p.png`);
    await renderStill({
      composition,
      serveUrl,
      output: lowPath,
      frame: checkpoint.outputFrame,
      inputProps,
      scale: 0.5,
      imageFormat: "png",
      chromiumOptions: { gl: "angle" },
      overwrite: true,
    });
  }
} else {
  console.log("[mocap] réutilisation du rendu Remotion déjà validé...");
}

const ffmpeg = resolveFfmpeg();
const encoder = chooseEncoder(ffmpeg);
console.log(`[mocap] export vertical 1080×1920 avec ${encoder.name}...`);
run(ffmpeg, [
  "-hide_banner", "-loglevel", "error", "-y", "-i", lowResolutionPath,
  "-vf", "scale=1080:1920:flags=lanczos,setsar=1", "-r", "30", "-fps_mode", "cfr",
  "-c:v", encoder.name, ...encoder.args, "-pix_fmt", "yuv420p", "-an", "-movflags", "+faststart", outputPath,
]);

for (const checkpoint of mocap.metadata.checkpoints) {
  const index = String(checkpoint.index).padStart(2, "0");
  const source = path.join(workDirectory, `pose-${index}-540p.png`);
  const target = path.join(posesDirectory, `pose-${index}.png`);
  run(ffmpeg, ["-hide_banner", "-loglevel", "error", "-y", "-i", source, "-vf", "scale=1080:1920:flags=lanczos", "-frames:v", "1", target]);
}

const info = inspectVideo(ffmpeg, outputPath);
const outputStats = await stat(outputPath);
const manifest = {
  title: `${mocap.metadata.title} · ${STICKMAN_PRESETS[presetArgument].label}`,
  preset: presetArgument,
  presetDescription: STICKMAN_PRESETS[presetArgument].description,
  type: "stickman-mocap-retargeted",
  durationSeconds: Number(info.durationSeconds.toFixed(3)),
  format: "9:16",
  width: info.width,
  height: info.height,
  fps: 30,
  sourceFps: mocap.metadata.sourceFps,
  sourceFramesUsed: [mocap.metadata.sourceStartFrame, mocap.metadata.sourceEndFrame],
  renderedFrames: mocap.metadata.outputFrames,
  audio: "none",
  renderer: "Remotion + SVG, piloté par capture de mouvement ASF/AMC",
  source: mocap.metadata.source,
  sourceUrl: mocap.metadata.sourceUrl,
  licenseStatement: mocap.metadata.licenseStatement,
  checkpoints: mocap.metadata.checkpoints.map((checkpoint) => ({
    ...checkpoint,
    image: `/demos/stickman-mocap-5s-poses/pose-${String(checkpoint.index).padStart(2, "0")}.png`,
  })),
  video: "/demos/stickman-mocap-5s.mp4",
  sizeBytes: outputStats.size,
  generatedAt: new Date().toISOString(),
};
await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
console.log(JSON.stringify({ outputPath, manifestPath, ...info, sizeBytes: outputStats.size, poses: manifest.checkpoints.length }, null, 2));
}

await withResourceLease({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] }, main, {
  onWaiting: () => console.log("En attente du budget RAM/CPU partagé…"),
});
