#!/usr/bin/env node

// Rendu du test de vectorisation : SVG -> animation 5 s -> MP4 540x960 ->
// upscale 1080x1920 -> contrôle FFprobe -> rapport JSON.
// Pattern repris de tools/render-mocap-stickman.mjs (choix d'encodeur + ffprobe).
import { bundle } from "@remotion/bundler";
import { renderMedia, renderStill, selectComposition } from "@remotion/renderer";
import { mkdir, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const projectRoot = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const testDir = path.join(projectRoot, "work", "vectorization-test");
const entryPoint = path.join(projectRoot, "remotion", "vectorization-test-index.tsx");
const lowRes = path.join(testDir, "preview-540x960.mp4");
const final_ = path.join(testDir, "output.mp4");
const stillPath = path.join(testDir, "animation-frame33.png");
const reportPath = path.join(testDir, "animation_report.json");

function run(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, env: resourceLeaseEnvironment() });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(
      `${command} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-4000)}`,
    );
  }
  return result;
}

const ffprobeJson = (file) =>
  JSON.parse(
    run("ffprobe", [
      "-v", "error",
      "-show_entries", "format=duration,size,bit_rate",
      "-show_entries", "stream=codec_name,width,height,r_frame_rate,pix_fmt",
      "-of", "json", file,
    ]).stdout,
  );

const probeEncode = () => {
  const out = run("ffmpeg", ["-hide_banner", "-encoders"]).stdout + run("ffmpeg", ["-hide_banner", "-encoders"]).stderr;
  if (/\blibx264\b/.test(out)) return { name: "libx264", args: ["-preset", "medium", "-crf", "18"] };
  if (/\blibopenh264\b/.test(out)) return { name: "libopenh264", args: ["-b:v", "10M"] };
  if (/\bh264_qsv\b/.test(out)) return { name: "h264_qsv", args: ["-global_quality", "20"] };
  if (/\bh264_mf\b/.test(out)) return { name: "h264_mf", args: ["-b:v", "10M"] };
  return { name: "mpeg4", args: ["-q:v", "2"] };
};

async function main() {
await mkdir(testDir, { recursive: true });
console.log("[vect] bundle Remotion...");
const serveUrl = await bundle({ entryPoint, outDir: path.join(testDir, "bundle"), webpackOverride: (c) => c });

console.log("[vect] composition...");
const inputProps = {};
const composition = await selectComposition({ serveUrl, id: "VectorizationTest5s", inputProps });

console.log("[vect] rendu 540x960 (150 frames)...");
const t0 = Date.now();
await renderMedia({
  composition, serveUrl, codec: "h264", outputLocation: lowRes,
  inputProps, scale: 0.5, overwrite: true, chromiumOptions: { gl: "angle" }, videoBitrate: "6M",
});
const renderSeconds = (Date.now() - t0) / 1000;

console.log("[vect] image de contrôle frame 33 (1,1 s)...");
await renderStill({
  composition, serveUrl, output: stillPath, frame: 33, inputProps,
  scale: 0.5, imageFormat: "png", chromiumOptions: { gl: "angle" }, overwrite: true,
});

console.log("[vect] upscale 1080x1920...");
const encoder = probeEncode();
console.log(`[vect] encodeur: ${encoder.name}`);
run("ffmpeg", [
  "-hide_banner", "-loglevel", "error", "-y", "-i", lowRes,
  "-vf", "scale=1080:1920:flags=lanczos,setsar=1", "-r", "30", "-fps_mode", "cfr",
  "-c:v", encoder.name, ...encoder.args, "-pix_fmt", "yuv420p", "-an", "-movflags", "+faststart", final_,
]);

console.log("[vect] contrôle FFprobe + décodage complet...");
const probe = ffprobeJson(final_);
const video = probe.streams.find((s) => s.width && s.height);
run("ffmpeg", ["-hide_banner", "-loglevel", "error", "-i", final_, "-map", "0:v:0", "-frames:v", "1", "-f", "null", "-"]);

const report = {
  composition: "VectorizationTest5s",
  render_seconds: Math.round(renderSeconds * 10) / 10,
  preview_540x960: { path: "work/vectorization-test/preview-540x960.mp4" },
  output: {
    path: "work/vectorization-test/output.mp4",
    codec: video.codec_name,
    width: video.width,
    height: video.height,
    fps: video.r_frame_rate,
    pix_fmt: video.pix_fmt,
    duration_seconds: Number(probe.format.duration),
    bytes: Number(probe.format.size),
    decode_check: "ffmpeg -frames:v 1 → aucune erreur",
  },
  encoder: encoder.name,
};
await writeFile(reportPath, JSON.stringify(report, null, 2), "utf8");
console.log(JSON.stringify(report, null, 2));
}

await withResourceLease({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] }, main, {
  onWaiting: () => console.log("En attente du budget RAM/CPU partagé…"),
});
