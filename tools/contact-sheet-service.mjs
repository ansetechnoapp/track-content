import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { runLocalCommand } from "./local-process.mjs";

const DEFAULT_CAPTURES_PER_SHEET = 6;
const ALLOWED_CAPTURES_PER_SHEET = new Set([4, 6, 9]);
const MAX_TOTAL_CAPTURES = 200;
const MAX_INTERVAL_SECONDS = 300;
const MAX_SCENE_GAP_SECONDS = 0.5;
const COMMAND_TIMEOUT_MS = Number.parseInt(process.env.TRACK_VIDEO_TIMEOUT_MS || String(10 * 60 * 1000), 10);

function canRun(command) {
  const result = spawnSync(command, ["-version"], { stdio: "ignore", windowsHide: true });
  return !result.error && result.status === 0;
}

function resolveFfmpegCommand() {
  if (ffmpegStatic && canRun(ffmpegStatic)) return ffmpegStatic;
  if (canRun("ffmpeg")) return "ffmpeg";
  throw new Error("FFmpeg est introuvable. Consultez docs/OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation gratuite et locale.");
}

async function runCommand(command, args) {
  return runLocalCommand(command, args, {
    timeoutMs: COMMAND_TIMEOUT_MS,
    maxStdoutBytes: 100_000,
    maxStderrBytes: 20_000,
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

function limitTimestamps(timestamps) {
  if (timestamps.length <= MAX_TOTAL_CAPTURES) return { timestamps, capped: false };
  const lastIndex = timestamps.length - 1;
  const selected = [];
  for (let index = 0; index < MAX_TOTAL_CAPTURES; index += 1) {
    const sourceIndex = Math.round(index * lastIndex / (MAX_TOTAL_CAPTURES - 1));
    const timestamp = timestamps[sourceIndex];
    if (selected.at(-1) !== timestamp) selected.push(timestamp);
  }
  return { timestamps: selected, capped: true };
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

function buildSheetGeometry(width, height, capturesPerSheet) {
  const portrait = height > width * 1.1;
  const columns = capturesPerSheet === 4 ? 2 : 3;
  const rows = Math.ceil(capturesPerSheet / columns);
  const cellWidth = 560;
  const imageHeight = Math.max(180, Math.round(cellWidth * height / width));
  const labelHeight = 48;
  return { portrait, columns, rows, cellWidth, imageHeight, cellHeight: imageHeight + labelHeight, labelHeight };
}

function resolveFontFile() {
  const candidates = process.platform === "win32"
    ? [path.join(process.env.WINDIR || "C:\\Windows", "Fonts", "arial.ttf")]
    : ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf"];
  return candidates.find((candidate) => existsSync(candidate)) || null;
}

function escapeDrawtextText(value) {
  return String(value).replaceAll("\\", "\\\\").replaceAll(":", "\\:").replaceAll("'", "\\'").replaceAll("%", "\\%");
}

function escapeFilterPath(value) {
  return String(value).replaceAll("\\", "/").replaceAll(":", "\\:").replaceAll("'", "\\'");
}

function thumbnailFilter(geometry, label) {
  const fontFile = resolveFontFile();
  const drawtext = `drawtext=${[
    `text='${escapeDrawtextText(label)}'`,
    fontFile ? `fontfile='${escapeFilterPath(fontFile)}'` : null,
    "fontcolor=#13151f",
    "fontsize=20",
    "x=18",
    `y=${geometry.imageHeight + 13}`,
  ].filter(Boolean).join(":")}`;
  return `scale=${geometry.cellWidth}:${geometry.imageHeight}:force_original_aspect_ratio=decrease:flags=lanczos,pad=${geometry.cellWidth}:${geometry.cellHeight}:(ow-iw)/2:(oh-ih)/2:color=#f7f5f0,${drawtext},setsar=1`;
}

async function extractFrame(command, inputPath, outputPath, timestamp, geometry, label) {
  await runFfmpeg(command, [
    "-hide_banner", "-loglevel", "error", "-y", "-ss", timestamp.toFixed(3), "-i", inputPath,
    "-frames:v", "1", "-vf", thumbnailFilter(geometry, label), "-pix_fmt", "yuvj420p", "-q:v", "2", outputPath,
  ]);
}

async function createSheet(command, frameDirectory, outputPath, geometry) {
  await runFfmpeg(command, [
    "-hide_banner", "-loglevel", "error", "-y", "-framerate", "1",
    "-i", path.join(frameDirectory, "frame-%03d.jpg"), "-frames:v", "1",
    "-vf", `tile=${geometry.columns}x${geometry.rows}:padding=10:margin=10:color=#f7f5f0`, "-pix_fmt", "yuvj420p", "-q:v", "2", outputPath,
  ]);
}

function normalizeCapturesPerSheet(value) {
  const parsed = Number(value);
  return ALLOWED_CAPTURES_PER_SHEET.has(parsed) ? parsed : DEFAULT_CAPTURES_PER_SHEET;
}

function cleanSourceName(value) {
  return String(value || "rush vidéo").replace(/[\r\n]+/gu, " ").trim().slice(0, 160) || "rush vidéo";
}

function buildAiTimelineText({ sourceName, metadata, normalizedMode, intervalSeconds, capturesPerSheet, sheets }) {
  const lines = [
    `RUSH : ${cleanSourceName(sourceName)}`,
    `DURÉE : ${formatTimecode(metadata.duration)}`,
    `SOURCE : ${metadata.width} × ${metadata.height} · ${metadata.width >= metadata.height ? "paysage" : "portrait"}`,
    `SÉLECTION : ${normalizedMode === "interval" ? `une capture toutes les ${Number(intervalSeconds)} secondes` : "changements de scène détectés"}`,
    `PLANCHES : ${sheets.length} · ${capturesPerSheet} captures maximum par planche · ${Math.max(1, Math.ceil(sheets.length / 9))} lot(s) de 9 planches maximum`,
    "",
    "Consigne de lecture : lire les planches dans l’ordre, puis les captures de gauche à droite et de haut en bas selon leur identifiant.",
    "Les captures montrent des instants ; ne pas inventer un mouvement qui n’est pas confirmé par plusieurs images.",
    "",
  ];
  for (const sheet of sheets) {
    lines.push(`PLANCHE ${String(sheet.index).padStart(2, "0")} / ${String(sheets.length).padStart(2, "0")}`);
    for (const capture of sheet.captures) {
      lines.push(`${capture.id} | ${capture.timecode} | ${capture.selectionReason}`);
    }
    lines.push("");
  }
  return lines.join("\n");
}

export function buildAiPrompt({ sourceName, sheets, timelineText }) {
  return [
    "Tu es le directeur éditorial d’une vidéo courte, pas un outil de description d’images.",
    `Rush à transformer : ${cleanSourceName(sourceName)}.`,
    `Il y a ${sheets.length} planche(s) de captures chronologiques, à envoyer en ${Math.max(1, Math.ceil(sheets.length / 9))} lot(s) de 9 planches maximum.`,
    "Ta mission est de trouver l’expérience que la vidéo doit faire vivre au spectateur : curiosité, plaisir, émotion, surprise ou envie de rester jusqu’à la fin.",
    "La timeline technique sert uniquement à te repérer. Regroupe les images en grands temps forts au lieu de décrire chaque capture ou chaque objet.",
    "Ne fais pas d’inventaire des pièces, meubles, matériaux, plantes ou détails visibles. Ne parle pas de confiance, d’observation visuelle ou d’action probable dans la réponse finale.",
    "N’invente aucun fait qui n’est pas confirmé par les images. Si un détail est incertain, écarte-le plutôt que de le transformer en affirmation.",
    "Par défaut, recommande une vidéo portée par les images, la musique et les sons d’ambiance, sans voix off. Une voix off n’est pertinente que si elle ajoute une idée ou une émotion impossible à transmettre par le montage seul.",
    "Ne rédige pas une description de la vidéo. Prépare un brief éditorial court, concret et directement exploitable dans CapCut.",
    "",
    "FORMAT DE RÉPONSE OBLIGATOIRE :",
    "1. PROMESSE : une phrase qui résume ce que le spectateur va ressentir ou découvrir.",
    "2. ACCROCHE : une idée très courte pour les 1 à 2 premières secondes, en texte à l’écran ou en image.",
    "3. EXPÉRIENCE : 4 à 6 temps forts maximum, avec des timecodes approximatifs et l’intention de montage (attirer, installer, surprendre, faire respirer, conclure), sans décrire chaque détail.",
    "4. RYTHME ET SON : tempo, musique, silences et sons d’ambiance qui servent l’expérience.",
    "5. TEXTE À L’ÉCRAN : uniquement si nécessaire, 3 incrustations courtes maximum.",
    "6. VOIX OFF : écrire exactement « Aucune voix off recommandée » si elle n’apporte rien ; sinon proposer 3 à 5 phrases courtes, naturelles et évocatrices, jamais descriptives.",
    "7. VERDICT : expliquer en une phrase pourquoi cette version donne envie de regarder la vidéo.",
    "",
    "TIMELINE TECHNIQUE :",
    timelineText,
  ].join("\n");
}

export async function createContactSheets({ input, inputPath: providedInputPath = null, mode = "interval", intervalSeconds = 2, capturesPerSheet = DEFAULT_CAPTURES_PER_SHEET, sourceName = "rush vidéo" }) {
  const command = resolveFfmpegCommand();
  let tempDirectory = null;
  try {
    tempDirectory = await mkdtemp(path.join(os.tmpdir(), "track-content-contact-sheet-"));
    const inputPath = providedInputPath || path.join(tempDirectory, "source-video");
    if (!providedInputPath) {
      if (!input || typeof input.length !== "number") throw new Error("La vidéo source est vide.");
      await writeFile(inputPath, input);
    }
    const metadata = await readVideoMetadata(command, inputPath);
    const normalizedCapturesPerSheet = normalizeCapturesPerSheet(capturesPerSheet);
    const geometry = buildSheetGeometry(metadata.width, metadata.height, normalizedCapturesPerSheet);
    const normalizedMode = mode === "scene" ? "scene" : "interval";
    const rawTimestamps = normalizedMode === "scene"
      ? await detectSceneTimestamps(command, inputPath, metadata.duration)
      : buildIntervalTimestamps(metadata.duration, intervalSeconds);
    const { timestamps, capped } = limitTimestamps(rawTimestamps);
    const sheets = [];

    for (let start = 0; start < timestamps.length; start += normalizedCapturesPerSheet) {
      const group = timestamps.slice(start, start + normalizedCapturesPerSheet);
      const sheetNumber = Math.floor(start / normalizedCapturesPerSheet) + 1;
      const frameDirectory = path.join(tempDirectory, `sheet-${sheetNumber}`);
      await mkdir(frameDirectory);
      const captures = group.map((timestamp, index) => ({
        id: `F${String(start + index + 1).padStart(3, "0")}`,
        index: start + index + 1,
        timestamp,
        timecode: formatTimecode(timestamp),
        selectionReason: normalizedMode === "scene" ? "changement de scène ou extrémité du rush" : index === 0 && start === 0 ? "début du rush" : index === group.length - 1 && start + group.length === timestamps.length ? "fin du rush" : "repère chronologique",
      }));
      for (let index = 0; index < captures.length; index += 1) {
        const capture = captures[index];
        await extractFrame(command, inputPath, path.join(frameDirectory, `frame-${String(index).padStart(3, "0")}.jpg`), capture.timestamp, geometry, `${capture.id} · ${capture.timecode}`);
      }
      const outputPath = path.join(tempDirectory, `captures-${sheetNumber}.jpg`);
      await createSheet(command, frameDirectory, outputPath, geometry);
      const image = await readFile(outputPath);
      sheets.push({
        index: sheetNumber,
        filename: `captures-${sheetNumber}.jpg`,
        captureCount: group.length,
        captures,
        dataUrl: `data:image/jpeg;base64,${image.toString("base64")}`,
      });
    }

    const timelineText = buildAiTimelineText({ sourceName, metadata, normalizedMode, intervalSeconds, capturesPerSheet: normalizedCapturesPerSheet, sheets });
    const aiBatchCount = Math.max(1, Math.ceil(sheets.length / 9));
    return {
      format: "track-content-contact-sheets",
      mode: normalizedMode,
      intervalSeconds: normalizedMode === "interval" ? Number(intervalSeconds) : null,
      durationSeconds: metadata.duration,
      source: { width: metadata.width, height: metadata.height, orientation: geometry.portrait ? "portrait" : "landscape" },
      capturesPerSheet: normalizedCapturesPerSheet,
      captureCount: timestamps.length,
      captureLimitApplied: capped,
      sheetCount: sheets.length,
      sheets,
      aiBatchLimit: 9,
      aiBatchCount,
      timelineText,
      aiPrompt: buildAiPrompt({ sourceName, sheets, timelineText }),
    };
  } finally {
    if (tempDirectory) await rm(tempDirectory, { recursive: true, force: true }).catch(() => undefined);
  }
}
