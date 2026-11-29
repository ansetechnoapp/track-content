#!/usr/bin/env node
import { createHash } from "node:crypto";
import { access, mkdir, readFile, realpath, rm, stat, statfs, writeFile } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { registerResourceProcess, withResourceLease } from "./resource-scheduler.mjs";
import { renderOutputDimensions, validateRenderSourceDimensions, validateRenderedDimensions } from "./render-dimensions.mjs";
import { validateRenderedDuration } from "./render-duration.mjs";
import { resolveDesktopDataRoot, resolveRuntime } from "./hyperframes-native-runner.mjs";
import { isPathInside, samePathOnDisk } from "./canonical-paths.mjs";
import { desktopCanvasRenderMode, writeCanvasRendererDiagnostic } from "./canvas-desktop-browser.mjs";
import { renderCompositionFramesInDesktopCef } from "./studio-composition-render-browser.mjs";
import { summarizeAppliedVideoVariations } from "./studio-video-variations.mjs";
import { projectImageSequencers } from "./studio-hyperframes-image-sequencer.mjs";

const MAX_FRAMES = 216_000;
const MAX_RENDER_SECONDS = 3_600;
const MAX_PREVIEW_SECONDS = 180;
const MAX_RENDER_WALL_TIME_MS = 2 * 60 * 60_000;
const MAX_RENDER_UPLOAD_BYTES = 24 * 1024 ** 3;
const MAX_ASSET_BYTES = 8 * 1024 ** 3;
const MAX_TOTAL_ASSET_BYTES = 32 * 1024 ** 3;
const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
let cleanupPaths = [];

export { renderOutputDimensions } from "./render-dimensions.mjs";

function emit(type, fields = {}) {
  process.stdout.write(JSON.stringify({ type, ...fields }) + "\n");
}

function fail(message) {
  throw new Error(message);
}

function imageSequencerCollection(composition) {
  const source = composition || {};
  const hasCamel = Object.hasOwn(source, "imageSequencers");
  const hasSnake = Object.hasOwn(source, "image_sequencers");
  if (hasCamel && hasSnake) {
    const camel = source.imageSequencers;
    const snake = source.image_sequencers;
    if (!Array.isArray(camel) || !Array.isArray(snake)) {
      fail("La liste des séquenceurs d’images est invalide.");
    }
    if (camel === snake) return camel;
    if (camel.length === 0) return snake;
    if (snake.length === 0) return camel;
    fail("La composition fournit deux listes de séquenceurs d’images ambiguës.");
  }
  if (hasCamel) return source.imageSequencers;
  if (hasSnake) return source.image_sequencers;
  return [];
}

export function parseArgs(argv) {
  const values = new Map();
  let motionCache = false;
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    if (key === "--motion-cache") {
      if (motionCache) fail("Option répétée : --motion-cache.");
      motionCache = true;
      continue;
    }
    if (!["--manifest", "--raw", "--output", "--report", "--run-id", "--preview-start-us", "--preview-end-us", "--preview-source-duration-us", "--preview-frame-times-us", "--preview-max-short-side-px", "--motion-cache-range-start-us", "--motion-cache-range-end-us"].includes(key) || values.has(key)) {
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
    motionCache,
    previewStartUs: values.has("--preview-start-us") ? Number(values.get("--preview-start-us")) : null,
    previewEndUs: values.has("--preview-end-us") ? Number(values.get("--preview-end-us")) : null,
    previewSourceDurationUs: values.has("--preview-source-duration-us") ? Number(values.get("--preview-source-duration-us")) : null,
    previewFrameTimesUs: values.has("--preview-frame-times-us")
      ? JSON.parse(values.get("--preview-frame-times-us"))
      : null,
    previewMaxShortSidePx: values.has("--preview-max-short-side-px")
      ? Number(values.get("--preview-max-short-side-px"))
      : null,
    motionCacheRangeStartUs: values.has("--motion-cache-range-start-us") ? Number(values.get("--motion-cache-range-start-us")) : null,
    motionCacheRangeEndUs: values.has("--motion-cache-range-end-us") ? Number(values.get("--motion-cache-range-end-us")) : null,
  };
  if ([result.manifest, result.raw, result.output, result.report, result.runId].some((value) => !value)) {
    fail("Le manifeste, le flux vidéo temporaire, la sortie MP4, le reçu et l’identifiant du rendu sont obligatoires.");
  }
  if (!/^[0-9a-f]{8}-[0-9a-f-]{27}$/iu.test(result.runId)) fail("L’identifiant du rendu est invalide.");
  const previewFlags = [result.previewStartUs, result.previewEndUs, result.previewFrameTimesUs];
  if (previewFlags.some((value) => value !== null) && previewFlags.some((value) => value === null)) {
    fail("Les bornes et les images ciblées du preview doivent être fournies ensemble.");
  }
  const hasPreview = previewFlags.some((value) => value !== null);
  if (result.previewSourceDurationUs !== null && !hasPreview) {
    fail("La durée source peut être fournie uniquement avec un preview ciblé.");
  }
  if (result.previewSourceDurationUs !== null
    && (!Number.isSafeInteger(result.previewSourceDurationUs) || result.previewSourceDurationUs < 1)) {
    fail("La durée source du preview est invalide.");
  }
  if (result.previewFrameTimesUs !== null
    && (!Array.isArray(result.previewFrameTimesUs) || result.previewFrameTimesUs.length > 120
      || result.previewFrameTimesUs.some((time) => !Number.isSafeInteger(time)))) {
    fail("La liste des images ciblées du preview est invalide ou trop longue.");
  }
  if (result.motionCache && result.previewStartUs !== null) {
    fail("Le cache motion accepte sa plage utile, pas les bornes d’un preview ciblé.");
  }
  const motionCacheRange = [result.motionCacheRangeStartUs, result.motionCacheRangeEndUs];
  if (motionCacheRange.some((value) => value !== null)
    && (motionCacheRange.some((value) => !Number.isSafeInteger(value))
      || result.motionCacheRangeStartUs < 0
      || result.motionCacheRangeEndUs <= result.motionCacheRangeStartUs
      || result.previewStartUs !== null)) {
    fail("La plage utile du cache motion est invalide ou combinée à un preview ciblé.");
  }
  if (result.motionCache && result.motionCacheRangeStartUs === null) {
    fail("Le cache motion doit recevoir ses bornes temporelles utiles.");
  }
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
  if (!isPathInside(root, candidate)) {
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

export function parseStreamFrameRate(stream) {
  return parseRate(stream?.avg_frame_rate) || parseRate(stream?.r_frame_rate);
}

export function resolveQuizVisualProbeFrames(composition, range, fpsNum, fpsDen) {
  const tracks = new Map((composition?.tracks || []).map((track) => [
    track.track_id ?? track.id,
    track,
  ]));
  const clips = composition?.quiz_clips ?? composition?.quizClips ?? [];
  const frameCount = Number(range?.frameCount);
  const startUs = Number(range?.startUs), endUs = Number(range?.endUs);
  const numerator = Number(fpsNum), denominator = Number(fpsDen);
  if (!Array.isArray(clips) || !Number.isSafeInteger(startUs) || !Number.isSafeInteger(endUs)
    || endUs <= startUs || !Number.isSafeInteger(frameCount) || frameCount < 1
    || !Number.isSafeInteger(numerator) || numerator < 1
    || !Number.isSafeInteger(denominator) || denominator < 1) return [];

  const probes = [];
  const isDisabled = createClipDisabledPredicate(composition);
  for (const clip of clips) {
    const trackId = clip.track_id ?? clip.trackId;
    const track = tracks.get(trackId);
    if (isDisabled(clip) || clip.visible === false || track?.visible === false) continue;
    const clipStartUs = Number(clip.start_us ?? clip.startUs);
    const durationUs = Number(clip.duration_us ?? clip.durationUs);
    if (!Number.isSafeInteger(clipStartUs) || !Number.isSafeInteger(durationUs) || durationUs <= 0) continue;
    const activeStartUs = Math.max(startUs, clipStartUs);
    const activeEndUs = Math.min(endUs, clipStartUs + durationUs);
    if (activeEndUs <= activeStartUs) continue;
    const timeUs = activeStartUs + Math.floor((activeEndUs - activeStartUs) / 2);
    const frameIndex = Math.floor((timeUs - startUs) * numerator / (1_000_000 * denominator));
    if (frameIndex < 0 || frameIndex >= frameCount) continue;
    probes.push({ clipId: String(clip.clip_id ?? clip.id ?? "quiz"), timeUs, frameIndex });
  }
  return probes;
}

export function parseQuizFrameSignalStats(output) {
  const frames = [];
  let current = null;
  for (const line of String(output || "").split(/\r?\n/u)) {
    if (/\bframe:\s*\d+\b/u.test(line)) {
      if (current) frames.push(current);
      current = { yAvg: null, yMax: null };
    }
    if (!current) continue;
    const yAvg = line.match(/lavfi\.signalstats\.YAVG=([0-9]+(?:\.[0-9]+)?)/u)?.[1];
    const yMax = line.match(/lavfi\.signalstats\.YMAX=([0-9]+(?:\.[0-9]+)?)/u)?.[1];
    if (yAvg !== undefined) current.yAvg = Number(yAvg);
    if (yMax !== undefined) current.yMax = Number(yMax);
  }
  if (current) frames.push(current);
  return frames.filter((frame) => Number.isFinite(frame.yAvg) && Number.isFinite(frame.yMax));
}

export function isQuizFrameVisuallyBlank(stats) {
  const yAvg = Number(stats?.yAvg), yMax = Number(stats?.yMax);
  return Number.isFinite(yAvg) && Number.isFinite(yMax) && yAvg <= 30 && yMax <= 40;
}

export function isSupportedCompositionSchemaVersion(schemaVersion) {
  return [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13].includes(Number(schemaVersion));
}

export function validateCompositionRenderCompatibility(composition) {
  if (!isSupportedCompositionSchemaVersion(composition?.schema_version)) {
    fail("Cette version de composition n’est pas prise en charge par le moteur de rendu.");
  }

  const sequencers = imageSequencerCollection(composition);
  if (!Array.isArray(sequencers)) fail("La liste des séquenceurs d’images est invalide.");
  if (sequencers.length) {
    projectImageSequencers({ ...composition, image_sequencers: sequencers });
  }

  const quizClips = composition?.quiz_clips ?? composition?.quizClips ?? [];
  const width = Number(composition?.width), height = Number(composition?.height);
  const portraitQuizFormat = Number.isSafeInteger(width) && Number.isSafeInteger(height)
    && width > 0 && height > 0 && width * 16 === height * 9;
  const landscapeQuizFormat = Number.isSafeInteger(width) && Number.isSafeInteger(height)
    && width > 0 && height > 0 && width * 9 === height * 16;
  if (Array.isArray(quizClips) && quizClips.length > 0 && !portraitQuizFormat && !landscapeQuizFormat) {
    fail("Un clip Quiz exige une composition au format exact 9:16 vertical ou 16:9 paysage.");
  }

  const engineKey = Object.hasOwn(composition, "render_engine")
    ? "render_engine"
    : Object.hasOwn(composition, "renderEngine")
      ? "renderEngine"
      : null;
  if (engineKey && composition[engineKey] !== "pixi_webcodecs") {
    fail("Le moteur de rendu demandé n’est pas raccordé à PixiJS; aucun remplacement silencieux n’est effectué.");
  }

  const textAudio = composition.text_audio ?? composition.textAudio;
  const motionKey = textAudio && Object.hasOwn(textAudio, "motion_elements")
    ? "motion_elements"
    : textAudio && Object.hasOwn(textAudio, "motionElements")
      ? "motionElements"
      : null;
  if (motionKey) {
    const motionElements = textAudio[motionKey];
    if (!Array.isArray(motionElements)) {
      fail("La liste des éléments de motion design est invalide.");
    }
    validateMotionRenderBudget(motionElements);
  }
}

export function validateCompositionExportReadiness(composition) {
  validateCompositionRenderCompatibility(composition);
  const textAudio = composition.text_audio ?? composition.textAudio;
  const motionElements = textAudio?.motion_elements ?? textAudio?.motionElements ?? [];
  if (motionElements.length > 0) {
    fail("L’export Studio avec motion design reste bloqué jusqu’à la validation visuelle de bout en bout du parcours PixiJS/WebGL 2/WebCodecs.");
  }
}

export function validateCompositionReadiness(composition, { preview = false, motionCache = false } = {}) {
  if (motionCache) {
    validateCompositionRenderCompatibility(composition);
    const textAudio = composition.text_audio ?? composition.textAudio;
    const motionElements = textAudio?.motion_elements ?? textAudio?.motionElements ?? [];
    const quizClips = composition.quiz_clips ?? composition.quizClips ?? [];
    if ((!Array.isArray(motionElements) || motionElements.length === 0)
      && (!Array.isArray(quizClips) || quizClips.length === 0)) {
      fail("Le mode cache de composition exige un élément motion design ou un clip Quiz.");
    }
    return;
  }
  if (preview) {
    validateCompositionRenderCompatibility(composition);
    return;
  }
  validateCompositionExportReadiness(composition);
}

function validateMotionRenderBudget(elements) {
  const maximumElements = 256;
  const maximumKeys = 4_000;
  const maximumChecklistItems = 24;
  const maximumRenderNodes = 4_096;
  const maximumDepthLayers = 8;
  const supportedKinds = new Set(["frame", "badge", "checklist", "accent", "depth_text"]);
  if (elements.length > maximumElements) {
    fail("Le motion design dépasse la limite de " + maximumElements + " éléments.");
  }
  let totalKeys = 0;
  let totalRenderNodes = 0;
  for (const element of elements) {
    const style = element?.style;
    const kind = String(style?.kind || "");
    if (!supportedKinds.has(kind)) {
      fail("Le type d’élément motion « " + (kind || "absent") + " » n’est pas pris en charge par PixiJS.");
    }
    const keys = element.keys ?? [];
    if (!Array.isArray(keys) || keys.length > maximumKeys) {
      fail("Un élément motion dépasse la limite de " + maximumKeys + " images clés.");
    }
    totalKeys += keys.length;
    if (totalKeys > maximumKeys) {
      fail("Le motion design dépasse la limite de " + maximumKeys + " images clés au total.");
    }
    let specificNodes = 0;
    if (kind === "badge") {
      specificNodes = 1;
    } else if (kind === "checklist") {
      if (!Array.isArray(style.items) || style.items.length < 1 || style.items.length > maximumChecklistItems) {
        fail("Une checklist doit contenir de 1 à " + maximumChecklistItems + " lignes.");
      }
      specificNodes = style.items.length * 3;
    } else if (kind === "depth_text") {
      const depth = Number(style.depth_px ?? style.depthPx ?? 0);
      if (!Number.isFinite(depth) || depth < 0 || depth > 256) {
        fail("La profondeur d’un texte motion est invalide.");
      }
      specificNodes = Math.min(maximumDepthLayers, Math.max(1, Math.ceil(depth))) + 1;
    }
    totalRenderNodes += 3 + specificNodes;
    if (totalRenderNodes > maximumRenderNodes) {
      fail("Le motion design dépasse le budget de " + maximumRenderNodes + " objets PixiJS.");
    }
  }
}

export function createClipDisabledPredicate(composition) {
  const disabledClipIds = new Set((composition?.disabled_clip_ids ?? composition?.disabledClipIds ?? [])
    .map(String));
  return (clip) => disabledClipIds.has(String(clip.clip_id ?? clip.clipId ?? ""));
}

export function createTrackMutePredicate(composition) {
  const mutedTrackIds = new Set((composition.tracks || [])
    .filter((track) => track.muted === true)
    .map((track) => String(track.track_id ?? track.trackId ?? "")));
  const mutedSourceAudioClipIds = new Set((composition.source_audio_muted_clip_ids
    ?? composition.sourceAudioMutedClipIds ?? []).map(String));
  const isDisabled = createClipDisabledPredicate(composition);
  return (clip) => clip.muted === true
    || mutedTrackIds.has(String(clip.track_id ?? clip.trackId ?? ""))
    || mutedSourceAudioClipIds.has(String(clip.clip_id ?? clip.clipId ?? ""))
    || isDisabled(clip);
}

export function resolveTextAudioAnchorTimeUs(composition, clipId, fallbackUs) {
  const textAudio = composition.text_audio || composition.textAudio || {};
  const treatment = (textAudio.audio || []).find((item) => String(item.clip_id ?? item.clipId ?? "") === String(clipId));
  const anchor = treatment?.anchor;
  if (!anchor) return fallbackUs;
  let target = null;
  const kind = anchor.kind;
  if (kind === "passage") {
    const passageId = anchor.passage_id ?? anchor.passageId;
    target = (textAudio.passages || []).find((item) => String(item.passage_id ?? item.id ?? "") === String(passageId))?.start_us;
  } else if (kind === "token") {
    const tokenId = anchor.token_id ?? anchor.tokenId;
    for (const passage of textAudio.passages || []) {
      const token = (passage.tokens || []).find((item) => String(item.token_id ?? item.id ?? "") === String(tokenId));
      if (token) { target = token.start_us; break; }
    }
  } else if (kind === "time") {
    target = anchor.time_us ?? anchor.timeUs;
  }
  if (target === null || target === undefined || !Number.isSafeInteger(Number(target))) return fallbackUs;
  const offset = Number(anchor.offset_us ?? anchor.offsetUs ?? 0);
  if (!Number.isSafeInteger(offset) || Math.abs(offset) > 30_000_000) return fallbackUs;
  return Math.max(0, Number(target) + offset);
}

function resolveMotionElementEndUs(composition, element) {
  const anchor = element?.anchor || {};
  const kind = String(anchor.kind || "clip");
  let endUs = null;
  if (kind === "time") {
    endUs = anchor.end_us ?? anchor.endUs;
  } else if (kind === "clip") {
    const clipId = String(anchor.clip_id ?? anchor.clipId ?? "");
    const clip = ["video_clips", "image_clips", "text_clips", "quiz_clips", "audio_clips"]
      .flatMap((key) => composition[key] || [])
      .find((item) => String(item.clip_id ?? item.clipId ?? "") === clipId);
    if (clip) {
      const fallbackStartUs = Number(clip.start_us ?? clip.startUs ?? 0);
      const isAudioClip = (composition.audio_clips || []).some((item) => String(item.clip_id ?? item.clipId ?? "") === clipId);
      const startUs = isAudioClip
        ? resolveTextAudioAnchorTimeUs(composition, clipId, fallbackStartUs)
        : fallbackStartUs;
      endUs = startUs + Number(clip.duration_us ?? clip.durationUs ?? 0);
    }
  } else if (kind === "passage") {
    const passageId = String(anchor.passage_id ?? anchor.passageId ?? "");
    const passage = (composition.text_audio?.passages ?? composition.textAudio?.passages ?? [])
      .find((item) => String(item.passage_id ?? item.passageId ?? item.id ?? "") === passageId);
    if (passage) endUs = passage.end_us ?? passage.endUs;
  } else if (kind === "token") {
    const tokenId = String(anchor.token_id ?? anchor.tokenId ?? "");
    for (const passage of composition.text_audio?.passages ?? composition.textAudio?.passages ?? []) {
      const token = (passage.tokens || []).find((item) => String(item.token_id ?? item.tokenId ?? item.id ?? "") === tokenId);
      if (token) { endUs = token.end_us ?? token.endUs; break; }
    }
  }
  const offset = Number(anchor.offset_us ?? anchor.offsetUs ?? 0);
  const resolvedEnd = Number(endUs);
  return Number.isSafeInteger(resolvedEnd) && Number.isSafeInteger(offset) && resolvedEnd > 0
    ? Math.max(0, resolvedEnd + offset)
    : 0;
}

export function calculateCompositionDurationUs(composition) {
  const audioClipIds = new Set((composition.audio_clips || []).map((clip) => String(clip.clip_id)));
  const clipDuration = ["video_clips", "image_clips", "text_clips", "quiz_clips", "audio_clips"]
    .flatMap((key) => composition[key] || [])
    .reduce((duration, clip) => {
      const startUs = audioClipIds.has(String(clip.clip_id))
        ? resolveTextAudioAnchorTimeUs(composition, clip.clip_id, Number(clip.start_us))
        : Number(clip.start_us);
      return Math.max(duration, startUs + Number(clip.duration_us));
    }, 0);
  const textAudio = composition.text_audio ?? composition.textAudio ?? {};
  const motionDuration = (textAudio.motion_elements ?? textAudio.motionElements ?? [])
    .reduce((duration, element) => Math.max(duration, resolveMotionElementEndUs(composition, element)), 0);
  const sequencers = imageSequencerCollection(composition);
  if (!Array.isArray(sequencers)) fail("La liste des séquenceurs d’images est invalide.");
  const sequencerDuration = sequencers.reduce((duration, sequencer) => {
    const startUs = Number(sequencer?.start_us ?? sequencer?.startUs);
    const durationUs = Number(sequencer?.duration_us ?? sequencer?.durationUs);
    const endUs = startUs + durationUs;
    if (!Number.isSafeInteger(startUs) || startUs < 0
      || !Number.isSafeInteger(durationUs) || durationUs < 1
      || !Number.isSafeInteger(endUs) || endUs > 6 * 60 * 60 * 1_000_000) {
      fail("La plage temporelle d’un séquenceur d’images est invalide.");
    }
    return Math.max(duration, endUs);
  }, 0);
  return Math.max(clipDuration, motionDuration, sequencerDuration);
}

export function validateVideoTrackOverlaps(composition) {
  const orderedVideo = [...(composition.video_clips || [])].sort((a, b) => {
    const trackA = String(a.track_id || "");
    const trackB = String(b.track_id || "");
    if (trackA !== trackB) return trackA < trackB ? -1 : 1;
    return Number(a.start_us) - Number(b.start_us);
  });
  for (let index = 1; index < orderedVideo.length; index += 1) {
    const previous = orderedVideo[index - 1];
    const current = orderedVideo[index];
    if (String(current.track_id || "") === String(previous.track_id || "")
      && Number(current.start_us) < Number(previous.start_us) + Number(previous.duration_us)) {
      fail("Les clips vidéo se chevauchent sur une même piste; sépare-les avant le rendu.");
    }
  }
}

export function calculateFrameRange(durationUs, fpsNum, fpsDen, preview = null) {
  const duration = Number(durationUs);
  const numerator = Number(fpsNum);
  const denominator = Number(fpsDen);
  if (!Number.isSafeInteger(duration) || duration < 0
    || !Number.isSafeInteger(numerator) || numerator < 1
    || !Number.isSafeInteger(denominator) || denominator < 1
    || numerator / denominator > 60) {
    fail("La durée ou la cadence de la composition est invalide.");
  }
  const isPreview = preview !== null;
  const compositionDuration = isPreview ? Number(preview.sourceDurationUs ?? duration) : duration;
  const startUs = isPreview ? Number(preview.startUs) : 0;
  const endUs = isPreview ? Number(preview.endUs) : duration;
  const frameTimesUs = isPreview ? preview.frameTimesUs : [];
  const maxRangeUs = isPreview ? Number(preview.maxRangeUs ?? MAX_PREVIEW_SECONDS * 1_000_000) : duration;
  if (isPreview && (!Number.isSafeInteger(compositionDuration) || compositionDuration < duration
    || !Number.isSafeInteger(startUs) || !Number.isSafeInteger(endUs)
    || !Number.isSafeInteger(maxRangeUs) || maxRangeUs < 1
    || startUs < 0 || endUs <= startUs || endUs - startUs > maxRangeUs || endUs > compositionDuration
    || !Array.isArray(frameTimesUs) || frameTimesUs.length > 120
    || frameTimesUs.some((time) => !Number.isSafeInteger(time) || time < startUs || time >= endUs))) {
    fail("La plage du preview doit rester dans la composition et respecter sa durée maximale ainsi que la limite d’images ciblées.");
  }
  const frameStart = isPreview
    ? Math.floor(startUs * numerator / (1_000_000 * denominator))
    : 0;
  const frameEnd = isPreview
    ? Math.ceil(endUs * numerator / (1_000_000 * denominator))
    : Math.ceil(duration * numerator / (1_000_000 * denominator));
  return {
    requestedStartUs: startUs,
    requestedEndUs: endUs,
    startUs: Math.round(frameStart * 1_000_000 * denominator / numerator),
    endUs: Math.round(frameEnd * 1_000_000 * denominator / numerator),
    frameStart,
    frameEnd,
    frameCount: frameEnd - frameStart,
    frameTimesUs: [...frameTimesUs],
  };
}

export function cropAudioTrackToRange(track, composition, treatment, range, clipId) {
  const originalStartUs = resolveTextAudioAnchorTimeUs(composition, clipId, Number(track.startUs));
  const originalEndUs = originalStartUs + Number(track.durationUs);
  const overlapStartUs = Math.max(originalStartUs, Number(range.startUs));
  const overlapEndUs = Math.min(originalEndUs, Number(range.endUs));
  if (overlapEndUs <= overlapStartUs) return null;
  const sourceOffsetUs = overlapStartUs - originalStartUs;
  const playbackRate = Number(track.playbackRate ?? 1);
  const originalFadeInUs = Number(track.fadeInUs) || 0;
  const originalFadeOutUs = Number(track.fadeOutUs) || 0;
  return {
    ...track,
    clipStartUs: originalStartUs,
    clipEndUs: originalEndUs,
    globalStartUs: overlapStartUs,
    startUs: overlapStartUs - Number(range.startUs),
    sourceInUs: Number(track.sourceInUs) + Math.round(sourceOffsetUs * playbackRate),
    durationUs: overlapEndUs - overlapStartUs,
    fadeInUs: Math.max(0, originalFadeInUs - sourceOffsetUs),
    fadeOutUs: overlapEndUs === originalEndUs ? Math.min(originalFadeOutUs, overlapEndUs - overlapStartUs) : 0,
    clipId: String(clipId),
    envelope: (treatment?.envelope || []).map((point) => ({
      timeUs: Number(point.time_us),
      gain: Number(point.gain),
    })).sort((left, right) => left.timeUs - right.timeUs),
    ducking: treatment?.ducking ? {
      voiceClipIds: Array.isArray(treatment.ducking.voice_clip_ids) ? treatment.ducking.voice_clip_ids.map(String) : [],
      targetGain: Number(treatment.ducking.target_gain),
      attackUs: Number(treatment.ducking.attack_us),
      releaseUs: Number(treatment.ducking.release_us),
    } : null,
  };
}

export function collectReferencedAssets(composition) {
  const allAssets = Array.isArray(composition.assets) ? composition.assets : [];
  const byId = new Map();
  for (const clip of composition.video_clips || []) {
    byId.set(String(clip.asset_id || ""), "video");
  }
  for (const clip of composition.image_clips || []) {
    const id = String(clip.asset_id || "");
    if (byId.has(id) && byId.get(id) !== "image") fail("Un identifiant de média est partagé entre plusieurs types incompatibles.");
    byId.set(id, "image");
  }
  for (const sequencer of composition.image_sequencers || []) {
    for (const slot of sequencer?.slots || []) {
      if (slot?.asset_id === null || slot?.asset_id === undefined) continue;
      const id = String(slot.asset_id);
      if (byId.has(id) && byId.get(id) !== "image") fail("Un slot de séquenceur référence un média d’un type incompatible.");
      byId.set(id, "image");
    }
  }
  for (const clip of composition.quiz_clips || []) {
    if (!clip.clue_asset_id) continue;
    const id = String(clip.clue_asset_id || "");
    if (byId.has(id) && byId.get(id) !== "image") fail("L’indice d’un quiz référence un média d’un type incompatible.");
    byId.set(id, "image");
  }
  for (const clip of composition.audio_clips || []) {
    const id = String(clip.asset_id || "");
    if (byId.has(id) && byId.get(id) !== "audio") fail("Un identifiant de média est partagé entre plusieurs types incompatibles.");
    byId.set(id, "audio");
  }

  const referenced = new Map();
  for (const [assetId, expectedKind] of byId) {
    if (!/^[a-zA-Z0-9._-]{1,100}$/u.test(assetId)) fail("Un clip référence un identifiant de média invalide.");
    const matches = allAssets.filter((asset) => asset.asset_id === assetId);
    if (matches.length !== 1) fail("Un clip référence un média absent ou dupliqué.");
    const asset = matches[0];
    if (asset.kind !== expectedKind) fail("Un clip pointe vers un type de média incompatible.");
    if (!Number.isSafeInteger(Number(asset.duration_us)) || Number(asset.duration_us) <= 0) {
      fail("La durée d’un média référencé est invalide.");
    }
    referenced.set(assetId, asset);
  }

  for (const [key, expectedKind] of [["video_clips", "video"], ["audio_clips", "audio"]]) {
    for (const clip of composition[key] || []) {
      const startUs = Number(clip.start_us), sourceInUs = Number(clip.source_in_us), durationUs = Number(clip.duration_us);
      const playbackRate = key === "video_clips"
        ? Number(composition.video_playback_rates?.[String(clip.clip_id)] ?? 1)
        : 1;
      const asset = referenced.get(String(clip.asset_id || ""));
      if (!asset || !Number.isSafeInteger(startUs) || !Number.isSafeInteger(sourceInUs)
        || !Number.isSafeInteger(durationUs) || startUs < 0 || sourceInUs < 0 || durationUs < 1
        || !Number.isFinite(playbackRate) || playbackRate < 0.25 || playbackRate > 4
        || sourceInUs + Math.round(durationUs * playbackRate) > Number(asset.duration_us)
        || asset.kind !== expectedKind) {
        fail("Les bornes ou le média source d’un clip sont invalides.");
      }
    }
  }
  for (const clip of composition.image_clips || []) {
    const startUs = Number(clip.start_us), durationUs = Number(clip.duration_us);
    const asset = referenced.get(String(clip.asset_id || ""));
    if (!asset || !Number.isSafeInteger(startUs) || !Number.isSafeInteger(durationUs)
      || startUs < 0 || durationUs < 1 || asset.kind !== "image") {
      fail("Les bornes ou le média source d’un clip image sont invalides.");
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

async function runTool(program, args, { signal, timeoutMs = MAX_RENDER_WALL_TIME_MS, maxOutput = 2 * 1024 * 1024 } = {}) {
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
  reader.on("line", (line) => {
    let command;
    try { command = JSON.parse(line); }
    catch { command = { type: "invalid" }; }
    if (command.type === "cancel") controller.abort();
  });
  reader.on("close", () => controller.abort());
  signal.addEventListener("abort", () => reader.close(), { once: true });
  return () => reader.close();
}

async function prepare(args, runtime, desktop) {
  const manifestFile = await realpath(args.manifest);
  const manifestStat = await stat(manifestFile);
  if (!manifestStat.isFile() || manifestStat.size < 2 || manifestStat.size > 20 * 1024 * 1024) {
    fail("Le manifeste du montage est absent, vide ou supérieur à 20 Mio.");
  }
  const manifestBytes = await readFile(manifestFile);
  const composition = JSON.parse(manifestBytes.toString("utf8"));
  const isPreview = args.previewStartUs !== null;
  validateCompositionReadiness(composition, { preview: isPreview, motionCache: args.motionCache });
  const projectId = safeComponent(composition.project_id, "L’identifiant du projet");
  const compositionId = safeComponent(composition.composition_id, "L’identifiant du montage");
  const renderRoot = await realpath(path.join(desktop.path, "editing-studio"));
  const compositionRoot = await realpath(path.join(renderRoot, projectId, "compositions", compositionId));
  assertInside(renderRoot, compositionRoot, "Le dossier du montage");
  const resolvedPaths = {};
  for (const key of ["raw", "output", "report"]) {
    const candidate = path.resolve(args[key]);
    if (!isPathInside(compositionRoot, candidate)) {
      fail("Les fichiers du rendu doivent rester dans le dossier du montage.");
    }
    const parent = await realpath(path.dirname(candidate));
    assertInside(compositionRoot, parent, "La sortie du rendu");
    resolvedPaths[key] = path.join(parent, path.basename(candidate));
  }
  if (args.motionCache) {
    const expectedDirectory = path.join(compositionRoot, ".cache", "motion");
    const expectedStem = /^[0-9a-f]{64}$/iu;
    if (!samePathOnDisk(path.dirname(resolvedPaths.output), expectedDirectory)
      || !expectedStem.test(path.basename(resolvedPaths.output, ".mp4"))
      || path.basename(resolvedPaths.raw, ".h264") !== path.basename(resolvedPaths.output, ".mp4")
      || path.basename(resolvedPaths.report).replace(/\.report\.json$/iu, "") !== path.basename(resolvedPaths.output, ".mp4")) {
      fail("Le mode cache motion exige des sorties SHA-256 dans .cache/motion du montage.");
    }
  }
  for (const output of [resolvedPaths.raw, resolvedPaths.output, resolvedPaths.report]) {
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
  const clips = ["video_clips", "image_clips", "text_clips", "quiz_clips", "audio_clips"].flatMap((key) => composition[key] || []);
  const durationUs = calculateCompositionDurationUs(composition);
  try { validateRenderSourceDimensions(width, height); }
  catch (error) { fail(error instanceof Error ? error.message : "Les dimensions source du montage sont invalides."); }
  if (!isPreview && (width < 360 || height < 360)) {
    fail("L’export final doit mesurer au moins 360 px de chaque côté.");
  }
  if (!Number.isInteger(fpsNum) || !Number.isInteger(fpsDen) || fpsNum < 1 || fpsDen < 1 || fps > 60) {
    fail("La cadence du rendu doit être comprise entre 1 et 60 images par seconde.");
  }
  const frameRange = isPreview
    ? calculateFrameRange(durationUs, fpsNum, fpsDen, { startUs: args.previewStartUs, endUs: args.previewEndUs, sourceDurationUs: args.previewSourceDurationUs, frameTimesUs: args.previewFrameTimesUs })
    : args.motionCacheRangeStartUs !== null
      ? calculateFrameRange(durationUs, fpsNum, fpsDen, {
        startUs: args.motionCacheRangeStartUs,
        endUs: args.motionCacheRangeEndUs,
        frameTimesUs: [],
        maxRangeUs: durationUs,
      })
      : calculateFrameRange(durationUs, fpsNum, fpsDen);
  const costProfile = composition.text_audio?.creative?.cost_profile ?? "balanced";
  const previewShortSideByProfile = { light: 360, balanced: 450, cinematic: 540 };
  if (!Object.hasOwn(previewShortSideByProfile, costProfile)) {
    fail("Le profil de coût de l’aperçu est inconnu.");
  }
  const previewShortSidePx = args.previewMaxShortSidePx !== null
    ? args.previewMaxShortSidePx
    : previewShortSideByProfile[costProfile];
  if (args.previewMaxShortSidePx !== null && ![144, 240, 360, 450, 540].includes(args.previewMaxShortSidePx)) {
    fail("La résolution de preview demandée doit valoir 144, 240, 360, 450 ou 540 px.");
  }
  const output = renderOutputDimensions(width, height, isPreview, {
    maxShortSidePx: previewShortSidePx,
    allowWorkingTiers: args.previewMaxShortSidePx !== null,
  });
  const { frameStart, frameEnd, frameCount } = frameRange;
  const durationSeconds = frameCount * fpsDen / fpsNum;
  const expectedVideoBytes = Math.ceil(output.width * output.height * fps * 0.24 * durationSeconds / 8 * 1.25);
  const targetFrameBytes = frameRange.frameTimesUs.length * output.width * output.height * 4;
  if (!Number.isSafeInteger(frameCount) || frameCount < 1 || frameCount > MAX_FRAMES || durationSeconds > MAX_RENDER_SECONDS) {
    fail("La durée du rendu doit être comprise entre une image et 60 minutes.");
  }
  if (!Number.isSafeInteger(expectedVideoBytes) || expectedVideoBytes > MAX_RENDER_UPLOAD_BYTES * 0.8) {
    fail("Le flux H.264 temporaire estimé dépasserait la limite de 1 Gio. Réduis la résolution ou la durée du montage.");
  }
  if (new Set(clips.map((clip) => clip.clip_id)).size !== clips.length) fail("Les identifiants des clips doivent être uniques.");
  validateVideoTrackOverlaps(composition);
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
  for (const clip of composition.quiz_clips || []) {
    const startUs = Number(clip.start_us), durationUs = Number(clip.duration_us);
    const draft = clip.draft || {};
    const draftDuration = Number(draft.durationSeconds ?? draft.duration_seconds);
    const correctIndex = Number(draft.correctIndex ?? draft.correct_index);
    if (!Number.isSafeInteger(startUs) || startUs < 0 || !Number.isSafeInteger(durationUs)
      || durationUs !== draftDuration * 1_000_000 || draftDuration < 5 || draftDuration > 15
      || typeof draft.question !== "string" || !Array.isArray(draft.options) || draft.options.length !== 3
      || !Number.isSafeInteger(correctIndex) || correctIndex < 0 || correctIndex > 2
      || !/^#[0-9a-f]{6}$/iu.test(String(clip.background_color || ""))
      || !/^#[0-9a-f]{6}$/iu.test(String(clip.accent_color || ""))
      || !/^#[0-9a-f]{6}$/iu.test(String(clip.secondary_color || ""))) {
      fail("Les paramètres ou la durée du clip quiz sont invalides.");
    }
    if (clip.clue_asset_id) {
      const clue = assets.get(String(clip.clue_asset_id));
      if (!clue || clue.kind !== "image") fail("L’indice du quiz ne référence pas une image importée.");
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
  const requiredBytes = Math.max(1024 ** 3, expectedVideoBytes * 4 + targetFrameBytes + 256 * 1024 ** 2);
  if (!Number.isFinite(availableBytes) || availableBytes < requiredBytes) {
    fail("Le profil Desktop ne dispose pas de l’espace libre nécessaire pour le flux temporaire, le MP4 et sa vérification.");
  }
  return {
    composition,
    assets,
    paths: { ...resolvedPaths, h264: resolvedPaths.raw, manifestSha256: sha256(manifestBytes), startedAt: new Date().toISOString() },
    width: output.width, height: output.height, sourceWidth: width, sourceHeight: height,
    renderScale: output.scale, fpsNum, fpsDen, fps, durationUs, durationSeconds, frameCount, expectedVideoBytes, targetFrameBytes,
    range: frameRange, isPreview, previewShortSidePx,
    motionCache: args.motionCache,
    renderRoot,
  };
}

async function collectAudioTracks(prepared, runtime, signal) {
  const tracks = [];
  const probeCache = new Map();
  const isTrackMuted = createTrackMutePredicate(prepared.composition);
  const treatments = new Map((prepared.composition.text_audio?.audio || [])
    .map((treatment) => [String(treatment.clip_id || ""), treatment]));
  const applyTreatment = (track, clipId) => {
    const treatment = treatments.get(String(clipId));
    return cropAudioTrackToRange(track, prepared.composition, treatment, prepared.range, clipId);
  };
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
    if (isTrackMuted(clip)) continue;
    const asset = prepared.assets.get(clip.asset_id);
    if (await audioStream(asset)) {
      const track = applyTreatment({
        path: asset.path, startUs: Number(clip.start_us), sourceInUs: Number(clip.source_in_us),
        durationUs: Number(clip.duration_us), gain: 1, fadeInUs: 0, fadeOutUs: 0,
        playbackRate: Number(prepared.composition.video_playback_rates?.[String(clip.clip_id)] ?? 1),
        kind: "source_video", assetId: asset.asset_id,
      }, clip.clip_id);
      if (track) tracks.push(track);
    }
  }
  for (const clip of prepared.composition.audio_clips || []) {
    if (isTrackMuted(clip)) continue;
    const asset = prepared.assets.get(clip.asset_id);
    if (!await audioStream(asset)) fail("La piste « " + asset.name + " » ne contient plus d’audio décodable.");
    const track = applyTreatment({
      path: asset.path, startUs: Number(clip.start_us), sourceInUs: Number(clip.source_in_us),
      durationUs: Number(clip.duration_us), gain: Number(clip.gain),
      playbackRate: 1,
      fadeInUs: Number(clip.fade_in_us), fadeOutUs: Number(clip.fade_out_us),
      kind: clip.kind, assetId: asset.asset_id,
    }, clip.clip_id);
    if (track) tracks.push(track);
  }
  if (tracks.length > 48) fail("Le rendu accepte au plus 48 clips audio à la fois.");
  return tracks;
}

function ffmpegExpression(expression) {
  return expression.replaceAll(",", "\\,");
}

function envelopeExpression(track) {
  const points = track.envelope || [];
  if (!points.length) return "1";
  const globalTime = "(t+" + formatSeconds(track.globalStartUs ?? track.startUs) + ")";
  let expression = Number(points[points.length - 1].gain).toFixed(6);
  for (let index = points.length - 2; index >= 0; index -= 1) {
    const left = points[index], right = points[index + 1];
    const span = Math.max(1, right.timeUs - left.timeUs);
    const delta = Number(right.gain) - Number(left.gain);
    const value = Number(left.gain).toFixed(6) + "+(" + delta.toFixed(6) + ")*(" + globalTime
      + "-" + formatSeconds(left.timeUs) + ")/" + formatSeconds(span);
    expression = "if(lt(" + globalTime + "," + formatSeconds(right.timeUs) + ")," + value + "," + expression + ")";
  }
  return "if(lt(" + globalTime + "," + formatSeconds(points[0].timeUs) + "),"
    + Number(points[0].gain).toFixed(6) + "," + expression + ")";
}

function duckingExpression(track, tracks) {
  const ducking = track.ducking;
  if (!ducking || !(ducking.voiceClipIds || []).length) return "1";
  const voices = new Map(tracks.map((candidate) => [candidate.clipId, candidate]));
  const target = Number(ducking.targetGain);
  const attack = Math.max(0, Number(ducking.attackUs));
  const release = Math.max(0, Number(ducking.releaseUs));
  const expressions = ducking.voiceClipIds.map((voiceId) => voices.get(voiceId)).filter(Boolean).map((voice) => {
    const start = Number(voice.clipStartUs ?? voice.startUs);
    const end = Number(voice.clipEndUs ?? (start + voice.durationUs));
    const time = "(t+" + formatSeconds(track.globalStartUs ?? track.startUs) + ")";
    const attackDuration = Math.min(attack, Math.max(0, end - start));
    const attackEnd = start + attackDuration;
    const releaseEnd = end + release;
    const reached = attack > 0
      ? 1 + (target - 1) * attackDuration / attack
      : target;
    const held = "if(lt(" + time + "," + formatSeconds(start) + "),1,";
    const attackValue = attack > 0
      ? "if(lt(" + time + "," + formatSeconds(attackEnd) + "),1+(" + (target - 1).toFixed(6)
        + ")*(" + time + "-" + formatSeconds(start) + ")/" + formatSeconds(attack) + ","
      : "";
    const releaseValue = release > 0
      ? "if(lt(" + time + "," + formatSeconds(releaseEnd) + ")," + reached.toFixed(6) + "+(1-"
        + reached.toFixed(6) + ")*(" + time + "-" + formatSeconds(end) + ")/" + formatSeconds(release) + ",1)"
      : "1";
    const during = "if(lt(" + time + "," + formatSeconds(end) + ")," + target.toFixed(6) + "," + releaseValue + ")";
    return held + attackValue + during + (attack > 0 ? "))" : ")");
  });
  return expressions.reduce((result, expression) => result === "1"
    ? expression
    : "min(" + result + "," + expression + ")", "1");
}

export function audioFilter(tracks, duration) {
  const chains = [];
  tracks.forEach((track, index) => {
    const playbackRate = Number(track.playbackRate ?? 1);
    if (!Number.isFinite(playbackRate) || playbackRate < 0.25 || playbackRate > 4) {
      fail("La vitesse de lecture audio/vidéo doit rester comprise entre 0,25× et 4×.");
    }
    const gainExpression = Number(track.gain).toFixed(6) + "*(" + envelopeExpression(track) + ")*("
      + duckingExpression(track, tracks) + ")";
    const pieces = [
      "atrim=start=" + formatSeconds(track.sourceInUs) + ":duration=" + formatSeconds(track.durationUs * playbackRate),
      "asetpts=PTS-STARTPTS",
    ];
    let tempo = playbackRate;
    while (tempo < 0.5) {
      pieces.push("atempo=0.5");
      tempo *= 2;
    }
    while (tempo > 2) {
      pieces.push("atempo=2");
      tempo /= 2;
    }
    if (Math.abs(tempo - 1) > 0.000001) pieces.push("atempo=" + tempo.toFixed(6));
    pieces.push("volume='" + ffmpegExpression(gainExpression) + "':eval=frame");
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

export function parseAudioAnalysis(stderr) {
  const find = (pattern) => {
    const match = String(stderr).match(pattern);
    return match ? Number(match[1]) : null;
  };
  return {
    integratedLoudnessLufs: find(/\bI:\s*(-?\d+(?:\.\d+)?)\s*LUFS\b/u),
    loudnessRangeLu: find(/\bLRA:\s*(\d+(?:\.\d+)?)\s*LU\b/u),
    truePeakDbfs: find(/\bTrue peak:\s*(-?\d+(?:\.\d+)?)\s*dBFS\b/u),
    source: "ebur128_post_encode_mix",
  };
}

async function muxAndVerify(prepared, audioTracks, runtime, signal, rendererReceipt, runId) {
  const { composition, paths, width, height, fpsNum, fpsDen, fps, durationSeconds, frameCount, range } = prepared;
  const rawVideoStatBeforeMux = await stat(paths.h264);
  if (!rawVideoStatBeforeMux.isFile() || rawVideoStatBeforeMux.size < 1 || rawVideoStatBeforeMux.size > MAX_RENDER_UPLOAD_BYTES) {
    fail("Le flux WebCodecs H.264 Annex B est vide ou dépasse 24 Gio.");
  }
  const audioDuration = durationSeconds.toFixed(6);
  const args = [
    "-hide_banner", "-loglevel", "error", "-nostdin", "-y",
    "-f", "h264", "-framerate", fpsNum + "/" + fpsDen, "-i", paths.h264,
  ];
  for (const track of audioTracks) args.push("-i", track.path);
  args.push("-map", "0:v:0", "-frames:v", String(frameCount));
  if (audioTracks.length) args.push("-filter_complex", audioFilter(audioTracks, audioDuration), "-map", "[mix]");
  else args.push("-an");
  // WebCodecs Annex B packets can carry bitstream timing that disagrees with
  // the composition cadence. Stream copy preserves that timing, so assign
  // explicit presentation timestamps at the requested rational frame rate.
  const frameTimestamp = `N*${fpsDen}/(${fpsNum}*TB)`;
  args.push(
    "-c:v", "copy",
    "-bsf:v", `setts=pts=${frameTimestamp}:dts=${frameTimestamp}:duration=${fpsDen}/(${fpsNum}*TB)`,
    "-video_track_timescale", String(fpsNum),
    "-r", fpsNum + "/" + fpsDen,
    "-fps_mode", "cfr",
    "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
    ...(audioTracks.length ? ["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"] : []),
    "-t", audioDuration,
    "-movflags", "+faststart",
    "-metadata", "encoder=Track Content Studio · PixiJS 8 / WebGL 2 / WebCodecs H.264 Annex B",
    "-metadata", "comment=Composition " + composition.composition_id + " revision " + composition.revision + "; WebCodecs H.264 stream copy",
    "-threads", prepared.motionCache ? "1" : "2",
    paths.output,
  );
  emit("progress", { progress: "Assemblage de la vidéo et mixage audio…" });
  await writeCanvasRendererDiagnostic("studio_render_mux_started", { run_id: runId, frame_count: frameCount, audio_tracks: audioTracks.length });
  await runTool(runtime.ffmpeg, args, { signal, timeoutMs: MAX_RENDER_WALL_TIME_MS, maxOutput: 1_000_000 });
  await writeCanvasRendererDiagnostic("studio_render_mux_completed", { run_id: runId, output_bytes: (await stat(paths.output)).size });
  const probe = await probeJson(runtime, paths.output, ["-count_frames", "-show_streams", "-show_format"], signal);
  const video = probe.streams?.find((stream) => stream.codec_type === "video");
  const audio = probe.streams?.find((stream) => stream.codec_type === "audio");
  if (!video || video.codec_name !== "h264") fail("Le MP4 assemblé ne correspond pas au codec H.264 attendu.");
  try {
    validateRenderedDimensions(Number(video.width), Number(video.height), width, height, prepared.isPreview, prepared.previewShortSidePx);
  } catch (error) {
    fail(error instanceof Error ? error.message : "Le MP4 assemblé ne correspond pas aux dimensions préparées.");
  }
  if (video.pix_fmt !== "yuv420p") fail("Le flux H.264 utilise un format de pixels non validé (" + (video.pix_fmt || "inconnu") + ").");
  if (video.color_primaries !== "bt709" || video.color_transfer !== "bt709"
    || video.color_space !== "bt709" || video.color_range !== "tv") {
    fail("Le MP4 n’annonce pas le profil couleur SDR BT.709 limité attendu.");
  }
  const videoFps = parseStreamFrameRate(video);
  if (Math.abs(videoFps - fps) > 0.0001) {
    fail(`La cadence du MP4 assemblé ne correspond pas à la composition (moyenne ${video.avg_frame_rate || "inconnue"}, nominale ${video.r_frame_rate || "inconnue"}, attendue ${fpsNum}/${fpsDen}).`);
  }
  const outputFrames = Number(video.nb_read_frames || video.nb_frames || 0);
  if (!Number.isFinite(outputFrames) || outputFrames !== frameCount) {
    fail("Le MP4 ne contient pas le nombre complet d’images attendu par la composition.");
  }
  let outputDuration;
  try {
    outputDuration = validateRenderedDuration(video.duration, probe.format?.duration, durationSeconds, fps);
  } catch (error) {
    fail(error instanceof Error ? error.message : "La durée du MP4 assemblé ne correspond pas à la composition.");
  }
  if (audioTracks.length && (!audio || audio.codec_name !== "aac"
    || Number(audio.sample_rate) !== 48000 || Number(audio.channels) !== 2)) {
    fail("Le MP4 assemblé ne contient pas le mix AAC stéréo 48 kHz attendu.");
  }
  if (!audioTracks.length && audio) fail("Le MP4 contient une piste audio inattendue.");
  emit("progress", { progress: "Vérification complète du décodage audio et vidéo…" });
  await writeCanvasRendererDiagnostic("studio_render_full_decode_started", { run_id: runId });
  const quizVisualProbes = resolveQuizVisualProbeFrames(composition, range, fpsNum, fpsDen);
  const quizProbeFrameIndices = [...new Set(quizVisualProbes.map((probe) => probe.frameIndex))];
  const decodeArgs = [
    "-hide_banner", "-loglevel", quizProbeFrameIndices.length ? "info" : "error", "-nostdin", "-xerror",
    "-threads", prepared.motionCache ? "1" : "2",
    "-filter_threads", prepared.motionCache ? "1" : "2",
    "-i", paths.output,
  ];
  if (quizProbeFrameIndices.length) {
    const selection = quizProbeFrameIndices.map((frame) => `eq(n\\,${frame})`).join("+");
    decodeArgs.push(
      "-vf", `select=${selection},signalstats,metadata=print`,
      "-fps_mode", "passthrough", "-frames:v", String(quizProbeFrameIndices.length),
    );
  }
  decodeArgs.push("-f", "null", "-");
  const fullDecode = await runTool(runtime.ffmpeg, decodeArgs, {
    signal,
    timeoutMs: MAX_RENDER_WALL_TIME_MS,
    maxOutput: 1_000_000,
  });
  let quizVisualChecks = [];
  if (quizProbeFrameIndices.length) {
    const measuredFrames = parseQuizFrameSignalStats(`${fullDecode.stdout}\n${fullDecode.stderr}`);
    if (measuredFrames.length !== quizProbeFrameIndices.length) {
      fail("Le rendu n’a pas fourni les mesures de pixels attendues pour les QuizClip visibles.");
    }
    const statsByFrameIndex = new Map(quizProbeFrameIndices.map((frameIndex, index) => [frameIndex, measuredFrames[index]]));
    quizVisualChecks = quizVisualProbes.map((probe) => ({
      ...probe,
      ...statsByFrameIndex.get(probe.frameIndex),
    }));
    const blankQuiz = quizVisualChecks.find(isQuizFrameVisuallyBlank);
    if (blankQuiz) {
      fail(`La frame de contrôle du QuizClip « ${blankQuiz.clipId} » est presque noire à ${blankQuiz.timeUs} µs (YAVG=${blankQuiz.yAvg}, YMAX=${blankQuiz.yMax}); le cache n’est pas validé.`);
    }
    await writeCanvasRendererDiagnostic("studio_render_quiz_visual_checks_completed", {
      run_id: runId,
      count: quizVisualChecks.length,
      checks: quizVisualChecks.map(({ clipId, timeUs, yAvg, yMax }) => ({ clip_id: clipId, time_us: timeUs, y_avg: yAvg, y_max: yMax })),
    });
  }
  await writeCanvasRendererDiagnostic("studio_render_full_decode_completed", { run_id: runId });
  let audioAnalysis = null;
  if (audioTracks.length) {
    emit("progress", { progress: "Mesure du mix audio encodé…" });
    const analysis = await runTool(runtime.ffmpeg, [
      "-hide_banner", "-nostats", "-nostdin",
      "-threads", prepared.motionCache ? "1" : "2",
      "-filter_threads", prepared.motionCache ? "1" : "2",
      "-i", paths.output,
      "-filter_complex", "ebur128=peak=true", "-f", "null", "-",
    ], { signal, timeoutMs: MAX_RENDER_WALL_TIME_MS, maxOutput: 1_000_000 });
    audioAnalysis = parseAudioAnalysis(analysis.stderr);
  }
  const targetFrames = [];
  if (range.frameTimesUs.length) {
    await writeCanvasRendererDiagnostic("studio_render_target_frames_started", { run_id: runId, count: range.frameTimesUs.length });
    const frameDirectory = path.join(path.dirname(paths.output), "frames");
    await mkdir(frameDirectory, { recursive: true });
    const requestedTargetFrames = range.frameTimesUs.map((timeUs) => {
      const sourceFrame = Math.floor(timeUs * fpsNum / (1_000_000 * fpsDen));
      const relativeFrame = sourceFrame - range.frameStart;
      if (relativeFrame < 0 || relativeFrame >= frameCount) fail("Une image ciblée tombe hors du flux vidéo rendu.");
      return { timeUs, relativeFrame };
    });
    const uniqueTargetFrames = [...new Set(requestedTargetFrames.map(({ relativeFrame }) => relativeFrame))];
    const selection = uniqueTargetFrames.map((frame) => `eq(n\\,${frame})`).join("+");
    await writeCanvasRendererDiagnostic("studio_render_target_frame_extract_started", {
      run_id: runId,
      frame_indices: uniqueTargetFrames,
      extraction: "single-ffmpeg-decode",
    });
    await runTool(runtime.ffmpeg, [
      "-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i", paths.output,
      "-vf", `select=${selection}`, "-vsync", "0", "-frames:v", String(uniqueTargetFrames.length),
      "-start_number", "1", path.join(frameDirectory, "frame-%03d.png"),
    ], { signal, timeoutMs: 120_000, maxOutput: 1_000_000 });
    await writeCanvasRendererDiagnostic("studio_render_target_frame_extract_completed", {
      run_id: runId,
      unique_frames: uniqueTargetFrames.length,
    });
    for (let index = 0; index < range.frameTimesUs.length; index += 1) {
      const { timeUs, relativeFrame } = requestedTargetFrames[index];
      const extractedIndex = uniqueTargetFrames.indexOf(relativeFrame) + 1;
      const framePath = path.join(frameDirectory, "frame-" + String(extractedIndex).padStart(3, "0") + ".png");
      const frameStat = await stat(framePath);
      if (!frameStat.isFile() || frameStat.size < 1) fail("Une image ciblée du preview est vide.");
      targetFrames.push({ timeUs, frameIndex: relativeFrame, path: framePath, sizeBytes: frameStat.size, sha256: await hashFile(framePath) });
    }
    await writeCanvasRendererDiagnostic("studio_render_target_frames_completed", { run_id: runId, count: targetFrames.length });
  }
  const rawVideoStat = await stat(paths.h264);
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
    videoClipVariations: summarizeAppliedVideoVariations(composition),
    sourceAssets: [...prepared.assets.values()].map((asset) => ({
      assetId: asset.asset_id,
      name: asset.name,
      sha256: asset.sha256,
      sizeBytes: asset.size,
    })),
    resolution: {
      width,
      height,
      sourceWidth: prepared.sourceWidth,
      sourceHeight: prepared.sourceHeight,
      renderScale: prepared.renderScale,
    },
    frameRate: { numerator: fpsNum, denominator: fpsDen },
    color: { primaries: "bt709", transfer: "bt709", matrix: "bt709", range: "limited" },
    frameCount,
    durationSeconds: outputDuration,
    requestedRange: {
      startUs: range.requestedStartUs,
      endUs: range.requestedEndUs,
      renderedStartUs: range.startUs,
      renderedEndUs: range.endUs,
    },
    targetFrames,
    quizVisualChecks,
    engine: {
      id: "pixi_webcodecs",
      version: `PixiJS ${rendererReceipt.pixiVersion} / WebCodecs ${rendererReceipt.encoder.codec}`,
      renderer: "WebGL 2",
      codec: "h264",
      bitstreamFormat: "annexb",
    },
    renderEngine: "PixiJS 8.19.0 / WebGL 2; WebCodecs H.264 Baseline Annex B",
    renderSurface: rendererReceipt.surface,
    renderMode: rendererReceipt.renderMode,
    renderTargetId: rendererReceipt.targetId,
    rendererHostTargetId: rendererReceipt.rendererHostTargetId,
    rendererVisibilityState: rendererReceipt.visibilityState,
    pixiVersion: rendererReceipt.pixiVersion,
    webglBackend: rendererReceipt.backend,
    rendererEncoder: {
      codec: rendererReceipt.codec,
      config: rendererReceipt.encoder,
      hardwareAccelerationRequested: rendererReceipt.hardwareAccelerationRequested,
      hardwareAccelerationSelected: rendererReceipt.hardwareAccelerationSelected,
    },
    encoder: {
      codec: video.codec_name,
      backend: "WebCodecs",
      profile: rendererReceipt.encoder.codec,
      bitstreamFormat: rendererReceipt.bitstreamFormat,
      targetBitrate: rendererReceipt.encoder.bitrate,
      hardwareAccelerationRequested: rendererReceipt.hardwareAccelerationRequested,
      hardwareAccelerationSelected: rendererReceipt.hardwareAccelerationSelected,
      videoMuxMode: "copy",
    },
    audioTracks: audioTracks.map((track) => ({
      assetId: track.assetId,
      kind: track.kind,
      startUs: track.startUs,
      sourceInUs: track.sourceInUs,
      durationUs: track.durationUs,
      playbackRate: Number(track.playbackRate ?? 1),
      gain: track.gain,
      fadeInUs: track.fadeInUs,
      fadeOutUs: track.fadeOutUs,
      envelope: track.envelope,
      ducking: track.ducking,
    })),
    audioAnalysis,
    renderedVideo: {
      path: paths.output,
      sizeBytes: (await stat(paths.output)).size,
      sha256: await hashFile(paths.output),
      codec: video.codec_name,
      pixelFormat: video.pix_fmt,
      frameRate: video.avg_frame_rate || video.r_frame_rate,
    },
    rawH264: {
      sizeBytes: rawVideoStat.size,
      sha256: await hashFile(paths.h264),
      codec: "h264",
      bitstreamFormat: "annexb",
      profile: rendererReceipt.encoder.codec,
    },
    ffprobeVersion,
    startedAt: paths.startedAt,
    completedAt: new Date().toISOString(),
    status: "completed",
  };
  await writeFile(paths.report, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
  await writeCanvasRendererDiagnostic("studio_render_report_written", { run_id: runId, frame_count: frameCount, target_frames: targetFrames.length });
  await rm(paths.h264, { force: true });
  return report;
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  cleanupPaths = [];
  const desktop = resolveDesktopDataRoot();
  if (!desktop.ready) fail(desktop.reason || "Stockage Desktop indisponible.");
  const runtime = resolveRuntime();
  const controller = new AbortController();
  const stopReadingCommands = readCommands(controller);
  const runId = args.runId;
  const composition = JSON.parse(await readFile(args.manifest, "utf8"));
  const memoryMiB = Number(composition.width) * Number(composition.height) > 2_073_600 ? 3072 : 2048;
  const resources = {
    profile: args.motionCache ? "motion-cache" : "render",
    memoryMiB,
    cpuThreads: args.motionCache ? 1 : 2,
    locks: ["heavy-render"],
  };
  try {
    await withResourceLease(resources, async () => {
    try {
      await writeCanvasRendererDiagnostic("studio_render_prepare_started", { run_id: runId, width: composition.width, height: composition.height });
      const prepared = await prepare(args, runtime, desktop);
      cleanupPaths = [prepared.paths.output, prepared.paths.report, prepared.paths.h264];
      await writeCanvasRendererDiagnostic("studio_render_prepare_completed", { run_id: runId, frame_count: prepared.frameCount, assets: prepared.assets.size, width: prepared.width, height: prepared.height });
      await writeCanvasRendererDiagnostic("studio_render_audio_scan_started", { run_id: runId });
      const audioTracks = await collectAudioTracks(prepared, runtime, controller.signal);
      await writeCanvasRendererDiagnostic("studio_render_audio_scan_completed", { run_id: runId, audio_tracks: audioTracks.length });
      const renderMode = desktopCanvasRenderMode();
      emit("ready", {
        runId,
        engine: { id: "pixi_webcodecs", version: "8.19.0" },
        surface: "canvas_renderer_cef",
        renderMode,
        resolution: { width: prepared.width, height: prepared.height },
        frameCount: prepared.frameCount,
        durationSeconds: prepared.durationSeconds,
        range: prepared.range,
        estimatedVideoBytes: prepared.expectedVideoBytes,
      });
      const rendererReceipt = await renderCompositionFramesInDesktopCef({
        prepared,
        rawPath: prepared.paths.h264,
        pixiBundlePath: path.join(ROOT, "native/track-content-desktop/src/editing_studio/pixi-studio.bundle.js"),
        creativeMotionRendererPath: path.join(ROOT, "native/track-content-desktop/src/editing_studio/creative-motion-renderer.js"),
        compositionRendererPath: path.join(ROOT, "native/track-content-desktop/src/editing_studio/composition-renderer.js"),
        clientPath: path.join(ROOT, "tools/studio-composition-render-client.js"),
        pagePath: path.join(ROOT, "tools/studio-composition-render-page.html"),
        signal: controller.signal,
        runId,
        motionCache: args.motionCache,
        onProgress: (frame, frames) => emit("progress", {
          runId,
          progress: `Rendu PixiJS CEF · image ${frame} sur ${frames}…`,
          frame,
          frames,
        }),
      });
      if (controller.signal.aborted) throw new Error("Rendu annulé.");
      const expectedSurface = "canvas_renderer_cef";
      if (!rendererReceipt || rendererReceipt.surface !== expectedSurface
        || rendererReceipt.backend !== "webgl2"
        || rendererReceipt.pixiVersion !== "8.19.0"
        || rendererReceipt.codec !== "h264"
        || rendererReceipt.bitstreamFormat !== "annexb"
        || !/^avc1\.4200(?:1e|1f|20|28|29|2a|32|33|34)$/iu.test(String(rendererReceipt.encoder?.codec || ""))
        || rendererReceipt.encoder?.avc?.format !== "annexb"
        || rendererReceipt.frameCount !== prepared.frameCount
        || rendererReceipt.width !== prepared.width
        || rendererReceipt.height !== prepared.height
        || rendererReceipt.fpsNum !== prepared.fpsNum
        || rendererReceipt.fpsDen !== prepared.fpsDen
        || rendererReceipt.startUs !== prepared.range.startUs
        || rendererReceipt.endUs !== prepared.range.endUs) {
        fail("La preuve du moteur WebGL 2/WebCodecs H.264 ne correspond pas au manifeste.");
      }
      const report = await muxAndVerify(prepared, audioTracks, runtime, controller.signal, rendererReceipt, runId);
      emit("complete", { runId, output: prepared.paths.output, report: prepared.paths.report, sha256: report.renderedVideo.sha256 });
    } catch (error) {
      controller.abort();
      for (const file of [args.output, args.report, args.raw]) await rm(file, { force: true }).catch(() => {});
      if (args.previewStartUs !== null) {
        await rm(path.join(path.dirname(args.output), "frames"), { recursive: true, force: true }).catch(() => {});
      }
      const message = error instanceof Error ? error.message : String(error);
      await writeCanvasRendererDiagnostic("studio_render_failed", { run_id: runId, error: message });
      emit("error", { runId, message });
      process.exitCode = message === "Rendu annulé." ? 2 : 1;
    }
  }, {
    signal: controller.signal,
    onWaiting: async () => {
      await writeCanvasRendererDiagnostic("studio_render_waiting_for_resources", { run_id: runId, memory_mib: resources.memoryMiB, cpu_threads: resources.cpuThreads });
      emit("waiting", { message: "Le scheduler attend la mémoire et le verrou de rendu…" });
    },
    onAcquired: () => {
      void writeCanvasRendererDiagnostic("studio_render_resources_acquired", { run_id: runId, memory_mib: resources.memoryMiB, cpu_threads: resources.cpuThreads });
      emit("resource", { message: "Ressources réservées pour le rendu." });
    },
    waitTimeoutMs: 30 * 60_000,
    });
  } finally {
    stopReadingCommands();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch(async (error) => {
    await Promise.all(cleanupPaths.map((file) => rm(file, { force: true }).catch(() => {})));
    emit("error", { message: error instanceof Error ? error.message : String(error) });
    process.exitCode = 1;
  });
}
