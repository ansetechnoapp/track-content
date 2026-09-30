#!/usr/bin/env node

import { bundle } from "@remotion/bundler";
import { renderMedia, selectComposition } from "@remotion/renderer";
import { mkdir, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const projectRoot = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const entryPoint = path.join(projectRoot, "remotion", "stickman-index.tsx");
const outputDirectory = path.join(projectRoot, "public", "demos");
const workDirectory = path.join(projectRoot, "work", "stickman-demo");
const lowResolutionPath = path.join(workDirectory, "stickman-productivite-60s-v2-540p.mp4");
const outputPath = path.join(outputDirectory, "stickman-productivite-60s-v2.mp4");
const manifestPath = path.join(outputDirectory, "stickman-productivite-60s-v2.json");
const bundleDirectory = path.join(workDirectory, "bundle");

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, ...options, env: resourceLeaseEnvironment(options.env || process.env) });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-4000)}`);
  return result;
}

function resolveFfmpeg() {
  if (ffmpegStatic) return ffmpegStatic;
  return "ffmpeg";
}

function chooseCodec(ffmpeg) {
  const probe = run(ffmpeg, ["-hide_banner", "-encoders"]);
  const encoders = `${probe.stdout}\n${probe.stderr}`;
  return /\blibx264\b/.test(encoders) ? "libx264" : "mpeg4";
}

function inspectVideo(ffmpeg, filePath) {
  const probe = spawnSync(ffmpeg, ["-hide_banner", "-i", filePath], { encoding: "utf8", windowsHide: true });
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  const dimensions = output.match(/Video:[^\r\n]*?(\d{3,5})x(\d{3,5})/i);
  const duration = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  if (!dimensions || Number(dimensions[1]) !== 1080 || Number(dimensions[2]) !== 1920) throw new Error("Le prototype n’est pas en 1080×1920.");
  if (!duration) throw new Error("La durée du prototype est introuvable.");
  const seconds = Number(duration[1]) * 3600 + Number(duration[2]) * 60 + Number(duration[3]);
  if (Math.abs(seconds - 60) > 0.15) throw new Error(`La durée produite est ${seconds.toFixed(3)} s au lieu de 60 s.`);
  run(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", filePath, "-map", "0:v:0", "-frames:v", "1", "-f", "null", "-"]);
  return { width: Number(dimensions[1]), height: Number(dimensions[2]), durationSeconds: Number(seconds.toFixed(3)) };
}

async function main() {
await mkdir(outputDirectory, { recursive: true });
await mkdir(workDirectory, { recursive: true });

console.log("[stickman] bundle Remotion...");
const serveUrl = await bundle({ entryPoint, outDir: bundleDirectory, webpackOverride: (config) => config });
console.log("[stickman] rendu vectoriel 540×960...");
const composition = await selectComposition({ serveUrl, id: "StickmanDemo", inputProps: {} });
await renderMedia({
  composition,
  serveUrl,
  codec: "h264",
  outputLocation: lowResolutionPath,
  inputProps: {},
  scale: 0.5,
  overwrite: true,
  chromiumOptions: { gl: "angle" },
  videoBitrate: "5M",
});

const ffmpeg = resolveFfmpeg();
const codec = chooseCodec(ffmpeg);
console.log(`[stickman] mise à l’échelle 1080×1920 avec ${codec}...`);
run(ffmpeg, [
  "-hide_banner", "-loglevel", "error", "-y", "-i", lowResolutionPath,
  "-vf", "scale=1080:1920:flags=lanczos,setsar=1",
  "-r", "30", "-fps_mode", "cfr", "-c:v", codec,
  ...(codec === "libx264" ? ["-preset", "medium", "-crf", "18"] : ["-b:v", "8M"]),
  "-pix_fmt", "yuv420p", "-an", "-movflags", "+faststart", outputPath,
]);

const info = inspectVideo(ffmpeg, outputPath);
const outputStats = await stat(outputPath);
const manifest = {
  title: "Le stickman qui voulait devenir productif · V2 mouvement",
  type: "animation-vectorielle-stickman",
  durationSeconds: info.durationSeconds,
  format: "9:16",
  width: info.width,
  height: info.height,
  fps: 30,
  audio: "none",
  renderer: "Remotion + React + SVG",
  scenes: [
    [0, 6, "Objectif du jour"], [6, 14, "Planifier"], [14, 23, "Optimiser"], [23, 32, "Pause stratégique"],
    [32, 41, "Dans sa tête"], [41, 49, "Retour à la réalité"], [49, 57, "Ranger le bureau"], [57, 60, "Bilan"],
  ].map(([start, end, name]) => ({ startSeconds: start, endSeconds: end, name })),
  file: path.relative(projectRoot, outputPath).replaceAll("\\", "/"),
  sizeBytes: outputStats.size,
  generatedAt: new Date().toISOString(),
};
await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
console.log(JSON.stringify({ outputPath, manifestPath, ...info, sizeBytes: outputStats.size }, null, 2));
}

await withResourceLease({ profile: "render", memoryMiB: 6144, cpuThreads: 3, locks: ["heavy-render"] }, main, {
  onWaiting: () => console.log("En attente du budget RAM/CPU partagé…"),
});
