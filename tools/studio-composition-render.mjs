#!/usr/bin/env node
import { createHash } from "node:crypto";
import { access, mkdir, readFile, realpath, rm, stat, statfs, writeFile } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { registerResourceProcess, withResourceLease } from "./resource-scheduler.mjs";
import { resolveDesktopDataRoot, resolveRuntime } from "./hyperframes-native-runner.mjs";

const MAX_FRAMES = 36_000;
const MAX_RENDER_SECONDS = 600;
const MAX_RENDER_UPLOAD_BYTES = 1024 ** 3;
const MAX_ASSET_BYTES = 8 * 1024 ** 3;
const MAX_TOTAL_ASSET_BYTES = 32 * 1024 ** 3;
const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
let cleanupPaths = [];

function emit(type, fields = {}) {
  process.stdout.write(JSON.stringify({ type, ...fields }) + "\n");
}

function fail(message) {
  throw new Error(message);
}

function parseArgs(argv) {
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    if (!["--manifest", "--raw", "--output", "--report", "--run-id"].includes(key) || values.has(key)) {
      fail("Option du rendu de composition inconnue ou répétée : " + key);
    }
    const value = argv[index + 1];
    if (!value || value.startsWith("--")) fail("Valeur absente pour " + key + ".");
    values.set(key, value);
    index += 1;
  }
  const result = {
    manifest: values.get("--manifest"),
    raw: values.get("--raw"),
    output: values.get("--output"),
    report: values.get("--report"),
    runId: values.get("--run-id"),
  };
  if (Object.values(result).some((value) => !value)) {
    fail("Le manifeste, le flux H.264, la sortie MP4, le reçu et l’identifiant du rendu sont obligatoires.");
  }
  if (!/^[0-9a-f]{8}-[0-9a-f-]{27}$/iu.test(result.runId)) fail("L’identifiant du rendu est invalide.");
  return result;
}

function safeComponent(value, label) {
  const text = String(value || "");
  if (!/^[a-zA-Z0-9._-]{1,100}$/u.test(text) || text === "." || text === "..") {
    fail(label + " ne peut pas désigner un dossier local sûr.");
  }
  return text;
}

function assertInside(root, candidate, label) {
  const relative = path.relative(root, candidate);
  if (!relative || relative.startsWith(".." + path.sep) || relative === ".." || path.isAbsolute(relative)) {
    fail(label + " doit rester dans le dossier contrôlé du montage.");
  }
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

async function hashFile(file) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}

function parseRate(value) {
  const [numerator, denominator] = String(value || "").split("/");
  const num = Number(numerator), den = Number(denominator || 1);
  return Number.isFinite(num) && Number.isFinite(den) && den > 0 ? num / den : 0;
}

export function collectReferencedAssets(composition) {
  const allAssets = Array.isArray(composition.assets) ? composition.assets : [];
  const byId = new Map();
  for (const clip of composition.video_clips || []) {
    byId.set(String(clip.asset_id || ""), "video");
  }
  for (const clip of composition.audio_clips || []) {
    const id = String(clip.asset_id || "");
    if (byId.has(id) && byId.get(id) !== "audio") fail("Un identifiant de média est partagé entre une vidéo et une piste audio.");
    byId.set(id, "audio");
  }

  const referenced = new Map();
  for (const [assetId, expectedKind] of byId) {
    if (!/^[a-zA-Z0-9._-]{1,100}$/u.test(assetId)) fail("Un clip référence un identifiant de média invalide.");
    const matches = allAssets.filter((asset) => asset.asset_id === assetId);
    if (matches.length !== 1) fail("Un clip référence un média absent ou dupliqué.");
    const asset = matches[0];
    if (asset.kind !== expectedKind) fail("Un clip vidéo ou audio pointe vers un type de média incompatible.");
    if (!Number.isSafeInteger(Number(asset.duration_us)) || Number(asset.duration_us) <= 0) {
      fail("La durée d’un média référencé est invalide.");
    }
    referenced.set(assetId, asset);
  }

  for (const [key, expectedKind] of [["video_clips", "video"], ["audio_clips", "audio"]]) {
    for (const clip of composition[key] || []) {
      const startUs = Number(clip.start_us), sourceInUs = Number(clip.source_in_us), durationUs = Number(clip.duration_us);
      const asset = referenced.get(String(clip.asset_id || ""));
      if (!asset || !Number.isSafeInteger(startUs) || !Number.isSafeInteger(sourceInUs)
        || !Number.isSafeInteger(durationUs) || startUs < 0 || sourceInUs < 0 || durationUs < 1
        || sourceInUs + durationUs > Number(asset.duration_us) || asset.kind !== expectedKind) {
        fail("Les bornes ou le média source d’un clip sont invalides.");
      }
    }
  }
  return referenced;
}

function seconds(value) {
  return (Number(value) || 0) / 1_000_000;
}

function formatSeconds(value) {
  return seconds(value).toFixed(6).replace(/\.?0+$/u, "") || "0";
}

async function runTool(program, args, { signal, timeoutMs = 15 * 60_000, maxOutput = 2 * 1024 * 1024 } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(program, args, { windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    let stdout = "", stderr = "", settled = false, processClosed = false, releaseProcess = () => {};
    const timeout = setTimeout(() => child.kill(), timeoutMs);
    const abort = () => child.kill();
    signal?.addEventListener("abort", abort, { once: true });
    const collect = (current, chunk) => {
      const next = current + chunk.toString("utf8");
      return Buffer.byteLength(next) > maxOutput ? next.slice(-Math.floor(maxOutput / 2)) : next;
    };
    child.stdout.on("data", (chunk) => { stdout = collect(stdout, chunk); });
    child.stderr.on("data", (chunk) => { stderr = collect(stderr, chunk); });
    child.once("error", (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      signal?.removeEventListener("abort", abort);
      reject(error);
    });
    child.once("close", async (code, childSignal) => {
      if (settled) return;
      processClosed = true;
      settled = true;
      clearTimeout(timeout);
      signal?.removeEventListener("abort", abort);
      await releaseProcess();
      if (signal?.aborted) reject(new Error("Rendu annulé."));
      else if (code !== 0) {
        reject(new Error(path.basename(program) + " s’est terminé avec "
          + (code ?? childSignal ?? "une erreur") + " : " + stderr.trim().slice(-1200)));
      } else resolve({ stdout, stderr });
    });
    void registerResourceProcess(child.pid).then((release) => {
      releaseProcess = release;
      if (processClosed) void releaseProcess();
    }).catch((error) => {
      if (settled) return;
      settled = true;
      child.kill();
      clearTimeout(timeout);
      signal?.removeEventListener("abort", abort);
      reject(error);
    });
  });
}

async function probeJson(runtime, file, args, signal) {
  const { stdout } = await runTool(runtime.ffprobe, ["-v", "error", ...args, "-of", "json", file], { signal });
  try { return JSON.parse(stdout); }
  catch { fail("FFprobe a renvoyé des informations illisibles pour " + path.basename(file) + "."); }
}

function readCommands(controller) {
  const { signal } = controller;
  const reader = createInterface({ input: process.stdin, crlfDelay: Infinity });
  const queued = [];
  let waiter = null;
  reader.on("line", (line) => {
    let command;
    try { command = JSON.parse(line); }
    catch { command = { type: "invalid" }; }
    if (command.type === "cancel") controller.abort();
    if (waiter) {
      const resolve = waiter;
      waiter = null;
      resolve(command);
    } else queued.push(command);
  });
  reader.on("close", () => {
    if (waiter) waiter({ type: "cancel" });
  });
  signal.addEventListener("abort", () => reader.close(), { once: true });
  return () => queued.length
    ? Promise.resolve(queued.shift())
    : new Promise((resolve) => { waiter = resolve; });
}

async function prepare(args, runtime, desktop) {
  const manifestFile = await realpath(args.manifest);
  const manifestStat = await stat(manifestFile);
  if (!manifestStat.isFile() || manifestStat.size < 2 || manifestStat.size > 20 * 1024 * 1024) {
    fail("Le manifeste du montage est absent, vide ou supérieur à 20 Mio.");
  }
  const manifestBytes = await readFile(manifestFile);
  const composition = JSON.parse(manifestBytes.toString("utf8"));
  if (composition.schema_version !== 1) fail("Cette version de composition n’est pas prise en charge par le moteur de rendu.");
  const projectId = safeComponent(composition.project_id, "L’identifiant du projet");
  const compositionId = safeComponent(composition.composition_id, "L’identifiant du montage");
  const renderRoot = await realpath(path.join(desktop.path, "editing-studio"));
  const compositionRoot = await realpath(path.join(renderRoot, projectId, "compositions", compositionId));
  assertInside(renderRoot, compositionRoot, "Le dossier du montage");
  const resolvedPaths = {};
  for (const key of ["raw", "output", "report"]) {
    const candidate = path.resolve(args[key]);
    const relative = path.relative(compositionRoot, candidate);
    if (!relative || relative.startsWith(".." + path.sep) || relative === ".." || path.isAbsolute(relative)) {
      fail("Les fichiers du rendu doivent rester dans le dossier du montage.");
    }
    const parent = await realpath(path.dirname(candidate));
    assertInside(compositionRoot, parent, "La sortie du rendu");
    resolvedPaths[key] = path.join(parent, path.basename(candidate));
  }
  const rawStat = await stat(resolvedPaths.raw);
  if (!rawStat.isFile() || rawStat.size > 1024 ** 3) {
    fail("Le flux H.264 reçu est vide ou dépasse 1 Gio.");
  }
  for (const output of [resolvedPaths.output, resolvedPaths.report]) {
    try {
      await access(output);
      fail("Un fichier existe déjà à l’emplacement réservé au rendu.");
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
  }

  const width = Number(composition.width), height = Number(composition.height);
  const fpsNum = Number(composition.fps_num), fpsDen = Number(composition.fps_den);
  const fps = fpsNum / fpsDen;
  const clips = ["video_clips", "text_clips", "audio_clips"].flatMap((key) => composition[key] || []);
  const durationUs = clips.reduce((duration, clip) => Math.max(duration, Number(clip.start_us) + Number(clip.duration_us)), 0);
  const frameCount = Math.ceil(durationUs * fpsNum / (1_000_000 * fpsDen));
  const durationSeconds = frameCount * fpsDen / fpsNum;
  const expectedVideoBytes = Math.ceil(width * height * fps * 0.085 * durationSeconds / 8 * 1.25);
  if (!Number.isInteger(width) || !Number.isInteger(height) || width < 360 || height < 360
    || width > 3840 || height > 3840 || width % 2 || height % 2) {
    fail("La résolution du rendu doit être paire et comprise entre 360 et 3840 px.");
  }
  if (!Number.isInteger(fpsNum) || !Number.isInteger(fpsDen) || fpsNum < 1 || fpsDen < 1 || fps > 60) {
    fail("La cadence du rendu doit être comprise entre 1 et 60 images par seconde.");
  }
  if (!Number.isSafeInteger(frameCount) || frameCount < 1 || frameCount > MAX_FRAMES || durationSeconds > MAX_RENDER_SECONDS) {
    fail("La durée du rendu doit être comprise entre une image et 10 minutes.");
  }
  if (!Number.isSafeInteger(expectedVideoBytes) || expectedVideoBytes > MAX_RENDER_UPLOAD_BYTES * 0.8) {
    fail("Le flux H.264 estimé dépasserait la limite temporaire de 1 Gio. Réduis la résolution ou la durée du montage.");
  }
  if (new Set(clips.map((clip) => clip.clip_id)).size !== clips.length) fail("Les identifiants des clips doivent être uniques.");
  const videoClips = composition.video_clips || [];
  const orderedVideo = [...videoClips].sort((a, b) => Number(a.start_us) - Number(b.start_us));
  for (let index = 1; index < orderedVideo.length; index += 1) {
    if (Number(orderedVideo[index].start_us) < Number(orderedVideo[index - 1].start_us) + Number(orderedVideo[index - 1].duration_us)) {
      fail("Les clips vidéo se chevauchent sur la même piste; sépare-les avant le rendu.");
    }
  }
  const assets = collectReferencedAssets(composition);
  let totalAssetBytes = 0;
  for (const asset of assets.values()) {
    const source = await realpath(asset.path);
    assertInside(renderRoot, source, "Le média " + (asset.name || asset.asset_id));
    const sourceStat = await stat(source);
    if (!sourceStat.isFile() || sourceStat.size < 1 || sourceStat.size > MAX_ASSET_BYTES) {
      fail("Le média " + (asset.name || asset.asset_id) + " est vide ou dépasse 8 Gio.");
    }
    totalAssetBytes += sourceStat.size;
    if (totalAssetBytes > MAX_TOTAL_ASSET_BYTES) fail("Le poids cumulé des médias dépasse 32 Gio.");
    const expectedHash = String(asset.sha256 || "").toLowerCase();
    if (!/^[0-9a-f]{64}$/u.test(expectedHash) || await hashFile(source) !== expectedHash) {
      fail("Le média " + (asset.name || asset.asset_id) + " a changé depuis son importation.");
    }
    assets.set(asset.asset_id, { ...asset, path: source, size: sourceStat.size });
  }
  for (const clip of composition.text_clips || []) {
    if (Number(clip.start_us) < 0 || Number(clip.duration_us) <= 0 || typeof clip.text !== "string") {
      fail("Les bornes d’un clip texte sont invalides.");
    }
  }
  for (const clip of composition.audio_clips || []) {
    if (!assets.has(clip.asset_id)) fail("Un clip audio n’a pas de média source.");
    if (Number(clip.start_us) < 0 || Number(clip.source_in_us) < 0 || Number(clip.duration_us) <= 0
      || !Number.isFinite(Number(clip.gain)) || Number(clip.gain) < 0 || Number(clip.gain) > 4) {
      fail("Les bornes ou le gain d’un clip audio sont invalides.");
    }
  }
  for (const executable of [runtime.ffmpeg, runtime.ffprobe]) await access(executable);
  const disk = await statfs(desktop.path);
  const availableBytes = Number(disk.bavail) * Number(disk.bsize);
  const requiredBytes = Math.max(1024 ** 3, expectedVideoBytes * 2 + 256 * 1024 ** 2);
  if (!Number.isFinite(availableBytes) || availableBytes < requiredBytes) {
    fail("Le profil Desktop ne dispose pas de l’espace libre nécessaire pour le flux temporaire, le MP4 et sa vérification.");
  }
  return {
    composition,
    assets,
    paths: { ...resolvedPaths, manifestSha256: sha256(manifestBytes), startedAt: new Date().toISOString() },
    width, height, fpsNum, fpsDen, fps, durationSeconds, frameCount, expectedVideoBytes,
    renderRoot,
  };
}

async function collectAudioTracks(prepared, runtime, signal) {
  const tracks = [];
  const probeCache = new Map();
  async function audioStream(asset) {
    if (!probeCache.has(asset.path)) {
      probeCache.set(asset.path, probeJson(runtime, asset.path, [
        "-select_streams", "a:0", "-show_entries", "stream=codec_type,codec_name,sample_rate,channels",
      ], signal));
    }
    const probe = await probeCache.get(asset.path);
    const stream = probe.streams?.[0];
    return stream?.codec_type === "audio" ? stream : null;
  }
  for (const clip of prepared.composition.video_clips || []) {
    const asset = prepared.assets.get(clip.asset_id);
    if (await audioStream(asset)) {
      tracks.push({
        path: asset.path, startUs: Number(clip.start_us), sourceInUs: Number(clip.source_in_us),
        durationUs: Number(clip.duration_us), gain: 1, fadeInUs: 0, fadeOutUs: 0,
        kind: "source_video", assetId: asset.asset_id,
      });
    }
  }
  for (const clip of prepared.composition.audio_clips || []) {
    const asset = prepared.assets.get(clip.asset_id);
    if (!await audioStream(asset)) fail("La piste « " + asset.name + " » ne contient plus d’audio décodable.");
    tracks.push({
      path: asset.path, startUs: Number(clip.start_us), sourceInUs: Number(clip.source_in_us),
      durationUs: Number(clip.duration_us), gain: Number(clip.gain),
      fadeInUs: Number(clip.fade_in_us), fadeOutUs: Number(clip.fade_out_us),
      kind: clip.kind, assetId: asset.asset_id,
    });
  }
  if (tracks.length > 48) fail("Le rendu accepte au plus 48 clips audio à la fois.");
  return tracks;
}

function audioFilter(tracks, duration) {
  const chains = [];
  tracks.forEach((track, index) => {
    const pieces = [
      "atrim=start=" + formatSeconds(track.sourceInUs) + ":duration=" + formatSeconds(track.durationUs),
      "asetpts=PTS-STARTPTS",
      "volume=" + Number(track.gain).toFixed(4),
    ];
    if (track.fadeInUs > 0) pieces.push("afade=t=in:st=0:d=" + formatSeconds(track.fadeInUs));
    if (track.fadeOutUs > 0) {
      const start = Math.max(0, track.durationUs - track.fadeOutUs);
      pieces.push("afade=t=out:st=" + formatSeconds(start) + ":d=" + formatSeconds(track.fadeOutUs));
    }
    pieces.push("adelay=" + Math.max(0, Math.round(track.startUs / 1000)) + ":all=1");
    chains.push("[" + (index + 1) + ":a:0]" + pieces.join(",") + "[a" + index + "]");
  });
  const inputs = tracks.map((_track, index) => "[a" + index + "]").join("");
  chains.push(inputs + "amix=inputs=" + tracks.length
    + ":duration=longest:dropout_transition=0:normalize=0,alimiter=limit=0.95,"
    + "aresample=48000:async=1:first_pts=0,aformat=sample_rates=48000:channel_layouts=stereo,"
    + "apad=pad_dur=" + duration + ",atrim=duration=" + duration + "[mix]");
  return chains.join(";");
}

async function muxAndVerify(prepared, audioTracks, runtime, signal, rendererReceipt, runId) {
  const { composition, paths, width, height, fpsNum, fpsDen, fps, durationSeconds, frameCount } = prepared;
  const rawStatBeforeMux = await stat(paths.raw);
  if (!rawStatBeforeMux.isFile() || rawStatBeforeMux.size < 1 || rawStatBeforeMux.size > 1024 ** 3) {
    fail("Le flux H.264 reçu est vide ou dépasse 1 Gio.");
  }
  const audioDuration = durationSeconds.toFixed(6);
  const args = [
    "-hide_banner", "-loglevel", "error", "-nostdin", "-y",
    "-fflags", "+genpts", "-framerate", fpsNum + "/" + fpsDen, "-f", "h264", "-i", paths.raw,
  ];
  for (const track of audioTracks) args.push("-i", track.path);
  args.push("-map", "0:v:0");
  if (audioTracks.length) args.push("-filter_complex", audioFilter(audioTracks, audioDuration), "-map", "[mix]");
  else args.push("-an");
  args.push(
    "-c:v", "copy",
    "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
    ...(audioTracks.length ? ["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"] : []),
    "-t", audioDuration,
    "-movflags", "+faststart",
    "-metadata", "encoder=Track Content Studio · PixiJS 8 / WebGL 2 / WebCodecs",
    "-metadata", "comment=Composition " + composition.composition_id + " revision " + composition.revision + "; H.264 WebCodecs",
    "-threads", "2",
    paths.output,
  );
  emit("progress", { progress: "Assemblage de la vidéo et mixage audio…" });
  await runTool(runtime.ffmpeg, args, { signal, timeoutMs: 15 * 60_000, maxOutput: 1_000_000 });
  const probe = await probeJson(runtime, paths.output, ["-count_frames", "-show_streams", "-show_format"], signal);
  const video = probe.streams?.find((stream) => stream.codec_type === "video");
  const audio = probe.streams?.find((stream) => stream.codec_type === "audio");
  if (!video || video.codec_name !== "h264" || Number(video.width) !== width || Number(video.height) !== height) {
    fail("Le MP4 assemblé ne correspond pas au codec H.264 ou aux dimensions déclarées.");
  }
  if (video.pix_fmt !== "yuv420p") fail("Le flux H.264 utilise un format de pixels non validé (" + (video.pix_fmt || "inconnu") + ").");
  if (video.color_primaries !== "bt709" || video.color_transfer !== "bt709"
    || video.color_space !== "bt709" || video.color_range !== "tv") {
    fail("Le MP4 n’annonce pas le profil couleur SDR BT.709 limité attendu.");
  }
  const videoFps = parseRate(video.avg_frame_rate || video.r_frame_rate);
  if (Math.abs(videoFps - fps) > 0.0001) fail("La cadence du MP4 assemblé ne correspond pas à la composition.");
  const outputFrames = Number(video.nb_read_frames || video.nb_frames || 0);
  if (!Number.isFinite(outputFrames) || outputFrames !== frameCount) {
    fail("Le MP4 ne contient pas le nombre complet d’images attendu par la composition.");
  }
  const outputDuration = Number(video.duration || probe.format?.duration || 0);
  if (!Number.isFinite(outputDuration) || Math.abs(outputDuration - durationSeconds) > Math.max(0.05, 1 / fps)) {
    fail("La durée du MP4 assemblé ne correspond pas à la composition.");
  }
  if (audioTracks.length && (!audio || audio.codec_name !== "aac"
    || Number(audio.sample_rate) !== 48000 || Number(audio.channels) !== 2)) {
    fail("Le MP4 assemblé ne contient pas le mix AAC stéréo 48 kHz attendu.");
  }
  if (!audioTracks.length && audio) fail("Le MP4 contient une piste audio inattendue.");
  emit("progress", { progress: "Vérification complète du décodage audio et vidéo…" });
  await runTool(runtime.ffmpeg, [
    "-hide_banner", "-loglevel", "error", "-nostdin", "-xerror", "-i", paths.output, "-f", "null", "-",
  ], { signal, timeoutMs: 15 * 60_000, maxOutput: 1_000_000 });
  const rawStat = await stat(paths.raw);
  const ffprobeVersion = (await runTool(runtime.ffprobe, ["-version"], { signal, timeoutMs: 10_000 })).stdout.split(/\r?\n/u)[0];
  const report = {
    format: "track-content-studio-pixi-render",
    schemaVersion: 1,
    runId,
    projectId: composition.project_id,
    compositionId: composition.composition_id,
    compositionRevision: composition.revision,
    compositionName: composition.name,
    manifestSha256: paths.manifestSha256,
    sourceAssets: [...prepared.assets.values()].map((asset) => ({
      assetId: asset.asset_id,
      name: asset.name,
      sha256: asset.sha256,
      sizeBytes: asset.size,
    })),
    resolution: { width, height },
    frameRate: { numerator: fpsNum, denominator: fpsDen },
    color: { primaries: "bt709", transfer: "bt709", matrix: "bt709", range: "limited" },
    frameCount,
    durationSeconds: outputDuration,
    renderEngine: "PixiJS 8.19.0 / WebGL 2 / WebCodecs",
    pixiVersion: rendererReceipt.pixiVersion,
    webglBackend: rendererReceipt.backend,
    encoder: {
      codec: rendererReceipt.encoder,
      hardwareAccelerationRequested: rendererReceipt.hardwareAccelerationRequested,
      hardwareAccelerationSelected: rendererReceipt.hardwareAccelerationSelected,
    },
    audioTracks: audioTracks.map((track) => ({
      assetId: track.assetId,
      kind: track.kind,
      startUs: track.startUs,
      sourceInUs: track.sourceInUs,
      durationUs: track.durationUs,
      gain: track.gain,
      fadeInUs: track.fadeInUs,
      fadeOutUs: track.fadeOutUs,
    })),
    renderedVideo: {
      path: paths.output,
      sizeBytes: (await stat(paths.output)).size,
      sha256: await hashFile(paths.output),
      codec: video.codec_name,
      pixelFormat: video.pix_fmt,
      frameRate: video.avg_frame_rate || video.r_frame_rate,
    },
    rawH264: { sizeBytes: rawStat.size, sha256: await hashFile(paths.raw) },
    ffprobeVersion,
    startedAt: paths.startedAt,
    completedAt: new Date().toISOString(),
    status: "completed",
  };
  await writeFile(paths.report, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
  await rm(paths.raw, { force: true });
  return report;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  cleanupPaths = [args.output, args.report, args.raw];
  const desktop = resolveDesktopDataRoot();
  if (!desktop.ready) fail(desktop.reason || "Stockage Desktop indisponible.");
  const runtime = resolveRuntime();
  const controller = new AbortController();
  const nextCommand = readCommands(controller);
  const runId = args.runId;
  const composition = JSON.parse(await readFile(args.manifest, "utf8"));
  const memoryMiB = Number(composition.width) * Number(composition.height) > 2_073_600 ? 3072 : 2048;
  const resources = { profile: "render", memoryMiB, cpuThreads: 2, locks: ["heavy-render"] };
  await withResourceLease(resources, async () => {
    try {
      const prepared = await prepare(args, runtime, desktop);
      const audioTracks = await collectAudioTracks(prepared, runtime, controller.signal);
      emit("ready", {
        runId,
        resolution: { width: prepared.width, height: prepared.height },
        frameCount: prepared.frameCount,
        durationSeconds: prepared.durationSeconds,
        estimatedVideoBytes: prepared.expectedVideoBytes,
      });
      const command = await nextCommand();
      if (command.type === "cancel") throw new Error("Rendu annulé.");
      if (command.type !== "rendered" || command.runId !== runId) {
        fail("Le lecteur n’a pas confirmé la réception complète du flux H.264.");
      }
      const rendererReceipt = command.renderer;
      if (!rendererReceipt || rendererReceipt.backend !== "webgl2"
        || rendererReceipt.pixiVersion !== "8.19.0"
        || rendererReceipt.frameCount !== prepared.frameCount
        || rendererReceipt.width !== prepared.width
        || rendererReceipt.height !== prepared.height
        || rendererReceipt.fpsNum !== prepared.fpsNum
        || rendererReceipt.fpsDen !== prepared.fpsDen) {
        fail("La preuve du moteur WebGL 2/WebCodecs ne correspond pas au manifeste.");
      }
      const report = await muxAndVerify(prepared, audioTracks, runtime, controller.signal, rendererReceipt, runId);
      emit("complete", { runId, output: prepared.paths.output, report: prepared.paths.report, sha256: report.renderedVideo.sha256 });
    } catch (error) {
      controller.abort();
      for (const file of [args.output, args.report, args.raw]) await rm(file, { force: true }).catch(() => {});
      const message = error instanceof Error ? error.message : String(error);
      emit("error", { runId, message });
      process.exitCode = message === "Rendu annulé." ? 2 : 1;
    }
  }, {
    signal: controller.signal,
    onWaiting: () => emit("waiting", { message: "Le scheduler attend la mémoire et le verrou de rendu…" }),
    onAcquired: () => emit("resource", { message: "Ressources réservées pour le rendu." }),
    waitTimeoutMs: 30 * 60_000,
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch(async (error) => {
    await Promise.all(cleanupPaths.map((file) => rm(file, { force: true }).catch(() => {})));
    emit("error", { message: error instanceof Error ? error.message : String(error) });
    process.exitCode = 1;
  });
}
