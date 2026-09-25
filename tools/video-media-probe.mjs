import { spawnSync } from "node:child_process";

function rationalNumber(value) {
  const [numerator, denominator] = String(value || "").split("/").map(Number);
  if (!Number.isFinite(numerator)) return 0;
  return Number.isFinite(denominator) && denominator !== 0 ? numerator / denominator : numerator;
}

export function probeVideo(filePath, { ffprobe = process.env.FFPROBE_PATH || "ffprobe" } = {}) {
  const result = spawnSync(ffprobe, [
    "-v", "error",
    "-show_entries", "format=duration:stream=codec_type,width,height,duration,avg_frame_rate,r_frame_rate",
    "-of", "json",
    filePath,
  ], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  if (result.error) throw new Error(`ffprobe est introuvable ou inutilisable : ${result.error.message}`);
  if (result.status !== 0) throw new Error(`ffprobe n’a pas pu lire ${filePath} : ${(result.stderr || "").slice(-1200)}`);
  let metadata;
  try {
    metadata = JSON.parse(result.stdout);
  } catch {
    throw new Error(`ffprobe a renvoyé des métadonnées illisibles pour ${filePath}.`);
  }
  const streams = Array.isArray(metadata.streams) ? metadata.streams : [];
  const video = streams.find((stream) => stream.codec_type === "video");
  if (!video) throw new Error(`Aucun flux vidéo dans ${filePath}.`);
  const durationSeconds = Number(video.duration || metadata.format?.duration);
  const fps = rationalNumber(video.avg_frame_rate || video.r_frame_rate);
  if (!Number.isFinite(durationSeconds) || durationSeconds <= 0 || !fps) throw new Error(`Durée ou cadence introuvable dans ${filePath}.`);
  return {
    width: Number(video.width),
    height: Number(video.height),
    fps: Number(fps.toFixed(3)),
    durationSeconds,
    hasAudio: streams.some((stream) => stream.codec_type === "audio"),
  };
}
