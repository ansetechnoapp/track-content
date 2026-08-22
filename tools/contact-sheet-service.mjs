import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";

const CAPTURES_PER_SHEET = 10;
const MAX_INTERVAL_SECONDS = 300;
const MAX_SCENE_GAP_SECONDS = 0.5;

function canRun(command) {
  const result = spawnSync(command, ["-version"], { stdio: "ignore", windowsHide: true });
  return !result.error && result.status === 0;
}

function resolveFfmpegCommand() {
  if (ffmpegStatic && canRun(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg")) return "ffmpeg";
  throw new Error("FFmpeg est introuvable. Consultez OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation gratuite et locale.");
}

function runCommand(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: ["ignore", "pipe", "pipe"], windowsHide: true });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => { stdout += chunk.toString(); });
    child.stderr.on("data", (chunk) => { stderr += chunk.toString(); });
    child.on("error", reject);
    child.on("exit", (code) => resolve({ code: code ?? -1, stdout, stderr }));
  });
}

async function runFfmpeg(command, args) {
  const result = await runCommand(command, args);
  if (result.code !== 0) {
    throw new Error(`FFmpeg a échoué (${result.code}). ${result.stderr.trim().slice(-1600)}`);
  }
}

function parseVideoMetadata(text) {
  const durationMatch = text.match(/Duration:\s*(\d+):(\d+):([\d.]+)/u);
  const videoMatch = text.match(/Video:[^\r\n]*?(\d{2,5})x(\d{2,5})(?:[,\s])/u);
  if (!durationMatch || !videoMatch) throw new Error("Impossible de lire la durée ou les dimensions de cette vidéo.");
  const duration = Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3]);
  const width = Number(videoMatch[1]);
  const height = Number(videoMatch[2]);
  if (!Number.isFinite(duration) || duration <= 0 || !width || !height) throw new Error("Les informations vidéo sont invalides.");
  return { duration, width, height };
}

async function readVideoMetadata(command, inputPath) {
  const result = await runCommand(command, ["-hide_banner", "-i", inputPath]);
  return parseVideoMetadata(`${result.stdout}\n${result.stderr}`);
}

function addTimestamp(timestamps, value, duration) {
  const clamped = Math.min(Math.max(0, value), duration);
  const previous = timestamps[timestamps.length - 1];
  if (previous === undefined || clamped - previous >= 0.05) timestamps.push(clamped);
}

export function buildIntervalTimestamps(duration, intervalSeconds) {
  const interval = Number(intervalSeconds);
  if (!Number.isFinite(interval) || interval <= 0 || interval > MAX_INTERVAL_SECONDS) {
    throw new Error(`L’intervalle doit être compris entre 0,1 et ${MAX_INTERVAL_SECONDS} secondes.`);
  }
  const timestamps = [];
  for (let timestamp = 0; timestamp < duration; timestamp += interval) addTimestamp(timestamps, timestamp, duration);
  addTimestamp(timestamps, duration, duration);
  return timestamps;
}

function parseSceneTimestamps(text, duration) {
  const timestamps = [0];
  for (const match of text.matchAll(/pts_time:([\d.]+)/gu)) {
    const timestamp = Number(match[1]);
    if (Number.isFinite(timestamp)) addTimestamp(timestamps, timestamp, duration);
  }
  addTimestamp(timestamps, duration, duration);
  return timestamps.filter((timestamp, index, values) => index === 0 || timestamp - values[index - 1] >= MAX_SCENE_GAP_SECONDS);
}

async function detectSceneTimestamps(command, inputPath, duration) {
  const result = await runCommand(command, [
    "-hide_banner", "-loglevel", "info", "-i", inputPath,
    "-vf", "select='gt(scene,0.35)',showinfo", "-an", "-f", "null", "-",
  ]);
  return parseSceneTimestamps(`${result.stdout}\n${result.stderr}`, duration);
}

function formatTimecode(seconds) {
  const totalMilliseconds = Math.max(0, Math.round(seconds * 1000));
  const hours = Math.floor(totalMilliseconds / 3_600_000);
  const minutes = Math.floor((totalMilliseconds % 3_600_000) / 60_000);
  const remainingSeconds = Math.floor((totalMilliseconds % 60_000) / 1000);
  const milliseconds = totalMilliseconds % 1000;
  return `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}:${String(remainingSeconds).padStart(2, "0")}.${String(milliseconds).padStart(3, "0")}`;
}

function buildSheetGeometry(width, height) {
  const portrait = height > width * 1.1;
  const columns = portrait ? 2 : 5;
  const rows = portrait ? 5 : 2;
  const cellWidth = portrait ? 300 : 320;
  const cellHeight = Math.max(180, Math.round(cellWidth * height / width));
  return { portrait, columns, rows, cellWidth, cellHeight };
}

function thumbnailFilter(cellWidth, cellHeight) {
  return `scale=${cellWidth}:${cellHeight}:force_original_aspect_ratio=decrease,pad=${cellWidth}:${cellHeight}:(ow-iw)/2:(oh-ih)/2:color=#f7f5f0,setsar=1`;
}

async function extractFrame(command, inputPath, outputPath, timestamp, geometry) {
  await runFfmpeg(command, [
    "-hide_banner", "-loglevel", "error", "-y", "-ss", timestamp.toFixed(3), "-i", inputPath,
    "-frames:v", "1", "-vf", thumbnailFilter(geometry.cellWidth, geometry.cellHeight), "-pix_fmt", "yuvj420p", "-q:v", "3", outputPath,
  ]);
}

async function createSheet(command, frameDirectory, outputPath, geometry) {
  await runFfmpeg(command, [
    "-hide_banner", "-loglevel", "error", "-y", "-framerate", "1",
    "-i", path.join(frameDirectory, "frame-%03d.jpg"), "-frames:v", "1",
    "-vf", `tile=${geometry.columns}x${geometry.rows}:padding=10:margin=10:color=#f7f5f0`, "-pix_fmt", "yuvj420p", "-q:v", "2", outputPath,
  ]);
}

export async function createContactSheets({ input, mode = "interval", intervalSeconds = 2 }) {
  const command = resolveFfmpegCommand();
  let tempDirectory = null;
  try {
    tempDirectory = await mkdtemp(path.join(os.tmpdir(), "track-content-contact-sheet-"));
    const inputPath = path.join(tempDirectory, "source-video");
    await writeFile(inputPath, input);
    const metadata = await readVideoMetadata(command, inputPath);
    const geometry = buildSheetGeometry(metadata.width, metadata.height);
    const normalizedMode = mode === "scene" ? "scene" : "interval";
    const timestamps = normalizedMode === "scene"
      ? await detectSceneTimestamps(command, inputPath, metadata.duration)
      : buildIntervalTimestamps(metadata.duration, intervalSeconds);
    const sheets = [];

    for (let start = 0; start < timestamps.length; start += CAPTURES_PER_SHEET) {
      const group = timestamps.slice(start, start + CAPTURES_PER_SHEET);
      const sheetNumber = Math.floor(start / CAPTURES_PER_SHEET) + 1;
      const frameDirectory = path.join(tempDirectory, `sheet-${sheetNumber}`);
      await mkdir(frameDirectory);
      for (let index = 0; index < group.length; index += 1) {
        await extractFrame(command, inputPath, path.join(frameDirectory, `frame-${String(index).padStart(3, "0")}.jpg`), group[index], geometry);
      }
      const outputPath = path.join(tempDirectory, `captures-${sheetNumber}.jpg`);
      await createSheet(command, frameDirectory, outputPath, geometry);
      const image = await readFile(outputPath);
      sheets.push({
        index: sheetNumber,
        filename: `captures-${sheetNumber}.jpg`,
        captureCount: group.length,
        captures: group.map((timestamp, index) => ({ index: start + index + 1, timestamp, timecode: formatTimecode(timestamp) })),
        dataUrl: `data:image/jpeg;base64,${image.toString("base64")}`,
      });
    }

    return {
      format: "track-content-contact-sheets",
      mode: normalizedMode,
      intervalSeconds: normalizedMode === "interval" ? Number(intervalSeconds) : null,
      durationSeconds: metadata.duration,
      source: { width: metadata.width, height: metadata.height, orientation: geometry.portrait ? "portrait" : "landscape" },
      capturesPerSheet: CAPTURES_PER_SHEET,
      captureCount: timestamps.length,
      sheetCount: sheets.length,
      sheets,
    };
  } finally {
    if (tempDirectory) await rm(tempDirectory, { recursive: true, force: true }).catch(() => undefined);
  }
}
