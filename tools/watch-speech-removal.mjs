#!/usr/bin/env node

/**
 * Watch a local inbox and create a CapCut-ready copy with confirmed human
 * speech intervals removed. The video never leaves the computer: this script
 * talks only to the local speech-removal server on 127.0.0.1.
 *
 * Defaults:
 *   media/inbox  -> media/processed
 *
 * Override with environment variables when needed:
 *   SPEECH_WATCH_INBOX, SPEECH_WATCH_OUTPUT, SPEECH_SERVER_URL,
 *   SPEECH_SENSITIVITY (prudent|normal|agressif),
 *   SPEECH_KEEP_AMBIGUOUS (true|false), SPEECH_MERGE_SHORT_GAPS (true|false),
 *   SPEECH_WATCH_ON_START (true|false), SPEECH_WATCH_OVERWRITE (true|false)
 */

import { existsSync } from "node:fs";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { watch } from "node:fs";

const ROOT = process.cwd();
const INBOX = path.resolve(process.env.SPEECH_WATCH_INBOX || path.join(ROOT, "media", "inbox"));
const OUTPUT = path.resolve(process.env.SPEECH_WATCH_OUTPUT || path.join(ROOT, "media", "processed"));
const SERVER_URL = (process.env.SPEECH_SERVER_URL || "http://127.0.0.1:8789").replace(/\/$/, "");
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const STABLE_CHECKS = 3;
const STABLE_DELAY_MS = 1200;
const WATCH_ON_START = parseBoolean(process.env.SPEECH_WATCH_ON_START, true);
const RUN_ONCE = parseBoolean(process.env.SPEECH_WATCH_ONCE, false) || process.argv.includes("--once");
const OVERWRITE = parseBoolean(process.env.SPEECH_WATCH_OVERWRITE, false);
const KEEP_AMBIGUOUS = parseBoolean(process.env.SPEECH_KEEP_AMBIGUOUS, true);
const MERGE_SHORT_GAPS = parseBoolean(process.env.SPEECH_MERGE_SHORT_GAPS, true);
const SENSITIVITY = ["prudent", "normal", "agressif"].includes(process.env.SPEECH_SENSITIVITY)
  ? process.env.SPEECH_SENSITIVITY
  : "normal";
const VIDEO_EXTENSIONS = new Set([".mp4", ".mov", ".m4v", ".avi", ".mkv", ".webm", ".mpeg", ".mpg", ".wmv", ".ts"]);
const active = new Set();

function parseBoolean(value, fallback) {
  if (value === undefined) return fallback;
  return String(value).toLowerCase() === "true";
}

function isVideo(filePath) {
  return VIDEO_EXTENSIONS.has(path.extname(filePath).toLowerCase());
}

function outputPathFor(inputPath) {
  const extension = path.extname(inputPath);
  const stem = path.basename(inputPath, extension);
  return path.join(OUTPUT, `${stem}-sans-paroles.mp4`);
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitUntilStable(filePath) {
  let previous = null;
  let stable = 0;
  for (let attempt = 0; attempt < 60; attempt += 1) {
    try {
      const current = await stat(filePath);
      if (!current.isFile()) return null;
      const signature = `${current.size}:${current.mtimeMs}`;
      if (signature === previous) stable += 1;
      else stable = 0;
      previous = signature;
      if (stable >= STABLE_CHECKS) return current;
    } catch (error) {
      if (error?.code === "ENOENT") return null;
      throw error;
    }
    await sleep(STABLE_DELAY_MS);
  }
  throw new Error(`Le fichier n’est pas resté stable assez longtemps : ${filePath}`);
}

async function serverHealth() {
  const response = await fetch(`${SERVER_URL}/health`, { signal: AbortSignal.timeout(5000) });
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload?.ready || !payload?.ffmpeg) {
    throw new Error(payload?.message || "Le moteur local whisper.cpp/FFmpeg n’est pas prêt.");
  }
  return payload;
}

async function analyze(filePath) {
  const bytes = await readFile(filePath);
  if (bytes.byteLength > MAX_INPUT_BYTES) throw new Error("La vidéo dépasse la limite locale de 250 Mo.");
  const name = path.basename(filePath);
  const form = new FormData();
  form.set("video", new File([bytes], name, { type: mimeType(filePath) }));
  form.set("sensitivity", SENSITIVITY);
  form.set("keepAmbiguous", String(KEEP_AMBIGUOUS));
  form.set("mergeShortGaps", String(MERGE_SHORT_GAPS));
  form.set("assistants", JSON.stringify({ mediaInfo: false, sceneDetection: false, subtitleSync: false, visualCheck: false, losslessCut: false }));
  const response = await fetch(`${SERVER_URL}/api/speech/analyze`, { method: "POST", body: form });
  const payload = await response.json().catch(() => null);
  if (!response.ok || !payload?.analysis) throw new Error(payload?.error || "L’analyse locale a échoué.");
  return { bytes, name, analysis: payload.analysis };
}

async function removeSpeech(filePath, analyzed) {
  const form = new FormData();
  form.set("video", new File([analyzed.bytes], analyzed.name, { type: mimeType(filePath) }));
  form.set("mode", "remove-speech");
  form.set("analysisVersion", analyzed.analysis.analysisVersion || "");
  form.set("segments", JSON.stringify(analyzed.analysis.segments || []));
  // manualReview=false enables the server’s post-export verification passes.
  // They are what prevents a stale or partial analysis from leaving speech.
  form.set("manualReview", "false");
  form.set("sensitivity", SENSITIVITY);
  form.set("keepAmbiguous", String(KEEP_AMBIGUOUS));
  form.set("mergeShortGaps", String(MERGE_SHORT_GAPS));
  const response = await fetch(`${SERVER_URL}/api/speech/remove`, { method: "POST", body: form });
  if (!response.ok) {
    const payload = await response.json().catch(() => null);
    throw new Error(payload?.error || "La création de la vidéo sans paroles a échoué.");
  }
  return Buffer.from(await response.arrayBuffer());
}

function mimeType(filePath) {
  const extension = path.extname(filePath).toLowerCase();
  return extension === ".mov" ? "video/quicktime" : extension === ".webm" ? "video/webm" : "video/mp4";
}

async function processFile(filePath) {
  const absolutePath = path.resolve(filePath);
  if (!absolutePath.startsWith(`${INBOX}${path.sep}`) || !isVideo(absolutePath)) return;
  if (active.has(absolutePath)) return;
  const destination = outputPathFor(absolutePath);
  if (!OVERWRITE && existsSync(destination)) {
    console.log(`[speech-watch] déjà traité : ${path.basename(absolutePath)}`);
    return;
  }
  active.add(absolutePath);
  try {
    const stable = await waitUntilStable(absolutePath);
    if (!stable) return;
    console.log(`[speech-watch] analyse : ${path.basename(absolutePath)}`);
    const analyzed = await analyze(absolutePath);
    const segments = analyzed.analysis.segments || [];
    console.log(`[speech-watch] ${segments.length} intervalle(s) parlé(s) confirmé(s)`);
    const output = await removeSpeech(absolutePath, analyzed);
    await writeFile(destination, output);
    console.log(`[speech-watch] prêt pour CapCut : ${destination}`);
  } catch (error) {
    console.error(`[speech-watch] échec pour ${path.basename(absolutePath)} : ${error instanceof Error ? error.message : error}`);
  } finally {
    active.delete(absolutePath);
  }
}

async function initialScan() {
  const entries = await readdir(INBOX, { withFileTypes: true });
  for (const entry of entries) {
    if (entry.isFile() && isVideo(entry.name)) await processFile(path.join(INBOX, entry.name));
  }
}

async function main() {
  await mkdir(INBOX, { recursive: true });
  await mkdir(OUTPUT, { recursive: true });
  const health = await serverHealth();
  console.log(`[speech-watch] moteur prêt · ${health.vadReady ? "Silero VAD actif" : "Silero VAD absent"}`);
  console.log(`[speech-watch] surveillance : ${INBOX}`);
  console.log(`[speech-watch] sortie CapCut : ${OUTPUT}`);
  if (WATCH_ON_START) await initialScan();
  if (RUN_ONCE) return;
  watch(INBOX, { persistent: true }, (_event, filename) => {
    if (filename) void processFile(path.join(INBOX, filename));
  });
  console.log("[speech-watch] en attente de nouvelles vidéos (Ctrl+C pour arrêter)…");
}

main().catch((error) => {
  console.error(`[speech-watch] ${error instanceof Error ? error.message : error}`);
  process.exitCode = 1;
});
