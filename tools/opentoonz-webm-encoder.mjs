import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { copyFile, link, lstat, mkdir, realpath, rm } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";

const MAX_PROBE_OUTPUT = 2 * 1024 * 1024;

function fail(message) {
  throw new Error(message);
}

async function sha256File(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hash.update(chunk);
  return hash.digest("hex");
}

function executableNames(baseName) {
  return process.platform === "win32" ? [baseName + ".exe"] : [baseName];
}

function pathCandidates(baseName, configured, siblingDirectory = "") {
  const names = executableNames(baseName);
  const candidates = [configured, ...names.map((name) => siblingDirectory ? path.join(siblingDirectory, name) : "")];
  for (const directory of (process.env.PATH || "").split(path.delimiter).filter(Boolean)) {
    candidates.push(...names.map((name) => path.join(directory, name)));
  }
  return [...new Set(candidates.filter(Boolean))];
}

async function resolveExecutable(baseName, candidates, versionArgs) {
  for (const candidate of candidates) {
    let canonical;
    let info;
    try {
      info = await lstat(candidate);
      if (info.isSymbolicLink() || !info.isFile() || info.size < 1024) continue;
      canonical = await realpath(candidate);
    } catch {
      continue;
    }
    const version = spawnSync(canonical, versionArgs, {
      encoding: "utf8",
      windowsHide: true,
      timeout: 20_000,
      maxBuffer: 1024 * 1024,
    });
    if (version.error || version.status !== 0) continue;
    const output = String(version.stdout || version.stderr || "").trim();
    return {
      executable: canonical,
      sizeBytes: info.size,
      sha256: await sha256File(canonical),
      version: output.split(/\r?\n/, 1)[0],
    };
  }
  fail(baseName + " est introuvable ou ne peut pas être exécuté.");
}

export async function resolveOpenToonzWebmRuntime() {
  const ffmpeg = await resolveExecutable("ffmpeg", pathCandidates(
    "ffmpeg",
    process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH
      || process.env.FFMPEG_PATH
      || process.env.FFMPEG_BIN,
  ), ["-version"]);
  const ffprobe = await resolveExecutable("ffprobe", pathCandidates(
    "ffprobe",
    process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || process.env.FFPROBE_PATH,
    path.dirname(ffmpeg.executable),
  ), ["-version"]);

  const encoders = spawnSync(ffmpeg.executable, ["-hide_banner", "-encoders"], {
    encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 4 * 1024 * 1024,
  });
  if (encoders.error || encoders.status !== 0) {
    fail("Impossible de vérifier les encodeurs FFmpeg : " + (encoders.error?.message || String(encoders.stderr || "").slice(0, 400)));
  }
  const encoderList = String(encoders.stdout || "") + "\n" + String(encoders.stderr || "");
  if (!/\blibvpx-vp9\b/.test(encoderList)) {
    fail("FFmpeg ne fournit pas l’encodeur libvpx-vp9 requis pour le rendu WebM.");
  }

  const encoderHelp = spawnSync(ffmpeg.executable, ["-hide_banner", "-h", "encoder=libvpx-vp9"], {
    encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 1024 * 1024,
  });
  const encoderDetails = String(encoderHelp.stdout || "") + "\n" + String(encoderHelp.stderr || "");
  if (encoderHelp.error || encoderHelp.status !== 0 || !/Supported pixel formats:[^\r\n]*\byuva420p\b/i.test(encoderDetails)) {
    fail("L’encodeur VP9 disponible ne prend pas en charge le pixel format yuva420p requis par l’alpha.");
  }

  const filters = spawnSync(ffmpeg.executable, ["-hide_banner", "-filters"], {
    encoding: "utf8", windowsHide: true, timeout: 20_000, maxBuffer: 4 * 1024 * 1024,
  });
  if (filters.error || filters.status !== 0 || !/\balphaextract\b/.test(String(filters.stdout || "") + String(filters.stderr || ""))) {
    fail("FFmpeg ne fournit pas le filtre alphaextract requis pour vérifier le rendu transparent.");
  }

  return { ffmpeg, ffprobe, encoder: "libvpx-vp9", pixelFormat: "yuva420p" };
}

function greatestCommonDivisor(left, right) {
  let a = left;
  let b = right;
  while (b !== 0) [a, b] = [b, a % b];
  return a;
}

function frameRateRational(frameRate) {
  if (!Number.isFinite(frameRate) || frameRate < 1 || frameRate > 60) {
    fail("La cadence WebM doit être comprise entre 1 et 60 images par seconde pour rester compatible avec le Studio.");
  }
  const scale = 1_000_000;
  const numerator = Math.round(frameRate * scale);
  const divisor = greatestCommonDivisor(numerator, scale);
  return `${numerator / divisor}/${scale / divisor}`;
}

export async function stageFrameSequence(runDirectory, framePaths) {
  const canonicalRunDirectory = await realpath(runDirectory);
  const sequenceDirectory = path.join(canonicalRunDirectory, "webm-input");
  await mkdir(sequenceDirectory, { recursive: false });
  try {
    for (const [index, source] of framePaths.entries()) {
      const target = path.join(sequenceDirectory, `frame-${String(index).padStart(6, "0")}.png`);
      try {
        await link(source, target);
      } catch {
        await copyFile(source, target);
      }
    }
    const canonicalSequenceDirectory = await realpath(sequenceDirectory);
    const relative = path.relative(canonicalRunDirectory, canonicalSequenceDirectory);
    if (!relative || relative === "." || relative.startsWith("..") || path.isAbsolute(relative)) {
      fail("Le dossier temporaire des images WebM sort du dossier de rendu.");
    }
    return {
      directory: canonicalSequenceDirectory,
      pattern: path.join(canonicalSequenceDirectory, "frame-%06d.png"),
    };
  } catch (error) {
    await cleanFrameSequence(canonicalRunDirectory, sequenceDirectory).catch(() => undefined);
    throw error;
  }
}

export async function cleanFrameSequence(runDirectory, sequenceDirectory) {
  const canonicalRunDirectory = await realpath(runDirectory);
  let sequenceInfo;
  try {
    sequenceInfo = await lstat(sequenceDirectory);
  } catch (error) {
    if (error?.code === "ENOENT") return;
    throw error;
  }
  if (sequenceInfo.isSymbolicLink() || !sequenceInfo.isDirectory()) {
    fail("Le dossier temporaire d’images WebM a changé; il n’a pas été supprimé.");
  }
  const canonicalSequenceDirectory = await realpath(sequenceDirectory);
  const relative = path.relative(canonicalRunDirectory, canonicalSequenceDirectory);
  if (!relative || relative === "." || relative.startsWith("..") || path.isAbsolute(relative)) {
    fail("Le dossier temporaire d’images WebM sort du dossier de rendu; il n’a pas été supprimé.");
  }
  await rm(canonicalSequenceDirectory, { recursive: true, force: false });
}

export function webmEncodeArgs({ inputPattern, outputPath, frameCount, frameRate }) {
  const rate = frameRateRational(frameRate);
  return [
    "-hide_banner", "-nostdin", "-n",
    "-framerate", rate,
    "-start_number", "0",
    "-i", inputPattern,
    "-map", "0:v:0",
    "-frames:v", String(frameCount),
    "-an", "-sn", "-dn",
    "-c:v", "libvpx-vp9",
    "-threads:v", "2",
    "-pix_fmt", "yuva420p",
    "-lossless", "1",
    "-auto-alt-ref", "0",
    "-deadline", "good",
    "-cpu-used", "3",
    "-row-mt", "1",
    "-metadata:s:v:0", "alpha_mode=1",
    "-r", rate,
    "-fps_mode", "cfr",
    "-f", "webm",
    outputPath,
  ];
}

function parseFrameRate(value) {
  const [numeratorText, denominatorText] = String(value || "").split("/");
  const numerator = Number(numeratorText);
  const denominator = Number(denominatorText);
  if (!Number.isFinite(numerator) || !Number.isFinite(denominator) || numerator <= 0 || denominator <= 0) return null;
  return numerator / denominator;
}

function hasAlphaTag(tags) {
  if (!tags || typeof tags !== "object") return false;
  return Object.entries(tags).some(([key, value]) => key.toLowerCase() === "alpha_mode" && String(value) === "1");
}

export async function validateOpenToonzWebm(runtime, outputPath, expected) {
  const info = await lstat(outputPath);
  if (info.isSymbolicLink() || !info.isFile() || info.size < 1) fail("Le WebM produit est absent, vide ou détourné.");
  const probe = spawnSync(runtime.ffprobe.executable, [
    "-v", "error", "-count_frames", "-select_streams", "v:0",
    "-show_entries", "stream=codec_name,width,height,avg_frame_rate,pix_fmt,nb_read_frames:stream_tags=alpha_mode:format=format_name,duration",
    "-of", "json", outputPath,
  ], { encoding: "utf8", windowsHide: true, timeout: 120_000, maxBuffer: MAX_PROBE_OUTPUT });
  if (probe.error || probe.status !== 0) {
    fail("FFprobe ne peut pas relire le WebM produit : " + (probe.error?.message || String(probe.stderr || "").slice(0, 500)));
  }
  let data;
  try { data = JSON.parse(String(probe.stdout || "")); } catch { fail("FFprobe a renvoyé un rapport JSON invalide pour le WebM."); }
  const stream = Array.isArray(data.streams) ? data.streams[0] : null;
  if (!stream || stream.codec_name !== "vp9") fail("Le WebM produit ne contient pas une piste vidéo VP9.");
  const formatNames = String(data.format?.format_name || "").split(",");
  if (!formatNames.includes("webm")) fail("Le rendu produit n’utilise pas le conteneur WebM.");
  if (Number(stream.width) !== expected.width || Number(stream.height) !== expected.height) {
    fail(`Définition WebM inattendue : ${stream.width}×${stream.height}; attendu ${expected.width}×${expected.height}.`);
  }
  const actualRate = parseFrameRate(stream.avg_frame_rate);
  if (actualRate === null || Math.abs(actualRate - expected.frameRate) > 0.00001) {
    fail(`Cadence WebM inattendue : ${stream.avg_frame_rate || "absente"}; attendu ${expected.frameRate} i/s.`);
  }
  if (Number(stream.nb_read_frames) !== expected.frameCount) {
    fail(`Nombre d’images WebM inattendu : ${stream.nb_read_frames || "absent"}; attendu ${expected.frameCount}.`);
  }
  if (!hasAlphaTag(stream.tags)) fail("Le WebM VP9 ne déclare pas son canal alpha.");

  const alphaDecode = spawnSync(runtime.ffmpeg.executable, [
    "-hide_banner", "-nostdin", "-v", "error", "-i", outputPath,
    "-map", "0:v:0", "-frames:v", "1", "-vf", "alphaextract", "-f", "null", "-",
  ], { encoding: "utf8", windowsHide: true, timeout: 30_000, maxBuffer: 1024 * 1024 });
  if (alphaDecode.error || alphaDecode.status !== 0) {
    fail("FFmpeg n’a pas pu décoder le canal alpha du WebM : " + (alphaDecode.error?.message || String(alphaDecode.stderr || "").slice(0, 500)));
  }

  return {
    path: outputPath,
    sizeBytes: info.size,
    sha256: await sha256File(outputPath),
    container: "webm",
    codec: stream.codec_name,
    width: Number(stream.width),
    height: Number(stream.height),
    pixelFormat: stream.pix_fmt || null,
    frameRate: actualRate,
    frameCount: Number(stream.nb_read_frames),
    alphaMode: 1,
    alphaDecodeVerified: true,
    duration: data.format?.duration || null,
  };
}
