#!/usr/bin/env node
import { createHash, randomBytes } from "node:crypto";
import { constants as fsConstants } from "node:fs";
import {
  copyFile,
  lstat,
  mkdir,
  mkdtemp,
  readFile,
  realpath,
  rm,
  stat,
  statfs,
  writeFile,
} from "node:fs/promises";
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { createServer } from "node:http";
import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";
import { terminateProcessTree } from "./local-process.mjs";
import { resolveDesktopDataRoot } from "./hyperframes-native-runner.mjs";
import { renderOutputDimensions, validateRenderSourceDimensions, validateRenderedDimensions } from "./render-dimensions.mjs";
import { validateRenderedDuration } from "./render-duration.mjs";
import { makeSceneHtml as makeHyperFramesSceneHtml, MOTION_PATTERNS } from "./studio-hyperframes-scene.mjs";
import { projectImageSequencers } from "./studio-hyperframes-image-sequencer.mjs";
import { buildAudioMixPlan } from "./studio-hyperframes-audio.mjs";
import { summarizeAppliedVideoVariations } from "./studio-video-variations.mjs";
import { normalizeCodeMotionSpec } from "./studio-code-motion.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const EXPECTED_HYPERFRAMES_VERSION = "0.8.41";
const MiB = 1024 * 1024;
const MAX_MANIFEST_BYTES = 20 * MiB;
const MAX_ASSET_BYTES = 8 * 1024 ** 3;
const MAX_TOTAL_ASSET_BYTES = 32 * 1024 ** 3;
const MAX_RENDER_FRAMES = 216_000;
const MAX_RENDER_SECONDS = 3_600;
const MAX_RENDER_WALL_TIME_MS = 2 * 60 * 60_000;
const MAX_COMPOSITION_DURATION_US = 6 * 60 * 60 * 1_000_000;
// Aligné sur MAX_COMPOSITION_TRACKS du domaine Rust : garde-fou technique, pas une limite d'usage.
const MAX_COMPOSITION_TRACKS = 512;
const MAX_RENDER_BYTES = 24 * 1024 ** 3;
const MAX_PREVIEW_SECONDS = 180;
const MAX_PREVIEW_TARGETS = 120;
const MAX_HYPERFRAMES_AUDIO_OCCURRENCES = 48;
const MAX_HYPERFRAMES_MOTION_ELEMENTS = 128;
const MAX_HYPERFRAMES_MOTION_KEYS = 4_000;

function emit(type, fields = {}) {
  process.stdout.write(JSON.stringify({ type, ...fields }) + "\n");
}

function fail(message) {
  throw new Error(message);
}

export function parseArgs(argv) {
  const allowed = new Set([
    "--manifest", "--raw", "--output", "--report", "--run-id",
    "--preview-start-us", "--preview-end-us", "--preview-source-duration-us", "--preview-frame-times-us", "--preview-max-short-side-px",
    "--motion-cache-range-start-us", "--motion-cache-range-end-us",
  ]);
  const values = new Map();
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (!allowed.has(flag) || values.has(flag)) fail("Option du rendu de composition inconnue ou répétée : " + flag);
    const value = argv[index + 1];
    if (!value || value.startsWith("--")) fail("Valeur absente pour " + flag + ".");
    values.set(flag, value);
    index += 1;
  }
  let frameTimes = null;
  if (values.has("--preview-frame-times-us")) {
    try { frameTimes = JSON.parse(values.get("--preview-frame-times-us")); }
    catch { fail("La liste des images ciblées du preview est illisible."); }
  }
  const result = {
    manifest: values.get("--manifest"),
    raw: values.get("--raw"),
    output: values.get("--output"),
    report: values.get("--report"),
    runId: values.get("--run-id"),
    previewStartUs: values.has("--preview-start-us") ? Number(values.get("--preview-start-us")) : null,
    previewEndUs: values.has("--preview-end-us") ? Number(values.get("--preview-end-us")) : null,
    previewSourceDurationUs: values.has("--preview-source-duration-us") ? Number(values.get("--preview-source-duration-us")) : null,
    previewFrameTimesUs: frameTimes,
    previewMaxShortSidePx: values.has("--preview-max-short-side-px") ? Number(values.get("--preview-max-short-side-px")) : null,
    motionCacheRangeStartUs: values.has("--motion-cache-range-start-us") ? Number(values.get("--motion-cache-range-start-us")) : null,
    motionCacheRangeEndUs: values.has("--motion-cache-range-end-us") ? Number(values.get("--motion-cache-range-end-us")) : null,
  };
  if ([result.manifest, result.raw, result.output, result.report, result.runId].some((value) => !value)) {
    fail("Le manifeste, le flux temporaire, le MP4, le reçu et l’identifiant du rendu sont obligatoires.");
  }
  if (!/^[0-9a-f]{8}-[0-9a-f-]{27}$/iu.test(result.runId)) fail("L’identifiant du rendu est invalide.");
  const previewValues = [result.previewStartUs, result.previewEndUs, result.previewFrameTimesUs];
  if (previewValues.some((value) => value !== null) && previewValues.some((value) => value === null)) {
    fail("Les bornes et les images ciblées du preview doivent être fournies ensemble.");
  }
  const hasPreview = previewValues.some((value) => value !== null);
  if (result.previewSourceDurationUs !== null && !hasPreview) {
    fail("La durée source peut être fournie uniquement avec un preview ciblé.");
  }
  if (result.previewSourceDurationUs !== null
    && (!Number.isSafeInteger(result.previewSourceDurationUs) || result.previewSourceDurationUs < 1)) {
    fail("La durée source du preview est invalide.");
  }
  const motionCacheRange = [result.motionCacheRangeStartUs, result.motionCacheRangeEndUs];
  if (motionCacheRange.some((value) => value !== null)
    && (motionCacheRange.some((value) => !Number.isSafeInteger(value))
      || result.motionCacheRangeStartUs < 0
      || result.motionCacheRangeEndUs <= result.motionCacheRangeStartUs
      || result.previewStartUs !== null)) {
    fail("La plage utile du cache motion est invalide ou combinée à un preview ciblé.");
  }
  if (result.previewFrameTimesUs !== null
    && (!Array.isArray(result.previewFrameTimesUs)
      || result.previewFrameTimesUs.length > MAX_PREVIEW_TARGETS
      || result.previewFrameTimesUs.some((time) => !Number.isSafeInteger(time)))) {
    fail("La liste des images ciblées du preview est invalide ou trop longue.");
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

function inside(root, candidate, allowEqual = false) {
  const relative = path.relative(root, candidate);
  return (allowEqual && relative === "")
    || (relative !== "" && relative !== ".." && !relative.startsWith(".." + path.sep) && !path.isAbsolute(relative));
}

function assertInside(root, candidate, label, allowEqual = false) {
  if (!inside(root, candidate, allowEqual)) fail(label + " doit rester dans le dossier contrôlé du montage.");
}

function samePath(left, right) {
  const a = path.resolve(left);
  const b = path.resolve(right);
  return process.platform === "win32" ? a.toLowerCase() === b.toLowerCase() : a === b;
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

async function hashFile(file) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}

async function assertAbsent(file, label) {
  try {
    await lstat(file);
    fail(label + " existe déjà à l’emplacement réservé.");
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
  }
}

async function resolvePackagedRuntime() {
  if (process.platform !== "win32") fail("Le rendu HyperFrames Studio exige le runtime Desktop Windows empaqueté.");
  const configuredRoot = String(process.env.TRACK_CONTENT_DESKTOP_RUNTIME_DIR || "").trim();
  const expectedRuntimeRoots = [
    path.join(ROOT, "runtime"),
    path.join(ROOT, "native", "track-content-desktop", "runtime"),
  ];
  const runtimeRoot = path.resolve(configuredRoot || expectedRuntimeRoots[1]);
  const runtimeRootReal = await realpath(runtimeRoot);
  const acceptedRuntimeRoots = await Promise.all(expectedRuntimeRoots.map((candidate) => realpath(candidate).catch(() => "")));
  if (!acceptedRuntimeRoots.some((candidate) => candidate && samePath(candidate, runtimeRootReal))) {
    fail("Le runtime HyperFrames doit être celui livré avec cette installation Desktop.");
  }
  const expected = {
    node: path.join(runtimeRootReal, "node.exe"),
    hyperframesRoot: path.join(runtimeRootReal, "hyperframes"),
    engineRoot: path.join(runtimeRootReal, "hyperframes", "node_modules", "hyperframes"),
    enginePackage: path.join(runtimeRootReal, "hyperframes", "node_modules", "hyperframes", "package.json"),
    engineEntry: path.join(runtimeRootReal, "hyperframes", "node_modules", "hyperframes", "bin", "hyperframes.mjs"),
    engineBundle: path.join(runtimeRootReal, "hyperframes", "node_modules", "hyperframes", "dist", "cli.js"),
    browser: path.join(runtimeRootReal, "hyperframes", "chrome", "chrome-headless-shell.exe"),
    ffmpeg: path.join(runtimeRootReal, "ffmpeg.exe"),
    ffprobe: path.join(runtimeRootReal, "ffprobe.exe"),
    icuData: path.join(runtimeRootReal, "hyperframes", "chrome", "icudtl.dat"),
  };
  const runtimeNode = await realpath(expected.node).catch(() => "");
  const processNode = await realpath(process.execPath).catch(() => "");
  if (!runtimeNode || !processNode || !samePath(runtimeNode, processNode)) {
    fail("Le superviseur doit lui-même utiliser runtime/node.exe livré avec Desktop.");
  }
  for (const [label, file] of [
    ["CLI HyperFrames", expected.engineEntry],
    ["paquet HyperFrames", expected.enginePackage],
    ["bundle HyperFrames", expected.engineBundle],
    ["Chrome Headless Shell", expected.browser],
    ["FFmpeg", expected.ffmpeg],
    ["FFprobe", expected.ffprobe],
    ["Chrome ICU data", expected.icuData],
  ]) {
    const resolved = await realpath(file).catch(() => "");
    if (!resolved || !inside(runtimeRootReal, resolved)) fail(label + " doit provenir exclusivement du runtime Desktop livré.");
    const info = await lstat(file);
    if (!info.isFile() || info.isSymbolicLink()) fail(label + " n’est pas un fichier local régulier.");
  }
  const packageInfo = JSON.parse(await readFile(expected.enginePackage, "utf8"));
  if (packageInfo.version !== EXPECTED_HYPERFRAMES_VERSION) {
    fail("La version livrée de HyperFrames doit être exactement " + EXPECTED_HYPERFRAMES_VERSION + ".");
  }
  const cliSource = await readFile(expected.engineBundle, "utf8");
  if (!cliSource.includes("TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1")) {
    fail("Le runtime HyperFrames livré n’inclut pas la protection hors ligne des polices.");
  }
  return {
    ...expected,
    root: runtimeRootReal,
    version: packageInfo.version,
  };
}

export function validateVideoFitModes(videoFitModes, videoClips) {
  const modes = videoFitModes === undefined ? {} : videoFitModes;
  if (modes === null || typeof modes !== "object" || Array.isArray(modes)) {
    fail("Les modes d’adaptation vidéo du manifeste sont invalides.");
  }
  const videoClipIds = new Set(videoClips.map((clip) => String(clip?.clip_id || "")));
  for (const [clipId, mode] of Object.entries(modes)) {
    if (!videoClipIds.has(clipId)) {
      fail("Un mode d’adaptation pointe vers un clip vidéo absent.");
    }
    if (!["contain", "cover"].includes(mode)) {
      fail("Un mode d’adaptation vidéo utilise une option inconnue.");
    }
  }
  return modes;
}

function validateVisualFraming(composition) {
  const visualIds = new Set([
    ...composition.video_clips.map((clip) => String(clip?.clip_id || "")),
    ...composition.image_clips.map((clip) => String(clip?.clip_id || "")),
    ...composition.quiz_clips.map((clip) => String(clip?.clip_id || "")),
  ]);
  const maps = [
    [composition.visual_fit_modes, "Les modes de cadrage visuel"],
    [composition.canvas_background_modes, "Les fonds de canevas"],
    [composition.canvas_background_colors, "Les couleurs de fond de canevas"],
  ];
  for (const [rawMap, label] of maps) {
    const map = rawMap === undefined ? {} : rawMap;
    if (!map || typeof map !== "object" || Array.isArray(map)) fail(label + " du manifeste sont invalides.");
    for (const clipId of Object.keys(map)) {
      if (!visualIds.has(clipId)) fail(label + " pointent vers un clip visuel absent.");
    }
  }
  for (const [clipId, mode] of Object.entries(composition.visual_fit_modes || {})) {
    if (!visualIds.has(clipId) || !["contain", "cover"].includes(mode)) fail("Un mode de cadrage visuel utilise une option inconnue.");
  }
  for (const [clipId, mode] of Object.entries(composition.canvas_background_modes || {})) {
    if (!visualIds.has(clipId) || !["none", "blur", "solid_color"].includes(mode)) fail("Un fond de canevas utilise une option inconnue.");
  }
  for (const [clipId, color] of Object.entries(composition.canvas_background_colors || {})) {
    if (!visualIds.has(clipId) || composition.canvas_background_modes?.[clipId] !== "solid_color"
      || !/^#[0-9a-f]{6}$/iu.test(String(color))) fail("Une couleur de fond de canevas est invalide.");
  }
}

export function validateUnsupportedFeatures(composition) {
  if (![8, 9, 10, 11, 12, 13].includes(Number(composition?.schema_version))) fail("Le runner HyperFrames prend uniquement en charge les schémas de composition 8 à 13.");
  const sequencers = Object.hasOwn(composition, "image_sequencers") ? composition.image_sequencers : [];
  if (!Array.isArray(sequencers)) fail("La liste des séquenceurs d’images est invalide.");
  const sequencerLayers = projectImageSequencers(composition);
  if (composition?.render_engine !== "hyperframes") {
    fail("Le manifeste ne demande pas le moteur HyperFrames; aucun remplacement de moteur n’est effectué.");
  }
  if (!Number.isSafeInteger(Number(composition.revision)) || Number(composition.revision) < 0) {
    fail("La révision de la composition est invalide.");
  }
  if (composition.quiz_clips === undefined) composition.quiz_clips = [];
  if (composition.graphic_clips === undefined) composition.graphic_clips = [];
  for (const key of ["assets", "tracks", "image_clips", "video_clips", "text_clips", "graphic_clips", "quiz_clips", "audio_clips", "keyframes"]) {
    if (!Array.isArray(composition[key])) fail("La liste " + key + " du manifeste est invalide.");
  }
  const width = Number(composition.width), height = Number(composition.height);
  const portrait = width * 16 === height * 9;
  const landscape = width * 9 === height * 16;
  if (composition.quiz_clips.length > 0 && !portrait && !landscape) {
    fail("Un clip Quiz exige une composition au format exact 9:16 vertical ou 16:9 paysage.");
  }
  validateVideoFitModes(composition.video_fit_modes, composition.video_clips);
  validateVisualFraming(composition);
  const allVisualClips = [
    ...composition.video_clips,
    ...composition.image_clips,
    ...composition.text_clips,
    ...composition.graphic_clips,
    ...composition.quiz_clips,
  ];
  validateClipEffects(composition.clip_effects, allVisualClips);
  validateClipBlendModes(composition.clip_blend_modes, allVisualClips);
  validateClipMasks(composition.clip_masks, allVisualClips);
  validateTransformGroups(composition.transform_groups, allVisualClips);
  composition.clip_visual_variations = validateClipVisualVariations(
    composition.clip_visual_variations,
    composition.video_clips,
  );
  if (composition.image_clips.length + composition.video_clips.length
    + composition.text_clips.length + composition.graphic_clips.length + composition.quiz_clips.length + composition.audio_clips.length > 10_000) {
    fail("La composition dépasse la limite de 10 000 clips.");
  }
  const textAudio = composition.text_audio ?? {};
  if (typeof textAudio !== "object" || Array.isArray(textAudio)) fail("Le bloc text_audio du manifeste est invalide.");
  for (const key of ["passages", "treatments", "decorations", "animations", "audio", "motion_elements"]) {
    if (!Array.isArray(textAudio[key] ?? [])) fail("La liste text_audio." + key + " du manifeste est invalide.");
  }
  const motionElements = textAudio.motion_elements ?? [];
  if (composition.image_clips.length + composition.video_clips.length
    + composition.text_clips.length + composition.graphic_clips.length + composition.quiz_clips.length === 0
    && motionElements.length === 0
    && sequencerLayers.length === 0) {
    fail("La composition ne contient aucun élément visuel à rendre.");
  }
  if (motionElements.length > MAX_HYPERFRAMES_MOTION_ELEMENTS) {
    fail("L’adaptateur HyperFrames accepte au plus 128 éléments créatifs par rendu.");
  }
  const motionKeys = motionElements.reduce((total, element) => total + (Array.isArray(element?.keys) ? element.keys.length : 0), 0);
  const textAnimationKeys = textAudio.animations.reduce((total, animation) => total + (Array.isArray(animation?.keys) ? animation.keys.length : 0), 0);
  if (composition.keyframes.length + motionKeys + textAnimationKeys > MAX_HYPERFRAMES_MOTION_KEYS) {
    fail("Le rendu HyperFrames dépasse 4 000 images clés créatives.");
  }
  if (composition.audio_clips.length > MAX_HYPERFRAMES_AUDIO_OCCURRENCES) {
    fail("L’adaptateur HyperFrames accepte au plus 48 clips audio sources par rendu.");
  }
}

const SUPPORTED_CLIP_EFFECT_KINDS = new Set([
  "grayscale",
  "sepia",
  "gaussian_blur",
  "drop_shadow",
  "glow",
  "color_adjust",
  "vignette",
]);
const SUPPORTED_BLEND_MODES = new Set([
  "normal",
  "add",
  "multiply",
  "screen",
  "darken",
  "lighten",
]);
const SUPPORTED_MASK_SHAPES = new Set(["rectangle", "rounded_rect", "ellipse"]);

function validateClipEffects(rawEffects, visualClips) {
  const effectsByClip = rawEffects === undefined ? {} : rawEffects;
  if (effectsByClip === null || typeof effectsByClip !== "object" || Array.isArray(effectsByClip)) {
    fail("La pile des effets vidéo du manifeste est invalide.");
  }
  const visualClipIds = new Set(visualClips.map((clip) => String(clip?.clip_id || "")));
  let total = 0;
  for (const [clipId, effects] of Object.entries(effectsByClip)) {
    if (!visualClipIds.has(clipId) || !Array.isArray(effects) || effects.length > 16) {
      fail("Une pile d’effets pointe vers un clip absent ou dépasse 16 effets.");
    }
    total += effects.length;
    if (total > 10_000) fail("La composition dépasse la limite de 10 000 effets vidéo.");
    const ids = new Set();
    for (const effect of effects) {
      const effectId = String(effect?.effect_id || "");
      const intensity = Number(effect?.intensity);
      if (!effectId || ids.has(effectId)
        || !SUPPORTED_CLIP_EFFECT_KINDS.has(String(effect?.kind || ""))
        || !Number.isFinite(intensity) || intensity < 0 || intensity > 1
        || (effect?.enabled !== undefined && typeof effect.enabled !== "boolean")) {
        fail("Un effet vidéo contient un identifiant, une intensité ou un état invalide.");
      }
      ids.add(effectId);
    }
  }
  return effectsByClip;
}

function validateClipBlendModes(rawBlendModes, visualClips) {
  const modes = rawBlendModes === undefined ? {} : rawBlendModes;
  if (modes === null || typeof modes !== "object" || Array.isArray(modes)) {
    fail("Les modes de fusion du manifeste sont invalides.");
  }
  const visualClipIds = new Set(visualClips.map((clip) => String(clip?.clip_id || "")));
  for (const [clipId, blendMode] of Object.entries(modes)) {
    if (!visualClipIds.has(clipId) || !SUPPORTED_BLEND_MODES.has(String(blendMode || ""))) {
      fail("Un mode de fusion pointe vers un clip absent ou utilise une valeur non prise en charge.");
    }
  }
  return modes;
}

function validateClipMasks(rawMasks, visualClips) {
  const masks = rawMasks === undefined ? {} : rawMasks;
  if (masks === null || typeof masks !== "object" || Array.isArray(masks)) {
    fail("Les masques du manifeste sont invalides.");
  }
  const visualClipIds = new Set(visualClips.map((clip) => String(clip?.clip_id || "")));
  for (const [clipId, mask] of Object.entries(masks)) {
    if (!visualClipIds.has(clipId) || !mask || typeof mask !== "object" || Array.isArray(mask)) {
      fail("Un masque pointe vers un clip absent ou contient une structure invalide.");
    }
    const x = Number(mask.x_percent ?? 50);
    const y = Number(mask.y_percent ?? 50);
    const w = Number(mask.width_percent ?? 80);
    const h = Number(mask.height_percent ?? 80);
    const r = Number(mask.corner_radius_px ?? 0);
    const feather = Number(mask.feather_px ?? 0);
    if (!SUPPORTED_MASK_SHAPES.has(String(mask.shape || "rectangle"))
      || !Number.isFinite(x) || x < 0 || x > 100
      || !Number.isFinite(y) || y < 0 || y > 100
      || !Number.isFinite(w) || w < 0.1 || w > 100
      || !Number.isFinite(h) || h < 0.1 || h > 100
      || !Number.isFinite(r) || r < 0 || r > 512
      || !Number.isFinite(feather) || feather < 0 || feather > 128
      || (mask.invert !== undefined && typeof mask.invert !== "boolean")) {
      fail("Les dimensions ou options d’un masque de clip sont invalides.");
    }
  }
  return masks;
}

function validateTransformGroups(rawGroups, visualClips) {
  const groups = rawGroups === undefined ? [] : rawGroups;
  if (!Array.isArray(groups)) fail("La liste des groupes de transformation est invalide.");
  const visualClipIds = new Set(visualClips.map((clip) => String(clip?.clip_id || "")));
  const groupIds = new Set();
  const assignedMembers = new Set();
  for (const group of groups) {
    const groupId = String(group?.group_id || "");
    const members = group?.member_clip_ids;
    if (!groupId || groupIds.has(groupId) || visualClipIds.has(groupId)
      || !Array.isArray(members) || members.length === 0) {
      fail("Un groupe de transformation du manifeste est invalide.");
    }
    groupIds.add(groupId);
    for (const memberId of members) {
      const id = String(memberId || "");
      if (!visualClipIds.has(id) || assignedMembers.has(id)) {
        fail("Un groupe de transformation référence un clip absent ou déjà groupé.");
      }
      assignedMembers.add(id);
    }
  }
  return groups;
}

export function validateClipVisualVariations(rawVariations, videoClips) {
  const variationsByClip = rawVariations === undefined ? {} : rawVariations;
  if (variationsByClip === null || typeof variationsByClip !== "object" || Array.isArray(variationsByClip)) {
    fail("Les variations des clips vidéo du manifeste sont invalides.");
  }
  const videoClipIds = new Set(videoClips.map((clip) => String(clip?.clip_id || "")));
  const keys = ["flip_horizontal", "reframe_crop", "slow_zoom", "subtle_look"];
  for (const [clipId, variation] of Object.entries(variationsByClip)) {
    if (!videoClipIds.has(clipId) || !variation || typeof variation !== "object" || Array.isArray(variation)
      || keys.some((key) => variation[key] !== undefined && typeof variation[key] !== "boolean")) {
      fail("Une variation vidéo est invalide ou pointe vers un clip absent.");
    }
  }
  return variationsByClip;
}

export function calcFrameRange(durationUs, fpsNum, fpsDen, preview) {
  const duration = Number(durationUs);
  const fps = fpsNum / fpsDen;
  const compositionDuration = preview ? Number(preview.sourceDurationUs ?? duration) : duration;
  if (!Number.isSafeInteger(duration) || duration < 1
    || !Number.isSafeInteger(fpsNum) || fpsNum < 1
    || !Number.isSafeInteger(fpsDen) || fpsDen < 1
    || fpsNum > 120_000 || fpsDen > 10_000 || duration > MAX_COMPOSITION_DURATION_US
    || (preview && (!Number.isSafeInteger(compositionDuration)
      || compositionDuration < duration || compositionDuration > MAX_COMPOSITION_DURATION_US))
    || !Number.isFinite(fps) || fps > 60) {
    fail("La durée ou la cadence de la composition est invalide.");
  }
  const startUs = preview ? Number(preview.startUs) : 0;
  const endUs = preview ? Number(preview.endUs) : duration;
  const frameTimesUs = preview ? preview.frameTimesUs : [];
  const maxRangeUs = preview ? Number(preview.maxRangeUs ?? MAX_PREVIEW_SECONDS * 1_000_000) : duration;
  if (preview && (!Number.isSafeInteger(startUs) || !Number.isSafeInteger(endUs)
    || startUs < 0 || endUs <= startUs
    || !Number.isSafeInteger(maxRangeUs) || maxRangeUs < 1
    || endUs - startUs > maxRangeUs
    || endUs > compositionDuration
    || !Array.isArray(frameTimesUs) || frameTimesUs.length > MAX_PREVIEW_TARGETS
    || frameTimesUs.some((time) => !Number.isSafeInteger(time) || time < startUs || time >= endUs))) {
    fail("La plage de preview doit respecter sa durée maximale et rester dans la composition.");
  }
  const frameStart = preview ? Math.floor(startUs * fpsNum / (1_000_000 * fpsDen)) : 0;
  const frameEnd = Math.ceil(endUs * fpsNum / (1_000_000 * fpsDen));
  return {
    requestedStartUs: startUs,
    requestedEndUs: endUs,
    startUs: Math.round(frameStart * 1_000_000 * fpsDen / fpsNum),
    endUs: Math.round(frameEnd * 1_000_000 * fpsDen / fpsNum),
    frameStart,
    frameEnd,
    frameCount: frameEnd - frameStart,
    frameTimesUs: [...frameTimesUs],
  };
}

function clipDuration(clip, label) {
  const startUs = Number(clip?.start_us);
  const durationUs = Number(clip?.duration_us);
  if (!Number.isSafeInteger(startUs) || !Number.isSafeInteger(durationUs) || startUs < 0 || durationUs < 1) {
    fail("Le minutage " + label + " est invalide.");
  }
  return { startUs, durationUs, endUs: startUs + durationUs };
}

export function trackVisibility(composition) {
  const tracks = Array.isArray(composition.tracks) ? composition.tracks : [];
  if (tracks.length > MAX_COMPOSITION_TRACKS) {
    fail(`La composition dépasse la limite de ${MAX_COMPOSITION_TRACKS} pistes.`);
  }
  const indices = new Map();
  tracks.forEach((track, index) => {
    const id = String(track.track_id ?? "");
    if (!id || indices.has(id)) fail("Les identifiants de piste doivent être présents et uniques.");
    indices.set(id, { index, visible: track.visible !== false, muted: track.muted === true });
  });
  const resolve = (id) => {
    const key = String(id || (tracks.length ? "" : "track-1"));
    if (!tracks.length && (!key || key === "track-1")) return { index: 0, visible: true, muted: false };
    const track = indices.get(key);
    if (!track) fail("Un clip référence une piste absente de la composition.");
    return track;
  };
  return resolve;
}

async function validateAsset(asset, compositionRoot, expectedKind) {
  if (asset?.kind !== expectedKind) fail("Un clip référence un média dont le type ne correspond pas à son élément.");
  const assetPath = path.resolve(String(asset.path || ""));
  const resolved = await realpath(assetPath).catch(() => "");
  assertInside(compositionRoot, resolved, "Le média source");
  const info = await lstat(assetPath);
  if (!resolved || !info.isFile() || info.isSymbolicLink()) fail("Le média image doit être un fichier local sans lien symbolique.");
  const metadata = await stat(resolved);
  if (!metadata.size || metadata.size > MAX_ASSET_BYTES) fail("La taille d’un média image est invalide ou dépasse 8 Gio.");
  const supportedExtensions = {
    image: new Set([".jpg", ".jpeg", ".png", ".webp"]),
    video: new Set([".mp4", ".mov", ".webm", ".m4v"]),
    audio: new Set([".mp3", ".wav", ".m4a", ".aac", ".ogg", ".flac"]),
  };
  if (!supportedExtensions[expectedKind]?.has(path.extname(resolved).toLowerCase())) {
    fail("L’extension du média " + expectedKind + " n’est pas prise en charge par HyperFrames.");
  }
  const declaredHash = String(asset.sha256 || "").toLowerCase();
  if (!/^[a-f0-9]{64}$/u.test(declaredHash)) fail("L’empreinte SHA-256 déclarée d’un média image est invalide.");
  const actualHash = await hashFile(resolved);
  if (actualHash !== declaredHash) fail("Le média image a changé depuis son import dans la composition.");
  return { path: resolved, sizeBytes: metadata.size, sha256: actualHash };
}

function assetForClip(composition, assetId, expectedKind) {
  const id = String(assetId || "");
  const matches = composition.assets.filter((asset) => String(asset.asset_id) === id);
  if (!/^[a-zA-Z0-9._-]{1,100}$/u.test(id) || matches.length !== 1 || matches[0].kind !== expectedKind) {
    fail("Un clip référence un média absent, dupliqué ou de type incorrect.");
  }
  return matches[0];
}

function motionAnchorRange(composition, anchor) {
  if (!anchor || typeof anchor !== "object") fail("Un élément créatif ne contient pas d’ancrage valide.");
  let startUs;
  let endUs;
  if (anchor.kind === "clip") {
    const clipId = String(anchor.clip_id || "");
    const clip = [...composition.video_clips, ...composition.image_clips, ...composition.text_clips, ...composition.graphic_clips, ...composition.quiz_clips, ...composition.audio_clips]
      .find((item) => item.clip_id === clipId);
    if (!clip) fail("Un élément créatif référence un clip absent.");
    startUs = Number(clip.start_us);
    endUs = startUs + Number(clip.duration_us);
  } else if (anchor.kind === "passage") {
    const passage = (composition.text_audio?.passages || []).find((item) => item.passage_id === anchor.passage_id);
    if (!passage) fail("Un élément créatif référence un passage absent.");
    startUs = Number(passage.start_us);
    endUs = Number(passage.end_us);
  } else if (anchor.kind === "token") {
    const token = (composition.text_audio?.passages || []).flatMap((item) => item.tokens || [])
      .find((item) => item.token_id === anchor.token_id);
    if (!token) fail("Un élément créatif référence un mot absent.");
    startUs = Number(token.start_us);
    endUs = Number(token.end_us);
  } else if (anchor.kind === "time") {
    startUs = Number(anchor.start_us);
    endUs = Number(anchor.end_us);
  } else {
    fail("Le type d’ancrage créatif n’est pas pris en charge.");
  }
  const offsetUs = Number(anchor.offset_us || 0);
  startUs += offsetUs;
  endUs += offsetUs;
  if (!Number.isSafeInteger(startUs) || !Number.isSafeInteger(endUs) || startUs < 0 || endUs <= startUs) {
    fail("La plage temporelle d’un élément créatif est invalide.");
  }
  return { startUs, endUs };
}

async function resolveOutputPaths(args, compositionRoot) {
  const paths = {};
  for (const key of ["raw", "output", "report"]) {
    const candidate = path.resolve(args[key]);
    const parentPath = path.dirname(candidate);
    const parent = await realpath(parentPath).catch(() => "");
    if (!parent) fail("Le dossier parent d’une sortie du rendu est absent.");
    assertInside(compositionRoot, parent, "La sortie du rendu");
    const file = path.join(parent, path.basename(candidate));
    assertInside(compositionRoot, file, "La sortie du rendu");
    await assertAbsent(file, "Une sortie du rendu");
    paths[key] = file;
  }
  if (new Set(Object.values(paths).map((value) => value.toLowerCase())).size !== 3) {
    fail("Les chemins temporaire, MP4 et reçu doivent être distincts.");
  }
  return paths;
}

async function prepare(args, desktop) {
  const manifestRequested = path.resolve(args.manifest);
  const manifestInfo = await lstat(manifestRequested);
  if (!manifestInfo.isFile() || manifestInfo.isSymbolicLink() || manifestInfo.size < 2 || manifestInfo.size > MAX_MANIFEST_BYTES) {
    fail("Le manifeste est absent, symbolique, vide ou dépasse 20 Mio.");
  }
  const manifestPath = await realpath(manifestRequested);
  const manifestBytes = await readFile(manifestPath);
  const manifestSha256 = sha256(manifestBytes);
  let composition;
  try { composition = JSON.parse(manifestBytes.toString("utf8")); }
  catch { fail("Le manifeste de composition n’est pas un JSON valide."); }
  validateUnsupportedFeatures(composition);

  const projectId = safeComponent(composition.project_id, "L’identifiant du projet");
  const compositionId = safeComponent(composition.composition_id, "L’identifiant du montage");
  const renderRoot = await realpath(path.join(desktop.path, "editing-studio"));
  const compositionRoot = await realpath(path.join(renderRoot, projectId, "compositions", compositionId));
  assertInside(renderRoot, compositionRoot, "Le dossier du montage");
  assertInside(compositionRoot, manifestPath, "Le manifeste du montage");
  const paths = await resolveOutputPaths(args, compositionRoot);

  const width = Number(composition.width);
  const height = Number(composition.height);
  const fpsNum = Number(composition.fps_num);
  const fpsDen = Number(composition.fps_den);
  const fps = fpsNum / fpsDen;
  validateRenderSourceDimensions(width, height);
  if (!Number.isSafeInteger(fpsNum) || !Number.isSafeInteger(fpsDen) || fpsNum < 1 || fpsDen < 1 || fps > 60) {
    fail("La cadence doit être comprise entre 1 et 60 images par seconde.");
  }
  const isPreview = args.previewStartUs !== null;
  if (!isPreview && (width < 360 || height < 360)) fail("L’export final doit mesurer au moins 360 px de chaque côté.");
  const costProfile = composition.text_audio?.creative?.cost_profile ?? "balanced";
  const previewShortSideByProfile = { light: 360, balanced: 450, cinematic: 540 };
  if (!Object.hasOwn(previewShortSideByProfile, costProfile)) fail("Le profil de qualité du preview est inconnu.");
  const previewShortSidePx = args.previewMaxShortSidePx !== null
    ? args.previewMaxShortSidePx
    : previewShortSideByProfile[costProfile];
  if (args.previewMaxShortSidePx !== null && ![144, 240, 360, 450, 540].includes(args.previewMaxShortSidePx)) {
    fail("La résolution de preview demandée doit valoir 144, 240, 360, 450 ou 540 px.");
  }
  const dimensions = renderOutputDimensions(width, height, isPreview, {
    maxShortSidePx: previewShortSidePx,
    allowWorkingTiers: args.previewMaxShortSidePx !== null,
  });

  const trackFor = trackVisibility(composition);
  const disabledClipIds = new Set(
    (composition.disabled_clip_ids ?? composition.disabledClipIds ?? []).map(String),
  );
  const assets = new Map();
  const usedAssetIds = new Set();
  let totalAssetBytes = 0;
  const allClipIds = new Set();
  const layers = [];
  const audioSources = [];
  const textAudio = composition.text_audio ?? {};
  const nativeOverlaysRenderedNatively = composition.native_overlays_rendered_natively === true;
  const treatments = new Map((textAudio.treatments || []).map((item) => [item.clip_id, item]));
  const decorationsByClip = new Map();
  for (const decoration of textAudio.decorations || []) {
    const entries = decorationsByClip.get(decoration.clip_id) || [];
    entries.push(decoration);
    decorationsByClip.set(decoration.clip_id, entries);
  }
  const animationsByClip = new Map();
  for (const animation of textAudio.animations || []) {
    if (animation.target !== "block") {
      fail("HyperFrames prend en charge les animations de bloc; les animations de groupe ou de mot exigent PixiJS.");
    }
    const entries = animationsByClip.get(animation.clip_id) || [];
    entries.push(animation);
    animationsByClip.set(animation.clip_id, entries);
  }
  const keyframesByClip = new Map();
  for (const keyframe of composition.keyframes) {
    const entries = keyframesByClip.get(keyframe.clip_id) || [];
    entries.push(keyframe);
    keyframesByClip.set(keyframe.clip_id, entries);
  }
  const registerAsset = async (assetId, kind) => {
    const asset = assetForClip(composition, assetId, kind);
    if (!assets.has(assetId)) {
      const verified = await validateAsset(asset, compositionRoot, kind);
      totalAssetBytes += verified.sizeBytes;
      if (totalAssetBytes > MAX_TOTAL_ASSET_BYTES) fail("Les médias référencés dépassent 32 Gio au total.");
      assets.set(assetId, { ...asset, ...verified });
    }
    usedAssetIds.add(assetId);
    return assets.get(assetId);
  };
  const sequencerLayers = projectImageSequencers(composition, trackFor, disabledClipIds);
  for (const layer of sequencerLayers) {
    if (!layer.clipId || allClipIds.has(layer.clipId)) fail("Les identifiants de clip doivent être uniques.");
    allClipIds.add(layer.clipId);
    for (const assetId of layer.assetIds) await registerAsset(assetId, "image");
    layers.push(layer);
  }
  const addAudioSource = async (clip, kind, track, sourceKind) => {
    if (track.muted) return;
    if (disabledClipIds.has(String(clip.clip_id || ""))) return;
    const clipId = String(clip.clip_id || "");
    const assetId = String(clip.asset_id || "");
    const asset = await registerAsset(assetId, kind);
    const timing = clipDuration(clip, "d’un clip audio");
    const sourceInUs = Number(clip.source_in_us);
    const playbackRate = sourceKind === "video"
      ? Number(composition.video_playback_rates?.[clipId] ?? 1)
      : 1;
    if (!Number.isSafeInteger(sourceInUs) || sourceInUs < 0
      || !Number.isFinite(playbackRate) || playbackRate < 0.25 || playbackRate > 4) {
      fail("Le point d’entrée ou la vitesse d’un média audio est invalide.");
    }
    if (asset.duration_us > 0 && sourceInUs + timing.durationUs * playbackRate > asset.duration_us + 1) {
      fail("Un clip audio dépasse la durée déclarée de son média source.");
    }
    if (sourceKind === "video" && playbackRate !== 1) {
      fail("HyperFrames Studio ne prend pas encore en charge la vitesse variable des clips vidéo.");
    }
    const treatment = treatments.get(clipId) || null;
    let startUs = timing.startUs;
    if (sourceKind === "audio" && treatment?.anchor) {
      const anchor = treatment.anchor;
      let anchorUs = null;
      if (anchor.kind === "passage") {
        anchorUs = (textAudio.passages || []).find((item) => item.passage_id === anchor.passage_id)?.start_us;
      } else if (anchor.kind === "token") {
        anchorUs = (textAudio.passages || []).flatMap((item) => item.tokens || [])
          .find((item) => item.token_id === anchor.token_id)?.start_us;
      } else if (anchor.kind === "time") {
        anchorUs = anchor.time_us;
      }
      if (anchorUs !== undefined && anchorUs !== null) {
        startUs = Number(anchorUs) + Number(anchor.offset_us || 0);
      }
    }
    const durationUs = timing.durationUs;
    const gain = sourceKind === "audio" ? Number(clip.gain) : 1;
    const fadeInUs = sourceKind === "audio" ? Number(clip.fade_in_us || 0) : 0;
    const fadeOutUs = sourceKind === "audio" ? Number(clip.fade_out_us || 0) : 0;
    if (!Number.isFinite(gain) || gain < 0 || gain > 8
      || !Number.isSafeInteger(fadeInUs) || !Number.isSafeInteger(fadeOutUs)
      || fadeInUs < 0 || fadeOutUs < 0 || fadeInUs + fadeOutUs > durationUs) {
      fail("Le gain ou les fondus d’un clip audio sont invalides.");
    }
    const envelope = (treatment?.envelope || []).map((point) => ({
      timeUs: Number(point.time_us),
      gain: Number(point.gain),
    }));
    if (envelope.some((point) => !Number.isSafeInteger(point.timeUs) || point.timeUs < 0
      || point.timeUs > durationUs || !Number.isFinite(point.gain) || point.gain < 0 || point.gain > 8)) {
      fail("L’automation de gain audio contient un point invalide.");
    }
    if (startUs < 0 || !Number.isSafeInteger(startUs)) fail("Le début d’un clip audio est invalide.");
    audioSources.push({
      clipId,
      assetId,
      sourceKind,
      kind: sourceKind === "audio" ? String(clip.kind || "effect") : "source_video",
      startUs,
      endUs: startUs + durationUs,
      sourceInUs,
      durationUs,
      playbackRate,
      gain,
      fadeInUs,
      fadeOutUs,
      envelope,
      ducking: treatment?.ducking || null,
      order: audioSources.length,
    });
  };

  for (const [index, clip] of composition.image_clips.entries()) {
    const clipId = String(clip.clip_id || "");
    if (!clipId || allClipIds.has(clipId)) fail("Les identifiants de clip doivent être uniques.");
    allClipIds.add(clipId);
    const timing = clipDuration(clip, "d’un clip image");
    const track = trackFor(clip.track_id);
    const assetId = String(clip.asset_id || "");
    await registerAsset(assetId, "image");
    layers.push({
      kind: "image",
      clipId,
      effects: composition.clip_effects?.[clipId] || [],
      blendMode: composition.clip_blend_modes?.[clipId] || "normal",
      clipMask: composition.clip_masks?.[clipId] || null,
      assetId,
      startUs: timing.startUs,
      endUs: timing.endUs,
      trackIndex: track.index,
      visible: track.visible && !disabledClipIds.has(clipId),
      order: index,
      fitMode: composition.visual_fit_modes?.[clipId] === "cover" ? "cover" : "contain",
      canvasBackgroundMode: composition.canvas_background_modes?.[clipId] || "none",
      canvasBackgroundColor: composition.canvas_background_colors?.[clipId] || "#0b2030",
      keyframes: keyframesByClip.get(clipId) || [],
    });
  }
  for (const [index, clip] of composition.video_clips.entries()) {
    const clipId = String(clip.clip_id || "");
    if (!clipId || allClipIds.has(clipId)) fail("Les identifiants de clip doivent être uniques.");
    allClipIds.add(clipId);
    const timing = clipDuration(clip, "d’un clip vidéo");
    const track = trackFor(clip.track_id);
    const assetId = String(clip.asset_id || "");
    await registerAsset(assetId, "video");
    const sourceInUs = Number(clip.source_in_us);
    const playbackRate = Number(composition.video_playback_rates?.[clipId] ?? 1);
    if (!Number.isSafeInteger(sourceInUs) || sourceInUs < 0
      || !Number.isFinite(playbackRate) || playbackRate < 0.25 || playbackRate > 4) {
      fail("Le point d’entrée ou la vitesse d’un clip vidéo est invalide.");
    }
    if (playbackRate !== 1) fail("HyperFrames ne prend pas encore en charge la vitesse variable des clips vidéo.");
    layers.push({
      kind: "video",
      clipId,
      effects: composition.clip_effects?.[clipId] || [],
      blendMode: composition.clip_blend_modes?.[clipId] || "normal",
      clipMask: composition.clip_masks?.[clipId] || null,
      assetId,
      startUs: timing.startUs,
      endUs: timing.endUs,
      sourceInUs,
      trackIndex: track.index,
      visible: track.visible && !disabledClipIds.has(clipId),
      muted: true,
      order: index,
      playbackRate,
      fitMode: (composition.video_fit_modes?.[clipId] || composition.visual_fit_modes?.[clipId]) === "cover" ? "cover" : "contain",
      canvasBackgroundMode: composition.canvas_background_modes?.[clipId] || "none",
      canvasBackgroundColor: composition.canvas_background_colors?.[clipId] || "#0b2030",
      visualVariations: composition.clip_visual_variations?.[clipId] || {},
      keyframes: keyframesByClip.get(clipId) || [],
    });
    const mutedClipIds = new Set(composition.source_audio_muted_clip_ids || []);
    if (!mutedClipIds.has(clipId)) await addAudioSource(clip, "video", track, "video");
  }
  for (const [index, clip] of composition.text_clips.entries()) {
    const clipId = String(clip.clip_id || "");
    if (!clipId || allClipIds.has(clipId)) fail("Les identifiants de clip doivent être uniques.");
    allClipIds.add(clipId);
    const timing = clipDuration(clip, "d’un clip texte");
    const track = trackFor(clip.track_id);
    const fontSize = Number(clip.font_size_px);
    const xPercent = Number(clip.x_percent);
    const yPercent = Number(clip.y_percent);
    const color = String(clip.color_hex || "");
    const alignment = String(clip.alignment || "");
    const clipAnimations = animationsByClip.get(clipId) || [];
    const clipTokens = (textAudio.passages || []).filter((passage) => (passage.linked_clip_ids || []).includes(clipId))
      .flatMap((passage) => passage.tokens || []);
    if (!Number.isFinite(fontSize) || fontSize < 1 || fontSize > 1024
      || !Number.isFinite(xPercent) || xPercent < 0 || xPercent > 100
      || !Number.isFinite(yPercent) || yPercent < 0 || yPercent > 100
      || !/^#[0-9a-f]{6}$/iu.test(color)
      || !new Set(["left", "center", "right"]).has(alignment)
      || String(clip.text || "").length > 20_000) {
      fail("Le style d’un clip texte est invalide ou dépasse les limites HyperFrames.");
    }
    const boxStyle = clip.box_style ?? null;
    const rawCodeMotion = boxStyle?.code_motion ?? boxStyle?.codeMotion ?? null;
    const codeMotion = rawCodeMotion ? normalizeCodeMotionSpec(rawCodeMotion) : null;
    if (boxStyle) {
      const widthPercent = boxStyle.width_percent === undefined || boxStyle.width_percent === null
        ? null : Number(boxStyle.width_percent);
      const heightPercent = boxStyle.height_percent === undefined || boxStyle.height_percent === null
        ? null : Number(boxStyle.height_percent);
      const borderWidthPx = boxStyle.border_width_px === undefined || boxStyle.border_width_px === null
        ? null : Number(boxStyle.border_width_px);
      const cornerRadiusPx = boxStyle.corner_radius_px === undefined || boxStyle.corner_radius_px === null
        ? null : Number(boxStyle.corner_radius_px);
      if ((widthPercent !== null && (!Number.isFinite(widthPercent) || widthPercent <= 0 || widthPercent > 100))
        || (heightPercent !== null && (!Number.isFinite(heightPercent) || heightPercent <= 0 || heightPercent > 100))
        || (borderWidthPx !== null && (!Number.isFinite(borderWidthPx) || borderWidthPx < 0 || borderWidthPx > 64))
        || (cornerRadiusPx !== null && (!Number.isFinite(cornerRadiusPx) || cornerRadiusPx < 0 || cornerRadiusPx > 512))
        || (boxStyle.background_color_hex && !/^#[0-9a-f]{6}$/iu.test(String(boxStyle.background_color_hex)))
        || (boxStyle.border_color_hex && !/^#[0-9a-f]{6}$/iu.test(String(boxStyle.border_color_hex)))
        || (boxStyle.procedural_flag_pattern && !["ghana", "senegal", "nigeria"].includes(String(boxStyle.procedural_flag_pattern)))
        || (boxStyle.procedural_pattern && !MOTION_PATTERNS.includes(String(boxStyle.procedural_pattern)))) {
        fail("Le style de cadre, le motif de drapeau ou le motif motion du clip texte est invalide.");
      }
    }
    if (clipAnimations.some((animation) => ["word_reveal", "word_emphasis", "group_reveal"].includes(animation.recipe))
      && clipTokens.length === 0) {
      fail("Les recettes mot/groupe HyperFrames exigent des mots minutés liés au clip texte.");
    }
    if (!nativeOverlaysRenderedNatively || codeMotion) {
      layers.push({
        kind: "text",
        clipId,
        effects: composition.clip_effects?.[clipId] || [],
        blendMode: composition.clip_blend_modes?.[clipId] || "normal",
        clipMask: composition.clip_masks?.[clipId] || null,
        codeMotion,
        text: String(clip.text || ""),
        startUs: timing.startUs,
        endUs: timing.endUs,
        trackIndex: track.index,
        visible: track.visible && !disabledClipIds.has(clipId),
        order: index,
        fontSize,
        xPercent,
        yPercent,
        color,
        alignment,
        bold: clip.bold === true,
        boxStyle: boxStyle ? {
          widthPercent: boxStyle.width_percent,
          heightPercent: boxStyle.height_percent,
          backgroundColor: boxStyle.background_color_hex,
          borderColor: boxStyle.border_color_hex,
          borderWidthPx: boxStyle.border_width_px,
          cornerRadiusPx: boxStyle.corner_radius_px,
          paddingXPx: boxStyle.padding_x_px,
          paddingYPx: boxStyle.padding_y_px,
          proceduralFlagPattern: boxStyle.procedural_flag_pattern,
          proceduralPattern: boxStyle.procedural_pattern,
          vectorRig: boxStyle.vector_rig ?? boxStyle.vectorRig ?? null,
          htmlWidget: boxStyle.html_widget ?? boxStyle.htmlWidget ?? null,
        } : null,
        treatment: treatments.get(clipId) || null,
        decorations: decorationsByClip.get(clipId) || [],
        animations: clipAnimations,
        keyframes: keyframesByClip.get(clipId) || [],
        tokens: clipTokens,
      });
    }
  }

  for (const [index, clip] of composition.graphic_clips.entries()) {
    const clipId = String(clip.clip_id || "");
    if (!clipId || allClipIds.has(clipId)) fail("Les identifiants de clip doivent être uniques.");
    allClipIds.add(clipId);
    const timing = clipDuration(clip, "d’un clip graphique");
    const track = trackFor(clip.track_id);
    const label = String(clip.label || "");
    const xPercent = Number(clip.x_percent);
    const yPercent = Number(clip.y_percent);
    const color = String(clip.color_hex || "");
    const boxStyle = clip.box_style;
    const rawCodeMotion = boxStyle?.code_motion ?? boxStyle?.codeMotion ?? null;
    const codeMotion = rawCodeMotion ? normalizeCodeMotionSpec(rawCodeMotion) : null;
    if (!Number.isFinite(xPercent) || xPercent < 0 || xPercent > 100
      || !Number.isFinite(yPercent) || yPercent < 0 || yPercent > 100
      || !/^#[0-9a-f]{6}$/iu.test(color)
      || label.length > 2_000
      || !boxStyle || typeof boxStyle !== "object" || Array.isArray(boxStyle)) {
      fail("Le style d’un clip graphique est invalide ou dépasse les limites HyperFrames.");
    }
    const widthPercent = boxStyle.width_percent === undefined || boxStyle.width_percent === null
      ? null : Number(boxStyle.width_percent);
    const heightPercent = boxStyle.height_percent === undefined || boxStyle.height_percent === null
      ? null : Number(boxStyle.height_percent);
    const borderWidthPx = boxStyle.border_width_px === undefined || boxStyle.border_width_px === null
      ? null : Number(boxStyle.border_width_px);
    const cornerRadiusPx = boxStyle.corner_radius_px === undefined || boxStyle.corner_radius_px === null
      ? null : Number(boxStyle.corner_radius_px);
    if ((widthPercent !== null && (!Number.isFinite(widthPercent) || widthPercent <= 0 || widthPercent > 100))
      || (heightPercent !== null && (!Number.isFinite(heightPercent) || heightPercent <= 0 || heightPercent > 100))
      || (borderWidthPx !== null && (!Number.isFinite(borderWidthPx) || borderWidthPx < 0 || borderWidthPx > 64))
      || (cornerRadiusPx !== null && (!Number.isFinite(cornerRadiusPx) || cornerRadiusPx < 0 || cornerRadiusPx > 512))
      || (boxStyle.background_color_hex && !/^#[0-9a-f]{6}$/iu.test(String(boxStyle.background_color_hex)))
      || (boxStyle.border_color_hex && !/^#[0-9a-f]{6}$/iu.test(String(boxStyle.border_color_hex)))
      || (boxStyle.procedural_flag_pattern && !["ghana", "senegal", "nigeria"].includes(String(boxStyle.procedural_flag_pattern)))
      || (boxStyle.procedural_pattern && !MOTION_PATTERNS.includes(String(boxStyle.procedural_pattern)))) {
      fail("Le style de cadre, le motif de drapeau ou le motif motion du clip graphique est invalide.");
    }
    if (!nativeOverlaysRenderedNatively || codeMotion) {
      layers.push({
        kind: "graphic",
        clipId,
        effects: composition.clip_effects?.[clipId] || [],
        blendMode: composition.clip_blend_modes?.[clipId] || "normal",
        clipMask: composition.clip_masks?.[clipId] || null,
        codeMotion,
        label,
        placeholderLabel: clip.placeholder_label ?? clip.placeholderLabel ?? null,
        startUs: timing.startUs,
        endUs: timing.endUs,
        trackIndex: track.index,
        visible: track.visible && !disabledClipIds.has(clipId),
        order: index,
        color,
        xPercent,
        yPercent,
        boxStyle: {
          widthPercent: boxStyle.width_percent,
          heightPercent: boxStyle.height_percent,
          backgroundColor: boxStyle.background_color_hex,
          borderColor: boxStyle.border_color_hex,
          borderWidthPx: boxStyle.border_width_px,
          cornerRadiusPx: boxStyle.corner_radius_px,
          paddingXPx: boxStyle.padding_x_px,
          paddingYPx: boxStyle.padding_y_px,
          proceduralFlagPattern: boxStyle.procedural_flag_pattern,
          proceduralPattern: boxStyle.procedural_pattern,
          vectorRig: boxStyle.vector_rig ?? boxStyle.vectorRig ?? null,
          htmlWidget: boxStyle.html_widget ?? boxStyle.htmlWidget ?? null,
        },
        keyframes: keyframesByClip.get(clipId) || [],
      });
    }
  }

  for (const [index, clip] of composition.quiz_clips.entries()) {
    const clipId = String(clip.clip_id || "");
    if (!clipId || allClipIds.has(clipId)) fail("Les identifiants de clip doivent être uniques.");
    allClipIds.add(clipId);
    const timing = clipDuration(clip, "d’un clip quiz");
    const track = trackFor(clip.track_id);
    const draft = clip.draft && typeof clip.draft === "object" ? clip.draft : {};
    const durationSeconds = Number(draft.durationSeconds ?? draft.duration_seconds);
    const options = draft.options;
    const correctIndex = Number(draft.correctIndex ?? draft.correct_index);
    if (!Number.isSafeInteger(durationSeconds) || durationSeconds < 5 || durationSeconds > 15
      || timing.endUs - timing.startUs !== durationSeconds * 1_000_000
      || !Array.isArray(options) || options.length !== 3
      || !Number.isSafeInteger(correctIndex) || correctIndex < 0 || correctIndex > 2
      || typeof draft.question !== "string" || draft.question.length > 2_000
      || typeof draft.explanation !== "string" || draft.explanation.length > 2_000
      || !/^#[0-9a-f]{6}$/iu.test(String(clip.background_color || ""))
      || !/^#[0-9a-f]{6}$/iu.test(String(clip.accent_color || ""))
      || !/^#[0-9a-f]{6}$/iu.test(String(clip.secondary_color || ""))) {
      fail("Les paramètres ou la durée du clip quiz sont invalides.");
    }
    let clueAssetId = null;
    if (clip.clue_asset_id) {
      clueAssetId = String(clip.clue_asset_id);
      await registerAsset(clueAssetId, "image");
    }
    if (!nativeOverlaysRenderedNatively) {
      layers.push({
        kind: "quiz",
        clipId,
        effects: composition.clip_effects?.[clipId] || [],
        blendMode: composition.clip_blend_modes?.[clipId] || "normal",
        clipMask: composition.clip_masks?.[clipId] || null,
        draft,
        subject: String(clip.subject || "DRAPEAUX D’AFRIQUE"),
        backgroundColor: String(clip.background_color),
        accentColor: String(clip.accent_color),
        secondaryColor: String(clip.secondary_color),
        clueAssetId,
        ctaText: String(clip.cta_text || "Tu avais bon ? Commente A, B ou C"),
        fitMode: composition.visual_fit_modes?.[clipId] === "cover" ? "cover" : "contain",
        canvasBackgroundMode: composition.canvas_background_modes?.[clipId] || "none",
        canvasBackgroundColor: composition.canvas_background_colors?.[clipId] || "#0b2030",
        startUs: timing.startUs,
        endUs: timing.endUs,
        trackIndex: track.index,
        visible: track.visible && !disabledClipIds.has(clipId),
        order: index,
        keyframes: keyframesByClip.get(clipId) || [],
      });
    }
  }

  for (const [index, clip] of composition.audio_clips.entries()) {
    const clipId = String(clip.clip_id || "");
    if (!clipId || allClipIds.has(clipId)) fail("Les identifiants de clip doivent être uniques.");
    allClipIds.add(clipId);
    const track = trackFor(clip.track_id);
    await addAudioSource(clip, "audio", track, "audio");
  }

  const depthLayersByProfile = { light: 2, balanced: 4, cinematic: 8 };
  if (!Object.hasOwn(depthLayersByProfile, costProfile)) fail("Le profil de qualité créative est inconnu.");
  const depthElements = (textAudio.motion_elements || []).filter((element) => element.style?.kind === "depth_text");
  const requestedDepthLayers = depthElements.reduce((total, element) => total + Math.max(0, Math.ceil(Number(element.style?.depth_px) || 0)), 0);
  if (requestedDepthLayers > depthLayersByProfile[costProfile]) {
    fail("Le profil créatif sélectionné autorise au plus " + depthLayersByProfile[costProfile] + " couches typographiques de profondeur.");
  }
  for (const [index, element] of (textAudio.motion_elements || []).entries()) {
    const clipId = String(element.element_id || "");
    if (!/^[a-zA-Z0-9._-]{1,100}$/u.test(clipId) || allClipIds.has("motion-" + clipId)) {
      fail("Les identifiants d’élément créatif doivent être sûrs et uniques.");
    }
    allClipIds.add("motion-" + clipId);
    const anchor = motionAnchorRange(composition, element.anchor);
    const track = { index: composition.tracks.length + 1, visible: true, muted: false };
    layers.push({
      kind: "motion",
      clipId: "motion-" + clipId,
      motionId: clipId,
      label: String(element.label || ""),
      style: element.style,
      xPercent: Number(element.x_percent),
      yPercent: Number(element.y_percent),
      startUs: anchor.startUs,
      endUs: anchor.endUs,
      trackIndex: track.index,
      visible: true,
      order: index,
      keyframes: element.keys || [],
      animations: [],
      decorations: [],
      treatment: null,
    });
  }
  if (audioSources.length > MAX_HYPERFRAMES_AUDIO_OCCURRENCES) {
    fail("Le rendu HyperFrames dépasse la limite de 48 pistes audio sources actives.");
  }
  if (!layers.some((layer) => layer.visible)) fail("Aucun élément visuel visible ne peut être rendu dans cette composition.");

  const durationUs = [...layers, ...audioSources].reduce((value, item) => Math.max(value, item.endUs), 0);
  const range = isPreview
    ? calcFrameRange(durationUs, fpsNum, fpsDen, { startUs: args.previewStartUs, endUs: args.previewEndUs, sourceDurationUs: args.previewSourceDurationUs, frameTimesUs: args.previewFrameTimesUs })
    : args.motionCacheRangeStartUs !== null
      ? calcFrameRange(durationUs, fpsNum, fpsDen, {
        startUs: args.motionCacheRangeStartUs,
        endUs: args.motionCacheRangeEndUs,
        frameTimesUs: [],
        maxRangeUs: durationUs,
      })
      : calcFrameRange(durationUs, fpsNum, fpsDen, null);
  const durationSeconds = range.frameCount * fpsDen / fpsNum;
  if (!Number.isSafeInteger(range.frameCount) || range.frameCount < 1
    || range.frameCount > MAX_RENDER_FRAMES || durationSeconds > MAX_RENDER_SECONDS) {
    fail("La durée doit être comprise entre une image et soixante minutes.");
  }
  const estimatedBytes = Math.ceil(dimensions.width * dimensions.height * fps * 0.24 * durationSeconds / 8 * 1.25);
  if (!Number.isSafeInteger(estimatedBytes) || estimatedBytes > MAX_RENDER_BYTES * 0.8) {
    fail("La sortie estimée dépasserait 19,2 Gio; réduis la résolution ou la durée.");
  }
  const disk = await statfs(desktop.path);
  const availableBytes = Number(disk.bavail) * Number(disk.bsize);
  const requiredBytes = Math.max(512 * MiB, estimatedBytes * 4 + 256 * MiB);
  if (!Number.isFinite(availableBytes) || availableBytes < requiredBytes) {
    fail("L’espace libre Desktop est insuffisant pour la scène temporaire, le H.264 et le MP4.");
  }
  for (const file of [paths.raw, paths.output, paths.report]) {
    const info = await lstat(path.dirname(file));
    if (!info.isDirectory() || info.isSymbolicLink()) fail("Un dossier de sortie n’est pas un dossier local sûr.");
  }
  const stageMeta = composition.clip_stage_meta || {};
  const stageActions = Array.isArray(composition.stage_actions) ? composition.stage_actions : [];
  for (const layer of layers) {
    const actions = stageActions.filter((action) => String(action.target_clip_id || "") === layer.clipId);
    const rig = stageMeta[layer.clipId]?.body_rig || null;
    layer.puppet = actions.length ? { actions, rig, width, height } : null;
  }
  const layerSpanById = new Map(layers.map((layer) => [layer.clipId, layer]));
  const transformGroups = (composition.transform_groups || []).map((group) => {
    const spans = (group.member_clip_ids || []).map((id) => layerSpanById.get(id)).filter(Boolean);
    const startUs = spans.length ? Math.min(...spans.map((span) => span.startUs)) : 0;
    return {
      groupId: String(group.group_id),
      memberClipIds: [...(group.member_clip_ids || []).map(String)],
      startUs,
      keyframes: keyframesByClip.get(String(group.group_id)) || [],
    };
  });
  return {
    composition,
    projectId,
    compositionId,
    compositionRoot,
    manifestPath,
    manifestSha256,
    paths,
    assets,
    usedAssetIds: [...usedAssetIds],
    layers,
    transformGroups,
    hasCodeMotion: layers.some((layer) => layer.codeMotion),
    audioSources,
    width: dimensions.width,
    height: dimensions.height,
    sourceWidth: width,
    sourceHeight: height,
    renderScale: dimensions.scale,
    fpsNum,
    fpsDen,
    fps,
    durationUs,
    durationSeconds,
    frameCount: range.frameCount,
    range,
    isPreview,
    previewShortSidePx,
    costProfile,
    estimatedBytes,
    startedAt: new Date().toISOString(),
  };
}

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/gu, (character) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;",
  })[character]);
}

function mimeType(file) {
  const extension = path.extname(file).toLowerCase();
  return ({
    ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".png": "image/png", ".webp": "image/webp",
    ".mp4": "video/mp4", ".mov": "video/quicktime", ".webm": "video/webm", ".m4v": "video/x-m4v",
    ".mp3": "audio/mpeg", ".wav": "audio/wav", ".m4a": "audio/mp4", ".aac": "audio/aac",
    ".ogg": "audio/ogg", ".flac": "audio/flac",
  })[extension]
    || "application/octet-stream";
}

async function startAssetServer(prepared) {
  const token = randomBytes(24).toString("hex");
  const assetServer = createServer(async (request, response) => {
    try {
      if (request.method !== "GET") {
        response.writeHead(405, { "Content-Length": "0", "Cache-Control": "no-store" });
        return response.end();
      }
      const url = new URL(request.url || "/", "http://127.0.0.1");
      if (url.searchParams.get("token") !== token) {
        response.writeHead(403, { "Content-Length": "0", "Cache-Control": "no-store" });
        return response.end();
      }
      const match = url.pathname.match(/^\/asset\/([a-zA-Z0-9._-]{1,100})$/u);
      const asset = match ? prepared.assets.get(match[1]) : null;
      if (!asset) {
        response.writeHead(404, { "Content-Length": "0", "Cache-Control": "no-store" });
        return response.end();
      }
      response.writeHead(200, {
        "Content-Type": mimeType(asset.path),
        "Content-Length": String(asset.sizeBytes),
        "Cache-Control": "no-store",
        "Access-Control-Allow-Origin": "*",
        "Cross-Origin-Resource-Policy": "cross-origin",
        "X-Content-Type-Options": "nosniff",
      });
      createReadStream(asset.path).on("error", () => response.destroy()).pipe(response);
    } catch {
      if (!response.headersSent) response.writeHead(500, { "Content-Length": "0" });
      response.end();
    }
  });
  await new Promise((resolve, reject) => {
    assetServer.once("error", reject);
    assetServer.listen(0, "127.0.0.1", resolve);
  });
  const address = assetServer.address();
  if (!address || typeof address === "string") {
    assetServer.close();
    fail("Le serveur local des médias n’a pas obtenu de port valide.");
  }
  return {
    server: assetServer,
    origin: "http://127.0.0.1:" + address.port,
    assetUrl: (id) => "http://127.0.0.1:" + address.port + "/asset/" + encodeURIComponent(id) + "?token=" + token,
  };
}

async function createTemporaryProject(prepared, server) {
  const outputDirectory = path.dirname(prepared.paths.output);
  await mkdir(outputDirectory, { recursive: true });
  const tempRoot = await mkdtemp(path.join(outputDirectory, ".hf-" + prepared.compositionId.slice(0, 8) + "-"));
  const project = path.join(tempRoot, "project");
  await mkdir(project);
  await mkdir(path.join(project, "assets"));
  await mkdir(path.join(project, "vendor"));
  await mkdir(path.join(project, "renders"));
  const localVideoAssets = new Map();
  for (const [assetId, asset] of prepared.assets.entries()) {
    if (asset.kind === "video") {
      const ext = path.extname(asset.path) || ".mp4";
      const fileName = safeComponent(assetId, "L’identifiant de la vidéo") + ext;
      await copyFile(asset.path, path.join(project, "assets", fileName));
      localVideoAssets.set(assetId, `assets/${fileName}`);
    }
  }
  const indexHtml = makeHyperFramesSceneHtml(
    prepared,
    (id) => localVideoAssets.get(id) ?? server.assetUrl(id),
  );
  const config = {
    "paths": { "blocks": "compositions", "components": "compositions/components", "assets": "assets" },
    "media": { "autoProxy": false },
  };
  await writeFile(path.join(project, "index.html"), indexHtml, { flag: "wx" });
  await writeFile(path.join(project, "hyperframes.json"), JSON.stringify(config, null, 2) + "\n", { flag: "wx" });
  return { tempRoot, project };
}

export function runtimeEnvironment(runtime, baseEnvironment = process.env, { codeMotion = false } = {}) {
  return {
    ...baseEnvironment,
    HYPERFRAMES_NO_TELEMETRY: "1",
    HYPERFRAMES_BROWSER_PATH: runtime.browser,
    HYPERFRAMES_FFMPEG_PATH: runtime.ffmpeg,
    HYPERFRAMES_FFPROBE_PATH: runtime.ffprobe,
    TRACK_CONTENT_DESKTOP_RUNTIME_DIR: runtime.root,
    FFMPEG_ENCODE_TIMEOUT_MS: baseEnvironment.FFMPEG_ENCODE_TIMEOUT_MS || String(30 * 60 * 1000),
    PRODUCER_ENABLE_CHUNKED_ENCODE: baseEnvironment.PRODUCER_ENABLE_CHUNKED_ENCODE || "true",
    PRODUCER_MAX_WORKERS: "1",
    PRODUCER_FORCE_SCREENSHOT: codeMotion ? "true" : baseEnvironment.PRODUCER_FORCE_SCREENSHOT,
    HF_DE_PARALLEL_ROUTER: "false",
    OMP_NUM_THREADS: "1",
    MKL_NUM_THREADS: "1",
    OPENBLAS_NUM_THREADS: "1",
    NUMEXPR_NUM_THREADS: "1",
  };
}

async function verifyRuntimeCapabilities(runtime, signal) {
  const env = runtimeEnvironment(runtime);
  const browserVersion = await runProcess(runtime.browser, ["--version"], runtime.root, env, signal, () => {}, 30_000);
  const ffmpegVersion = await runProcess(runtime.ffmpeg, ["-version"], runtime.root, env, signal, () => {}, 30_000);
  const ffprobeVersion = await runProcess(runtime.ffprobe, ["-version"], runtime.root, env, signal, () => {}, 30_000);
  const encoderOutput = await runProcess(runtime.ffmpeg, ["-hide_banner", "-encoders"], runtime.root, env, signal, () => {}, 30_000);
  const videoEncoder = /\blibx264\b/iu.test(encoderOutput)
    ? "libx264"
    : /\blibopenh264\b/iu.test(encoderOutput) ? "libopenh264" : "";
  if (!/(?:Chrome|Chromium)/iu.test(browserVersion)) fail("Le navigateur livré n’est pas un Chromium local compatible.");
  if (!videoEncoder || !/\baac\b/iu.test(encoderOutput)) {
    fail("Le FFmpeg livré doit fournir un encodeur H.264 logiciel (libx264 ou libopenh264) et AAC.");
  }
  return {
    browser: browserVersion.trim().split(/\r?\n/u)[0],
    ffmpeg: ffmpegVersion.trim().split(/\r?\n/u)[0],
    ffprobe: ffprobeVersion.trim().split(/\r?\n/u)[0],
    videoEncoder,
    videoProfile: videoEncoder === "libopenh264" ? "constrained_baseline" : "high",
  };
}

function runProcess(program, args, cwd, env, signal, onLine = () => {}, timeoutMs = MAX_RENDER_WALL_TIME_MS) {
  return new Promise((resolve, reject) => {
    let child;
    try {
      child = spawn(program, args, {
        cwd,
        env: resourceLeaseEnvironment(env),
        windowsHide: true,
        stdio: ["ignore", "pipe", "pipe"],
      });
    } catch (error) {
      reject(error);
      return;
    }
    let output = "";
    let pending = "";
    let settled = false;
    let closed = false;
    let release = () => {};
    let terminationError = null;
    const timeout = setTimeout(() => {
      terminationError = Object.assign(new Error(path.basename(program) + " a dépassé son délai maximal."), { code: "ETIMEDOUT" });
      terminateProcessTree(child);
    }, timeoutMs);
    timeout.unref?.();
    const abort = () => {
      if (terminationError) return;
      terminationError = Object.assign(new Error("Rendu annulé."), { code: "ABORT_ERR" });
      terminateProcessTree(child);
    };
    if (signal?.aborted) abort();
    else signal?.addEventListener("abort", abort, { once: true });
    const consume = (chunk) => {
      output += String(chunk);
      if (output.length > 100_000) output = output.slice(-100_000);
      pending += String(chunk);
      const lines = pending.split(/\r?\n/u);
      pending = lines.pop() || "";
      for (const line of lines) if (line.trim()) onLine(line.trim());
    };
    child.stdout.on("data", consume);
    child.stderr.on("data", consume);
    const done = async (error, value) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      signal?.removeEventListener("abort", abort);
      await release();
      if (error) reject(error);
      else resolve(value);
    };
    child.once("error", (error) => { void done(error); });
    child.once("close", (code, childSignal) => {
      closed = true;
      if (pending.trim()) onLine(pending.trim());
      if (terminationError) return void done(terminationError);
      if (code !== 0) {
        return void done(new Error(path.basename(program) + " s’est terminé avec "
          + (code ?? childSignal ?? "une erreur") + " : " + output.trim().slice(-1800)));
      }
      return void done(null, output);
    });
    if (child.pid) {
      void registerResourceProcess(child.pid).then((unregister) => {
        release = unregister;
        if (closed) void release();
      }).catch((error) => {
        terminationError = error;
        terminateProcessTree(child);
      });
    }
  });
}

async function probe(runtime, file, signal) {
  const stdout = await runProcess(runtime.ffprobe, [
    "-v", "error", "-count_frames", "-show_streams", "-show_format", "-of", "json", file,
  ], path.dirname(file), runtimeEnvironment(runtime), signal, () => {}, 30_000);
  try { return JSON.parse(stdout); }
  catch { fail("FFprobe a renvoyé des données illisibles."); }
}

function parseRate(value) {
  const [numerator, denominator] = String(value || "").split("/");
  const num = Number(numerator);
  const den = Number(denominator || 1);
  return Number.isFinite(num) && Number.isFinite(den) && den > 0 ? num / den : 0;
}

async function muxAndVerify(prepared, runtime, runtimeVersions, signal, ownedFiles, ownedDirectories, tempRoot, hyperframesProject) {
  const rawIntermediate = path.join(tempRoot, "hyperframes.webm");
  const rawTemporary = path.join(tempRoot, "render.h264");
  const mp4Temporary = path.join(tempRoot, "render.mp4");
  const env = runtimeEnvironment(runtime, process.env, { codeMotion: prepared.hasCodeMotion });
  const renderArgs = [
    runtime.engineEntry,
    "render",
    "--fps", prepared.fpsNum + "/" + prepared.fpsDen,
    "--quality", prepared.isPreview ? "draft" : "standard",
    "--workers", "1",
    "--format", "webm",
    "--output", rawIntermediate,
  ];
  emit("progress", { runId: prepared.runId, progress: "HyperFrames prépare le rendu déterministe…" });
  await runProcess(runtime.node, renderArgs, hyperframesProject, env, signal, (line) => {
    if (/frame|render|capture|encode|progress/iu.test(line)) {
      emit("progress", { runId: prepared.runId, progress: line.slice(0, 240) });
    }
  });
  const intermediateInfo = await stat(rawIntermediate);
  if (!intermediateInfo.isFile() || !intermediateInfo.size || intermediateInfo.size > MAX_RENDER_BYTES) {
    fail("HyperFrames n’a pas produit un flux WebM local valide.");
  }
  const intermediateProbe = await probe(runtime, rawIntermediate, signal);
  const intermediateVideo = (intermediateProbe.streams || []).find((stream) => stream.codec_type === "video");
  const intermediateFrameRate = intermediateVideo
    ? parseRate(intermediateVideo.avg_frame_rate) || parseRate(intermediateVideo.r_frame_rate)
    : null;
  const intermediateFrameCount = Number(intermediateVideo?.nb_read_frames);
  if (!intermediateVideo
    || !Number.isFinite(intermediateFrameRate)
    || Math.abs(intermediateFrameRate - prepared.fps) > 0.0001
    || !Number.isSafeInteger(intermediateFrameCount)
    || intermediateFrameCount !== prepared.frameCount) {
    fail("La cadence du WebM intermédiaire HyperFrames ne correspond pas à la composition (" + JSON.stringify({
      frameRate: intermediateVideo?.avg_frame_rate || intermediateVideo?.r_frame_rate || "inconnue",
      frames: intermediateVideo?.nb_read_frames || "inconnu",
      expectedRate: prepared.fpsNum + "/" + prepared.fpsDen,
      expectedFrames: prepared.frameCount,
    }) + ").");
  }
  emit("progress", { runId: prepared.runId, progress: "FFmpeg encode le flux H.264 Annex B…" });
  await runProcess(runtime.ffmpeg, [
    "-hide_banner", "-loglevel", "error", "-nostdin", "-n",
    "-i", rawIntermediate,
    "-map", "0:v:0", "-an",
    "-vf", "fps=" + prepared.fpsNum + "/" + prepared.fpsDen + ",format=yuv420p",
    "-frames:v", String(prepared.frameCount),
    "-c:v", runtimeVersions.videoEncoder, "-threads", "1",
    ...(runtimeVersions.videoEncoder === "libx264" ? ["-preset", "medium"] : []),
    "-profile:v", runtimeVersions.videoProfile,
    "-pix_fmt", "yuv420p", "-r", prepared.fpsNum + "/" + prepared.fpsDen,
    "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
    "-f", "h264", rawTemporary,
  ], prepared.compositionRoot, env, signal);
  const rawInfo = await stat(rawTemporary);
  if (!rawInfo.isFile() || !rawInfo.size || rawInfo.size > MAX_RENDER_BYTES) fail("Le flux H.264 brut est absent ou invalide.");
  const rawSha256 = await hashFile(rawTemporary);
  await copyFile(rawTemporary, prepared.paths.raw, fsConstants.COPYFILE_EXCL);
  ownedFiles.add(prepared.paths.raw);

  const probedAudioAssets = new Map();
  const availableAudioSources = [];
  for (const source of prepared.audioSources) {
    const asset = prepared.assets.get(source.assetId);
    if (!probedAudioAssets.has(source.assetId)) {
      probedAudioAssets.set(source.assetId, await probe(runtime, asset.path, signal));
    }
    const sourceProbe = probedAudioAssets.get(source.assetId);
    const hasAudioStream = (sourceProbe.streams || []).some((stream) => stream.codec_type === "audio");
    if (!hasAudioStream && source.sourceKind === "audio") {
      fail("Le média audio « " + asset.name + " » ne contient pas de piste audio décodable.");
    }
    if (!hasAudioStream) continue;
    availableAudioSources.push({ ...source, path: asset.path });
  }
  const audioPlan = buildAudioMixPlan(prepared, availableAudioSources, 1);
  emit("progress", { runId: prepared.runId, progress: audioPlan.hasAudio
    ? "FFmpeg synchronise voix, musique et effets…"
    : "FFmpeg assemble le MP4 avec une piste AAC silencieuse…" });
  let muxArgs = [
    "-hide_banner", "-loglevel", "error", "-nostdin", "-n",
    "-f", "h264", "-framerate", prepared.fpsNum + "/" + prepared.fpsDen, "-i", rawTemporary,
  ];
  if (audioPlan.hasAudio) {
    const filterPath = path.join(tempRoot, "audio-mix.filter");
    await writeFile(filterPath, audioPlan.filterComplex + "\n", { flag: "wx" });
    muxArgs.push(...audioPlan.inputArgs, "-filter_complex_script", filterPath,
      "-map", "0:v:0", "-map", "[aout]");
  } else {
    muxArgs.push("-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=48000",
      "-map", "0:v:0", "-map", "1:a:0");
  }
  muxArgs.push(
    "-c:v", "copy", "-c:a", "aac", "-threads:a", "1", "-b:a", "128k",
    "-bsf:v", "setts=pts=N*" + prepared.fpsDen + "/(" + prepared.fpsNum + "*TB):dts=N*"
      + prepared.fpsDen + "/(" + prepared.fpsNum + "*TB):duration=" + prepared.fpsDen + "/(" + prepared.fpsNum + "*TB)",
    "-video_track_timescale", String(prepared.fpsNum),
    "-r", prepared.fpsNum + "/" + prepared.fpsDen, "-fps_mode", "cfr",
    "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
    "-t", String(prepared.durationSeconds), "-movflags", "+faststart",
    "-metadata", "comment=Track Content HyperFrames Studio",
    mp4Temporary,
  );
  await runProcess(runtime.ffmpeg, muxArgs, prepared.compositionRoot, env, signal, () => {}, MAX_RENDER_WALL_TIME_MS);
  await copyFile(mp4Temporary, prepared.paths.output, fsConstants.COPYFILE_EXCL);
  ownedFiles.add(prepared.paths.output);
  const outputInfo = await stat(prepared.paths.output);
  if (!outputInfo.isFile() || !outputInfo.size || outputInfo.size > MAX_RENDER_BYTES) fail("Le MP4 généré est absent ou dépasse la limite de 24 Gio.");

  emit("progress", { runId: prepared.runId, progress: "Vérification FFprobe du MP4 et des codecs…" });
  const probeJson = await probe(runtime, prepared.paths.output, signal);
  const video = (probeJson.streams || []).find((stream) => stream.codec_type === "video");
  const audio = (probeJson.streams || []).find((stream) => stream.codec_type === "audio");
  const formatNames = String(probeJson.format?.format_name || "").split(",");
  if (!formatNames.includes("mp4") || !video || !audio
    || video.codec_name !== "h264" || video.pix_fmt !== "yuv420p"
    || video.color_primaries !== "bt709" || video.color_transfer !== "bt709" || video.color_space !== "bt709"
    || audio.codec_name !== "aac" || Number(audio.sample_rate) !== 48_000 || Number(audio.channels) !== 2) {
    fail("Le MP4 doit contenir une piste H.264 yuv420p BT.709 et une piste AAC stéréo 48 kHz. Relevé : "
      + JSON.stringify({ formatNames, video: video && {
        codec: video.codec_name, pixelFormat: video.pix_fmt, colorPrimaries: video.color_primaries,
        colorTransfer: video.color_transfer, colorSpace: video.color_space,
      }, audio: audio && {
        codec: audio.codec_name, sampleRate: audio.sample_rate, channels: audio.channels,
      }, audioMixSources: audioPlan.tracks.length, streams: (probeJson.streams || []).map((stream) => ({
        type: stream.codec_type, codec: stream.codec_name, channels: stream.channels, sampleRate: stream.sample_rate,
      })) }));
  }
  validateRenderedDimensions(Number(video.width), Number(video.height), prepared.width, prepared.height, prepared.isPreview, prepared.previewShortSidePx);
  const actualFrameRate = parseRate(video.avg_frame_rate) || parseRate(video.r_frame_rate);
  if (Math.abs(actualFrameRate - prepared.fps) > 0.0001) {
    fail("La cadence MP4 ne correspond pas à la composition (moyenne " + (video.avg_frame_rate || "inconnue")
      + ", nominale " + (video.r_frame_rate || "inconnue") + ", attendue " + prepared.fpsNum + "/" + prepared.fpsDen + ").");
  }
  const reportedFrames = Number(video.nb_read_frames);
  if (!Number.isSafeInteger(reportedFrames) || reportedFrames !== prepared.frameCount) {
    fail("Le nombre d’images H.264 ne correspond pas à la plage demandée.");
  }
  const outputDuration = validateRenderedDuration(video.duration, probeJson.format?.duration, prepared.durationSeconds, prepared.fps);

  const targetFrames = [];
  if (prepared.range.frameTimesUs.length) {
    const framesDirectory = path.join(path.dirname(prepared.paths.output), "frames");
    await mkdir(framesDirectory);
    assertInside(prepared.compositionRoot, framesDirectory, "Le dossier des images ciblées");
    ownedDirectories.add(framesDirectory);
    for (let index = 0; index < prepared.range.frameTimesUs.length; index += 1) {
      const timeUs = prepared.range.frameTimesUs[index];
      const globalFrame = Math.floor(timeUs * prepared.fpsNum / (1_000_000 * prepared.fpsDen));
      const relativeFrame = globalFrame - prepared.range.frameStart;
      if (relativeFrame < 0 || relativeFrame >= prepared.frameCount) fail("Une image ciblée tombe hors de la plage rendue.");
      const framePath = path.join(framesDirectory, "frame-" + String(index + 1).padStart(3, "0") + ".png");
      const frameTemporary = path.join(tempRoot, "frame-" + String(index + 1).padStart(3, "0") + ".png");
      await runProcess(runtime.ffmpeg, [
        "-hide_banner", "-loglevel", "error", "-nostdin", "-n",
        "-i", prepared.paths.output,
        "-vf", "select=eq(n\\," + relativeFrame + ")",
        "-vsync", "0", "-frames:v", "1", frameTemporary,
      ], prepared.compositionRoot, env, signal, () => {}, 30_000);
      await copyFile(frameTemporary, framePath, fsConstants.COPYFILE_EXCL);
      ownedFiles.add(framePath);
      const frameInfo = await stat(framePath);
      if (!frameInfo.isFile() || !frameInfo.size) fail("Une image ciblée du preview est vide.");
      targetFrames.push({
        timeUs,
        frameIndex: relativeFrame,
        path: framePath,
        sizeBytes: frameInfo.size,
        sha256: await hashFile(framePath),
      });
    }
  }

  const currentManifest = await readFile(prepared.manifestPath);
  if (sha256(currentManifest) !== prepared.manifestSha256) {
    fail("Le manifeste a changé pendant le rendu; le reçu de révision est refusé.");
  }
  const report = {
    format: "track-content-studio-hyperframes-render",
    schemaVersion: 1,
    runId: prepared.runId,
    projectId: prepared.projectId,
    compositionId: prepared.compositionId,
    compositionRevision: Number(prepared.composition.revision),
    compositionName: String(prepared.composition.name || ""),
    manifestSha256: prepared.manifestSha256,
    videoClipVariations: summarizeAppliedVideoVariations(prepared.composition),
    sourceAssets: prepared.usedAssetIds.map((assetId) => {
      const asset = prepared.assets.get(assetId);
      return { assetId, name: String(asset.name || ""), sha256: asset.sha256, sizeBytes: asset.sizeBytes };
    }),
    resolution: {
      width: prepared.width,
      height: prepared.height,
      sourceWidth: prepared.sourceWidth,
      sourceHeight: prepared.sourceHeight,
      renderScale: prepared.renderScale,
    },
    frameRate: { numerator: prepared.fpsNum, denominator: prepared.fpsDen },
    color: { primaries: "bt709", transfer: "bt709", matrix: "bt709", range: "limited" },
    frameCount: prepared.frameCount,
    durationSeconds: outputDuration,
    requestedRange: {
      startUs: prepared.range.requestedStartUs,
      endUs: prepared.range.requestedEndUs,
      renderedStartUs: prepared.range.startUs,
      renderedEndUs: prepared.range.endUs,
    },
    targetFrames,
    engine: {
      id: "hyperframes",
      version: EXPECTED_HYPERFRAMES_VERSION,
      runtime: "local Desktop package",
      browser: runtimeVersions.browser,
      compositionId: prepared.compositionId,
    },
    renderEngine: "HyperFrames " + EXPECTED_HYPERFRAMES_VERSION + " / packaged Chromium",
    encoder: {
      codec: "h264",
      backend: "FFmpeg " + runtimeVersions.videoEncoder,
      pixelFormat: video.pix_fmt,
      profile: video.profile || "",
      ffmpegVersion: runtimeVersions.ffmpeg,
      bitstreamFormat: "annexb",
      intermediateCodec: "webm",
      audioCodec: "aac",
      audioSource: audioPlan.hasAudio ? "native audio clips and source-video audio, mixed locally by FFmpeg" : "generated silence",
    },
    audioTracks: audioPlan.tracks.map((track) => {
      const asset = prepared.assets.get(track.assetId);
      return { ...track, assetName: String(asset?.name || ""), sha256: asset?.sha256 || "" };
    }),
    renderedVideo: {
      path: prepared.paths.output,
      sizeBytes: outputInfo.size,
      sha256: await hashFile(prepared.paths.output),
      codec: video.codec_name,
      pixelFormat: video.pix_fmt,
      frameRate: video.avg_frame_rate || video.r_frame_rate,
    },
    rawH264: {
      sizeBytes: rawInfo.size,
      sha256: rawSha256,
      codec: "h264",
      bitstreamFormat: "annexb",
      profile: video.profile || "",
    },
    intermediateWebm: {
      sizeBytes: intermediateInfo.size,
      sha256: await hashFile(rawIntermediate),
      frameRate: { numerator: prepared.fpsNum, denominator: prepared.fpsDen },
      frameCount: intermediateFrameCount,
    },
    ffprobeVersion: runtimeVersions.ffprobe,
    startedAt: prepared.startedAt,
    completedAt: new Date().toISOString(),
    status: "completed",
    supportedFeatures: [
      "schema 8 to 11", "images", "video clips at native speed", "graphic clips and VectorRig", "per-clip video effects", "per-video-clip variations and source-audio muting", "text", "text treatments", "text decorations",
      "motion elements", "composition keyframes", "audio clips", "audio gain and fades", "audio envelopes",
      "audio ducking", "token timing", "visible and muted tracks", "preview frame extraction",
    ],
  };
  await writeFile(prepared.paths.report, JSON.stringify(report, null, 2) + "\n", { flag: "wx" });
  ownedFiles.add(prepared.paths.report);
  await rm(prepared.paths.raw, { force: true });
  ownedFiles.delete(prepared.paths.raw);
  return report;
}

function readCommands(controller) {
  const reader = createInterface({ input: process.stdin, crlfDelay: Infinity });
  reader.on("line", (line) => {
    let command;
    try { command = JSON.parse(line); } catch { command = {}; }
    if (command.type === "cancel") controller.abort();
  });
  reader.on("close", () => controller.abort());
  controller.signal.addEventListener("abort", () => reader.close(), { once: true });
  return () => reader.close();
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const controller = new AbortController();
  const stopReadingCommands = readCommands(controller);
  let prepared = null;
  let tempRoot = "";
  let assetServer = null;
  let succeeded = false;
  const ownedFiles = new Set();
  const ownedDirectories = new Set();
  try {
    const desktop = resolveDesktopDataRoot();
    if (!desktop.ready) fail(desktop.reason || "Le stockage Desktop est indisponible.");
    const composition = JSON.parse(await readFile(args.manifest, "utf8"));
    const memoryMiB = Number(composition.width) * Number(composition.height) > 2_073_600 ? 3072 : 2304;
    const resources = { profile: "render", memoryMiB, cpuThreads: 1, locks: ["heavy-render"] };
    let report;
    await withResourceLease(resources, async () => {
      const runtime = await resolvePackagedRuntime();
      const runtimeVersions = await verifyRuntimeCapabilities(runtime, controller.signal);
      prepared = await prepare(args, desktop);
      prepared.runId = args.runId;
      for (const file of [prepared.paths.raw, prepared.paths.output, prepared.paths.report]) {
        await assertAbsent(file, "Une sortie du rendu");
      }
      const server = await startAssetServer(prepared);
      assetServer = server.server;
      const temporary = await createTemporaryProject(prepared, server);
      tempRoot = temporary.tempRoot;
      assertInside(prepared.compositionRoot, tempRoot, "Le dossier temporaire HyperFrames");
      const indexPath = path.join(temporary.project, "index.html");
      const projectConfigPath = path.join(temporary.project, "hyperframes.json");
      for (const file of [indexPath, projectConfigPath]) {
        const info = await lstat(file);
        if (!info.isFile() || info.isSymbolicLink()) fail("La scène temporaire HyperFrames est invalide.");
      }
      const env = runtimeEnvironment(runtime);
      emit("ready", {
        runId: args.runId,
        engine: { id: "hyperframes", version: runtime.version },
        resolution: { width: prepared.width, height: prepared.height },
        frameCount: prepared.frameCount,
        durationSeconds: prepared.durationSeconds,
        range: prepared.range,
      });
      emit("progress", { runId: args.runId, progress: "Vérification locale de la scène HyperFrames…" });
      await runProcess(runtime.node, [runtime.engineEntry, "check"], temporary.project, env, controller.signal, (line) => {
        if (line.trim()) emit("progress", { runId: args.runId, progress: line.trim().slice(0, 240) });
      }, 5 * 60_000);
      report = await muxAndVerify(
        prepared, runtime, runtimeVersions, controller.signal, ownedFiles, ownedDirectories, tempRoot, temporary.project,
      );
    }, {
      signal: controller.signal,
      waitTimeoutMs: 30 * 60_000,
      onWaiting: () => emit("waiting", { runId: args.runId, message: "Le scheduler attend le verrou heavy-render et les ressources disponibles…" }),
      onAcquired: () => emit("resource", { runId: args.runId, message: "Verrou heavy-render réservé; un worker est autorisé." }),
    });
    succeeded = true;
    emit("complete", { runId: args.runId, output: prepared.paths.output, report: prepared.paths.report, sha256: report.renderedVideo.sha256 });
  } catch (error) {
    controller.abort();
    for (const file of ownedFiles) {
      await rm(file, { force: true }).catch(() => undefined);
    }
    for (const directory of ownedDirectories) {
      if (prepared) assertInside(prepared.compositionRoot, directory, "Le dossier des images ciblées", true);
      await rm(directory, { recursive: true, force: true }).catch(() => undefined);
    }
    if (tempRoot) await rm(tempRoot, { recursive: true, force: true }).catch(() => undefined);
    const message = error instanceof Error ? error.message : String(error);
    emit("error", { runId: args.runId, message });
    process.exitCode = error?.code === "ABORT_ERR" || message === "Rendu annulé." ? 2 : 1;
  } finally {
    assetServer?.close();
    if (tempRoot) await rm(tempRoot, { recursive: true, force: true }).catch(() => undefined);
    stopReadingCommands();
    if (!succeeded) process.exitCode = process.exitCode || 1;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch((error) => {
    emit("error", { message: error instanceof Error ? error.message : String(error) });
    process.exitCode = 1;
  });
}
