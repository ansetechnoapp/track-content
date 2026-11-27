#!/usr/bin/env node
/**
 * Générateur de Pêle-mêle Augmenté WebP (~60–110 Ko) indexé par SHA-256.
 * Produit une planche 4×3 ou 4×4 (1080 px de large) avec timecodes incrustés
 * pour permettre à l’agent et à l’utilisateur de juger rythme, coupes et layout
 * sans conserver de lourds MP4 sur disque ou sur CDN.
 */

import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { copyFile, mkdir, readFile, rm, stat } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { ensureTemplatesHubLayout } from "./templates-hub-paths.mjs";
import { probeVideo } from "./video-media-probe.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));

export function resolveFfmpegTools() {
  const configured = String(process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_PATH || "").trim();
  const ffmpeg = configured || "ffmpeg";
  const sibling = ffmpeg.endsWith("ffmpeg.exe")
    ? path.join(path.dirname(ffmpeg), "ffprobe.exe")
    : ffmpeg.endsWith("ffmpeg") && path.isAbsolute(ffmpeg)
      ? path.join(path.dirname(ffmpeg), "ffprobe")
      : "";
  return {
    ffmpeg,
    ffprobe: String(process.env.FFPROBE_PATH || sibling || "ffprobe").trim() || "ffprobe",
  };
}

function runProcess(executable, args, timeout = 120_000) {
  const res = spawnSync(executable, args, {
    cwd: ROOT,
    encoding: "buffer",
    windowsHide: true,
    timeout,
    maxBuffer: 64 * 1024 * 1024,
  });
  if (res.error) throw new Error(`${executable} introuvable : ${res.error.message}`);
  if (res.status !== 0) {
    const err = res.stderr ? res.stderr.toString("utf8") : "";
    throw new Error(`${executable} a échoué (${res.status}) : ${err.slice(-700)}`);
  }
  return res;
}

export function sha256Hex(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

export function boardShardPath(boardsDir, sha256) {
  const lower = String(sha256).toLowerCase();
  if (!/^[0-9a-f]{64}$/u.test(lower)) {
    throw new Error("Empreinte SHA-256 invalide pour le pêle-mêle.");
  }
  return path.join(boardsDir, lower.slice(0, 2), lower.slice(2, 4), `${lower}.webp`);
}

/**
 * Sélectionne N instants représentatifs répartis sur les coupes détectées et la durée totale.
 */
export function selectBoardTimestamps(durationSeconds, sceneTimes = [], targetCount = 12) {
  const count = Math.max(4, Math.min(16, targetCount));
  const picked = [];
  const minGap = Math.max(0.15, durationSeconds / (count * 2.2));
  const candidates = [
    0.15,
    ...sceneTimes.map((t) => Math.min(Math.max(0.1, t + 0.12), Math.max(0.2, durationSeconds - 0.2))),
  ];
  for (let i = 0; i < count; i += 1) {
    candidates.push(((i + 0.5) * durationSeconds) / count);
  }
  candidates.sort((a, b) => a - b);
  for (const t of candidates) {
    if (t < 0 || t >= durationSeconds) continue;
    if (!picked.length || t - picked[picked.length - 1] >= minGap) {
      picked.push(Number(t.toFixed(3)));
    }
    if (picked.length === count) break;
  }
  while (picked.length < count) {
    const next = Number((((picked.length + 0.5) * durationSeconds) / count).toFixed(3));
    picked.push(Math.min(Math.max(0.05, next), Math.max(0.1, durationSeconds - 0.05)));
  }
  return picked.slice(0, count);
}

/**
 * Génère un Pêle-mêle Augmenté WebP (4 colonnes × 3 ou 4 rangées, 1080px de large)
 * et le range dans `<templates-hub>/boards/<aa>/<bb>/<sha256>.webp`.
 */
export async function generateAugmentedBoard(videoPath, {
  columns = 4,
  rows = 3,
  tileWidth = 270,
  webpQuality = 58,
  sceneTimes = [],
  tempDir = null,
  hubOptions = {},
} = {}) {
  if (!existsSync(videoPath)) {
    throw new Error(`Vidéo introuvable pour générer le pêle-mêle : ${videoPath}`);
  }
  const { ffmpeg, ffprobe } = resolveFfmpegTools();
  const probe = probeVideo(videoPath, { ffprobe });
  const totalSlots = columns * rows;
  const timestamps = selectBoardTimestamps(probe.durationSeconds, sceneTimes, totalSlots);

  const layout = await ensureTemplatesHubLayout(hubOptions);
  const workDir = tempDir || path.join(layout.boardsDir, `.tmp-${Date.now()}-${Math.random().toString(16).slice(2, 8)}`);
  await mkdir(workDir, { recursive: true });

  try {
    const tilePaths = [];
    const tileHeight = Math.max(120, Math.round(tileWidth * (probe.height / Math.max(1, probe.width))));
    const evenTileHeight = tileHeight % 2 === 0 ? tileHeight : tileHeight + 1;

    for (const [index, ts] of timestamps.entries()) {
      const tilePath = path.join(workDir, `tile-${String(index).padStart(2, "0")}.png`);
      const label = `${ts.toFixed(1)}s`.replace(":", "\\:");
      const vfWithOverlay = [
        `scale=${tileWidth}:${evenTileHeight}:force_original_aspect_ratio=decrease`,
        `pad=${tileWidth}:${evenTileHeight}:(ow-iw)/2:(oh-ih)/2:color=#0a0c10`,
        `drawbox=x=4:y=4:w=64:h=20:color=#0a0c10@0.8:t=fill`,
        `drawtext=text='${label}':x=10:y=8:fontsize=12:fontcolor=#c6ff33`,
      ].join(",");
      const vfFallback = [
        `scale=${tileWidth}:${evenTileHeight}:force_original_aspect_ratio=decrease`,
        `pad=${tileWidth}:${evenTileHeight}:(ow-iw)/2:(oh-ih)/2:color=#0a0c10`,
      ].join(",");

      try {
        runProcess(ffmpeg, [
          "-hide_banner", "-loglevel", "error", "-ss", String(ts), "-i", videoPath,
          "-frames:v", "1", "-vf", vfWithOverlay, "-y", tilePath,
        ]);
      } catch {
        runProcess(ffmpeg, [
          "-hide_banner", "-loglevel", "error", "-ss", String(ts), "-i", videoPath,
          "-frames:v", "1", "-vf", vfFallback, "-y", tilePath,
        ]);
      }
      tilePaths.push(tilePath);
    }

    const outTmp = path.join(workDir, "board.webp");
    const listArgs = [];
    for (const tp of tilePaths) listArgs.push("-i", tp);
    const filterInputs = tilePaths.map((_, idx) => `[${idx}:v]`).join("");
    const filterComplex = `${filterInputs}xstack=inputs=${tilePaths.length}:layout=${buildXstackLayout(columns, rows, tileWidth, evenTileHeight)}[grid]`;

    runProcess(ffmpeg, [
      "-hide_banner", "-loglevel", "error",
      ...listArgs,
      "-filter_complex", filterComplex,
      "-map", "[grid]",
      "-c:v", "libwebp",
      "-quality", String(webpQuality),
      "-compression_level", "6",
      "-preset", "picture",
      "-y", outTmp,
    ]);

    const bytes = await readFile(outTmp);
    const sha256 = sha256Hex(bytes);
    const finalPath = boardShardPath(layout.boardsDir, sha256);
    await mkdir(path.dirname(finalPath), { recursive: true });
    await copyFile(outTmp, finalPath);
    const info = await stat(finalPath);
    return {
      sha256,
      path: finalPath,
      bytes: info.size,
      width: columns * tileWidth,
      height: rows * evenTileHeight,
      columns,
      rows,
      timestamps,
    };
  } finally {
    await rm(workDir, { recursive: true, force: true }).catch(() => {});
  }
}

function buildXstackLayout(columns, rows, cellW, cellH) {
  const coords = [];
  for (let r = 0; r < rows; r += 1) {
    for (let c = 0; c < columns; c += 1) {
      coords.push(`${c * cellW}_${r * cellH}`);
    }
  }
  return coords.join("|");
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  const videoArg = process.argv[2];
  if (!videoArg) {
    console.error("Utilisation : node tools/template-board-generator.mjs <chemin-video.mp4> [--rows 3|4]");
    process.exit(1);
  }
  const rowsFlagIdx = process.argv.indexOf("--rows");
  const rows = rowsFlagIdx > -1 ? Math.max(2, Math.min(4, Number(process.argv[rowsFlagIdx + 1]) || 3)) : 3;
  const result = await generateAugmentedBoard(path.resolve(videoArg), { rows });
  console.log(JSON.stringify(result, null, 2));
}
