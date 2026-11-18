import { existsSync } from "node:fs";
import { readFile, readdir } from "node:fs/promises";
import path from "node:path";
import { createHash } from "node:crypto";
import { defaultCapcutRoots, discoverCapcutProjects, normalizePath } from "./capcut-project-service.mjs";

const TIMELINE_NAMES = ["draft_content.json", "template-2.tmp", "draft_info.json"];
// Tracks appended by older CapCut tools are overlays of media that already live
// in the draft; reporting them twice would classify one source as several.
const INTERNAL_OVERLAY_TRACK_PREFIXES = ["Track Content · Variation miroir · "];
const CONTENT_ORIGINS = new Set(["reused", "mixed", "hybrid"]);

const number = (value, fallback = 0) => Number.isFinite(Number(value)) ? Number(value) : fallback;

async function readJson(filePath) {
  try { return JSON.parse(await readFile(filePath, "utf8")); } catch { return null; }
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

/** Pure read-only inspection used by the service, the CLI and the contract tests. */
export function inspectDraftMedia(data) {
  const groups = new Map();
  const pendingAliases = new Map();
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
        occurrences: [],
      };
      groups.set(key, group);
    }
    // Aliases are collected apart and assigned once, when the group closes: a
    // caller holding an earlier reference never sees a mutated array.
    const pending = pendingAliases.get(key) || [];
    pending.push(...aliases);
    pendingAliases.set(key, pending);
    for (const alias of aliases) {
      if (ambiguousIds.has(alias)) continue;
      const existing = idToGroup.get(alias);
      if (existing && existing !== group) {
        ambiguousIds.add(alias);
        idToGroup.delete(alias);
      } else idToGroup.set(alias, group);
    }
  });
  for (const [key, group] of groups) group.materialIds = [...new Set(pendingAliases.get(key) || [])].sort();
  for (const [trackIndex, track] of (Array.isArray(data?.tracks) ? data.tracks : []).entries()) {
    if (String(track?.type || "") !== "video") continue;
    const trackName = String(track?.name || "");
    if (INTERNAL_OVERLAY_TRACK_PREFIXES.some((prefix) => trackName.startsWith(prefix))) continue;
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
    .map((group) => ({ ...group, occurrences: group.occurrences.sort((a, b) => a.targetStart - b.targetStart || a.trackIndex - b.trackIndex) }))
    .filter((group) => group.occurrences.some((occurrence) => occurrence.visible) && (group.path || group.name))
    .sort((a, b) => b.occurrences.length - a.occurrences.length || a.fileName.localeCompare(b.fileName, "fr"));
}

export function normalizeContentOrigin(value) {
  return CONTENT_ORIGINS.has(String(value || "")) ? String(value) : "original";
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
    kind: "video",
    materialIds: [...media.materialIds],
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
 * Returns every CapCut material identifiable from the timeline, while the
 * draft report itself stays video-only. Media classification reads this list.
 */
export function inspectCapcutMediaCatalog(data) {
  const videos = inspectDraftMedia(data).map(publicMedia);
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

/** Read-only report of the exact linked CapCut draft; nothing is written. */
export async function inspectCapcutDraft(draftId) {
  const project = await projectByDraftId(draftId);
  const timeline = await readProjectTimeline(project.projectPath);
  const media = inspectDraftMedia(timeline.canonical).map(publicMedia);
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
    checkedAt: new Date().toISOString(),
  };
}
