import { createReadStream, existsSync } from "node:fs";
import { cp, mkdir, readFile, readdir, rename, rm, stat, writeFile } from "node:fs/promises";
import { spawn, spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import path from "node:path";
import ffmpegStatic from "ffmpeg-static";

import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects, normalizePath } from "./capcut-project-service.mjs";
import { beginCapcutAppendTransaction, rollbackCapcutAppendTransaction } from "./capcut-append-transaction-service.mjs";

const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);
const CAPCUT_ROOT = defaultCapcutRoots()[0] || "";
const DESKTOP_DATA_ROOT = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR?.trim()
  ? path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR) : null;
const COMPARISON_MEDIA_ROOT = DESKTOP_DATA_ROOT
  ? path.join(DESKTOP_DATA_ROOT, "artifacts", "comparison", "media")
  : path.join(process.cwd(), "work", "comparison-media");
const COMPARISON_BACKUP_ROOT = DESKTOP_DATA_ROOT
  ? path.join(DESKTOP_DATA_ROOT, "backups", "capcut-comparison")
  : path.join(process.cwd(), "work", "capcut-comparison-backups");
const FULL_SOURCES_ALIGNED_TIMELINE_MODE = "full-sources-aligned-v1";
const COMPARISON_INTRO_SECONDS = 5;
const COMPARISON_BLOCK_SECONDS = 3;
const COMPARISON_OUTRO_SECONDS = 8;
const CAPCUT_EXECUTABLE_CANDIDATES = [
  path.join(process.env.LOCALAPPDATA || "", "CapCut", "Apps", "CapCut.exe"),
  path.join(process.env.LOCALAPPDATA || "", "CapCut", "Apps", "9.3.0.3970", "CapCut.exe"),
  path.join(process.env.LOCALAPPDATA || "", "CapCut", "Apps", "9.2.0.3931", "CapCut.exe"),
];

let creationLock = Promise.resolve();
const COMPARISON_IDEMPOTENCY_TTL_MS = 10 * 60 * 1000;
const comparisonCreationRequests = new Map();
const EMPTY_PROJECT_IDEMPOTENCY_TTL_MS = 10 * 60 * 1000;
const emptyProjectCreationRequests = new Map();

function requireCapcutClosedForManagedRoot(capcutRoot, message) {
  const capcut = capcutRunning();
  const managedRoot = defaultCapcutRoots().some((root) => normalizePath(root) === normalizePath(capcutRoot));
  if (capcut.open && managedRoot) throw new Error(message);
  return capcut;
}

function comparisonCreationFingerprint({ comparison, title, launch = true }) {
  return JSON.stringify({ title, launch: Boolean(launch), comparison });
}

function enqueueComparisonCreation(options) {
  const previous = creationLock;
  let release;
  creationLock = new Promise((resolve) => { release = resolve; });
  return previous
    .then(() => createComparisonUnlocked(options))
    .finally(() => release());
}

function createComparisonWithIdempotency(options) {
  const requestId = typeof options?.requestId === "string" ? options.requestId.trim() : "";
  if (!requestId) return enqueueComparisonCreation(options);
  const fingerprint = comparisonCreationFingerprint(options);
  const existing = comparisonCreationRequests.get(requestId);
  if (existing) {
    if (existing.fingerprint !== fingerprint) {
      return Promise.reject(new Error("La clé de création CapCut est déjà utilisée pour un autre montage."));
    }
    return existing.promise;
  }
  const entry = { fingerprint, promise: null };
  entry.promise = enqueueComparisonCreation(options);
  comparisonCreationRequests.set(requestId, entry);
  void entry.promise.then(
    () => {
      setTimeout(() => {
        if (comparisonCreationRequests.get(requestId) === entry) comparisonCreationRequests.delete(requestId);
      }, COMPARISON_IDEMPOTENCY_TTL_MS).unref?.();
    },
    () => {
      if (comparisonCreationRequests.get(requestId) === entry) comparisonCreationRequests.delete(requestId);
    },
  );
  return entry.promise;
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function finiteNumber(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function inspectVideo(filePath) {
  const command = process.env.FFMPEG_BIN || ffmpegStatic || "ffmpeg";
  const result = spawnSync(command, ["-hide_banner", "-i", filePath], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  const output = `${result.stdout || ""}\n${result.stderr || ""}`;
  const durationMatch = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  const videoMatch = output.match(/Video:.*?(\d{2,5})x(\d{2,5})/is);
  const duration = durationMatch ? Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3]) : 0;
  const media = { duration, width: videoMatch ? Number(videoMatch[1]) : 0, height: videoMatch ? Number(videoMatch[2]) : 0, hasVideo: /Video:/i.test(output), hasAudio: /Audio:/i.test(output) };
  if (!media.hasVideo || !media.duration) throw new Error(`La vidéo locale ne peut pas être analysée par FFmpeg : ${filePath}`);
  return media;
}

function inspectAudio(filePath) {
  const command = process.env.FFMPEG_BIN || ffmpegStatic || "ffmpeg";
  const result = spawnSync(command, ["-hide_banner", "-i", filePath], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  const output = `${result.stdout || ""}\n${result.stderr || ""}`;
  const durationMatch = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  const duration = durationMatch ? Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3]) : 0;
  const media = { duration, width: 0, height: 0, hasVideo: /Video:/i.test(output), hasAudio: /Audio:/i.test(output) };
  if (!media.hasAudio || !media.duration) throw new Error(`Le fichier audio local ne peut pas être analysé par FFmpeg : ${filePath}`);
  return media;
}

function microseconds(seconds) {
  return Math.max(0, Math.round(finiteNumber(seconds) * 1_000_000));
}

function sourceFilePath(source) {
  const raw = String(source?.localPath || "").trim();
  if (!raw || raw.startsWith("Fichier choisi dans le navigateur")) {
    throw new Error(`Le chemin local de ${source?.label || "la source"} est manquant. Charge le fichier dans l’interface ou renseigne son chemin complet.`);
  }
  const resolved = path.isAbsolute(raw) ? path.normalize(raw) : path.resolve(process.cwd(), raw);
  if (!path.extname(resolved)) throw new Error(`Le chemin local de ${source?.label || "la source"} ne désigne pas un fichier vidéo.`);
  return resolved;
}

async function requireVideoFile(source) {
  const filePath = sourceFilePath(source);
  let info;
  try { info = await stat(filePath); } catch { throw new Error(`La vidéo locale est introuvable : ${filePath}`); }
  if (!info.isFile()) throw new Error(`Le chemin local n’est pas un fichier : ${filePath}`);
  return filePath;
}

async function requireAudioFile(audio) {
  const raw = String(audio?.localPath || "").trim();
  if (!raw || raw.startsWith("Fichier choisi dans le navigateur")) throw new Error("Le chemin local du fichier audio est manquant.");
  const filePath = path.isAbsolute(raw) ? path.normalize(raw) : path.resolve(process.cwd(), raw);
  let info;
  try { info = await stat(filePath); } catch { throw new Error(`Le fichier audio local est introuvable : ${filePath}`); }
  if (!info.isFile()) throw new Error(`Le chemin audio local n’est pas un fichier : ${filePath}`);
  if (!path.extname(filePath)) throw new Error("Le chemin audio local ne désigne pas un fichier audio.");
  return filePath;
}

function capcutNeedsShortPath(filePath) {
  const value = String(filePath || "");
  return value.length > 220 || path.basename(value).length > 100 || /[^\x20-\x7e]/.test(value);
}

async function stageCapcutMedia(sourceMedia, audioMedia = null, introMotionMedia = null) {
  const entries = [
    ...sourceMedia.map((media, index) => ({ media, name: index === 0 ? "source-a" : "source-b", kind: "source" })),
    ...(audioMedia ? [{ media: audioMedia, name: "audio", kind: "audio" }] : []),
    ...(introMotionMedia ? [{ media: introMotionMedia, name: "intro-motion", kind: "intro" }] : []),
  ];
  if (!entries.some(({ media }) => capcutNeedsShortPath(media?.path))) {
    return { sourceMedia, audioMedia, introMotionMedia, directory: "" };
  }

  const directory = path.join(
    COMPARISON_MEDIA_ROOT,
    `capcut-${Date.now()}-${randomUUID().slice(0, 8)}`,
  );
  await mkdir(directory, { recursive: true });
  try {
    const staged = [];
    for (const { media, name } of entries) {
      const extension = path.extname(String(media.path || "")) || ".bin";
      const target = path.join(directory, `${name}${extension.toLowerCase()}`);
      await cp(media.path, target);
      staged.push({ ...media, path: target });
    }
    return {
      sourceMedia: staged.slice(0, sourceMedia.length),
      audioMedia: audioMedia ? staged[sourceMedia.length] : null,
      introMotionMedia: introMotionMedia ? staged[sourceMedia.length + (audioMedia ? 1 : 0)] : null,
      directory,
    };
  } catch (error) {
    await rm(directory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

function createComparisonCover(projectPath, sourceMedia) {
  const coverPath = path.join(projectPath, "draft_cover.jpg");
  const first = sourceMedia?.[0];
  const second = sourceMedia?.[1];
  if (!first?.path || !second?.path) return false;
  const firstTime = Math.max(0, finiteNumber(first.duration) - 8).toFixed(3);
  const secondTime = Math.max(0, finiteNumber(second.duration) - 3).toFixed(3);
  const command = process.env.FFMPEG_BIN || ffmpegStatic || "ffmpeg";
  const filter = [
    "[0:v]scale=1080:960:force_original_aspect_ratio=increase,crop=1080:960,setsar=1[top]",
    "[1:v]scale=1080:960:force_original_aspect_ratio=increase,crop=1080:960,setsar=1[bottom]",
    "[top][bottom]vstack=inputs=2,drawbox=y=935:h=50:color=white@0.95:t=fill",
  ].join(";");
  const result = spawnSync(command, [
    "-y", "-ss", firstTime, "-i", first.path,
    "-ss", secondTime, "-i", second.path,
    "-filter_complex", filter,
    "-frames:v", "1", "-q:v", "2", "-update", "1", coverPath,
  ], { encoding: "utf8", windowsHide: true, timeout: 30_000 });
  return !result.error && result.status === 0 && existsSync(coverPath);
}

async function readJson(filePath) {
  try { return JSON.parse(await readFile(filePath, "utf8")); } catch { return null; }
}

async function writeJsonAtomic(filePath, value) {
  const temporary = `${filePath}.track-content-${process.pid}-${Date.now()}.tmp`;
  await writeFile(temporary, `${JSON.stringify(value)}\n`, "utf8");
  try {
    await rename(temporary, filePath);
  } catch (error) {
    await rm(temporary, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function timelineFiles(directory, names = TIMELINE_NAMES) {
  const files = [];
  async function visit(current, depth = 0) {
    if (depth > 4) return;
    let entries = [];
    try { entries = await readdir(current, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      const candidate = path.join(current, entry.name);
      if (entry.isDirectory()) await visit(candidate, depth + 1);
      else if (names.has(entry.name) && await readJson(candidate)) files.push(candidate);
    }
  }
  await visit(directory);
  return files;
}

function videoTracks(data) {
  return (Array.isArray(data?.tracks) ? data.tracks : []).filter((track) => track && track.type === "video");
}

function chooseTemplate(projects) {
  const ranked = projects.map((project) => ({ project, score: 0 })).filter(({ project }) => project.schemaVersion === 360000 && project.appSource === "cc" && project.operatingSystem.toLowerCase() === "windows");
  for (const item of ranked) {
    const data = item.project._data;
    const canvas = data?.canvas_config || {};
    const tracks = videoTracks(data);
    if (canvas.width === 1080 && canvas.height === 1920) item.score += 50;
    if (tracks.length === 2) item.score += 50;
    if (tracks.every((track) => Array.isArray(track.segments) && track.segments.length > 0)) item.score += 10;
    if (!item.project.projectPath.includes(".locked")) item.score += 1;
  }
  ranked.sort((left, right) => right.score - left.score || left.project.name.localeCompare(right.project.name, "fr"));
  const selected = ranked[0];
  if (!selected || selected.score < 100) {
    throw new Error("Aucun modèle CapCut vertical avec deux pistes vidéo n’a été trouvé. Crée une seule fois un brouillon 1080×1920 à deux pistes, puis relance.");
  }
  return selected.project;
}

function emptyMaterialGroups(materials) {
  return Object.fromEntries(Object.entries(materials || {}).map(([key, value]) => [key, Array.isArray(value) ? [] : clone(value)]));
}

function videoMaterial(prototype, source, media, index) {
  const material = clone(prototype || { type: "video", crop: { upper_left_x: 0, upper_left_y: 0, upper_right_x: 1, upper_right_y: 0, lower_left_x: 0, lower_left_y: 1, lower_right_x: 1, lower_right_y: 1 } });
  const id = randomUUID().toUpperCase();
  return {
    ...material,
    id,
    unique_id: "",
    type: "video",
    duration: microseconds(media.duration),
    path: source.path,
    media_path: "",
    material_name: source.fileName || path.basename(source.path),
    width: media.width || source.width || 0,
    height: media.height || source.height || 0,
    has_audio: Boolean(media.hasAudio),
    local_id: "",
    material_id: "",
    source: 0,
    is_copyright: false,
    request_id: "",
    is_ai_generate_content: false,
    aigc_type: 0,
    index,
  };
}

function cleanClip(prototype, layout, role) {
  const clip = clone(prototype?.clip || {});
  const split = layout === "split";
  const sourceAOverlay = layout === "source-a-overlay-on-b-full" && role === "a";
  clip.scale = split ? { x: 1, y: 0.5 } : sourceAOverlay ? { x: 0.5, y: 0.5 } : { x: 1, y: 1 };
  clip.rotation = 0;
  clip.transform = split
    ? { x: 0, y: role === "a" ? 0.5 : -0.5 }
    : sourceAOverlay
      ? { x: 0, y: 0.5 }
    : { x: 0, y: 0 };
  clip.flip = { vertical: false, horizontal: false };
  clip.alpha = 1;
  return clip;
}

function videoSegment(prototype, source, sourceMedia, item, role, materialId, trackRenderIndex, muteSourceAudio = true, visible = true) {
  const startUs = microseconds(item.startSeconds);
  const durationUs = microseconds(item.endSeconds - item.startSeconds);
  const sourceStartUs = microseconds(role === "a" ? item.sourceAStartSeconds : item.sourceBStartSeconds);
  const sourceDuration = finiteNumber(sourceMedia.duration || source.durationSeconds);
  if (sourceStartUs / 1_000_000 + durationUs / 1_000_000 > sourceDuration + 0.1) {
    throw new Error(`Le plan « ${item.caption || "sans nom"} » dépasse la durée de ${source.label || `la source ${role.toUpperCase()}`}.`);
  }
  const split = item.layout === "split";
  const sourceAOverlay = item.layout === "source-a-overlay-on-b-full" && role === "a";
  const segment = clone(prototype || {});
  return {
    ...segment,
    id: randomUUID().toUpperCase(),
    source_timerange: { start: sourceStartUs, duration: durationUs },
    target_timerange: { start: startUs, duration: durationUs },
    render_timerange: { start: 0, duration: 0 },
    speed: 1,
    volume: muteSourceAudio ? 0 : 1,
    last_nonzero_volume: 1,
    material_id: materialId,
    extra_material_refs: [],
    keyframe_refs: [],
    common_keyframes: [],
    lyric_keyframes: null,
    clip: cleanClip(prototype, item.layout, role),
    uniform_scale: {
      on: !split,
      value: split || sourceAOverlay ? 0.5 : 1,
    },
    visible,
    render_index: 10000 + trackRenderIndex,
    track_render_index: trackRenderIndex,
    enable_lut: false,
    enable_adjust: false,
    enable_hsl: false,
    enable_color_curves: false,
    enable_hsl_curves: false,
    enable_color_wheels: false,
    enable_smart_color_adjust: false,
    enable_color_match_adjust: false,
    enable_color_correct_adjust: false,
    enable_adjust_mask: false,
    enable_video_mask: false,
    source: "segmentsourcenormal",
  };
}

function audioMaterial(prototype, audio, media) {
  const material = clone(prototype || {});
  return {
    ...material,
    id: randomUUID().toUpperCase(),
    unique_id: "",
    type: "audio",
    duration: microseconds(media.duration),
    path: media.path,
    media_path: "",
    material_name: audio.fileName || path.basename(media.path),
    name: audio.label || audio.fileName || path.basename(media.path),
    has_audio: true,
    volume: Math.min(1, Math.max(0, finiteNumber(audio.volume, 0.75))),
    local_id: "",
    material_id: "",
    source: 0,
    is_copyright: false,
  };
}

function audioSegment(prototype, materialId, audio, media, projectDurationUs, trackRenderIndex = 3) {
  const startUs = microseconds(audio.startSeconds);
  const availableUs = Math.max(0, microseconds(media.duration) - startUs);
  const durationUs = Math.min(availableUs, Math.max(0, projectDurationUs - startUs));
  if (!durationUs) return null;
  const segment = clone(prototype || {});
  const volume = Math.min(1, Math.max(0, finiteNumber(audio.volume, 0.75)));
  return {
    ...segment,
    id: randomUUID().toUpperCase(),
    source_timerange: { start: 0, duration: durationUs },
    target_timerange: { start: startUs, duration: durationUs },
    render_timerange: { start: 0, duration: 0 },
    speed: 1,
    volume,
    last_nonzero_volume: volume || 1,
    material_id: materialId,
    extra_material_refs: [],
    keyframe_refs: [],
    common_keyframes: [],
    visible: true,
    render_index: 12000,
    track_render_index: trackRenderIndex,
    fade_in_duration: microseconds(audio.fadeInSeconds),
    fade_out_duration: microseconds(audio.fadeOutSeconds),
  };
}

function makeAudioTrack(prototype, segment, trackRenderIndex = 3) {
  if (!segment) return null;
  const track = clone(prototype || { type: "audio", segments: [] });
  track.id = randomUUID().toUpperCase();
  track.type = "audio";
  track.name = "AUDIO · VOIX OFF / MUSIQUE";
  track.segments = [segment];
  track.track_render_index = trackRenderIndex;
  return track;
}

function makeTrack(prototype, role, segments) {
  const track = clone(prototype || { type: "video", segments: [] });
  track.id = randomUUID().toUpperCase();
  track.type = "video";
  track.name = role === "a" ? "COMPARATIF · A EN HAUT / PLEIN ÉCRAN" : "COMPARATIF · B EN BAS / PLEIN ÉCRAN";
  track.segments = segments;
  track.track_render_index = role === "a" ? 1 : 2;
  return track;
}

function makeEmptyVideoTrack(prototype) {
  const track = clone(prototype || { type: "video", segments: [] });
  track.id = randomUUID().toUpperCase();
  track.type = "video";
  track.segments = [];
  track.track_render_index = 0;
  return track;
}

function makeIntroVideoTrack(prototype, segment) {
  const track = clone(prototype || { type: "video", segments: [] });
  track.id = randomUUID().toUpperCase();
  track.type = "video";
  track.name = "INTRO · MOTION OPTIONNELLE";
  track.segments = [segment];
  track.track_render_index = 0;
  return track;
}

function textContent(rawText, existingContent = "") {
  const text = String(rawText || "").trim();
  let content;
  try { content = JSON.parse(existingContent); } catch { content = null; }
  if (!content || typeof content !== "object" || Array.isArray(content)) content = {};
  content.text = text;
  content.styles = Array.isArray(content.styles) && content.styles.length
    ? content.styles.map((style) => ({ ...style, range: [0, text.length] }))
    : [{ fill: { content: { render_type: "solid", solid: { color: [1, 1, 1] } } }, size: 8, bold: true, range: [0, text.length] }];
  return JSON.stringify(content);
}

function makeTextMaterial(prototype, text) {
  const material = clone(prototype || { type: "text", font_size: 8, text_color: "#FFFFFF", text_alpha: 1, alignment: 1, line_feed: 1 });
  material.id = randomUUID().toUpperCase();
  material.type = "text";
  material.content = textContent(text, material.content);
  material.base_content = "";
  material.name = "";
  material.text_color = "#FFFFFF";
  material.text_alpha = 1;
  material.font_size = 8;
  material.alignment = 1;
  material.global_alpha = 1;
  material.is_rich_text = false;
  return material;
}

function makeTextSegment(prototype, materialId, animationId, start, duration, renderIndex, trackRenderIndex) {
  const segment = clone(prototype || { type: "text", clip: {} });
  segment.id = randomUUID().toUpperCase();
  segment.source_timerange = null;
  segment.target_timerange = { start, duration };
  segment.material_id = materialId;
  segment.extra_material_refs = animationId ? [animationId] : [];
  segment.render_index = renderIndex;
  segment.track_render_index = trackRenderIndex;
  segment.volume = 1;
  segment.visible = true;
  segment.clip = { scale: { x: 1, y: 1 }, rotation: 0, transform: { x: 0, y: 0 }, flip: { vertical: false, horizontal: false }, alpha: 1 };
  return segment;
}

function textRanges(comparison, durationUs) {
  const timeline = Array.isArray(comparison?.timeline) ? comparison.timeline : [];
  const first = timeline[0];
  const last = timeline.at(-1);
  const finalTextSegment = [...timeline].reverse().find((item) => item.layout === "text-only") || last;
  const hookEnd = Math.min(durationUs, microseconds(first?.endSeconds || 5));
  const revealStart = Math.min(durationUs, microseconds(finalTextSegment?.startSeconds || Math.max(0, comparison?.targetDurationSeconds - 8)));
  const revealDuration = Math.min(microseconds(4), Math.max(0, durationUs - revealStart));
  const ctaStart = Math.min(durationUs, revealStart + revealDuration);
  return [
    { text: comparison.hook, start: 0, duration: hookEnd, track: "hook-cta", renderIndex: 14000 },
    { text: comparison.reveal, start: revealStart, duration: revealDuration, track: "reveal", renderIndex: 14001 },
    { text: comparison.cta, start: ctaStart, duration: Math.min(microseconds(4), Math.max(0, durationUs - ctaStart)), track: "hook-cta", renderIndex: 14002 },
  ].filter((item) => item.text && item.duration > 0);
}

function replaceComparisonTokens(text, price, label) {
  const min = price?.min === null || price?.min === undefined ? "à renseigner" : String(price.min);
  const max = price?.max === null || price?.max === undefined ? "à renseigner" : String(price.max);
  const unit = price?.currency || "unité";
  const range = `${min}–${max} ${unit}`;
  return String(text || "")
    .replaceAll(`[donnée ${label} min]`, min)
    .replaceAll(`[donnée ${label} max]`, max)
    .replaceAll(`[donnée ${label}]`, range)
    .replaceAll(`[valeur ${label} min]`, min)
    .replaceAll(`[valeur ${label} max]`, max)
    .replaceAll(`[valeur ${label}]`, range)
    .replaceAll(`[data ${label} min]`, min)
    .replaceAll(`[data ${label} max]`, max)
    .replaceAll(`[data ${label}]`, range)
    .replaceAll(`[prix ${label} min]`, min)
    .replaceAll(`[prix ${label} max]`, max)
    .replaceAll(`[prix ${label}]`, range);
}

function resolvedTexts(comparison) {
  return {
    ...comparison,
    hook: replaceComparisonTokens(comparison.hook, comparison.priceA, "A"),
    reveal: replaceComparisonTokens(replaceComparisonTokens(comparison.reveal, comparison.priceA, "A"), comparison.priceB, "B"),
    cta: replaceComparisonTokens(replaceComparisonTokens(comparison.cta, comparison.priceA, "A"), comparison.priceB, "B"),
  };
}

function findTextPrototype(projects) {
  return projects.find((project) => project._data?.materials?.texts?.length && project._data?.tracks?.some((track) => track.type === "text" && track.segments?.length))?._data || null;
}

function findAudioPrototype(projects) {
  for (const project of projects) {
    const material = project._data?.materials?.audios?.[0] || null;
    const track = project._data?.tracks?.find((item) => item.type === "audio" && item.segments?.length) || null;
    if (material || track) return { material, track };
  }
  return { material: null, track: null };
}

function updateProjectMetadata(metadata, projectPath, timelineId, draftId, title, durationUs, capcutRoot = CAPCUT_ROOT, mediaSizeBytes = 0) {
  const next = clone(metadata || {});
  next.draft_name = title;
  next.draft_id = draftId;
  next.draft_fold_path = projectPath.replaceAll("\\", "/");
  next.draft_json_file = `${projectPath.replaceAll("\\", "/")}/draft_content.json`;
  next.draft_cover = "draft_cover.jpg";
  next.draft_root_path = capcutRoot.replaceAll("\\", "/");
  next.tm_duration = durationUs;
  next.tm_draft_removed = 0;
  next.tm_draft_modified = Date.now() * 1000;
  next.tm_draft_create = next.tm_draft_create || Date.now() * 1000;
  // CapCut displays the project size from the underscored field.  Leaving this
  // at zero makes a generated draft appear as `0.0B` on the home screen and
  // prevents CapCut from treating the imported media as ready to open.
  const normalizedMediaSize = Math.max(0, Math.round(finiteNumber(mediaSizeBytes)));
  // The project metadata and the home-screen index use different spellings
  // across CapCut versions, so keep both in sync.
  next.draft_timeline_materials_size_ = normalizedMediaSize;
  next.draft_timeline_materials_size = normalizedMediaSize;
  return next;
}

async function mediaSizeBytes(mediaEntries) {
  let total = 0;
  for (const media of mediaEntries) {
    try {
      const info = await stat(media.path);
      if (info.isFile()) total += info.size;
    } catch { /* CapCut will report the missing media separately. */ }
  }
  return total;
}

function draftMaterialEntry(source, media, metetype = "video") {
  const now = Math.floor(Date.now() / 1000);
  const mediaPath = String(media?.path || source?.localPath || "");
  return {
    ai_group_type: "",
    create_time: now,
    duration: microseconds(media.duration),
    enter_from: 0,
    extra_info: source.fileName || path.basename(mediaPath),
    file_Path: mediaPath.replaceAll("\\", "/"),
    height: media.height || source.height || 0,
    id: randomUUID(),
    import_time: now,
    import_time_ms: Date.now() * 1000,
    item_source: 1,
    material_color_tag: "",
    md5: "",
    metetype,
    roughcut_time_range: { duration: microseconds(media.duration), start: 0 },
    sub_time_range: { duration: -1, start: -1 },
    type: 0,
    width: media.width || source.width || 0,
  };
}

async function patchCompanionMetadata(projectPath, timelineId, trackIds, title) {
  const layoutPath = path.join(projectPath, "timeline_layout.json");
  const layout = await readJson(layoutPath);
  if (layout) {
    layout.dockItems = [{ dockIndex: 0, ratio: 1, timelineIds: [timelineId], timelineNames: [title] }];
    await writeJsonAtomic(layoutPath, layout);
  }
  const bizPath = path.join(projectPath, "draft_biz_config.json");
  const biz = await readJson(bizPath);
  if (biz) {
    biz.timeline_settings = { [timelineId]: { linkage_enabled: true } };
    biz.track_settings = Object.fromEntries(trackIds.map((id) => [id, { height: 85.5 }]));
    await writeJsonAtomic(bizPath, biz);
  }
  const settingsPath = path.join(projectPath, "draft_settings");
  try {
    const settings = await readFile(settingsPath, "utf8");
    await writeFile(settingsPath, settings.replace(/draft_last_edit_time=.*/i, `draft_last_edit_time=${Math.floor(Date.now() / 1000)}`), "utf8");
  } catch { /* optional */ }
}

async function rootMetadataBackup(root, backupRoot = COMPARISON_BACKUP_ROOT) {
  await mkdir(backupRoot, { recursive: true });
  const backup = path.join(backupRoot, `root-meta-${Date.now()}.json`);
  const source = path.join(root, "root_meta_info.json");
  try { await cp(source, backup); } catch { await writeFile(backup, `${JSON.stringify({ all_draft_store: [], draft_ids: 0, root_path: root })}\n`, "utf8"); }
  return backup;
}

async function launchCapcut(projectPath = "") {
  // The top-level CapCut.exe is only a bootstrapper and drops command-line
  // arguments. Launch the installed version directly so the draft path is
  // actually opened instead of showing only the home screen.
  const executable = CAPCUT_EXECUTABLE_CANDIDATES.slice(1).find((candidate) => candidate && existsSync(candidate))
    || CAPCUT_EXECUTABLE_CANDIDATES.find((candidate) => candidate && existsSync(candidate));
  if (!executable) return { launched: false, executable: "" };
  return new Promise((resolve) => {
    const child = spawn(executable, projectPath ? [projectPath] : [], { detached: true, stdio: "ignore", windowsHide: false });
    child.once("error", (error) => resolve({ launched: false, executable, error: error.message }));
    child.once("spawn", () => {
      child.unref();
      resolve({ launched: true, executable });
    });
  });
}

export async function openCapcutDraftExact({ draftId, projectTitle }) {
  if (!String(draftId || "").trim() || !String(projectTitle || "").trim()) {
    throw new Error("L’ouverture CapCut exige le draftId et le titre exacts du brouillon lié.");
  }
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const matches = projects.filter((project) => project.draftId === draftId && project.name === projectTitle);
  if (matches.length !== 1) throw new Error("Le brouillon CapCut exact à ouvrir est introuvable ou ambigu.");
  return launchCapcut(matches[0].projectPath);
}

function roundSeconds(value) {
  return Number(finiteNumber(value).toFixed(6));
}

function comparisonSequence(templateId) {
  if (templateId === "alternating-3s-v1") return ["split", "source-a-full", "split", "source-b-full"];
  if (templateId === "reverse-alternating-3s-v1") return ["split", "source-b-full", "split", "source-a-full"];
  if (templateId === "fullscreen-duel-3s-v1") return ["source-a-full", "source-b-full"];
  return ["source-a-full", "source-b-full", "split"];
}

function comparisonLayoutCaption(layout, blockNumber) {
  if (layout === "split") return `Vue partagée · séquence ${blockNumber}`;
  if (layout === "source-a-full") return `A plein écran · séquence ${blockNumber}`;
  if (layout === "source-b-full") return `B plein écran · séquence ${blockNumber}`;
  if (layout === "source-a-overlay-on-b-full") return `A incrustée · séquence ${blockNumber}`;
  return `Texte seul · séquence ${blockNumber}`;
}

function comparisonLayoutNote(layout) {
  if (layout === "split") return "A en haut et B en bas ; les deux sources montrent leur intervalle suivant.";
  if (layout === "source-a-full") return "A occupe tout le cadre ; B attend sa propre séquence et n’avance pas pendant ce plan.";
  if (layout === "source-b-full") return "B occupe tout le cadre ; A attend sa propre séquence et n’avance pas pendant ce plan.";
  if (layout === "source-a-overlay-on-b-full") return "A est incrustée sur B plein écran ; les deux sources montrent leur intervalle suivant.";
  return "Aucune vidéo pendant ce passage ; le texte CapCut occupe le cadre.";
}

function layoutShowsSource(layout, role) {
  return layout === "split"
    || layout === "source-a-overlay-on-b-full"
    || (role === "a" && layout === "source-a-full")
    || (role === "b" && layout === "source-b-full");
}

function alignedRemainderNote(role, duration) {
  const label = role === "a" ? "A" : "B";
  const other = role === "a" ? "B" : "A";
  return `${label} continue seul(e) pendant le reste de ${duration} s après la fin de ${other} ; aucune image de ${other} n’est inventée.`;
}

function fullSourcesAlignedTimeline(comparison, sourceADuration, sourceBDuration) {
  const sourceA = finiteNumber(sourceADuration);
  const sourceB = finiteNumber(sourceBDuration);
  if (sourceA <= 0 || sourceB <= 0) return comparison.timeline;
  const first = comparison.timeline[0];
  const introSeconds = first?.startSeconds === 0 && first.layout === "text-only" && first.endSeconds > 0
    ? first.endSeconds
    : COMPARISON_INTRO_SECONDS;
  const outroSeconds = COMPARISON_OUTRO_SECONDS;
  const sequence = comparisonSequence(comparison.comparisonTemplateId);
  const timeline = [{
    id: "comparison-segment-01",
    startSeconds: 0,
    endSeconds: roundSeconds(introSeconds),
    layout: "text-only",
    caption: "Accroche · choisir avant la révélation",
    sourceAStartSeconds: 0,
    sourceBStartSeconds: 0,
    note: "Aucune vidéo pendant l’accroche : le texte CapCut occupe l’introduction.",
  }];
  let sourceACursor = 0;
  let sourceBCursor = 0;
  let outputCursor = introSeconds;
  let blockIndex = 0;
  while (sourceACursor < sourceA - 0.000001 && sourceBCursor < sourceB - 0.000001) {
    const layout = sequence[blockIndex % sequence.length];
    const showsA = layoutShowsSource(layout, "a");
    const showsB = layoutShowsSource(layout, "b");
    const availableDurations = [
      showsA ? sourceA - sourceACursor : Number.POSITIVE_INFINITY,
      showsB ? sourceB - sourceBCursor : Number.POSITIVE_INFINITY,
    ];
    const duration = roundSeconds(Math.min(COMPARISON_BLOCK_SECONDS, ...availableDurations));
    if (duration <= 0.000001) break;
    const blockNumber = String(blockIndex + 1).padStart(2, "0");
    const startSeconds = roundSeconds(outputCursor);
    timeline.push({
      id: `comparison-segment-${String(timeline.length + 1).padStart(2, "0")}`,
      startSeconds,
      endSeconds: roundSeconds(startSeconds + duration),
      layout,
      caption: comparisonLayoutCaption(layout, blockNumber),
      sourceAStartSeconds: roundSeconds(sourceACursor),
      sourceBStartSeconds: roundSeconds(sourceBCursor),
      note: comparisonLayoutNote(layout),
    });
    if (showsA) sourceACursor = roundSeconds(sourceACursor + duration);
    if (showsB) sourceBCursor = roundSeconds(sourceBCursor + duration);
    outputCursor = roundSeconds(startSeconds + duration);
    blockIndex += 1;
  }

  const remainderRole = sourceACursor < sourceA - 0.000001 && sourceBCursor >= sourceB - 0.000001
    ? "a"
    : sourceBCursor < sourceB - 0.000001 && sourceACursor >= sourceA - 0.000001
      ? "b"
      : null;
  if (remainderRole) {
    const remainderEnd = remainderRole === "a" ? sourceA : sourceB;
    let remainderCursor = remainderRole === "a" ? sourceACursor : sourceBCursor;
    const remainderDuration = roundSeconds(remainderEnd - remainderCursor);
    while (remainderCursor < remainderEnd - 0.000001) {
      const duration = roundSeconds(Math.min(COMPARISON_BLOCK_SECONDS, remainderEnd - remainderCursor));
      const startSeconds = roundSeconds(outputCursor);
      const layout = remainderRole === "a" ? "source-a-full" : "source-b-full";
      timeline.push({
        id: `comparison-segment-${String(timeline.length + 1).padStart(2, "0")}`,
        startSeconds,
        endSeconds: roundSeconds(startSeconds + duration),
        layout,
        caption: `${remainderRole === "a" ? "Reste A" : "Reste B"} · séquence ${String(blockIndex + 1).padStart(2, "0")}`,
        sourceAStartSeconds: roundSeconds(sourceACursor),
        sourceBStartSeconds: roundSeconds(sourceBCursor),
        note: alignedRemainderNote(remainderRole, remainderDuration),
      });
      remainderCursor = roundSeconds(remainderCursor + duration);
      if (remainderRole === "a") sourceACursor = remainderCursor;
      else sourceBCursor = remainderCursor;
      outputCursor = roundSeconds(startSeconds + duration);
      blockIndex += 1;
    }
  }
  const outroStartSeconds = outputCursor;
  timeline.push({
    id: `comparison-segment-${String(timeline.length + 1).padStart(2, "0")}`,
    startSeconds: outroStartSeconds,
    endSeconds: roundSeconds(outroStartSeconds + outroSeconds),
    layout: "text-only",
    caption: "Révélation et appel à l’action",
    sourceAStartSeconds: 0,
    sourceBStartSeconds: 0,
    note: "Aucune vidéo : révélation de la donnée comparative puis appel à l’action à la fin de la timeline.",
  });
  return timeline;
}

function normalizeComparison(comparison) {
  const timeline = (Array.isArray(comparison?.timeline) ? comparison.timeline : []).map((item) => ({
    ...item,
    startSeconds: Math.max(0, finiteNumber(item.startSeconds)),
    endSeconds: Math.max(0, finiteNumber(item.endSeconds)),
    sourceAStartSeconds: Math.max(0, finiteNumber(item.sourceAStartSeconds)),
    sourceBStartSeconds: Math.max(0, finiteNumber(item.sourceBStartSeconds)),
    layout: ["text-only", "split", "source-a-full", "source-b-full", "source-a-overlay-on-b-full"].includes(item.layout) ? item.layout : "split",
  })).sort((a, b) => a.startSeconds - b.startSeconds);
  if (!timeline.length) throw new Error("La timeline du comparatif est vide.");
  let previousEnd = 0;
  for (const item of timeline) {
    if (item.endSeconds <= item.startSeconds) throw new Error("Un plan CapCut a une durée nulle ou négative.");
    if (item.startSeconds < previousEnd - 0.001) throw new Error("Les plans CapCut se chevauchent. Corrige la timeline avant la génération.");
    previousEnd = item.endSeconds;
  }
  return { ...comparison, timeline, targetDurationSeconds: Math.max(previousEnd, finiteNumber(comparison.targetDurationSeconds, previousEnd)) };
}

const appendTimelineNames = new Set(["draft_content.json", "template-2.tmp", "draft_info.json"]);

function comparisonRoleVisible(role, layout) {
  return layout === "split"
    || layout === "source-a-overlay-on-b-full"
    || (role === "a" && layout === "source-a-full")
    || (role === "b" && layout === "source-b-full");
}

function mediaMaterialPath(material) {
  return String(material?.path || material?.media_path || "").trim();
}

function exactCapcutMaterial(materials, sourcePath, role) {
  const wanted = normalizePath(sourcePath);
  const matches = (Array.isArray(materials) ? materials : []).filter((material) => {
    const candidate = mediaMaterialPath(material);
    return candidate && normalizePath(candidate) === wanted;
  });
  if (matches.length !== 1) {
    throw new Error(matches.length
      ? `La source ${role} correspond à plusieurs matériaux CapCut; le lien physique n’est pas unique.`
      : `La source ${role} n’est pas déjà présente dans le brouillon CapCut lié. Ajoute-la d’abord à ce brouillon, puis sélectionne son chemin exact dans Comparaison.`);
  }
  const material = matches[0];
  if (!String(material.id || material.material_id || "").trim()) {
    throw new Error(`Le matériau CapCut de la source ${role} ne possède pas d’identifiant réutilisable.`);
  }
  return { ...material, id: String(material.id || material.material_id) };
}

async function verifiedSourceFingerprint(filePath, expectedSha256, role) {
  if (!/^[a-f0-9]{64}$/iu.test(String(expectedSha256 || ""))) {
    throw new Error(`La source ${role} doit être inspectée dans Desktop avant l’insertion; son SHA-256 est absent ou invalide.`);
  }
  const before = await stat(filePath, { bigint: true });
  const hasher = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) hasher.update(chunk);
  const after = await stat(filePath, { bigint: true });
  if (before.size !== after.size || before.mtimeNs !== after.mtimeNs) {
    throw new Error(`La source ${role} a changé pendant sa vérification SHA-256.`);
  }
  const actualSha256 = hasher.digest("hex");
  if (actualSha256.toLowerCase() !== String(expectedSha256).toLowerCase()) {
    throw new Error(`Le SHA-256 actuel de la source ${role} ne correspond plus à celui inspecté dans Desktop.`);
  }
  return { sha256: actualSha256, sizeBytes: Number(after.size) };
}

function maxTimelineEnd(data) {
  let end = Math.max(0, finiteNumber(data?.duration));
  for (const track of Array.isArray(data?.tracks) ? data.tracks : []) {
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) {
      const start = finiteNumber(segment?.target_timerange?.start);
      const duration = finiteNumber(segment?.target_timerange?.duration);
      if (duration > 0) end = Math.max(end, start + duration);
    }
  }
  return end;
}

function appendTrackIndex(tracks) {
  return tracks.reduce((index, track) => Math.max(
    index,
    finiteNumber(track?.track_render_index, -1),
    finiteNumber(track?.render_index, -1),
  ), -1) + 1;
}

async function appendComparisonCompanionMetadata(projectPath, timelineId, tracks) {
  const bizPath = path.join(projectPath, "draft_biz_config.json");
  const biz = await readJson(bizPath);
  if (biz) {
    const previous = biz.track_settings && typeof biz.track_settings === "object" && !Array.isArray(biz.track_settings)
      ? biz.track_settings
      : {};
    const trackSettings = { ...previous };
    for (const track of tracks) trackSettings[track.id] = { height: 85.5 };
    await writeJsonAtomic(bizPath, { ...biz, track_settings: trackSettings });
  }
  const settingsPath = path.join(projectPath, "draft_settings");
  try {
    const settings = await readFile(settingsPath, "utf8");
    const updated = /draft_last_edit_time=.*/iu.test(settings)
      ? settings.replace(/draft_last_edit_time=.*/iu, `draft_last_edit_time=${Math.floor(Date.now() / 1000)}`)
      : `${settings.replace(/\s*$/u, "")}\ndraft_last_edit_time=${Math.floor(Date.now() / 1000)}\n`;
    await writeFile(settingsPath, updated, "utf8");
  } catch (error) {
    if (error?.code !== "ENOENT") throw error;
  }
}

/**
 * Appends a comparison to the currently linked CapCut draft. It reuses only
 * media entries already present in that draft and preserves every existing
 * track/material. `appendAuthorization` must re-check the native one-to-one
 * project link before and after the write.
 */
export async function appendComparisonToCurrent({ comparison, projectId, draftId, projectTitle, dataRoot, trackTitle = "COMPARAISON", appendAuthorization, preflightOnly = false, capcutStatus = capcutRunning }) {
  if (typeof appendAuthorization !== "function") throw new Error("L’insertion Comparaison exige une autorisation qui revérifie la liaison native.");
  if (!String(projectId || "").trim() || projectId === "desktop-global") throw new Error("L’insertion Comparaison exige le projectId natif exact.");
  const capcut = capcutStatus();
  if (capcut.detectable === false) throw new Error(`Impossible de confirmer que CapCut est fermé : ${capcut.detectionError || "détection du processus indisponible"}.`);
  if (capcut.open) throw new Error("Ferme CapCut avant d’ajouter la comparaison au brouillon lié.");
  await appendAuthorization();
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const linked = projects.find((project) => project.draftId === draftId);
  if (!linked) throw new Error("Le brouillon CapCut lié est introuvable.");
  if (linked.name !== projectTitle) throw new Error("Le titre CapCut ne correspond plus exactement au projet Desktop lié.");
  const projectPath = linked.projectPath;
  const metadata = await readJson(path.join(projectPath, "draft_meta_info.json"));
  if (metadata?.draft_id && metadata.draft_id !== draftId) throw new Error("Le draftId du dossier CapCut ne correspond pas au draftId lié.");
  if (metadata?.draft_name && metadata.draft_name !== projectTitle) throw new Error("Le titre du dossier CapCut diffère du titre exact lié.");

  let normalized = normalizeComparison(comparison);
  for (const [role, source] of [["A", normalized.sourceA], ["B", normalized.sourceB]]) {
    if (!String(source.sourceId || "").trim()) throw new Error(`La source ${role} doit avoir un identifiant stable.`);
    if (source.projectId !== projectId) throw new Error(`La source ${role} n’est pas liée au projectId natif actif.`);
  }
  if (normalized.sourceA.sourceId === normalized.sourceB.sourceId) throw new Error("Les sources A et B doivent avoir des identifiants distincts.");
  const sourceAPath = await requireVideoFile(normalized.sourceA);
  const sourceBPath = await requireVideoFile(normalized.sourceB);
  if (normalizePath(sourceAPath) === normalizePath(sourceBPath)) throw new Error("Les deux sources doivent être différentes.");
  const sourceFingerprints = await Promise.all([
    verifiedSourceFingerprint(sourceAPath, normalized.sourceA.sha256, "A"),
    verifiedSourceFingerprint(sourceBPath, normalized.sourceB.sha256, "B"),
  ]);
  const audioPath = normalized.audio?.enabled ? await requireAudioFile(normalized.audio) : "";
  const introMotionPath = normalized.introMotion?.enabled
    ? await requireVideoFile({ label: "l’intro motion", localPath: normalized.introMotion.localPath })
    : "";
  const audioFingerprint = audioPath
    ? await verifiedSourceFingerprint(audioPath, normalized.audio.sha256, "audio")
    : null;
  const introFingerprint = introMotionPath
    ? await verifiedSourceFingerprint(introMotionPath, normalized.introMotion.sha256, "intro motion")
    : null;
  const verifyAllSourceFingerprints = async () => {
    await Promise.all([
      verifiedSourceFingerprint(sourceAPath, normalized.sourceA.sha256, "A"),
      verifiedSourceFingerprint(sourceBPath, normalized.sourceB.sha256, "B"),
      ...(audioPath ? [verifiedSourceFingerprint(audioPath, normalized.audio.sha256, "audio")] : []),
      ...(introMotionPath ? [verifiedSourceFingerprint(introMotionPath, normalized.introMotion.sha256, "intro motion")] : []),
    ]);
  };

  const files = await timelineFiles(projectPath, appendTimelineNames);
  if (!files.length) throw new Error("Le brouillon lié ne contient aucune timeline CapCut exploitable.");
  const timelineSnapshots = [];
  for (const file of files) {
    const bytes = await readFile(file);
    let data;
    try { data = JSON.parse(bytes.toString("utf8")); } catch { throw new Error(`Le miroir CapCut ${path.basename(file)} n’est pas un JSON valide.`); }
    if (!Array.isArray(data?.tracks) || !data?.materials || typeof data.materials !== "object") {
      throw new Error(`Le fichier CapCut ${path.basename(file)} n’est pas une timeline compatible.`);
    }
    timelineSnapshots.push({ file, data, bytes, sha256: createHash("sha256").update(bytes).digest("hex") });
  }
  if (new Set(timelineSnapshots.map((item) => item.sha256)).size !== 1) {
    throw new Error("Les miroirs de timeline CapCut divergent déjà; l’insertion est bloquée pour préserver les données.");
  }
  const original = timelineSnapshots[0].data;
  const canvasWidth = finiteNumber(original.canvas_config?.width);
  const canvasHeight = finiteNumber(original.canvas_config?.height);
  if (!canvasWidth || !canvasHeight || canvasHeight <= canvasWidth || Math.abs(canvasWidth / canvasHeight - 9 / 16) > 0.02) {
    throw new Error("Le brouillon CapCut lié doit déjà être vertical 9:16; l’insertion ne modifiera pas son canevas.");
  }
  const sourceAMaterial = exactCapcutMaterial(original.materials.videos, sourceAPath, "A");
  const sourceBMaterial = exactCapcutMaterial(original.materials.videos, sourceBPath, "B");
  if (sourceAMaterial.id === sourceBMaterial.id) throw new Error("Les sources A et B doivent correspondre à deux matériaux CapCut différents.");
  const audioMaterialMatch = audioPath
    ? exactCapcutMaterial(original.materials.audios, audioPath, "audio")
    : null;
  const introMaterial = introMotionPath
    ? exactCapcutMaterial(original.materials.videos, introMotionPath, "intro motion")
    : null;
  const projectSettings = { fps: original.fps ?? null, canvasConfig: clone(original.canvas_config) };
  const mediaFromMaterial = (material, fallbackPath) => ({
    path: mediaMaterialPath(material) || fallbackPath,
    duration: finiteNumber(material.duration) / 1_000_000,
    width: finiteNumber(material.width),
    height: finiteNumber(material.height),
    hasAudio: Boolean(material.has_audio),
  });
  const sourceMedia = [mediaFromMaterial(sourceAMaterial, sourceAPath), mediaFromMaterial(sourceBMaterial, sourceBPath)];
  if (sourceMedia.some((media) => media.duration <= 0)) throw new Error("La durée d’une source CapCut liée est absente ou invalide.");
  if (normalized.timelineMode === FULL_SOURCES_ALIGNED_TIMELINE_MODE) {
    const timeline = fullSourcesAlignedTimeline(normalized, sourceMedia[0].duration, sourceMedia[1].duration);
    normalized = { ...normalized, timeline, targetDurationSeconds: timeline.at(-1)?.endSeconds || normalized.targetDurationSeconds };
  }
  const settings = normalized.capcutSettings || {};
  const formatIntent = {
    planProfile: { width: normalized.width ?? null, height: normalized.height ?? null, frameRate: normalized.frameRate ?? null },
    legacyCapCutProfile: { width: settings.width ?? null, height: settings.height ?? null, frameRate: settings.frameRate ?? null },
    linkedDraft: projectSettings,
    linkedDraftProfileApplied: false,
  };
  const existingTracks = Array.isArray(original.tracks) ? original.tracks : [];
  const baseIndex = appendTrackIndex(existingTracks);
  const offsetUs = maxTimelineEnd(original);
  const shiftedTimeline = normalized.timeline.map((item) => ({
    ...item,
    startSeconds: item.startSeconds + offsetUs / 1_000_000,
    endSeconds: item.endSeconds + offsetUs / 1_000_000,
  }));
  const shifted = { ...normalized, timeline: shiftedTimeline };
  const videoTrackPrototype = existingTracks.find((track) => track.type === "video" && track.segments?.length) || existingTracks.find((track) => track.type === "video") || null;
  const makeRoleSegmentsForAppend = (role, material, media, renderIndex) => shifted.timeline.flatMap((item) => {
    if (!comparisonRoleVisible(role, item.layout) || item.layout === "text-only") return [];
    const source = role === "a" ? normalized.sourceA : normalized.sourceB;
    const sourceStart = role === "a" ? item.sourceAStartSeconds : item.sourceBStartSeconds;
    if (sourceStart + item.endSeconds - item.startSeconds > media.duration + 0.1) {
      throw new Error(`Le plan « ${item.caption || "sans nom"} » dépasse la durée de la source ${role.toUpperCase()} déjà liée à CapCut.`);
    }
    return [videoSegment(videoTrackPrototype?.segments?.[0], source, media, item, role, material.id, renderIndex, settings.sourceAudioMuted !== false)];
  });
  const trackA = makeTrack(videoTrackPrototype, "a", makeRoleSegmentsForAppend("a", sourceAMaterial, sourceMedia[0], baseIndex));
  trackA.name = `${trackTitle} · A`;
  trackA.track_render_index = baseIndex;
  const trackB = makeTrack(videoTrackPrototype, "b", makeRoleSegmentsForAppend("b", sourceBMaterial, sourceMedia[1], baseIndex + 1));
  trackB.name = `${trackTitle} · B`;
  trackB.track_render_index = baseIndex + 1;
  const appendedTracks = [trackA, trackB];
  if (introMaterial) {
    const introMedia = mediaFromMaterial(introMaterial, introMotionPath);
    const first = shifted.timeline[0];
    const introEnd = first?.startSeconds === offsetUs / 1_000_000 && first.layout === "text-only" && first.endSeconds > first.startSeconds
      ? first.endSeconds
      : offsetUs / 1_000_000 + 5;
    const introSource = { label: normalized.introMotion.label || "Intro motion", fileName: normalized.introMotion.fileName || path.basename(introMotionPath), path: introMotionPath };
    const introSegment = videoSegment(videoTrackPrototype?.segments?.[0], introSource, introMedia,
      { startSeconds: offsetUs / 1_000_000, endSeconds: introEnd, sourceAStartSeconds: 0, sourceBStartSeconds: 0, layout: "source-a-full", caption: "Intro motion" },
      "a", introMaterial.id, baseIndex + appendedTracks.length, settings.sourceAudioMuted !== false);
    const introTrack = makeIntroVideoTrack(videoTrackPrototype, introSegment);
    introTrack.track_render_index = baseIndex + appendedTracks.length;
    appendedTracks.push(introTrack);
  }

  const planDurationUs = Math.max(0, ...normalized.timeline.map((item) => microseconds(item.endSeconds)));
  const durationUs = offsetUs + planDurationUs;
  const resolved = resolvedTexts(normalized);
  const textPrototypeData = { materials: original.materials, tracks: existingTracks };
  const textPrototype = textPrototypeData.materials?.texts?.[0] || null;
  const textTrackPrototype = textPrototypeData.tracks.find((track) => track.type === "text" && track.segments?.length) || null;
  const animationPrototype = original.materials?.material_animations?.[0] || null;
  const textMaterials = [];
  const textAnimations = [];
  const textRangesForAppend = textRanges(resolved, planDurationUs)
    .filter((item) => !(introMaterial && item.track === "hook-cta" && item.start === 0))
    .map((item) => ({ ...item, start: item.start + offsetUs }));
  const textRangesByTrack = [textRangesForAppend.filter((item) => item.track === "reveal"), textRangesForAppend.filter((item) => item.track === "hook-cta")];
  const textTracks = settings.addTextOverlays === false ? [] : textRangesByTrack.map((items, index) => {
    const trackRenderIndex = baseIndex + appendedTracks.length + index;
    const segments = items.map((item) => {
      const material = makeTextMaterial(textPrototype, item.text);
      textMaterials.push(material);
      let animationId = "";
      if (animationPrototype) {
        const animation = clone(animationPrototype);
        animation.id = randomUUID().toUpperCase();
        textAnimations.push(animation);
        animationId = animation.id;
      }
      return makeTextSegment(textTrackPrototype?.segments?.[0], material.id, animationId, item.start, item.duration, item.renderIndex, trackRenderIndex);
    });
    if (!segments.length) return null;
    return { ...(clone(textTrackPrototype) || { type: "text", segments: [] }), id: randomUUID().toUpperCase(), type: "text", name: `${trackTitle} · TEXTE ${index + 1}`, segments, track_render_index: trackRenderIndex };
  }).filter(Boolean);
  appendedTracks.push(...textTracks);
  let audioTrack = null;
  if (audioMaterialMatch) {
    const audioMedia = mediaFromMaterial(audioMaterialMatch, audioPath);
    const segment = audioSegment(existingTracks.find((track) => track.type === "audio" && track.segments?.length)?.segments?.[0], audioMaterialMatch.id, normalized.audio, audioMedia, planDurationUs, baseIndex + appendedTracks.length);
    if (segment) segment.target_timerange.start += offsetUs;
    audioTrack = makeAudioTrack(existingTracks.find((track) => track.type === "audio") || null, segment, baseIndex + appendedTracks.length);
    if (audioTrack) { audioTrack.name = `${trackTitle} · AUDIO`; appendedTracks.push(audioTrack); }
  }

  const next = clone(original);
  next.tracks = [...existingTracks, ...appendedTracks];
  next.duration = Math.max(finiteNumber(original.duration), durationUs);
  next.update_time = Math.floor(Date.now() / 1000);
  next.materials.texts = [...(Array.isArray(next.materials.texts) ? next.materials.texts : []), ...textMaterials];
  next.materials.material_animations = [...(Array.isArray(next.materials.material_animations) ? next.materials.material_animations : []), ...textAnimations];
  const projectSettingsPreserved = next.fps === projectSettings.fps
    && JSON.stringify(next.canvas_config) === JSON.stringify(projectSettings.canvasConfig);
  if (!projectSettingsPreserved) throw new Error("Le plan modifierait la cadence ou le canevas global du brouillon CapCut; l’ajout est bloqué.");
  const metadataPath = path.join(projectPath, "draft_meta_info.json");
  const bizPath = path.join(projectPath, "draft_biz_config.json");
  const settingsPath = path.join(projectPath, "draft_settings");
  const transactionFiles = [...timelineSnapshots.map((item) => item.file)];
  for (const candidate of [metadataPath, bizPath, settingsPath]) {
    try { if ((await stat(candidate)).isFile()) transactionFiles.push(candidate); } catch { /* fichier facultatif */ }
  }
  if (preflightOnly) {
    return {
      status: "ready",
      source: { draftId, name: projectTitle, projectPath },
      target: { draftId, name: projectTitle, projectPath },
      inserted: { tracks: appendedTracks.map((track) => track.name), startSeconds: offsetUs / 1_000_000, durationSeconds: planDurationUs / 1_000_000 },
      draftSettings: projectSettings,
      formatIntent,
      sourceBindings: {
        a: { sourceId: normalized.sourceA.sourceId, projectId, sha256: sourceFingerprints[0].sha256, materialId: sourceAMaterial.id, path: sourceAPath },
        b: { sourceId: normalized.sourceB.sourceId, projectId, sha256: sourceFingerprints[1].sha256, materialId: sourceBMaterial.id, path: sourceBPath },
        audio: audioMaterialMatch ? { sha256: audioFingerprint.sha256, materialId: audioMaterialMatch.id, path: audioPath } : null,
        intro: introMaterial ? { sha256: introFingerprint.sha256, materialId: introMaterial.id, path: introMotionPath } : null,
      },
      appliedSettings: { sourceAudioMuted: settings.sourceAudioMuted !== false, addTextOverlays: settings.addTextOverlays !== false, canvasAndFrameRate: "preserved" },
      audit: { sameDraft: true, exactTitle: true, existingTracksPreserved: true, existingVideoMaterialsPreserved: true, mirrorsInSync: true, projectSettingsPreserved: true, importedMediaCount: 0 },
      sourceMaterials: { a: sourceAMaterial.id, b: sourceBMaterial.id, audio: audioMaterialMatch?.id || "", intro: introMaterial?.id || "" },
      timelineId: String(original.id || ""),
    };
  }
  const transaction = await beginCapcutAppendTransaction({ dataRoot, projectPath, draftId, title: projectTitle, files: transactionFiles });
  try {
    for (const item of timelineSnapshots) {
      const current = await readFile(item.file);
      if (createHash("sha256").update(current).digest("hex") !== item.sha256) throw new Error("La timeline CapCut a changé après la sauvegarde; l’insertion a été annulée.");
    }
    await verifyAllSourceFingerprints();
    for (const item of timelineSnapshots) await writeJsonAtomic(item.file, next);
    const latestMetadata = await readJson(metadataPath);
    if (latestMetadata) await writeJsonAtomic(metadataPath, { ...latestMetadata, tm_duration: next.duration, tm_draft_modified: Date.now() * 1000 });
    await appendComparisonCompanionMetadata(projectPath, original.id, appendedTracks);
    await verifyAllSourceFingerprints();
    const capcutAfter = capcutStatus();
    if (capcutAfter.detectable === false) throw new Error(`Impossible de reconfirmer que CapCut est fermé : ${capcutAfter.detectionError || "détection du processus indisponible"}.`);
    if (capcutAfter.open) throw new Error("CapCut a été ouvert pendant l’insertion.");
    await appendAuthorization();
    const after = await discoverCapcutProjects(defaultCapcutRoots());
    const rechecked = after.find((project) => project.draftId === draftId);
    if (!rechecked || rechecked.name !== projectTitle || normalizePath(rechecked.projectPath) !== normalizePath(projectPath)) {
      throw new Error("L’identité, le titre ou le chemin du brouillon lié a changé pendant l’insertion.");
    }
    const writtenHashes = await Promise.all(timelineSnapshots.map(async ({ file }) => createHash("sha256").update(await readFile(file)).digest("hex")));
    const verified = await readJson(timelineSnapshots[0].file);
    const existingTracksPreserved = JSON.stringify(verified.tracks.slice(0, existingTracks.length)) === JSON.stringify(existingTracks);
    const writtenProjectSettingsPreserved = verified.fps === projectSettings.fps
      && JSON.stringify(verified.canvas_config) === JSON.stringify(projectSettings.canvasConfig);
    const appendedNames = appendedTracks.map((track) => track.name);
    if (new Set(writtenHashes).size !== 1 || !existingTracksPreserved || !writtenProjectSettingsPreserved || JSON.stringify(verified.materials.videos) !== JSON.stringify(original.materials.videos)
      || appendedNames.some((name) => !verified.tracks.some((track, index) => index >= existingTracks.length && track.name === name))) {
      throw new Error("Les pistes existantes, médias vidéo ou miroirs n’ont pas passé l’audit d’insertion.");
    }
    return {
      safeAppend: true,
      source: { draftId, name: projectTitle, projectPath },
      target: { draftId, name: projectTitle, projectPath },
      transaction,
      inserted: { tracks: appendedNames, startSeconds: offsetUs / 1_000_000, durationSeconds: planDurationUs / 1_000_000 },
      draftSettings: projectSettings,
      formatIntent,
      sourceBindings: {
        a: { sourceId: normalized.sourceA.sourceId, projectId, sha256: sourceFingerprints[0].sha256, materialId: sourceAMaterial.id, path: sourceAPath },
        b: { sourceId: normalized.sourceB.sourceId, projectId, sha256: sourceFingerprints[1].sha256, materialId: sourceBMaterial.id, path: sourceBPath },
        audio: audioMaterialMatch ? { sha256: audioFingerprint.sha256, materialId: audioMaterialMatch.id, path: audioPath } : null,
        intro: introMaterial ? { sha256: introFingerprint.sha256, materialId: introMaterial.id, path: introMotionPath } : null,
      },
      appliedSettings: { sourceAudioMuted: settings.sourceAudioMuted !== false, addTextOverlays: settings.addTextOverlays !== false, canvasAndFrameRate: "preserved" },
      audit: { sameDraft: true, exactTitle: true, existingTracksPreserved, existingVideoMaterialsPreserved: true, mirrorsInSync: new Set(writtenHashes).size === 1, projectSettingsPreserved: writtenProjectSettingsPreserved, importedMediaCount: 0 },
    };
  } catch (error) {
    try { await rollbackCapcutAppendTransaction(dataRoot, transaction); }
    catch (restoreError) { error.message += ` La restauration de la transaction ${transaction.transactionId} reste requise : ${restoreError.message}`; }
    throw error;
  }
}

async function createComparisonUnlocked({ comparison, title, launch = true, capcutRoot = CAPCUT_ROOT, backupRoot = COMPARISON_BACKUP_ROOT, sourceMedia: sourceMediaOverride = null, audioMedia: audioMediaOverride = null, introMotionMedia: introMotionMediaOverride = null, templateProjectPath = "" }) {
  if (!capcutRoot) throw new Error("Le dossier local des projets CapCut est introuvable.");
  const capcut = capcutRunning();
  if (capcut.open && normalizePath(capcutRoot) === normalizePath(CAPCUT_ROOT)) throw new Error("CapCut est ouvert. Ferme-le avant de générer le brouillon automatique, afin d’éviter qu’il écrase le nouveau projet.");
  let normalized = normalizeComparison(comparison);
  const sourceAPath = await requireVideoFile(normalized.sourceA);
  const sourceBPath = await requireVideoFile(normalized.sourceB);
  if (normalizePath(sourceAPath) === normalizePath(sourceBPath)) throw new Error("Les deux sources doivent être différentes.");

  const discovered = await discoverCapcutProjects([capcutRoot]);
  const projectsWithData = [];
  for (const project of discovered) {
    project._data = await readJson(project.draftPath);
    if (project._data) projectsWithData.push(project);
  }
  const template = templateProjectPath
    ? projectsWithData.find((project) => normalizePath(project.projectPath) === normalizePath(templateProjectPath))
    : chooseTemplate(projectsWithData);
  if (!template) throw new Error("Le modèle CapCut demandé est introuvable dans les brouillons locaux.");
  const templateData = clone(template._data);
  const templateVideos = Array.isArray(templateData.materials?.videos) ? templateData.materials.videos : [];
  const templateTextData = findTextPrototype(projectsWithData);
  const audioPrototypeData = findAudioPrototype(projectsWithData);
  const textPrototype = templateTextData?.materials?.texts?.[0] || null;
  const textTrackPrototype = templateTextData?.tracks?.find((track) => track.type === "text" && track.segments?.length) || null;
  const animationPrototype = templateTextData?.materials?.material_animations?.[0] || null;
  const settings = normalized.capcutSettings || {};
  const audioEnabled = Boolean(normalized.audio?.enabled);
  const audioPath = audioEnabled ? await requireAudioFile(normalized.audio) : "";
  const introMotionEnabled = Boolean(normalized.introMotion?.enabled);
  const introMotionPath = introMotionEnabled ? await requireVideoFile({ label: "l’intro motion", localPath: normalized.introMotion.localPath }) : "";
  const originalSourceMedia = sourceMediaOverride || [
    { path: sourceAPath, ...inspectVideo(sourceAPath) },
    { path: sourceBPath, ...inspectVideo(sourceBPath) },
  ];
  if (normalized.timelineMode === FULL_SOURCES_ALIGNED_TIMELINE_MODE) {
    const timeline = fullSourcesAlignedTimeline(normalized, originalSourceMedia[0]?.duration, originalSourceMedia[1]?.duration);
    normalized = {
      ...normalized,
      timeline,
      targetDurationSeconds: timeline.at(-1)?.endSeconds || normalized.targetDurationSeconds,
    };
  }
  const originalAudioMedia = audioEnabled
    ? (audioMediaOverride || { path: audioPath, ...inspectAudio(audioPath) })
    : null;
  const originalIntroMotionMedia = introMotionEnabled
    ? (introMotionMediaOverride || { path: introMotionPath, ...inspectVideo(introMotionPath) })
    : null;
  const stagedMedia = await stageCapcutMedia(originalSourceMedia, originalAudioMedia, originalIntroMotionMedia);
  const sourceMedia = stagedMedia.sourceMedia;
  const audioMedia = stagedMedia.audioMedia;
  const introMotionMedia = stagedMedia.introMotionMedia;
  const stagingDirectory = stagedMedia.directory;
  const importedMediaSize = await mediaSizeBytes([
    ...sourceMedia,
    ...(audioMedia ? [audioMedia] : []),
    ...(introMotionMedia ? [introMotionMedia] : []),
  ]);
  const tracks = videoTracks(templateData);
  const used = [];
  const videoMaterials = [];
  const firstTimelineSegment = normalized.timeline[0];
  const introEndSeconds = firstTimelineSegment?.startSeconds === 0 && firstTimelineSegment.layout === "text-only" && firstTimelineSegment.endSeconds > 0
    ? firstTimelineSegment.endSeconds
    : 5;
  const introMotionSource = introMotionEnabled && introMotionMedia
    ? {
      label: normalized.introMotion.label || "Intro motion optionnelle",
      fileName: normalized.introMotion.fileName || path.basename(introMotionMedia.path),
      path: introMotionMedia.path,
      width: introMotionMedia.width,
      height: introMotionMedia.height,
    }
    : null;
  const introMotionMaterial = introMotionSource
    ? videoMaterial(templateVideos[0], introMotionSource, introMotionMedia, videoMaterials.length)
    : null;
  if (introMotionMaterial) videoMaterials.push(introMotionMaterial);
  const introMotionSegment = introMotionSource && introMotionMedia
    ? videoSegment(
      tracks[0]?.segments?.[0],
      introMotionSource,
      introMotionMedia,
      { startSeconds: 0, endSeconds: introEndSeconds, sourceAStartSeconds: 0, sourceBStartSeconds: 0, layout: "source-a-full", caption: "Intro motion réelle · introduction" },
      "a",
      introMotionMaterial.id,
      0,
      settings.sourceAudioMuted !== false,
    )
    : null;
  const roleVisibleForLayout = (role, layout) => layout === "split"
    || layout === "source-a-overlay-on-b-full"
    || (role === "a" && layout === "source-a-full")
    || (role === "b" && layout === "source-b-full");
  const makeRoleSegments = (role, trackPrototype, trackRenderIndex) => normalized.timeline.flatMap((item) => {
    const source = role === "a" ? normalized.sourceA : normalized.sourceB;
    const media = sourceMedia[role === "a" ? 0 : 1];
    const active = roleVisibleForLayout(role, item.layout);
    // Do not materialize hidden duplicates on the other video track. The
    // timeline carries each source's own cursor, so inactive blocks would both
    // clutter CapCut and make it look as if source material had been lost.
    if (!active || item.layout === "text-only") return [];
    const sourceStartSeconds = role === "a" ? item.sourceAStartSeconds : item.sourceBStartSeconds;
    const sourceDuration = finiteNumber(media.duration || source.durationSeconds);
    const availableSeconds = sourceDuration - sourceStartSeconds;
    const durationSeconds = item.endSeconds - item.startSeconds;
    if (durationSeconds <= 0.000001) return [];
    if (durationSeconds > availableSeconds + 0.1) {
      throw new Error(`Le plan « ${item.caption || "sans nom"} » dépasse la durée de ${source.label || `la source ${role.toUpperCase()}`}.`);
    }
    const prototypeMaterial = templateVideos[used.length % Math.max(1, templateVideos.length)] || templateVideos[0];
    const material = videoMaterial(prototypeMaterial, { ...source, path: media.path }, media, videoMaterials.length);
    videoMaterials.push(material);
    used.push(material.id);
    return [videoSegment(trackPrototype?.segments?.[0], source, media, item, role, material.id, trackRenderIndex, settings.sourceAudioMuted !== false)];
  });
  // CapCut keeps the leading gap only when the bottom/base video lane is
  // genuinely empty. Never add a transparent or muted clip as a spacer:
  // CapCut can normalize that clip to time zero after reopening the draft.
  const emptyVideoTrack = introMotionSegment ? makeIntroVideoTrack(tracks[0], introMotionSegment) : makeEmptyVideoTrack(tracks[0]);
  const sourceATrack = makeTrack(tracks[0], "a", makeRoleSegments("a", tracks[0], 1));
  const sourceBTrack = makeTrack(tracks[1], "b", makeRoleSegments("b", tracks[1], 2));
  const durationUs = microseconds(Math.max(...normalized.timeline.map((item) => item.endSeconds)));
  const resolved = resolvedTexts(normalized);
  const textMaterials = [];
  const textAnimations = [];
  const textRangesForCapcut = textRanges(resolved, durationUs).filter((item) => !(introMotionSegment && item.track === "hook-cta" && item.start === 0));
  const textRangesByTrack = [
    textRangesForCapcut.filter((item) => item.track === "reveal"),
    textRangesForCapcut.filter((item) => item.track === "hook-cta"),
  ];
  const textTracks = settings.addTextOverlays === false ? [] : textRangesByTrack.map((items, trackIndex) => {
    const trackRenderIndex = (audioMedia ? 4 : 3) + trackIndex;
    const textSegments = items.map((item) => {
      const material = makeTextMaterial(textPrototype, item.text);
      textMaterials.push(material);
      let animationId = "";
      if (animationPrototype) {
        const animation = clone(animationPrototype);
        animation.id = randomUUID().toUpperCase();
        textAnimations.push(animation);
        animationId = animation.id;
      }
      return makeTextSegment(textTrackPrototype?.segments?.[0], material.id, animationId, item.start, item.duration, item.renderIndex, trackRenderIndex);
    });
    if (!textSegments.length) return null;
    return {
      ...(clone(textTrackPrototype) || { type: "text", segments: [] }),
      id: randomUUID().toUpperCase(), type: "text", name: "TEXTE · ACCROCHE / DONNÉE / CTA", segments: textSegments,
      track_render_index: trackRenderIndex,
    };
  }).filter(Boolean);
  const textSegmentCount = textTracks.reduce((sum, track) => sum + track.segments.length, 0);
  const audioMaterialValue = audioMedia ? audioMaterial(audioPrototypeData.material, normalized.audio, audioMedia) : null;
  const audioSegmentValue = audioMaterialValue ? audioSegment(audioPrototypeData.track?.segments?.[0], audioMaterialValue.id, normalized.audio, audioMedia, durationUs, 3) : null;
  const audioTrack = makeAudioTrack(audioPrototypeData.track, audioSegmentValue, 3);
  const next = clone(templateData);
  // CapCut desktop uses a stable local timeline identifier inside each draft
  // (the current Windows template exposes it as `data.id`). The draft itself
  // still receives a fresh draft_id below. Generating a new timeline id makes
  // CapCut create an empty 83099... timeline on open and skip the real one.
  next.id = String(templateData.id || "83099CD4-65B7-468a-BF08-5F52072AD1CC");
  next.name = title;
  next.duration = durationUs;
  next.fps = finiteNumber(settings.frameRate, finiteNumber(normalized.frameRate, 30));
  next.canvas_config = { ...(next.canvas_config || {}), ratio: "9:16", width: finiteNumber(settings.width, finiteNumber(normalized.width, 1080)), height: finiteNumber(settings.height, finiteNumber(normalized.height, 1920)), background: null };
  next.config = { ...(next.config || {}), video_mute: settings.sourceAudioMuted !== false };
  next.update_time = Math.floor(Date.now() / 1000);
  next.platform = { ...(next.platform || {}), app_source: "cc", os: "windows", app_version: template.appVersion || "9.2.0" };
  next.last_modified_platform = clone(next.platform);
  next.tracks = [emptyVideoTrack, sourceATrack, sourceBTrack, ...(audioTrack ? [audioTrack] : []), ...textTracks];
  next.materials = emptyMaterialGroups(next.materials);
  next.materials.videos = videoMaterials;
  next.materials.audios = audioMaterialValue ? [audioMaterialValue] : [];
  next.materials.texts = textMaterials;
  next.materials.material_animations = textAnimations;

  const safeTitle = String(title || "assemblage-deux-videos").normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 48) || "assemblage-deux-videos";
  const projectPath = path.join(capcutRoot, `${safeTitle}-${Date.now()}`);
  const timelineId = next.id;
  const draftId = randomUUID().toUpperCase();
  const nestedTimelinePath = path.join(projectPath, "Timelines", timelineId);
  let rootBackup = "";
  try {
    await cp(template.projectPath, projectPath, { recursive: true, force: false, filter: (source) => path.basename(source).toLowerCase() !== ".locked" });
    createComparisonCover(projectPath, sourceMedia);
    const files = await timelineFiles(projectPath);
    if (!files.length) throw new Error("Le modèle CapCut copié ne contient aucune timeline exploitable.");
    for (const file of files) await writeJsonAtomic(file, next);
    const oldNested = (await readdir(path.join(projectPath, "Timelines"), { withFileTypes: true })).find((entry) => entry.isDirectory());
    if (oldNested && path.join(projectPath, "Timelines", oldNested.name) !== nestedTimelinePath) {
      await rename(path.join(projectPath, "Timelines", oldNested.name), nestedTimelinePath);
      const nestedFiles = await timelineFiles(nestedTimelinePath);
      for (const file of nestedFiles) await writeJsonAtomic(file, next);
    }
    const draftMetaPath = path.join(projectPath, "draft_meta_info.json");
    const draftMeta = await readJson(draftMetaPath);
    const nextDraftMeta = updateProjectMetadata(draftMeta, projectPath, timelineId, draftId, title, durationUs, capcutRoot, importedMediaSize);
    const materialEntries = [
      draftMaterialEntry(normalized.sourceA, sourceMedia[0]),
      draftMaterialEntry(normalized.sourceB, sourceMedia[1]),
      ...(introMotionMedia ? [draftMaterialEntry(normalized.introMotion, introMotionMedia)] : []),
      ...(audioMedia ? [draftMaterialEntry(normalized.audio, audioMedia, "audio")] : []),
    ];
    const existingMaterialGroups = Array.isArray(nextDraftMeta?.draft_materials) ? nextDraftMeta.draft_materials : [];
    nextDraftMeta.draft_materials = existingMaterialGroups.length
      ? existingMaterialGroups.map((group, index) => index === 0 ? { ...group, type: 0, value: materialEntries } : group)
      : [{ type: 0, value: materialEntries }];
    await writeJsonAtomic(draftMetaPath, nextDraftMeta);
    await patchCompanionMetadata(projectPath, timelineId, [emptyVideoTrack.id, sourceATrack.id, sourceBTrack.id, ...textTracks.map((track) => track.id)], title);
    const rootMetaPath = path.join(capcutRoot, "root_meta_info.json");
    const rootMeta = (await readJson(rootMetaPath)) || { all_draft_store: [], draft_ids: 0, root_path: capcutRoot.replaceAll("\\", "/") };
    rootBackup = await rootMetadataBackup(capcutRoot, backupRoot);
    const templateRootEntry = (Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : [])
      .find((item) => normalizePath(item.draft_fold_path) === normalizePath(template.projectPath))
      || rootMeta.all_draft_store?.[0]
      || {};
    const entry = updateProjectMetadata(templateRootEntry, projectPath, timelineId, draftId, title, durationUs, capcutRoot, importedMediaSize);
    entry.draft_root_path = capcutRoot.replaceAll("\\", "/");
    // CapCut's Windows home index writes these two file references with a
    // backslash separator even though draft_fold_path uses forward slashes.
    const rootProjectPath = projectPath.replaceAll("\\", "/");
    entry.draft_cover = `${rootProjectPath}\\draft_cover.jpg`;
    entry.draft_json_file = `${rootProjectPath}\\draft_content.json`;
    entry.streaming_edit_draft_ready = true;
    rootMeta.all_draft_store = [...(Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : []), entry];
    rootMeta.draft_ids = Math.max(finiteNumber(rootMeta.draft_ids), 0) + 1;
    rootMeta.root_path = capcutRoot.replaceAll("\\", "/");
    await writeJsonAtomic(rootMetaPath, rootMeta);
    const launched = launch && settings.openAfterCreate !== false ? await launchCapcut(projectPath) : { launched: false, executable: "" };
    return {
      projectPath,
      draftId,
      timelineId,
      templateProjectPath: template.projectPath,
      templateName: template.name,
      durationSeconds: durationUs / 1_000_000,
      videoTrackCount: introMotionSegment ? 3 : 2,
      audioTrackCount: audioTrack ? 1 : 0,
      textSegmentCount,
      textTrackCount: textTracks.length,
      timelineSegmentCount: normalized.timeline.length,
      timelineProfile: "alternating-3s-v1",
      timelineMode: normalized.timelineMode,
      emptyVideoTrackCount: introMotionSegment ? 0 : 1,
      rootMetadataBackup: rootBackup,
      launched: launched.launched,
      executable: launched.executable,
    };
  } catch (error) {
    await rm(projectPath, { recursive: true, force: true }).catch(() => undefined);
    if (stagingDirectory) await rm(stagingDirectory, { recursive: true, force: true }).catch(() => undefined);
    if (rootBackup) {
      const rootMetaPath = path.join(capcutRoot, "root_meta_info.json");
      await cp(rootBackup, rootMetaPath, { force: true }).catch(() => undefined);
    }
    throw error;
  }
}

export async function createComparisonCapcutProject(options) {
  return createComparisonWithIdempotency(options || {});
}

function emptyProjectCreationFingerprint({ title, launch = false }) {
  return JSON.stringify({ title, launch: Boolean(launch) });
}

function enqueueEmptyProjectCreation(options) {
  const previous = creationLock;
  let release;
  creationLock = new Promise((resolve) => { release = resolve; });
  return previous
    .then(() => createEmptyCapcutUnlocked(options))
    .finally(() => release());
}

function createEmptyProjectWithIdempotency(options) {
  const requestId = typeof options?.requestId === "string" ? options.requestId.trim() : "";
  if (!requestId) return enqueueEmptyProjectCreation(options);
  const fingerprint = emptyProjectCreationFingerprint(options);
  const existing = emptyProjectCreationRequests.get(requestId);
  if (existing) {
    if (existing.fingerprint !== fingerprint) {
      return Promise.reject(new Error("La clé de création CapCut est déjà utilisée pour un autre projet."));
    }
    return existing.promise;
  }
  const entry = { fingerprint, promise: null };
  entry.promise = enqueueEmptyProjectCreation(options);
  emptyProjectCreationRequests.set(requestId, entry);
  void entry.promise.then(
    () => setTimeout(() => {
      if (emptyProjectCreationRequests.get(requestId) === entry) emptyProjectCreationRequests.delete(requestId);
    }, EMPTY_PROJECT_IDEMPOTENCY_TTL_MS).unref?.(),
    () => {
      if (emptyProjectCreationRequests.get(requestId) === entry) emptyProjectCreationRequests.delete(requestId);
    },
  );
  return entry.promise;
}

async function createEmptyCapcutUnlocked({ title, launch = false, capcutRoot = CAPCUT_ROOT, backupRoot = COMPARISON_BACKUP_ROOT }) {
  if (!capcutRoot) throw new Error("Le dossier local des projets CapCut est introuvable.");
  const requestedTitle = String(title || "");
  if (!requestedTitle.trim()) throw new Error("Le titre du projet CapCut est obligatoire.");
  if (requestedTitle !== requestedTitle.trim()) throw new Error("Le titre CapCut ne doit pas contenir d’espace au début ou à la fin.");
  if (requestedTitle.length > 120) throw new Error("Le titre exact du projet CapCut ne peut pas dépasser 120 caractères.");
  requireCapcutClosedForManagedRoot(capcutRoot, "CapCut est ouvert. Ferme-le avant de créer le brouillon vide.");

  const discovered = await discoverCapcutProjects([capcutRoot]);
  const projectsWithData = [];
  for (const project of discovered) {
    project._data = await readJson(project.draftPath);
    if (project._data) projectsWithData.push(project);
  }
  const template = chooseTemplate(projectsWithData);
  const templateData = clone(template._data);
  const safeTitle = requestedTitle.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 48) || "nouveau-projet-capcut";
  const projectPath = path.join(capcutRoot, `${safeTitle}-${Date.now()}-${randomUUID().slice(0, 8)}`);
  const timelineId = String(templateData.id || "83099CD4-65B7-468a-BF08-5F52072AD1CC");
  const draftId = randomUUID().toUpperCase();
  const nestedTimelinePath = path.join(projectPath, "Timelines", timelineId);
  const rootMetaPath = path.join(capcutRoot, "root_meta_info.json");
  const rootMetadataExisted = existsSync(rootMetaPath);
  let rootBackup = "";
  try {
    await cp(template.projectPath, projectPath, { recursive: true, force: false, filter: (candidate) => path.basename(candidate).toLowerCase() !== ".locked" });
    const next = clone(templateData);
    next.id = timelineId;
    next.name = requestedTitle;
    next.duration = 0;
    next.fps = finiteNumber(templateData.fps, 30);
    next.canvas_config = { ...(next.canvas_config || {}), ratio: "9:16", width: 1080, height: 1920, background: null };
    next.update_time = Math.floor(Date.now() / 1000);
    next.platform = { ...(next.platform || {}), app_source: "cc", os: "windows", app_version: template.appVersion || "9.2.0" };
    next.last_modified_platform = clone(next.platform);
    next.tracks = (Array.isArray(templateData.tracks) ? templateData.tracks : []).map((track) => ({ ...clone(track), segments: [] }));
    next.materials = emptyMaterialGroups(next.materials);

    const files = await timelineFiles(projectPath);
    if (!files.length) throw new Error("Le modèle CapCut copié ne contient aucune timeline exploitable.");
    for (const file of files) await writeJsonAtomic(file, next);
    const oldNested = (await readdir(path.join(projectPath, "Timelines"), { withFileTypes: true })).find((entry) => entry.isDirectory());
    if (oldNested && path.join(projectPath, "Timelines", oldNested.name) !== nestedTimelinePath) {
      await rename(path.join(projectPath, "Timelines", oldNested.name), nestedTimelinePath);
      for (const file of await timelineFiles(nestedTimelinePath)) await writeJsonAtomic(file, next);
    }
    const draftMetaPath = path.join(projectPath, "draft_meta_info.json");
    const draftMeta = await readJson(draftMetaPath);
    await writeJsonAtomic(draftMetaPath, {
      ...updateProjectMetadata(draftMeta, projectPath, timelineId, draftId, requestedTitle, 0, capcutRoot, 0),
      draft_materials: [],
    });
    await patchCompanionMetadata(projectPath, timelineId, (Array.isArray(next.tracks) ? next.tracks : []).map((track) => track.id).filter(Boolean), requestedTitle);
    const rootMeta = (await readJson(rootMetaPath)) || { all_draft_store: [], draft_ids: 0, root_path: capcutRoot.replaceAll("\\", "/") };
    rootBackup = await rootMetadataBackup(capcutRoot, backupRoot);
    const templateRootEntry = (Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : [])
      .find((item) => normalizePath(item.draft_fold_path) === normalizePath(template.projectPath))
      || rootMeta.all_draft_store?.[0]
      || {};
    const entry = updateProjectMetadata(templateRootEntry, projectPath, timelineId, draftId, requestedTitle, 0, capcutRoot, 0);
    entry.draft_root_path = capcutRoot.replaceAll("\\", "/");
    const rootProjectPath = projectPath.replaceAll("\\", "/");
    entry.draft_cover = `${rootProjectPath}\\draft_cover.jpg`;
    entry.draft_json_file = `${rootProjectPath}\\draft_content.json`;
    entry.streaming_edit_draft_ready = true;
    rootMeta.all_draft_store = [...(Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : []), entry];
    rootMeta.draft_ids = Math.max(finiteNumber(rootMeta.draft_ids), 0) + 1;
    rootMeta.root_path = capcutRoot.replaceAll("\\", "/");
    await writeJsonAtomic(rootMetaPath, rootMeta);
    const launched = launch && !capcutRunning().open ? await launchCapcut(projectPath) : { launched: false, executable: "" };
    return { projectPath, draftId, timelineId, name: requestedTitle, durationSeconds: 0, videoTrackCount: 0, audioTrackCount: 0, launched: launched.launched, executable: launched.executable, rootMetadataBackup: rootBackup };
  } catch (error) {
    await rm(projectPath, { recursive: true, force: true }).catch(() => undefined);
    if (rootBackup) {
      if (rootMetadataExisted) await cp(rootBackup, rootMetaPath, { force: true }).catch(() => undefined);
      else await rm(rootMetaPath, { force: true }).catch(() => undefined);
      await rm(rootBackup, { force: true }).catch(() => undefined);
    }
    throw error;
  }
}

export async function createEmptyCapcutProject(options) {
  return createEmptyProjectWithIdempotency(options || {});
}

async function createSpeechCapcutUnlocked({ sourcePath, title, launch = true, capcutRoot = CAPCUT_ROOT, backupRoot = COMPARISON_BACKUP_ROOT }) {
  if (!capcutRoot) throw new Error("Le dossier local des projets CapCut est introuvable.");
  const capcut = requireCapcutClosedForManagedRoot(capcutRoot, "CapCut est ouvert. Ferme-le avant de générer le brouillon automatique, afin d’éviter qu’il écrase le nouveau projet.");
  const source = await requireVideoFile({ label: "le rush", localPath: sourcePath, fileName: path.basename(sourcePath) });
  const media = inspectVideo(source);
  const sourceStat = await stat(source);
  const discovered = await discoverCapcutProjects([capcutRoot]);
  const projectsWithData = [];
  for (const project of discovered) {
    project._data = await readJson(project.draftPath);
    if (project._data) projectsWithData.push(project);
  }
  const template = chooseTemplate(projectsWithData);
  const templateData = clone(template._data);
  const templateVideos = Array.isArray(templateData.materials?.videos) ? templateData.materials.videos : [];
  const templateTracks = videoTracks(templateData);
  if (!templateTracks.length) throw new Error("Le modèle CapCut ne contient aucune piste vidéo exploitable.");

  const safeTitle = String(title || "Projet paroles et humains").normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 48) || "projet-paroles-humains";
  const projectPath = path.join(capcutRoot, `${safeTitle}-${Date.now()}`);
  const timelineId = String(templateData.id || "83099CD4-65B7-468a-BF08-5F52072AD1CC");
  const draftId = randomUUID().toUpperCase();
  const nestedTimelinePath = path.join(projectPath, "Timelines", timelineId);
  const mediaFileName = `source${path.extname(source).toLowerCase() || ".mp4"}`;
  const mediaPath = path.join(projectPath, mediaFileName);
  const rootMetaPath = path.join(capcutRoot, "root_meta_info.json");
  const rootMetadataExisted = existsSync(rootMetaPath);
  let rootBackup = "";
  try {
    await cp(template.projectPath, projectPath, { recursive: true, force: false, filter: (candidate) => path.basename(candidate).toLowerCase() !== ".locked" });
    await cp(source, mediaPath, { force: false });
    const sourceDescriptor = { path: mediaPath, fileName: path.basename(source), ...media };
    const material = videoMaterial(templateVideos[0], sourceDescriptor, { ...media, path: mediaPath }, 0);
    const segment = videoSegment(
      templateTracks[0]?.segments?.[0],
      sourceDescriptor,
      { ...media, path: mediaPath },
      { startSeconds: 0, endSeconds: media.duration, sourceAStartSeconds: 0, sourceBStartSeconds: 0, layout: "source-a-full", caption: "Rush original" },
      "a",
      material.id,
      1,
      false,
    );
    const track = makeTrack(templateTracks[0], "a", [segment]);
    track.name = "PAROLES + HUMAINS · RUSH ORIGINAL";
    const next = clone(templateData);
    next.id = timelineId;
    next.name = String(title || "Projet paroles et humains").trim().slice(0, 120) || "Projet paroles et humains";
    next.duration = microseconds(media.duration);
    next.fps = finiteNumber(templateData.fps, 30);
    next.canvas_config = { ...(next.canvas_config || {}), ratio: "9:16", width: finiteNumber(next.canvas_config?.width, 1080), height: finiteNumber(next.canvas_config?.height, 1920), background: null };
    next.update_time = Math.floor(Date.now() / 1000);
    next.platform = { ...(next.platform || {}), app_source: "cc", os: "windows", app_version: template.appVersion || "9.2.0" };
    next.last_modified_platform = clone(next.platform);
    next.tracks = [track];
    next.materials = emptyMaterialGroups(next.materials);
    next.materials.videos = [material];
    next.materials.audios = [];
    next.materials.texts = [];
    next.materials.material_animations = [];
    const files = await timelineFiles(projectPath);
    if (!files.length) throw new Error("Le modèle CapCut copié ne contient aucune timeline exploitable.");
    for (const file of files) await writeJsonAtomic(file, next);
    const oldNested = (await readdir(path.join(projectPath, "Timelines"), { withFileTypes: true })).find((entry) => entry.isDirectory());
    if (oldNested && path.join(projectPath, "Timelines", oldNested.name) !== nestedTimelinePath) {
      await rename(path.join(projectPath, "Timelines", oldNested.name), nestedTimelinePath);
      for (const file of await timelineFiles(nestedTimelinePath)) await writeJsonAtomic(file, next);
    }
    const draftMetaPath = path.join(projectPath, "draft_meta_info.json");
    const draftMeta = await readJson(draftMetaPath);
    await writeJsonAtomic(draftMetaPath, {
      ...updateProjectMetadata(draftMeta, projectPath, timelineId, draftId, next.name, next.duration, capcutRoot, sourceStat.size),
      draft_materials: [{ type: 0, value: [draftMaterialEntry(sourceDescriptor, { ...media, path: mediaPath })] }],
    });
    await patchCompanionMetadata(projectPath, timelineId, [track.id], next.name);
    const rootMeta = (await readJson(rootMetaPath)) || { all_draft_store: [], draft_ids: 0, root_path: capcutRoot.replaceAll("\\", "/") };
    rootBackup = await rootMetadataBackup(capcutRoot, backupRoot);
    const templateRootEntry = (Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : [])
      .find((item) => normalizePath(item.draft_fold_path) === normalizePath(template.projectPath))
      || rootMeta.all_draft_store?.[0]
      || {};
    const entry = updateProjectMetadata(templateRootEntry, projectPath, timelineId, draftId, next.name, next.duration, capcutRoot, sourceStat.size);
    entry.draft_root_path = capcutRoot.replaceAll("\\", "/");
    const rootProjectPath = projectPath.replaceAll("\\", "/");
    entry.draft_cover = `${rootProjectPath}\\draft_cover.jpg`;
    entry.draft_json_file = `${rootProjectPath}\\draft_content.json`;
    entry.streaming_edit_draft_ready = true;
    rootMeta.all_draft_store = [...(Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : []), entry];
    rootMeta.draft_ids = Math.max(finiteNumber(rootMeta.draft_ids), 0) + 1;
    rootMeta.root_path = capcutRoot.replaceAll("\\", "/");
    await writeJsonAtomic(rootMetaPath, rootMeta);
    const launched = launch ? await launchCapcut(projectPath) : { launched: false, executable: "" };
    return { projectPath, draftId, timelineId, name: next.name, sourcePath: mediaPath, durationSeconds: media.duration, videoTrackCount: 1, audioTrackCount: 0, launched: launched.launched, executable: launched.executable, rootMetadataBackup: rootBackup };
  } catch (error) {
    await rm(projectPath, { recursive: true, force: true }).catch(() => undefined);
    if (rootBackup) {
      if (rootMetadataExisted) await cp(rootBackup, rootMetaPath, { force: true }).catch(() => undefined);
      else await rm(rootMetaPath, { force: true }).catch(() => undefined);
      // A failed creation must not leave a backup that can be mistaken for a
      // user-visible operation. Successful creations keep their backup for the
      // caller; failed creations remove every temporary artifact.
      await rm(rootBackup, { force: true }).catch(() => undefined);
    }
    throw error;
  }
}

export async function createSpeechCapcutProject(options) {
  const previous = creationLock;
  let release;
  creationLock = new Promise((resolve) => { release = resolve; });
  await previous;
  try { return await createSpeechCapcutUnlocked(options); } finally { release(); }
}

async function cloneSpeechCapcutUnlocked({ sourceProjectPath, title, capcutRoot = CAPCUT_ROOT, backupRoot = COMPARISON_BACKUP_ROOT }) {
  if (!capcutRoot) throw new Error("Le dossier local des projets CapCut est introuvable.");
  const requestedTitle = String(title || "");
  if (!requestedTitle.trim()) throw new Error("Le titre du projet CapCut est obligatoire.");
  if (requestedTitle !== requestedTitle.trim()) throw new Error("Le titre CapCut ne doit pas être modifié automatiquement : retire les espaces au début ou à la fin.");
  if (requestedTitle.length > 120) throw new Error("Le titre exact du projet CapCut ne peut pas dépasser 120 caractères.");
  const capcut = requireCapcutClosedForManagedRoot(capcutRoot, "CapCut est ouvert. Ferme-le avant de créer la copie de travail, afin de protéger le projet original.");

  const discovered = await discoverCapcutProjects([capcutRoot]);
  const source = discovered.find((project) => normalizePath(project.projectPath) === normalizePath(sourceProjectPath));
  if (!source) throw new Error("Le projet CapCut source est introuvable dans la bibliothèque locale.");
  const sourceData = await readJson(source.draftPath);
  if (!sourceData || !Array.isArray(sourceData.tracks)) throw new Error("La structure du projet CapCut source est illisible.");

  const safeTitle = requestedTitle.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 48) || "projet-paroles-humains";
  const projectPath = path.join(capcutRoot, `${safeTitle}-copie-${Date.now()}-${randomUUID().slice(0, 8)}`);
  const timelineId = String(sourceData.id || "");
  const draftId = randomUUID().toUpperCase();
  const rootMetaPath = path.join(capcutRoot, "root_meta_info.json");
  const rootMetadataExisted = existsSync(rootMetaPath);
  let rootBackup = "";
  try {
    await cp(source.projectPath, projectPath, {
      recursive: true,
      force: false,
      filter: (candidate) => path.basename(candidate).toLowerCase() !== ".locked",
    });

    const timelineDataFiles = await timelineFiles(projectPath);
    if (!timelineDataFiles.length) throw new Error("La copie CapCut ne contient aucune timeline exploitable.");
    for (const file of timelineDataFiles) {
      const timeline = await readJson(file);
      if (!timeline) continue;
      const nextTimeline = { ...timeline, name: requestedTitle, update_time: Math.floor(Date.now() / 1000) };
      await writeJsonAtomic(file, nextTimeline);
    }

    const sourceMetaPath = path.join(source.projectPath, "draft_meta_info.json");
    const draftMetaPath = path.join(projectPath, "draft_meta_info.json");
    const sourceMeta = await readJson(sourceMetaPath);
    const existingMediaSize = finiteNumber(
      sourceMeta?.draft_timeline_materials_size_
        ?? sourceMeta?.draft_timeline_materials_size
        ?? 0,
    );
    const nextMeta = updateProjectMetadata(
      sourceMeta,
      projectPath,
      timelineId,
      draftId,
      requestedTitle,
      finiteNumber(sourceData.duration),
      capcutRoot,
      existingMediaSize,
    );
    await writeJsonAtomic(draftMetaPath, nextMeta);
    await patchCompanionMetadata(
      projectPath,
      timelineId,
      sourceData.tracks.filter((track) => track && track.id).map((track) => track.id),
      requestedTitle,
    );

    const rootMeta = (await readJson(rootMetaPath)) || { all_draft_store: [], draft_ids: 0, root_path: capcutRoot.replaceAll("\\", "/") };
    rootBackup = await rootMetadataBackup(capcutRoot, backupRoot);
    const sourceRootEntry = (Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : [])
      .find((item) => normalizePath(item.draft_fold_path) === normalizePath(source.projectPath))
      || {};
    const entry = updateProjectMetadata(sourceRootEntry, projectPath, timelineId, draftId, requestedTitle, finiteNumber(sourceData.duration), capcutRoot, existingMediaSize);
    entry.draft_root_path = capcutRoot.replaceAll("\\", "/");
    const rootProjectPath = projectPath.replaceAll("\\", "/");
    entry.draft_cover = `${rootProjectPath}\\draft_cover.jpg`;
    entry.draft_json_file = `${rootProjectPath}\\draft_content.json`;
    entry.streaming_edit_draft_ready = true;
    rootMeta.all_draft_store = [...(Array.isArray(rootMeta.all_draft_store) ? rootMeta.all_draft_store : []), entry];
    rootMeta.draft_ids = Math.max(finiteNumber(rootMeta.draft_ids), 0) + 1;
    rootMeta.root_path = capcutRoot.replaceAll("\\", "/");
    await writeJsonAtomic(rootMetaPath, rootMeta);

    return {
      projectPath,
      draftId,
      timelineId,
      name: requestedTitle,
      sourceProjectPath: source.projectPath,
      sourceDraftId: source.draftId,
      durationSeconds: finiteNumber(sourceData.duration) / 1_000_000,
      videoTrackCount: sourceData.tracks.filter((track) => track?.type === "video").length,
      rootMetadataBackup: rootBackup,
      launched: false,
    };
  } catch (error) {
    await rm(projectPath, { recursive: true, force: true }).catch(() => undefined);
    if (rootBackup) {
      if (rootMetadataExisted) await cp(rootBackup, rootMetaPath, { force: true }).catch(() => undefined);
      else await rm(rootMetaPath, { force: true }).catch(() => undefined);
      await rm(rootBackup, { force: true }).catch(() => undefined);
    }
    throw error;
  }
}

export async function cloneSpeechCapcutProject(options) {
  const previous = creationLock;
  let release;
  creationLock = new Promise((resolve) => { release = resolve; });
  await previous;
  try { return await cloneSpeechCapcutUnlocked(options); } finally { release(); }
}

export async function importComparisonSource(file, role) {
  if (!file || typeof file.stream !== "function") throw new Error("Fichier vidéo manquant.");
  if (!/^(a|b)$/.test(String(role))) throw new Error("Rôle de source invalide.");
  return importComparisonAsset(file, role, `source-${role}.mp4`);
}

export async function findLatestComparisonSource(role, fileName = "") {
  const normalizedRole = String(role || "");
  if (!/^(a|b)$/.test(normalizedRole)) throw new Error("Rôle de source invalide.");
  const directory = path.join(COMPARISON_MEDIA_ROOT, normalizedRole);
  let entries = [];
  try { entries = await readdir(directory, { withFileTypes: true }); } catch { return null; }
  const requestedName = String(fileName || "").replace(/[^a-zA-Z0-9._-]+/g, "-");
  const videoEntries = entries
    .filter((entry) => entry.isFile() && /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts)$/i.test(entry.name))
  const matchingEntries = videoEntries.filter((entry) => !requestedName || entry.name.endsWith(`-${requestedName}`) || entry.name === requestedName);
  const candidates = matchingEntries.length ? matchingEntries : videoEntries;
  const withStats = await Promise.all(candidates.map(async (entry) => {
    const candidatePath = path.join(directory, entry.name);
    try { return { entry, candidatePath, stats: await stat(candidatePath) }; } catch { return null; }
  }));
  const selected = withStats.filter(Boolean).sort((left, right) => right.stats.mtimeMs - left.stats.mtimeMs)[0];
  if (!selected) return null;
  return {
    path: selected.candidatePath,
    fileName: selected.entry.name.replace(/^\d+-/, "") || selected.entry.name,
    size: selected.stats.size,
  };
}

async function importComparisonAsset(file, role, fallbackName) {
  const originalName = String(file.name || fallbackName).replace(/[^a-zA-Z0-9._-]+/g, "-");
  const targetDirectory = path.join(COMPARISON_MEDIA_ROOT, role);
  await mkdir(targetDirectory, { recursive: true });
  const targetPath = path.join(targetDirectory, `${Date.now()}-${originalName || fallbackName}`);
  const { createWriteStream } = await import("node:fs");
  const { pipeline } = await import("node:stream/promises");
  await pipeline(file.stream(), createWriteStream(targetPath));
  return { path: targetPath, fileName: originalName, size: file.size || 0 };
}

export async function importComparisonAudio(file) {
  if (!file || typeof file.stream !== "function") throw new Error("Fichier audio manquant.");
  return importComparisonAsset(file, "audio", "audio.mp3");
}

export async function importComparisonIntroMotion(file) {
  if (!file || typeof file.stream !== "function") throw new Error("Fichier d’intro motion manquant.");
  return importComparisonAsset(file, "intro-motion", "intro-motion.webm");
}
