#!/usr/bin/env node

// Extrait une empreinte de style motion d'une vidéo de référence (URL ou MP4 local) :
// métadonnées, battements de montage, palette et squelette de TemplateManifest prêt à affiner.

import { spawnSync } from "node:child_process";
import { createWriteStream, existsSync } from "node:fs";
import { mkdir, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { probeVideo } from "./video-media-probe.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const RESOURCES = { profile: "light", memoryMiB: 384, cpuThreads: 1, locks: [] };
const MAX_KEY_FRAMES = 6;

export function parseArgs(argv) {
  let source = "";
  let outDir = "";
  let maxSeconds = 30;
  let sceneThreshold = 0.28;
  for (let index = 0; index < argv.length; index += 1) {
    const token = argv[index];
    if (token === "--out" || token === "--max-seconds" || token === "--scene-threshold") {
      const value = argv[index + 1];
      index += 1;
      if (!value || (value.startsWith("--") && token !== "--scene-threshold")) {
        throw new Error(`L’option ${token} attend une valeur.`);
      }
      if (token === "--out") outDir = value;
      else if (token === "--max-seconds") maxSeconds = Number(value);
      else sceneThreshold = Number(value);
      continue;
    }
    if (token.startsWith("--")) throw new Error(`Option inconnue : ${token}`);
    if (source) throw new Error("Une seule vidéo de référence peut être analysée à la fois.");
    source = token;
  }
  if (!source) {
    throw new Error(
      "Utilisation : node tools/motion-style-extractor.mjs <url-ou-chemin-mp4> [--out <dossier>] [--max-seconds 30] [--scene-threshold 0.28]",
    );
  }
  if (!Number.isFinite(maxSeconds) || maxSeconds < 5 || maxSeconds > 30) {
    throw new Error("--max-seconds doit être compris entre 5 et 30 secondes.");
  }
  if (!Number.isFinite(sceneThreshold) || sceneThreshold <= 0 || sceneThreshold >= 1) {
    throw new Error("--scene-threshold doit être une sensibilité entre 0 et 1 exclusive.");
  }
  const isUrl = /^https?:\/\//iu.test(source);
  if (!isUrl && !path.isAbsolute(source)) source = path.resolve(ROOT, source);
  return {
    source,
    isUrl,
    outDir: path.resolve(ROOT, outDir || path.join("output", "motion-style", "extraction")),
    maxSeconds: Math.round(maxSeconds),
    sceneThreshold,
  };
}

export function toolPaths() {
  const configured = String(process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_PATH || "").trim();
  const ffmpeg = configured || "ffmpeg";
  const sibling = ffmpeg.endsWith("ffmpeg.exe")
    ? path.join(path.dirname(ffmpeg), "ffprobe.exe")
    : ffmpeg.endsWith("ffmpeg") && path.isAbsolute(ffmpeg)
      ? path.join(path.dirname(ffmpeg), "ffprobe")
      : "";
  return { ffmpeg, ffprobe: String(process.env.FFPROBE_PATH || sibling || "ffprobe").trim() || "ffprobe" };
}

export function aspectRatioFor(width, height) {
  if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
    throw new Error("Les dimensions de la vidéo de référence sont invalides.");
  }
  return height > width ? "9:16" : "16:9";
}

export function sceneTimestampsFromLog(log, durationSeconds, maximum) {
  const times = [];
  for (const match of String(log).matchAll(/pts_time:([0-9.]+)/gu)) {
    const value = Number(match[1]);
    if (Number.isFinite(value) && value > 0 && value < durationSeconds) times.push(Number(value.toFixed(3)));
  }
  const deduplicated = times.filter((value, index) => index === 0 || value - times[index - 1] >= 0.2);
  return deduplicated.slice(0, Math.max(1, maximum));
}

export function keyFrameTimestamps(sceneTimes, durationSeconds, count = MAX_KEY_FRAMES) {
  const slots = Math.max(2, Math.min(count, Math.max(2, Math.round(durationSeconds))));
  const grid = [];
  for (let index = 0; index < slots; index += 1) grid.push(((index + 0.5) * durationSeconds) / slots);
  const merged = [...sceneTimes, ...grid]
    .filter((value) => Number.isFinite(value) && value > 0 && value < durationSeconds)
    .sort((left, right) => left - right);
  const minimumGap = durationSeconds / (slots * 2);
  const picked = [];
  for (const value of merged) {
    if (!picked.length || value - picked[picked.length - 1] >= minimumGap) {
      picked.push(Number(value.toFixed(3)));
    }
    if (picked.length === count) break;
  }
  return picked;
}

export function paletteFromRawRgb(buffer) {
  const buckets = new Map();
  for (let offset = 0; offset + 2 < buffer.length; offset += 3) {
    const red = buffer[offset];
    const green = buffer[offset + 1];
    const blue = buffer[offset + 2];
    const key = [red, green, blue].map((channel) => Math.round(channel / 32) * 32).join(",");
    const entry = buckets.get(key) || { rgb: key.split(",").map(Number), weight: 0, chroma: 0 };
    entry.weight += 1;
    const [highest, lowest] = [Math.max(red, green, blue), Math.min(red, green, blue)];
    entry.chroma = highest === 0 ? 0 : (highest - lowest) / highest;
    buckets.set(key, entry);
  }
  const entries = [...buckets.values()].sort((left, right) => right.weight - left.weight);
  if (!entries.length) throw new Error("Aucune couleur exploitable n’a été lue dans l’image.");
  const background = entries[0].rgb;
  const accents = entries
    .filter((entry) => entry.chroma > 0.35)
    .sort((left, right) => right.chroma * right.weight - left.chroma * left.weight)
    .slice(0, 3)
    .map((entry) => entry.rgb);
  return { background, accents };
}

export function toHexColor([red, green, blue]) {
  return "#" + [red, green, blue].map((channel) => Math.max(0, Math.min(255, Math.round(channel))).toString(16).padStart(2, "0")).join("");
}

export function readableTextColor(hexColor) {
  const digits = String(hexColor).replace("#", "");
  const [red, green, blue] = [0, 2, 4].map((index) => Number.parseInt(digits.slice(index, index + 2), 16));
  return 0.299 * red + 0.587 * green + 0.114 * blue > 150 ? "#0a0c10" : "#f7fbff";
}

export function buildBlueprint({ source, localPath, outDir, frames, tools, probe, sceneTimes, palette, windowSeconds }) {
  const ratio = aspectRatioFor(probe.width, probe.height);
  const slug = path.basename(localPath, path.extname(localPath))
    .toLowerCase()
    .replace(/[^a-z0-9-]+/gu, "-")
    .replace(/^-+|-+$/gu, "")
    .slice(0, 40) || "reference";
  return {
    $schema: "./motion-style-blueprint.v1.schema.json",
    id: "motion-style-" + slug,
    source: { kind: /^https?:/iu.test(source) ? "url" : "local-file", reference: source, analysedPath: localPath },
    canvas: { width: probe.width, height: probe.height, aspectRatio: ratio, fps: probe.fps },
    duration: { sourceSeconds: Number(probe.durationSeconds.toFixed(3)), analysedSeconds: windowSeconds },
    beats: { sceneThreshold: tools.sceneThreshold, timestampsSeconds: sceneTimes, shotCount: sceneTimes.length + 1 },
    palette: {
      background: toHexColor(palette.background),
      surface: toHexColor(palette.background.map((channel) => Math.min(255, channel + 18))),
      accents: palette.accents.map(toHexColor),
      text: readableTextColor(toHexColor(palette.background)),
    },
    keyFrames: frames.map((frame) => ({ timestampSeconds: frame.at, path: path.relative(outDir, frame.path).replaceAll("\\", "/") })),
    motionHints: {
      averageShotSeconds: sceneTimes.length > 1
        ? Number((windowSeconds / sceneTimes.length).toFixed(2))
        : windowSeconds,
      suggestedRecipes: sceneTimes.length > 6
        ? ["terminal_window", "typewriter_code", "node_step_card"]
        : sceneTimes.length > 2
          ? ["angled_neon_badge", "odometer_counter", "tilt_3d_card"]
          : ["paper_grain_backdrop", "bezier_agent_tree", "chronology_axis_bar"],
    },
  };
}

export function buildTemplateDraft(blueprint) {
  const [accent, secondary] = [blueprint.palette.accents[0] || "#48d597", blueprint.palette.accents[1] || "#ffd166"];
  const defaultSeconds = Math.min(30, Math.max(5, Math.round(blueprint.duration.analysedSeconds) || 15));
  const backdropEnd = defaultSeconds * 1_000_000;
  const titleEnd = Math.round(defaultSeconds * 0.55) * 1_000_000;
  return {
    $schema: "../native/track-content-desktop/resources/editing-studio/template-manifest.v1.schema.json",
    id: blueprint.id + "-draft",
    version: 1,
    category: "motion",
    name: `Style repéré · ${blueprint.canvas.aspectRatio}`,
    description: `Gabarit issu de l’analyse de ${blueprint.source.reference} : ${blueprint.beats.shotCount} plans, palette ${blueprint.palette.background}/${accent}.`,
    durationSecondsDefault: defaultSeconds,
    durationSecondsRange: [5, 30],
    supportedAspectRatios: ["16:9", "9:16"],
    parameters: [
      { key: "titre", type: "text", label: "Titre d’accroche", default: "Titre à réécrire", required: false, targetClipRole: "titre", maxChars: 60 },
      { key: "indicateur", type: "text", label: "Indicateur chiffré", default: "128 000", required: false, targetClipRole: "indicateur", maxChars: 24 },
      { key: "couleurAccent", type: "color_hex", label: "Couleur d’accent repérée", default: accent, required: false },
    ],
    timelineRecipe: {
      tracks: [
        { name: "V_Fond", kind: "video" },
        { name: "V_Titre", kind: "video" },
        { name: "V_Indicateur", kind: "video" },
      ],
      clips: [
        {
          role: "fond", kind: "text", track: "V_Fond", offsetUs: 0, durationUs: backdropEnd,
          textTemplate: "", style: {
            fontSizePx: 24, colorHex: blueprint.palette.text, xPercent: 50, yPercent: 50, align: "center",
            boxStyle: { widthPercent: 100, heightPercent: 100, backgroundColorHex: blueprint.palette.background, proceduralPattern: "paper_grain_backdrop" },
          }, keyframes: [],
        },
        {
          role: "titre", kind: "text", track: "V_Titre", offsetUs: 0, durationUs: titleEnd,
          textTemplate: "{{titre}}", style: {
            fontSizePx: 96, colorHex: blueprint.palette.text, xPercent: 50, yPercent: 42, align: "center",
            boxStyle: { widthPercent: 62, heightPercent: 16, backgroundColorHex: blueprint.palette.surface, borderColorHex: accent, borderWidthPx: 2, cornerRadiusPx: 12, proceduralPattern: "angled_neon_badge" },
          }, keyframes: [],
        },
        {
          role: "indicateur", kind: "text", track: "V_Indicateur", offsetUs: titleEnd - Math.round(defaultSeconds * 0.35) * 1_000_000,
          durationUs: Math.round(defaultSeconds * 0.35) * 1_000_000, textTemplate: "{{indicateur}}",
          style: {
            fontSizePx: 120, colorHex: secondary, xPercent: 50, yPercent: 68, align: "center",
            boxStyle: { widthPercent: 40, heightPercent: 14, backgroundColorHex: blueprint.palette.surface, borderColorHex: secondary, borderWidthPx: 2, cornerRadiusPx: 8, proceduralPattern: "odometer_counter" },
          }, keyframes: [],
        },
      ],
    },
  };
}

function runProcess(executable, args, { cwd, timeout = 120_000 } = {}) {
  const result = spawnSync(executable, args, { cwd, encoding: "buffer", windowsHide: true, timeout, maxBuffer: 64 * 1024 * 1024 });
  if (result.error) throw new Error(`${executable} est introuvable : ${result.error.message}`);
  if (result.status !== 0) {
    throw new Error(`${executable} a échoué : ${(result.stderr ? result.stderr.toString("utf8") : "").slice(-800)}`);
  }
  return result;
}

async function downloadVideo(url, destination) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 180_000);
  try {
    const response = await fetch(url, {
      redirect: "follow",
      signal: controller.signal,
      headers: { "user-agent": "Track-Content-Studio/1.0 (+local reference analysis)" },
    });
    if (!response.ok || !response.body) throw new Error(`Téléchargement refusé (${response.status}) par ${url}.`);
    await new Promise((resolve, reject) => {
      const file = createWriteStream(destination);
      response.body.pipe(file).on("finish", resolve).on("error", reject);
      file.on("error", reject);
    });
  } finally {
    clearTimeout(timer);
  }
  const size = await stat(destination).catch(() => null);
  if (!size || size.size < 1024) throw new Error("La vidéo téléchargée est vide ou illisible.");
}

async function extract(options) {
  const tools = toolPaths();
  await mkdir(options.outDir, { recursive: true });
  let localPath = options.source;
  if (options.isUrl) {
    localPath = path.join(options.outDir, "source-reference.mp4");
    await downloadVideo(options.source, localPath);
  } else if (!existsSync(localPath)) {
    throw new Error(`La vidéo de référence est introuvable : ${localPath}`);
  }
  const probe = probeVideo(localPath, { ffprobe: tools.ffprobe });
  const windowSeconds = Math.min(options.maxSeconds, Math.round(probe.durationSeconds));
  const sceneLog = runProcess(tools.ffmpeg, [
    "-hide_banner", "-nostats", "-ss", "0", "-t", String(windowSeconds), "-i", localPath,
    "-vf", `select='gt(scene,${options.sceneThreshold})',showinfo`, "-an", "-f", "null", "-",
  ], { timeout: 300_000 });
  const sceneTimes = sceneTimestampsFromLog(
    (sceneLog.stdout ? sceneLog.stdout.toString("utf8") : "") + (sceneLog.stderr ? sceneLog.stderr.toString("utf8") : ""),
    windowSeconds,
    24,
  );
  const timestamps = keyFrameTimestamps(sceneTimes, windowSeconds);
  const framesDirectory = path.join(options.outDir, "frames");
  await mkdir(framesDirectory, { recursive: true });
  const frames = [];
  for (const [index, at] of timestamps.entries()) {
    const framePath = path.join(framesDirectory, `reference-${String(index + 1).padStart(2, "0")}.jpg`);
    runProcess(tools.ffmpeg, ["-hide_banner", "-loglevel", "error", "-ss", String(at), "-i", localPath, "-frames:v", "1", "-q:v", "3", "-y", framePath]);
    const raw = runProcess(tools.ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-i", framePath, "-vf", "scale=16:16", "-frames:v", "1",
      "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
    ]);
    const palette = paletteFromRawRgb(raw.stdout);
    frames.push({ at, path: framePath, palette });
  }
  if (!frames.length) throw new Error("Aucune image clé n’a pu être extraite de la vidéo de référence.");
  const averaged = {
    background: [0, 1, 2].map((channel) => Math.round(frames.reduce((sum, frame) => sum + frame.palette.background[channel], 0) / frames.length)),
    accents: [...new Map(frames.flatMap((frame) => frame.palette.accents).map((rgb) => [rgb.join(","), rgb])).values()].slice(0, 3),
  };
  const blueprint = buildBlueprint({
    source: options.source,
    localPath,
    outDir: options.outDir,
    frames,
    tools: { sceneThreshold: options.sceneThreshold },
    probe,
    sceneTimes,
    palette: averaged,
    windowSeconds,
  });
  const draft = buildTemplateDraft(blueprint);
  const columns = Math.min(3, timestamps.length);
  const rows = Math.ceil(timestamps.length / columns);
  const every = Math.max(0.5, windowSeconds / (columns * rows));
  try {
    runProcess(tools.ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-ss", "0", "-t", String(windowSeconds), "-i", localPath,
      "-vf", `fps=1/${every.toFixed(3)},scale=320:-1,tile=${columns}x${rows}`, "-frames:v", "1", "-y",
      path.join(options.outDir, "contact-sheet.jpg"),
    ], { timeout: 300_000 });
    blueprint.contactSheet = "contact-sheet.jpg";
  } catch {
    // La planche de contact reste optionnelle devant l’échec du filtre tile.
  }
  await writeFile(path.join(options.outDir, "style-blueprint.json"), JSON.stringify(blueprint, null, 2) + "\n", "utf8");
  await writeFile(path.join(options.outDir, "template-draft.v1.json"), JSON.stringify(draft, null, 2) + "\n", "utf8");
  return { blueprint, draft, outDir: options.outDir };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const options = parseArgs(process.argv.slice(2));
  const { blueprint, draft, outDir } = await withResourceLease(RESOURCES, () => extract(options), {});
  console.log(JSON.stringify({
    outDir,
    aspectRatio: blueprint.canvas.aspectRatio,
    shots: blueprint.beats.shotCount,
    palette: blueprint.palette,
    blueprintFile: path.join(outDir, "style-blueprint.json"),
    templateDraftFile: path.join(outDir, "template-draft.v1.json"),
    keyFrames: blueprint.keyFrames.map((frame) => frame.path),
    nextStep: `node tools/motion-style-extractor.mjs → affiner ${draft.id} puis editing-studio template apply`,
  }, null, 2));
}
