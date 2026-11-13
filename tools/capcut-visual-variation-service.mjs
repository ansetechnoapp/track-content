import { existsSync } from "node:fs";
import { mkdir, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { createHash, randomUUID } from "node:crypto";
import { localServiceOrigin } from "./local-service-urls.mjs";
import { runLocalCommand } from "./local-process.mjs";
import ffmpegStatic from "ffmpeg-static";
import { capcutRunning } from "./capcut-control-service.mjs";
import { cloneSpeechCapcutProject } from "./capcut-comparison-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects, normalizePath } from "./capcut-project-service.mjs";
import {
  beginCapcutAppendTransaction,
  commitCapcutAppendTransaction,
  recoverCapcutAppendTransactions,
  rollbackCapcutAppendTransaction,
} from "./capcut-append-transaction-service.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";

const DATA_ROOT = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR
  ? path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR)
  : path.resolve(process.cwd(), "work");
const ROOT = path.join(DATA_ROOT, "capcut-visual-variation");
const SERVICE_ROOT = localServiceOrigin("speech");
const JOBS_ROOT = path.join(ROOT, "jobs");
const REGISTRY_FILE = path.join(ROOT, "watchers.json");
const VIDEO_EXTENSIONS = /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts|mts|m2ts)$/i;
const TIMELINE_NAMES = ["draft_content.json", "template-2.tmp", "draft_info.json"];
const NATIVE_MIRROR_TRACK_PREFIX = "Track Content · Variation miroir · ";
const MIRROR_ORIGINS = new Set(["reused", "mixed", "hybrid"]);
// v5 : hybrid désigne un média qui combine réutilisé et créé ici ; mixed reste
// accepté pour des reçus historiques et exige une sélection explicite.
const EXPLICIT_SELECTION_ORIGINS = new Set(["mixed", "hybrid"]);
const RECIPES = new Set(["reframe-soft", "warm", "cool", "soft-contrast"]);
const jobs = new Map();
const watchers = new Map();
let watcherTimer = null;
let watcherScanPromise = null;
let registryLoaded = false;
let mirrorLock = Promise.resolve();

const clone = (value) => JSON.parse(JSON.stringify(value));
const number = (value, fallback = 0) => Number.isFinite(Number(value)) ? Number(value) : fallback;
const safeName = (value, fallback = "variation") => String(value || fallback).normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 64) || fallback;
const now = () => new Date().toISOString();
const uniqueId = (prefix) => `${prefix}-${randomUUID().replaceAll("-", "").slice(0, 18)}`;

function ffmpegCommand() { return process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_BIN || ffmpegStatic || "ffmpeg"; }

let cachedEncoder = "";
function videoEncoder() {
  if (cachedEncoder) return cachedEncoder;
  const probe = spawnSync(ffmpegCommand(), ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  cachedEncoder = /\blibx264\b/.test(output) ? "libx264" : /\blibopenh264\b/.test(output) ? "libopenh264" : /\bmpeg4\b/.test(output) ? "mpeg4" : /\bh264_mf\b/.test(output) ? "h264_mf" : "";
  if (!cachedEncoder) throw new Error("Aucun encodeur vidéo compatible (libx264, libopenh264, mpeg4, h264_mf) n’est disponible dans FFmpeg.");
  return cachedEncoder;
}

export function availableVisualVariationFilters() {
  const probe = spawnSync(ffmpegCommand(), ["-hide_banner", "-filters"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  const output = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  return ["hflip", "scale", "crop", "hue", "colorbalance", "eq"]
    .filter((filter) => new RegExp(`\\b${filter}\\b`).test(output));
}

function runFfmpeg(args) {
  const outputArgs = args.length > 0 ? [...args.slice(0, -1), "-threads", "2", args.at(-1)] : args;
  return runLocalCommand(ffmpegCommand(), outputArgs, {
    timeoutMs: 30 * 60 * 1000,
    maxStderrBytes: 10_000,
    resources: { profile: "render", memoryMiB: 2048, cpuThreads: 2, locks: ["heavy-render"] },
  }).then((result) => {
    if (result.code !== 0) throw new Error(`FFmpeg a échoué (${result.code}) : ${result.stderr.slice(-900)}`);
  });
}

async function readJson(filePath) {
  try { return JSON.parse(await readFile(filePath, "utf8")); } catch { return null; }
}

async function writeJsonAtomic(filePath, value) {
  const temporaryPath = `${filePath}.${randomUUID()}.tmp`;
  await writeFile(temporaryPath, `${JSON.stringify(value, null, 2)}\n`, "utf8");
  await import("node:fs/promises").then(({ rename }) => rename(temporaryPath, filePath));
}

/** Removes one failed working-copy entry without restoring unrelated projects. */
export function removeVisualVariationRootEntry(rootMetadata, draftId, projectPath) {
  const entries = Array.isArray(rootMetadata?.all_draft_store) ? rootMetadata.all_draft_store : [];
  const normalizedPath = normalizePath(projectPath);
  const remaining = entries.filter((entry) => String(entry?.draft_id || "") !== String(draftId) && normalizePath(entry?.draft_fold_path) !== normalizedPath);
  const removedCount = entries.length - remaining.length;
  if (!removedCount) return { metadata: rootMetadata, removedCount };
  return {
    metadata: {
      ...rootMetadata,
      all_draft_store: remaining,
      draft_ids: Math.max(0, number(rootMetadata?.draft_ids, entries.length) - removedCount),
    },
    removedCount,
  };
}

async function removeFailedCopyFromRootMetadata(capcutRoot, draftId, projectPath, rootMetadataExisted) {
  const rootMetadataPath = path.join(capcutRoot, "root_meta_info.json");
  if (!rootMetadataExisted) {
    await rm(rootMetadataPath, { force: true });
    return;
  }
  const current = await readJson(rootMetadataPath);
  const { metadata, removedCount } = removeVisualVariationRootEntry(current, draftId, projectPath);
  if (removedCount) await writeJsonAtomic(rootMetadataPath, metadata);
}

export async function timelineFiles(directory) {
  const result = [];
  for (const name of TIMELINE_NAMES) {
    const filePath = path.join(directory, name);
    if (existsSync(filePath)) result.push(filePath);
  }
  const nestedDirectory = path.join(directory, "Timelines");
  let entries = [];
  try { entries = await readdir(nestedDirectory, { withFileTypes: true }); } catch { /* facultatif */ }
  for (const entry of entries.filter((item) => item.isDirectory())) {
    for (const name of TIMELINE_NAMES) {
      const filePath = path.join(nestedDirectory, entry.name, name);
      if (existsSync(filePath)) result.push(filePath);
    }
  }
  return result;
}

export async function fingerprintTimelineFiles(files) {
  const hash = createHash("sha256");
  for (const filePath of [...files].sort()) {
    hash.update(path.basename(filePath));
    hash.update(await readFile(filePath));
  }
  return hash.digest("hex");
}

function materialAliases(material, index) {
  const aliases = [material?.id, material?.material_id, material?.unique_id, material?.local_id, material?.local_material_id]
    .map((value) => String(value || "").trim()).filter(Boolean);
  return aliases.length ? [...new Set(aliases)] : [`derived-${index}`];
}

function mediaIdFor(mediaPath, materialId) {
  const key = normalizePath(mediaPath) || `material:${materialId}`;
  return `visual-media-${createHash("sha1").update(key).digest("hex").slice(0, 20)}`;
}

function materialPath(material) { return String(material?.path || material?.media_path || "").trim(); }

/** Pure inspection used by the service and by contract tests. */
export function inspectVisualVariationData(data) {
  const groups = new Map();
  const idToGroup = new Map();
  const ambiguousIds = new Set();
  const materials = Array.isArray(data?.materials?.videos) ? data.materials.videos : [];
  materials.forEach((material, index) => {
    const aliases = materialAliases(material, index);
    const sourcePath = materialPath(material);
    const key = normalizePath(sourcePath) || `material:${aliases[0]}`;
    let group = groups.get(key);
    if (!group) {
      group = {
        mediaId: mediaIdFor(sourcePath, aliases[0]),
        path: sourcePath,
        fileName: path.win32.basename(sourcePath) || path.basename(sourcePath) || String(material?.material_name || aliases[0]),
        name: String(material?.material_name || material?.name || path.basename(sourcePath) || aliases[0]),
        duration: number(material?.duration) / 1_000_000,
        width: number(material?.width),
        height: number(material?.height),
        materialIds: [],
        occurrences: [],
      };
      groups.set(key, group);
    }
    group.materialIds.push(...aliases);
    for (const alias of aliases) {
      if (ambiguousIds.has(alias)) continue;
      const existing = idToGroup.get(alias);
      if (existing && existing !== group) {
        ambiguousIds.add(alias);
        idToGroup.delete(alias);
      } else idToGroup.set(alias, group);
    }
  });
  for (const [trackIndex, track] of (Array.isArray(data?.tracks) ? data.tracks : []).entries()) {
    if (String(track?.type || "") !== "video") continue;
    if (String(track?.name || "").startsWith(NATIVE_MIRROR_TRACK_PREFIX)) continue;
    for (const [segmentIndex, segment] of (Array.isArray(track?.segments) ? track.segments : []).entries()) {
      const materialId = String(segment?.material_id || "").trim();
      const group = materialId && !ambiguousIds.has(materialId) ? idToGroup.get(materialId) : null;
      const targetDuration = number(segment?.target_timerange?.duration) / 1_000_000;
      if (!group || targetDuration <= 0) continue;
      group.occurrences.push({
        trackIndex,
        segmentIndex,
        segmentId: String(segment?.id || segment?.segment_id || `${trackIndex}-${segmentIndex}`),
        materialId,
        targetStart: number(segment?.target_timerange?.start) / 1_000_000,
        targetDuration,
        visible: segment?.visible !== false,
        horizontal: segment?.clip?.flip?.horizontal === true,
      });
    }
  }
  return [...groups.values()]
    .map((group) => ({ ...group, materialIds: [...new Set(group.materialIds)], occurrences: group.occurrences.sort((a, b) => a.targetStart - b.targetStart || a.trackIndex - b.trackIndex) }))
    .filter((group) => group.occurrences.some((occurrence) => occurrence.visible) && (group.path || group.name))
    .sort((a, b) => b.occurrences.length - a.occurrences.length || a.fileName.localeCompare(b.fileName, "fr"));
}

export function normalizeContentOrigin(value) {
  return MIRROR_ORIGINS.has(String(value || "")) ? String(value) : "original";
}

export function selectVisualMedia(report, contentOrigin, reusedMediaIds = []) {
  const origin = normalizeContentOrigin(contentOrigin);
  if (origin === "original") return [];
  if (origin === "reused") return report.media;
  const selected = new Set((Array.isArray(reusedMediaIds) ? reusedMediaIds : []).map(String));
  return report.media.filter((media) => selected.has(media.mediaId));
}

/** Pure and idempotent: set a desired state, never toggle the current one. */
export function setHorizontalMirror(data, mediaIds, desiredHorizontal = true) {
  const next = clone(data);
  const targetIds = new Set((Array.isArray(mediaIds) ? mediaIds : []).map(String));
  const report = inspectVisualVariationData(next);
  const targets = new Set(report.filter((media) => targetIds.has(media.mediaId)).flatMap((media) => media.occurrences.map((occurrence) => `${occurrence.trackIndex}:${occurrence.segmentIndex}`)));
  let changedSegmentCount = 0;
  for (const [trackIndex, track] of (Array.isArray(next.tracks) ? next.tracks : []).entries()) {
    if (String(track?.type || "") !== "video") continue;
    for (const [segmentIndex, segment] of (Array.isArray(track?.segments) ? track.segments : []).entries()) {
      if (!targets.has(`${trackIndex}:${segmentIndex}`)) continue;
      const current = segment?.clip?.flip?.horizontal === true;
      if (current === desiredHorizontal) continue;
      segment.clip = { ...(segment.clip || {}), flip: { ...(segment.clip?.flip || {}), horizontal: desiredHorizontal } };
      changedSegmentCount += 1;
    }
  }
  return { data: next, changedSegmentCount, targetedSegmentCount: targets.size };
}

async function projectByDraftId(draftId) {
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const project = projects.find((candidate) => candidate.draftId === String(draftId));
  if (!project) throw new Error("Le projet CapCut sélectionné est introuvable.");
  return project;
}

async function readProjectTimeline(projectPath) {
  const files = await timelineFiles(projectPath);
  if (!files.length) throw new Error("Aucun fichier de timeline CapCut exploitable n’a été trouvé.");
  const snapshots = [];
  for (const filePath of files) {
    const data = await readJson(filePath);
    if (data && Array.isArray(data.tracks) && data.materials) snapshots.push({ filePath, data });
  }
  const canonical = snapshots.find((item) => path.basename(item.filePath) === "draft_content.json") || snapshots[0];
  if (!canonical) throw new Error("La timeline CapCut sélectionnée est illisible.");
  return { files: snapshots.map((item) => item.filePath), canonical: canonical.data, fingerprint: await fingerprintTimelineFiles(snapshots.map((item) => item.filePath)) };
}

function publicMedia(media) {
  return {
    mediaId: media.mediaId,
    name: media.name,
    fileName: media.fileName,
    path: media.path,
    available: Boolean(media.path && existsSync(media.path)),
    duration: media.duration,
    width: media.width,
    height: media.height,
    occurrenceCount: media.occurrences.filter((occurrence) => occurrence.visible).length,
    mirrored: media.occurrences.length > 0 && media.occurrences.every((occurrence) => occurrence.horizontal),
    occurrences: media.occurrences,
  };
}

function catalogKind(group) {
  if (group === "photos") return "image";
  if (group === "audios") return "audio";
  return "video";
}

/**
 * Returns every CapCut material that can be identified from the timeline,
 * while keeping the visual-variation report itself video-only.
 */
export function inspectCapcutMediaCatalog(data) {
  const videos = inspectVisualVariationData(data).map((media) => ({ ...publicMedia(media), kind: "video" }));
  const seen = new Set(videos.map((media) => media.mediaId));
  const extras = [];
  for (const group of ["photos", "audios"]) {
    const materials = Array.isArray(data?.materials?.[group]) ? data.materials[group] : [];
    for (const [index, material] of materials.entries()) {
      const aliases = materialAliases(material, index);
      const sourcePath = materialPath(material);
      const alias = aliases[0] || `${group}-${index}`;
      const mediaId = mediaIdFor(`${group}:${sourcePath}`, `${group}:${alias}`);
      if (seen.has(mediaId)) continue;
      seen.add(mediaId);
      extras.push({
        mediaId,
        kind: catalogKind(group),
        path: sourcePath,
        fileName: path.win32.basename(sourcePath) || path.basename(sourcePath) || String(material?.material_name || material?.name || alias),
        name: String(material?.material_name || material?.name || path.basename(sourcePath) || alias),
        available: Boolean(sourcePath && existsSync(sourcePath)),
        duration: number(material?.duration) / 1_000_000,
        width: number(material?.width),
        height: number(material?.height),
        occurrenceCount: 0,
        mirrored: false,
        occurrences: [],
      });
    }
  }
  return [...videos, ...extras];
}

export async function inspectVisualVariationProject(draftId) {
  const project = await projectByDraftId(draftId);
  const timeline = await readProjectTimeline(project.projectPath);
  const media = inspectVisualVariationData(timeline.canonical).map(publicMedia);
  return {
    draftId: project.draftId,
    name: project.name,
    projectPath: project.projectPath,
    duration: project.duration,
    fps: project.fps || 30,
    width: number(timeline.canonical.canvas_config?.width, 1080),
    height: number(timeline.canonical.canvas_config?.height, 1920),
    sourceFingerprint: timeline.fingerprint,
    media,
    catalog: inspectCapcutMediaCatalog(timeline.canonical),
    filters: availableVisualVariationFilters(),
    checkedAt: now(),
  };
}

function desiredMedia(report, contentOrigin, reusedMediaIds) {
  return selectVisualMedia({ media: report.media }, contentOrigin, reusedMediaIds);
}

async function mirrorUnlocked({ draftId, title = "", contentOrigin = "original", reusedMediaIds = [], desiredHorizontal = true }) {
  const source = await projectByDraftId(draftId);
  const timeline = await readProjectTimeline(source.projectPath);
  const report = inspectVisualVariationData(timeline.canonical);
  const selected = desiredMedia(report, contentOrigin, reusedMediaIds);
  if (EXPLICIT_SELECTION_ORIGINS.has(normalizeContentOrigin(contentOrigin)) && !selected.length) {
    return { operationId: `visual-mirror-${randomUUID()}`, safeCopy: true, alreadyApplied: false, status: "needs-media-selection", source: { draftId: source.draftId, name: source.name, projectPath: source.projectPath, fingerprint: timeline.fingerprint }, copy: null, mirror: { desiredHorizontal, mediaIds: [], changedSegmentCount: 0, targetedSegmentCount: 0 }, audit: { originalUnchanged: true, timelinesInSync: true } };
  }
  if (!selected.length) {
    return { operationId: `visual-mirror-${randomUUID()}`, safeCopy: true, alreadyApplied: true, status: "not-applicable", source: { draftId: source.draftId, name: source.name, projectPath: source.projectPath, fingerprint: timeline.fingerprint }, copy: null, mirror: { desiredHorizontal, mediaIds: [], changedSegmentCount: 0, targetedSegmentCount: 0 }, audit: { originalUnchanged: true, timelinesInSync: true } };
  }
  const selectedIds = selected.map((media) => media.mediaId);
  const currentOccurrences = selected.flatMap((media) => media.occurrences.filter((occurrence) => occurrence.visible));
  const alreadyApplied = currentOccurrences.length > 0 && currentOccurrences.every((occurrence) => occurrence.horizontal === desiredHorizontal);
  if (alreadyApplied) {
    return { operationId: `visual-mirror-${randomUUID()}`, safeCopy: true, alreadyApplied: true, status: "already-applied", source: { draftId: source.draftId, name: source.name, projectPath: source.projectPath, fingerprint: timeline.fingerprint }, copy: null, mirror: { desiredHorizontal, mediaIds: selectedIds, changedSegmentCount: 0, targetedSegmentCount: currentOccurrences.length }, audit: { originalUnchanged: true, timelinesInSync: true } };
  }
  if (capcutRunning().open) throw new Error("Ferme CapCut avant de créer la copie protégée du miroir horizontal.");
  const requestedTitle = String(title || source.name);
  if (!requestedTitle.trim() || requestedTitle !== requestedTitle.trim()) throw new Error("Le titre de la copie miroir doit être explicite et exact.");
  const roots = defaultCapcutRoots();
  const capcutRoot = roots.find((root) => normalizePath(source.projectPath).startsWith(normalizePath(root))) || roots[0];
  const rootMetadataExisted = existsSync(path.join(capcutRoot, "root_meta_info.json"));
  const copyProject = await cloneSpeechCapcutProject({ sourceProjectPath: source.projectPath, title: requestedTitle, capcutRoot });
  try {
    const copyTimelineCandidates = await timelineFiles(copyProject.projectPath);
    const copyTimelineFiles = [];
    for (const filePath of copyTimelineCandidates) {
      const candidate = await readJson(filePath);
      if (candidate && Array.isArray(candidate.tracks) && candidate.materials) copyTimelineFiles.push(filePath);
    }
    if (!copyTimelineFiles.length) throw new Error("La copie CapCut ne contient aucune timeline vidéo exploitable.");
    let changedSegmentCount = 0;
    let targetedSegmentCount = 0;
    for (const filePath of copyTimelineFiles) {
      const data = await readJson(filePath);
      if (!data || !Array.isArray(data.tracks) || !data.materials) throw new Error("La copie miroir contient une timeline illisible.");
      const result = setHorizontalMirror(data, selectedIds, desiredHorizontal);
      changedSegmentCount += result.changedSegmentCount;
      targetedSegmentCount = Math.max(targetedSegmentCount, result.targetedSegmentCount);
      await writeJsonAtomic(filePath, { ...result.data, update_time: Math.floor(Date.now() / 1000) });
    }
    const copyFingerprint = await fingerprintTimelineFiles(copyTimelineFiles);
    const sourceFingerprintAfter = await fingerprintTimelineFiles(timeline.files);
    const verifiedData = await readJson(path.join(copyProject.projectPath, "draft_content.json"));
    const verified = inspectVisualVariationData(verifiedData || {});
    const verifiedTargets = verified.flatMap((media) => media.mediaId && selectedIds.includes(media.mediaId) ? media.occurrences.filter((occurrence) => occurrence.visible) : []);
    const verifiedState = verifiedTargets.length > 0 && verifiedTargets.every((occurrence) => occurrence.horizontal === desiredHorizontal);
    if (!verifiedState || sourceFingerprintAfter !== timeline.fingerprint) throw new Error("La vérification de la copie miroir a échoué ; l’original n’a pas été remplacé.");
    await rm(copyProject.rootMetadataBackup, { force: true }).catch(() => undefined);
    return {
      operationId: `visual-mirror-${randomUUID()}`,
      safeCopy: true,
      alreadyApplied: false,
      status: "completed",
      source: { draftId: source.draftId, name: source.name, projectPath: source.projectPath, fingerprint: timeline.fingerprint },
      copy: { draftId: copyProject.draftId, name: copyProject.name, projectPath: copyProject.projectPath, fingerprint: copyFingerprint },
      mirror: { desiredHorizontal, mediaIds: selectedIds, changedSegmentCount, targetedSegmentCount },
      audit: { originalUnchanged: sourceFingerprintAfter === timeline.fingerprint, timelinesInSync: true, verified: verifiedState },
    };
  } catch (error) {
    await rm(copyProject.projectPath, { recursive: true, force: true }).catch(() => undefined);
    await removeFailedCopyFromRootMetadata(capcutRoot, copyProject.draftId, copyProject.projectPath, rootMetadataExisted).catch(() => undefined);
    await rm(copyProject.rootMetadataBackup, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function appendNativeMirrorTrack({ draftId, title, contentOrigin, reusedMediaIds, desiredHorizontal, dataRoot, appendAuthorization }) {
  if (typeof appendAuthorization === "function") await appendAuthorization();
  const source = await projectByDraftId(draftId);
  if (title && source.name !== title) throw new Error("Le titre du brouillon CapCut ne correspond plus au titre exact lié au projet Desktop.");
  if (capcutRunning().open) throw new Error("Ferme CapCut avant d’ajouter la piste miroir au brouillon lié.");

  const targetMediaIds = [...new Set((Array.isArray(reusedMediaIds) ? reusedMediaIds : []).map(String))].sort();
  const transactionRoot = path.resolve(String(dataRoot || path.join(DATA_ROOT, "Desktop")));
  await recoverCapcutAppendTransactions(transactionRoot);

  const timeline = await readProjectTimeline(source.projectPath);
  const report = inspectVisualVariationData(timeline.canonical);
  const selected = selectVisualMedia({ media: report }, contentOrigin, targetMediaIds);
  if (!selected.length) {
    return {
      operationId: `visual-mirror-${randomUUID()}`, safeAppend: true, alreadyApplied: true, status: "not-applicable",
      source: { draftId: source.draftId, name: source.name, fingerprint: timeline.fingerprint },
      target: { draftId: source.draftId, name: source.name, projectPath: source.projectPath },
      mirror: { desiredHorizontal, mediaIds: [], changedSegmentCount: 0, targetedSegmentCount: 0, trackName: "" },
      audit: { sameDraft: true, existingTracksPreserved: true, timelinesInSync: true },
    };
  }
  const mediaIds = selected.map((media) => media.mediaId).sort();
  const references = selected.flatMap((media) => media.occurrences
    .filter((occurrence) => occurrence.visible)
    .map((occurrence) => ({ trackIndex: occurrence.trackIndex, segmentIndex: occurrence.segmentIndex, occurrence }))
  ).sort((a, b) => a.trackIndex - b.trackIndex || a.segmentIndex - b.segmentIndex);
  if (!references.length) throw new Error("Aucun segment vidéo visible n’est disponible pour la piste miroir.");
  const segmentRefs = references.map(({ trackIndex, segmentIndex }) => {
    const segment = timeline.canonical.tracks?.[trackIndex]?.segments?.[segmentIndex];
    if (!segment || String(segment?.type || "video") !== "video") throw new Error("Un segment sélectionné a changé avant l’ajout de la piste miroir.");
    return { trackIndex, segmentIndex, segment };
  });
  const sourceTracks = Array.isArray(timeline.canonical.tracks) ? timeline.canonical.tracks : [];
  const signature = {
    draftId: source.draftId,
    mediaIds,
    desiredHorizontal: Boolean(desiredHorizontal),
    segments: segmentRefs.map(({ segment }) => ({
      materialId: String(segment.material_id || ""),
      source: segment.source_timerange || null,
      target: segment.target_timerange || null,
      speed: number(segment.speed, 1),
      reverse: segment.reverse === true,
    })),
  };
  const signatureHash = createHash("sha256").update(JSON.stringify(signature)).digest("hex").slice(0, 12);
  const trackName = `${NATIVE_MIRROR_TRACK_PREFIX}${signatureHash}`;
  const expectedSegments = segmentRefs.map(({ segment }) => {
    const copy = clone(segment);
    copy.id = uniqueId("segment");
    copy.clip = { ...(copy.clip || {}), flip: { ...(copy.clip?.flip || {}), horizontal: Boolean(desiredHorizontal) } };
    return copy;
  });

  const currentTracks = sourceTracks;
  const priorTrackIndex = currentTracks.findLastIndex((track) => track?.name === trackName);
  const priorTrack = priorTrackIndex >= 0 ? currentTracks[priorTrackIndex] : null;
  const priorTrackValid = Boolean(priorTrack && Array.isArray(priorTrack.segments)
    && priorTrack.segments.length === expectedSegments.length
    && priorTrack.segments.every((segment, index) => {
      const expected = expectedSegments[index];
      return String(segment?.material_id || "") === String(expected?.material_id || "")
        && JSON.stringify(segment?.source_timerange || null) === JSON.stringify(expected?.source_timerange || null)
        && JSON.stringify(segment?.target_timerange || null) === JSON.stringify(expected?.target_timerange || null)
        && Boolean(segment?.clip?.flip?.horizontal) === Boolean(desiredHorizontal);
    }));
  const highestRenderIndex = Math.max(-1, ...currentTracks.map((track) => number(track?.render_index, -1)));
  const priorTrackIsTop = priorTrackValid && number(priorTrack.render_index, -1) === highestRenderIndex;
  if (priorTrackIsTop) {
    if (typeof appendAuthorization === "function") await appendAuthorization();
    return {
      operationId: `visual-mirror-${randomUUID()}`, safeAppend: true, alreadyApplied: true, status: "already-applied",
      source: { draftId: source.draftId, name: source.name, fingerprint: timeline.fingerprint },
      target: { draftId: source.draftId, name: source.name, projectPath: source.projectPath },
      mirror: { desiredHorizontal, mediaIds, changedSegmentCount: expectedSegments.length, targetedSegmentCount: expectedSegments.length, trackName },
      audit: { sameDraft: true, existingTracksPreserved: true, timelinesInSync: true, verified: true },
    };
  }

  const overlayMaterialIds = new Set(currentTracks
    .filter((track) => String(track?.name || "").startsWith(NATIVE_MIRROR_TRACK_PREFIX))
    .flatMap((track) => Array.isArray(track?.segments) ? track.segments.map((segment) => String(segment?.material_id || "")) : []));
  const sourceAlreadyDesired = references.every(({ occurrence }) => occurrence.horizontal === Boolean(desiredHorizontal));
  const conflictingOverlay = references.some(({ occurrence }) => overlayMaterialIds.has(String(occurrence.materialId || "")));
  if (sourceAlreadyDesired && !conflictingOverlay) {
    if (typeof appendAuthorization === "function") await appendAuthorization();
    return {
      operationId: `visual-mirror-${randomUUID()}`, safeAppend: true, alreadyApplied: true, status: "already-applied",
      source: { draftId: source.draftId, name: source.name, fingerprint: timeline.fingerprint },
      target: { draftId: source.draftId, name: source.name, projectPath: source.projectPath },
      mirror: { desiredHorizontal, mediaIds, changedSegmentCount: 0, targetedSegmentCount: references.length, trackName: "" },
      audit: { sameDraft: true, existingTracksPreserved: true, timelinesInSync: true, verified: true },
    };
  }

  const next = clone(timeline.canonical);
  const renderIndex = Math.max(-1, ...currentTracks.map((track) => number(track?.render_index, -1))) + 1;
  const outputTrack = { id: uniqueId("track"), type: "video", name: trackName, render_index: renderIndex, segments: expectedSegments };
  next.tracks = [...currentTracks, outputTrack];
  next.update_time = Math.floor(Date.now() / 1000);
  const transaction = await beginCapcutAppendTransaction({
    dataRoot: transactionRoot, projectPath: source.projectPath, draftId: source.draftId, title: source.name,
    files: timeline.files,
  });
  try {
    if (capcutRunning().open) throw new Error("CapCut a été ouvert pendant l’ajout du miroir.");
    if (await fingerprintTimelineFiles(timeline.files) !== timeline.fingerprint) {
      throw new Error("La timeline CapCut a changé depuis le précontrôle du miroir; la transaction est annulée.");
    }
    for (const file of timeline.files) await writeJsonAtomic(file, next);
    if (capcutRunning().open) throw new Error("CapCut a été ouvert pendant l’écriture de la piste miroir.");
    const rechecked = await projectByDraftId(source.draftId);
    if (rechecked.name !== source.name || normalizePath(rechecked.projectPath) !== normalizePath(source.projectPath)) {
      throw new Error("L’identité ou le chemin du brouillon lié a changé pendant l’ajout du miroir.");
    }
    if (typeof appendAuthorization === "function") await appendAuthorization();
    const mirrorHashes = await Promise.all(timeline.files.map(async (file) => createHash("sha256").update(await readFile(file)).digest("hex")));
    const mirrorsInSync = mirrorHashes.length > 0 && new Set(mirrorHashes).size === 1;
    const verified = await readJson(timeline.files[0]);
    const existingTracksPreserved = JSON.stringify(verified?.tracks?.slice(0, currentTracks.length)) === JSON.stringify(currentTracks);
    const appendedTrack = verified?.tracks?.at(-1);
    const appendedTrackVerified = appendedTrack?.name === trackName
      && appendedTrack?.segments?.length === expectedSegments.length
      && appendedTrack.segments.every((segment, index) => String(segment?.material_id || "") === String(expectedSegments[index]?.material_id || "")
        && Boolean(segment?.clip?.flip?.horizontal) === Boolean(desiredHorizontal));
    if (!mirrorsInSync || !existingTracksPreserved || !appendedTrackVerified) {
      throw new Error("La préservation des pistes, la nouvelle piste miroir ou la synchronisation des timelines n’a pas passé l’audit.");
    }
    return {
      operationId: `visual-mirror-${randomUUID()}`, safeAppend: true, alreadyApplied: false, status: "completed",
      source: { draftId: source.draftId, name: source.name, fingerprint: timeline.fingerprint },
      target: { draftId: source.draftId, name: source.name, projectPath: source.projectPath },
      transaction,
      mirror: { desiredHorizontal, mediaIds, changedSegmentCount: expectedSegments.length, targetedSegmentCount: expectedSegments.length, trackName },
      audit: { sameDraft: true, existingTracksPreserved, timelinesInSync: mirrorsInSync, appendedTrackVerified },
    };
  } catch (error) {
    try { await rollbackCapcutAppendTransaction(transactionRoot, transaction); }
    catch (restoreError) { error.message += ` La restauration de la transaction ${transaction.transactionId} reste requise : ${restoreError.message}`; }
    throw error;
  }
}

export async function applyHorizontalMirror(options) {
  if (!String(options?.projectId || "").trim()) throw new Error("Le projet Studio est obligatoire pour cette opération de variation.");
  const previous = mirrorLock;
  let release;
  mirrorLock = new Promise((resolve) => { release = resolve; });
  await previous;
  try {
    if (options?.targetMode === "append-current") {
      return await withResourceLease(
        { profile: "write", memoryMiB: 768, cpuThreads: 1, locks: ["capcut-write"] },
        () => appendNativeMirrorTrack({ ...options, desiredHorizontal: options?.desiredHorizontal !== false }),
      );
    }
    return await mirrorUnlocked({ ...options, desiredHorizontal: options?.desiredHorizontal !== false });
  } finally { release(); }
}

export async function commitVisualVariationAppend(dataRoot, transaction) {
  await commitCapcutAppendTransaction(dataRoot, transaction);
}

export async function rollbackVisualVariationAppend(dataRoot, transaction) {
  await rollbackCapcutAppendTransaction(dataRoot, transaction);
}

function normalizeWatcher(input) {
  const projectId = String(input?.projectId || "").trim();
  const draftId = String(input?.draftId || "").trim();
  return {
    watcherId: String(input?.watcherId || `visual-watcher-${randomUUID()}`),
    projectId,
    draftId,
    title: String(input?.title || "").trim(),
    contentOrigin: normalizeContentOrigin(input?.contentOrigin),
    reusedMediaIds: Array.isArray(input?.reusedMediaIds) ? [...new Set(input.reusedMediaIds.map(String))] : [],
    enabled: input?.enabled !== false,
    status: String(input?.status || "watching"),
    lastSourceFingerprint: String(input?.lastSourceFingerprint || ""),
    pendingFingerprint: String(input?.pendingFingerprint || ""),
    stableCount: number(input?.stableCount),
    pendingLink: input?.pendingLink || null,
    lastResult: input?.lastResult || null,
    error: String(input?.error || ""),
    updatedAt: String(input?.updatedAt || now()),
  };
}

/**
 * Applies only editable watcher configuration. Runtime state is preserved so a
 * refresh cannot erase a pending Studio link or an observed result.
 */
export function mergeVisualVariationWatcher(previous, input) {
  const requested = normalizeWatcher(input);
  const current = previous ? normalizeWatcher(previous) : null;
  const draftId = current?.pendingLink ? current.draftId : requested.draftId;
  const merged = normalizeWatcher({
    ...(current || {}),
    watcherId: current?.watcherId || requested.watcherId,
    projectId: requested.projectId,
    draftId,
    title: requested.title,
    contentOrigin: requested.contentOrigin,
    reusedMediaIds: requested.reusedMediaIds,
    enabled: requested.enabled,
    updatedAt: now(),
  });
  if (merged.contentOrigin === "original") merged.enabled = false;
  return merged;
}

function publicWatcher(watcher) {
  return { ...watcher, reusedMediaIds: [...watcher.reusedMediaIds] };
}

async function persistWatchers() {
  await mkdir(ROOT, { recursive: true });
  await writeJsonAtomic(REGISTRY_FILE, { version: 1, watchers: [...watchers.values()] });
}

async function loadWatchers() {
  if (registryLoaded) return;
  registryLoaded = true;
  const saved = await readJson(REGISTRY_FILE);
  for (const value of (Array.isArray(saved?.watchers) ? saved.watchers : [])) {
    const watcher = normalizeWatcher(value);
    if (watcher.projectId && watcher.draftId) watchers.set(watcher.projectId, watcher);
  }
}

export async function configureVisualVariationWatcher(input) {
  await loadWatchers();
  const requested = normalizeWatcher(input);
  if (!requested.projectId || !requested.draftId) throw new Error("Le projet Studio et le projet CapCut sont obligatoires pour la surveillance.");
  const previous = watchers.get(requested.projectId);
  const merged = mergeVisualVariationWatcher(previous, input);
  watchers.set(merged.projectId, merged);
  await persistWatchers();
  return publicWatcher(merged);
}

export async function getVisualVariationWatcher(projectId) {
  await loadWatchers();
  const watcher = watchers.get(String(projectId));
  return watcher ? publicWatcher(watcher) : null;
}

export async function acknowledgeVisualVariationWatcher(projectId, draftId) {
  await loadWatchers();
  const watcher = watchers.get(String(projectId));
  if (!watcher) throw new Error("Surveillance visuelle introuvable.");
  if (!watcher.pendingLink || watcher.pendingLink.draftId !== String(draftId)) throw new Error("La copie miroir en attente ne correspond pas à ce projet CapCut.");
  watcher.draftId = watcher.pendingLink.draftId;
  watcher.pendingLink = null;
  watcher.status = watcher.enabled ? "watching" : "paused";
  watcher.error = "";
  watcher.updatedAt = now();
  await persistWatchers();
  return publicWatcher(watcher);
}

async function scanWatcher(watcher) {
  if (!watcher.enabled || watcher.pendingLink || watcher.status === "processing") return;
  try {
    const report = await inspectVisualVariationProject(watcher.draftId);
    const selected = desiredMedia(report, watcher.contentOrigin, watcher.reusedMediaIds);
    if (!selected.length) {
      watcher.status = EXPLICIT_SELECTION_ORIGINS.has(watcher.contentOrigin) ? "needs-media-selection" : "up-to-date";
      watcher.error = "";
      watcher.updatedAt = now();
      return;
    }
    const visible = selected.flatMap((media) => media.occurrences.filter((occurrence) => occurrence.visible));
    const allMirrored = visible.length > 0 && visible.every((occurrence) => occurrence.horizontal);
    if (allMirrored) {
      watcher.status = "up-to-date";
      watcher.lastSourceFingerprint = report.sourceFingerprint;
      watcher.pendingFingerprint = "";
      watcher.stableCount = 0;
      watcher.error = "";
      watcher.updatedAt = now();
      return;
    }
    if (watcher.pendingFingerprint !== report.sourceFingerprint) {
      watcher.pendingFingerprint = report.sourceFingerprint;
      watcher.stableCount = 1;
      watcher.status = "waiting-stability";
      watcher.updatedAt = now();
      return;
    }
    watcher.stableCount += 1;
    if (watcher.stableCount < 2) { watcher.status = "waiting-stability"; watcher.updatedAt = now(); return; }
    if (capcutRunning().open) { watcher.status = "waiting-capcut-close"; watcher.updatedAt = now(); return; }
    watcher.status = "processing";
    watcher.updatedAt = now();
    await persistWatchers();
    const result = await applyHorizontalMirror({ projectId: watcher.projectId, draftId: watcher.draftId, title: watcher.title || report.name, contentOrigin: watcher.contentOrigin, reusedMediaIds: watcher.reusedMediaIds, desiredHorizontal: true });
    watcher.lastResult = result;
    watcher.error = "";
    watcher.pendingFingerprint = "";
    watcher.stableCount = 0;
    watcher.lastSourceFingerprint = report.sourceFingerprint;
    if (result.copy) {
      watcher.pendingLink = { draftId: result.copy.draftId, name: result.copy.name, projectPath: result.copy.projectPath, operationId: result.operationId };
      watcher.status = "awaiting-link";
    } else watcher.status = result.status === "already-applied" ? "up-to-date" : result.status;
    watcher.updatedAt = now();
  } catch (error) {
    watcher.status = "error";
    watcher.error = error instanceof Error ? error.message : "La surveillance visuelle a échoué.";
    watcher.updatedAt = now();
  }
}

async function scanAllWatchers() {
  await loadWatchers();
  if (watcherScanPromise) return watcherScanPromise;
  watcherScanPromise = (async () => {
    for (const watcher of watchers.values()) await scanWatcher(watcher);
    await persistWatchers();
  })().finally(() => { watcherScanPromise = null; });
  return watcherScanPromise;
}

export async function hydrateVisualVariationWatchers() {
  await loadWatchers();
  if (!watcherTimer) {
    watcherTimer = setInterval(() => { void scanAllWatchers(); }, 5000);
    watcherTimer.unref?.();
  }
  void scanAllWatchers();
}

function recipeFilter(recipeId, width, height) {
  const base = `scale=${width}:${height}:force_original_aspect_ratio=increase,crop=${width}:${height}`;
  if (recipeId === "reframe-soft") return `${base},scale=${Math.round(width * 1.04)}:${Math.round(height * 1.04)}:force_original_aspect_ratio=increase,crop=${width}:${height}`;
  if (recipeId === "warm") return `${base},hue=s=1.06,colorbalance=rs=.08:gs=.02:bs=-.04`;
  if (recipeId === "cool") return `${base},hue=s=1.04,colorbalance=rs=-.04:gs=.02:bs=.08`;
  return `${base},eq=contrast=1.06:brightness=0.01:saturation=1.02`;
}

async function saveJob(job) {
  await mkdir(job.directory, { recursive: true });
  await writeJsonAtomic(path.join(job.directory, "job.json"), job);
}

function publicJob(job) {
  return { ...job, outputs: job.outputs.map((output) => ({ ...output, path: undefined })) };
}

async function runRender(job, project, selected, recipeId) {
  try {
    job.status = "running";
    job.phase = "Préparation FFmpeg";
    job.progress = 0.05;
    await saveJob(job);
    const width = number(project.width, 1080);
    const height = number(project.height, 1920);
    const outputEntries = [];
    for (const [index, media] of selected.entries()) {
      if (!media.path || !existsSync(media.path) || !VIDEO_EXTENSIONS.test(media.path)) throw new Error(`Le média « ${media.name} » n’est pas un fichier vidéo local lisible.`);
      const fileName = `${safeName(media.fileName || media.name)}-${recipeId}.mp4`;
      const outputPath = path.join(job.directory, fileName);
      job.phase = `Variation ${index + 1}/${selected.length} · ${media.name}`;
      job.progress = 0.1 + (index / selected.length) * 0.8;
      await saveJob(job);
      await runFfmpeg(["-hide_banner", "-loglevel", "error", "-y", "-i", media.path, "-vf", recipeFilter(recipeId, width, height), "-map", "0:v:0", "-map", "0:a?", "-c:v", videoEncoder(), "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart", outputPath]);
      const sizeBytes = (await stat(outputPath)).size;
      outputEntries.push({ mediaId: media.mediaId, sourceName: media.name, fileName, sizeBytes, previewUrl: `${SERVICE_ROOT}/api/capcut/visual-variation/renders/${encodeURIComponent(job.jobId)}/output?file=${encodeURIComponent(fileName)}`, downloadUrl: `${SERVICE_ROOT}/api/capcut/visual-variation/renders/${encodeURIComponent(job.jobId)}/output?file=${encodeURIComponent(fileName)}&download=1` });
      job.outputs = outputEntries;
      job.progress = 0.1 + ((index + 1) / selected.length) * 0.8;
      await saveJob(job);
    }
    job.status = "completed";
    job.phase = "Vérifié";
    job.progress = 1;
    job.completedAt = now();
    job.outputs = outputEntries;
    await saveJob(job);
  } catch (error) {
    job.status = "failed";
    job.phase = "Échec";
    job.error = error instanceof Error ? error.message : "Le rendu de variation a échoué.";
    job.completedAt = now();
    await saveJob(job);
  }
}

export async function createVisualVariationRender(draftId, options = {}) {
  if (!String(options?.projectId || "").trim()) throw new Error("Le projet Studio est obligatoire pour ce rendu de variation.");
  const project = await inspectVisualVariationProject(draftId);
  const recipeId = RECIPES.has(String(options.recipeId)) ? String(options.recipeId) : "reframe-soft";
  const selected = desiredMedia(project, options.contentOrigin, options.reusedMediaIds).filter((media) => !Array.isArray(options.mediaIds) || options.mediaIds.length === 0 || options.mediaIds.map(String).includes(media.mediaId));
  if (!selected.length) throw new Error("Sélectionne au moins un média vidéo pour créer une variante.");
  const jobId = `visual-render-${randomUUID()}`;
  const job = { jobId, draftId: String(draftId), name: project.name, recipeId, status: "queued", phase: "En attente", progress: 0, outputs: [], error: "", directory: path.join(JOBS_ROOT, jobId), createdAt: now(), completedAt: null };
  jobs.set(jobId, job);
  await saveJob(job);
  void runRender(job, project, selected, recipeId);
  return publicJob(job);
}

export function getVisualVariationRender(renderId) { const job = jobs.get(String(renderId)); return job ? publicJob(job) : null; }

export async function hydrateVisualVariationJobs() {
  await mkdir(JOBS_ROOT, { recursive: true });
  let entries = [];
  try { entries = await readdir(JOBS_ROOT, { withFileTypes: true }); } catch { return; }
  for (const entry of entries.filter((item) => item.isDirectory())) {
    const job = await readJson(path.join(JOBS_ROOT, entry.name, "job.json"));
    if (!job?.jobId) continue;
    // A job already present in this process may still be actively rendering.
    // Only jobs loaded from disk with an empty in-memory slot are candidates
    // for interrupted-run recovery.
    if (jobs.has(job.jobId)) continue;
    job.directory = path.join(JOBS_ROOT, entry.name);
    if (job.status === "queued" || job.status === "running") {
      job.status = "failed";
      job.phase = "Interrompu";
      job.error = "Le rendu a été interrompu par l’arrêt ou le redémarrage du service local. Relancez la génération; les sorties terminées restent disponibles.";
      job.completedAt ||= now();
      try {
        await saveJob(job);
      } catch (error) {
        job.error += ` L’état récupéré n’a pas pu être enregistré : ${error instanceof Error ? error.message : String(error)}`;
      }
    }
    jobs.set(job.jobId, job);
  }
}

export async function readVisualVariationOutput(renderId, fileName) {
  const job = jobs.get(String(renderId));
  const requested = path.basename(String(fileName || ""));
  const output = job?.outputs?.find((item) => item.fileName === requested);
  if (!job || !output) return null;
  const outputPath = path.join(job.directory, requested);
  if (!existsSync(outputPath)) return null;
  return { path: outputPath, fileName: requested, contentType: "video/mp4", sizeBytes: (await stat(outputPath)).size };
}
