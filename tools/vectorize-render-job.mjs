#!/usr/bin/env node
// Processus de rendu isolé d'un job vectorize : bundle Remotion (le SVG du job
// est servi via un composant de données), rendu 540×960, upscale 1080×1920 avec
// l'encodeur disponible, extraction des 9 poses de référence et rapport JSON.
import { bundle } from "@remotion/bundler";
import { renderMedia, renderStill, selectComposition } from "@remotion/renderer";
import { mkdir, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { resolveRemotionBrowserOptions } from "./remotion-runtime.mjs";

const PROJECT_ROOT = process.cwd();
const jobId = process.argv[2];
if (!jobId) throw new Error("jobId requis");

const ROOT = path.resolve(process.env.TRACK_VECTORIZE_ROOT || path.join(PROJECT_ROOT, "work", "vectorize-jobs"));
const jobDirectory = path.join(ROOT, jobId);
const optimizedSvg = path.join(jobDirectory, "optimized.svg");
const entryPoint = path.join(PROJECT_ROOT, "remotion", "vectorize-index.tsx");
const posesDir = path.join(jobDirectory, "poses");
const bundleDir = path.join(jobDirectory, "bundle");

const POSE_SECONDS = [0, 0.625, 1.25, 1.875, 2.5, 3.125, 3.75, 4.375, 4.95];

function run(command, args) {
  const result = spawnSync(command, args, { encoding: "utf8", windowsHide: true, env: resourceLeaseEnvironment() });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`${path.basename(command)} a échoué (${result.status}). ${(result.stderr || result.stdout || "").slice(-2000)}`);
  }
  return result;
}

// Le bundle Remotion doit lire un arbre SVG JSON (contrat SvgNode du test validé),
// pas la chaîne brute : on convertit via tools/svg_to_json.py puis on écrit le
// module de données (l'exécution des jobs est sérialisée, donc pas de course).
const PYTHON = path.resolve(process.env.TRACK_VECTORIZE_PYTHON || path.join(PROJECT_ROOT, ".venv-video-tools", "Scripts", "python.exe"));

async function prepareDataModule() {
  const converted = run(PYTHON, [path.join(PROJECT_ROOT, "tools", "svg_to_json.py"), optimizedSvg]);
  const payload = converted.stdout.trim() || "null";
  const target = path.join(PROJECT_ROOT, "remotion", "data", "vectorize-job-svg.ts");
  await writeFile(
    target,
    `// Généré par tools/vectorize-render-job.mjs — ne pas éditer.\n` +
    `export type SvgNode = { tag: string; attrs: Record<string, string>; children: SvgNode[] };\n` +
    `export const SVG_TREE: SvgNode | null = ${payload};\n`,
    "utf8",
  );
}

function chooseEncoder() {
  const output = run("ffmpeg", ["-hide_banner", "-encoders"]);
  const encoders = `${output.stdout}\n${output.stderr}`;
  if (/\blibx264\b/.test(encoders)) return { name: "libx264", args: ["-preset", "medium", "-crf", "18"] };
  if (/\blibopenh264\b/.test(encoders)) return { name: "libopenh264", args: ["-b:v", "10M"] };
  if (/\bh264_qsv\b/.test(encoders)) return { name: "h264_qsv", args: ["-global_quality", 20] };
  if (/\bh264_mf\b/.test(encoders)) return { name: "h264_mf", args: ["-b:v", "10M"] };
  return { name: "mpeg4", args: ["-q:v", "2"] };
}

async function main() {
await prepareDataModule();
await mkdir(posesDir, { recursive: true });

console.log(`[vectorize:${jobId}] bundle Remotion...`);
const serveUrl = await bundle({
  entryPoint,
  outDir: bundleDir,
  webpackOverride: (config) => config,
});

const browserOptions = resolveRemotionBrowserOptions();
const composition = await selectComposition({ serveUrl, id: "Vectorize5s", inputProps: {}, ...browserOptions });

console.log(`[vectorize:${jobId}] rendu 540×960 (150 frames)...`);
await renderMedia({
  composition, serveUrl, codec: "h264",
  outputLocation: path.join(jobDirectory, "preview-540x960.mp4"),
  inputProps: {}, scale: 0.5, overwrite: true,
  concurrency: Math.max(1, Math.min(2, Number.parseInt(process.env.REMOTION_RENDER_CONCURRENCY || "2", 10) || 2)),
  chromiumOptions: { gl: "angle" }, videoBitrate: "6M",
  ...browserOptions,
});

console.log(`[vectorize:${jobId}] upscale 1080×1920...`);
const encoder = chooseEncoder();
run("ffmpeg", [
  "-hide_banner", "-loglevel", "error", "-y", "-i", path.join(jobDirectory, "preview-540x960.mp4"),
  "-vf", "scale=1080:1920:flags=lanczos,setsar=1", "-r", "30", "-fps_mode", "cfr",
  "-threads", "2", "-c:v", encoder.name, ...encoder.args, "-pix_fmt", "yuv420p", "-an", "-movflags", "+faststart",
  path.join(jobDirectory, "output.mp4"),
]);

console.log(`[vectorize:${jobId}] 9 poses de référence...`);
for (let index = 0; index < POSE_SECONDS.length; index += 1) {
  const frame = Math.round(POSE_SECONDS[index] * 30);
  await renderStill({
    composition, serveUrl, inputProps: {},
    output: path.join(posesDir, `pose-${index + 1}.png`),
    frame, imageFormat: "png", scale: 1,
    chromiumOptions: { gl: "angle" }, overwrite: true,
    ...browserOptions,
  });
}

// rapport de rendu local au processus
await writeFile(path.join(jobDirectory, "render.json"), JSON.stringify({
  jobId, encoder: encoder.name, poses: POSE_SECONDS.length,
  completedAt: new Date().toISOString(),
}, null, 2), "utf8");
console.log(`[vectorize:${jobId}] rendu terminé.`);
}

await withResourceLease({ profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] }, main, {
  onWaiting: () => console.log("En attente du budget RAM/CPU partagé…"),
});
