import { readdir, readFile, stat } from "node:fs/promises";
import path from "node:path";
import { createHash } from "node:crypto";

const TIMELINE_FILES = new Set(["draft_content.json", "draft_info.json", "template-2.tmp"]);
const IGNORED_DIRECTORY_NAMES = new Set([".recycle_bin"]);
const ROOT_METADATA_FILE = "root_meta_info.json";

function normalizePath(value) {
  if (!value) return "";
  let raw = String(value).replaceAll("/", "\\");
  if (raw.startsWith("\\\\?\\")) raw = raw.slice(4);
  const normalized = path.win32.normalize(raw).toLowerCase();
  return normalized.length > 3 ? normalized.replace(/[\\]+$/, "") : normalized;
}

function basename(value) {
  return normalizePath(value).split("\\").filter(Boolean).at(-1) || "";
}

function numeric(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function materialIdAliases(material, index) {
  const aliases = [
    material?.id,
    material?.material_id,
    material?.unique_id,
    material?.local_id,
    material?.local_material_id,
    material?.origin_material_id,
  ].map((value) => String(value || "").trim()).filter(Boolean);
  if (aliases.length) return [...new Set(aliases)];
  const mediaPath = String(material?.path || material?.media_path || "");
  const mediaName = String(material?.material_name || path.basename(mediaPath));
  // Some older CapCut drafts omit the material id. Keep every raw entry
  // addressable while allowing entries with the same physical path to be
  // grouped later in the inventory.
  return [`derived-${createHash("sha1").update(`${normalizePath(mediaPath)}|${mediaName}|${index}`).digest("hex").slice(0, 16)}`];
}

function rawMaterialId(material, index) {
  return materialIdAliases(material, index)[0];
}

function mediaGroupId(groupKey) {
  return `media-group-${createHash("sha1").update(groupKey).digest("hex").slice(0, 20)}`;
}

function uniqueMaterials(data) {
  const videos = Array.isArray(data?.materials?.videos) ? data.materials.videos : [];
  const groups = new Map();
  const groupKeyByMaterialId = new Map();
  const ambiguousMaterialIds = new Set();
  videos.forEach((material, index) => {
    const mediaPath = String(material?.path || material?.media_path || "");
    const mediaName = String(material?.material_name || path.basename(mediaPath));
    const fileName = path.win32.basename(mediaPath) || path.basename(mediaPath) || mediaName;
    const normalizedMediaPath = normalizePath(mediaPath);
    // A path is the only safe physical identity. If CapCut gives us no path,
    // preserve the raw material as its own group instead of guessing from a
    // display name, duration or resolution.
    const materialId = rawMaterialId(material, index);
    const groupKey = normalizedMediaPath ? `path:${normalizedMediaPath}` : `material:${materialId}`;
    let group = groups.get(groupKey);
    if (!group) {
      group = {
        mediaId: mediaGroupId(groupKey),
        path: mediaPath,
        fileName,
        name: mediaName,
        duration: numeric(material?.duration) / 1_000_000,
        width: numeric(material?.width),
        height: numeric(material?.height),
        materialIds: new Set(),
        occurrences: [],
        trackIndexes: new Set(),
      };
      groups.set(groupKey, group);
    }
    for (const alias of materialIdAliases(material, index)) {
      group.materialIds.add(alias);
      if (ambiguousMaterialIds.has(alias)) continue;
      const previousGroupKey = groupKeyByMaterialId.get(alias);
      if (previousGroupKey && previousGroupKey !== groupKey) {
        groupKeyByMaterialId.delete(alias);
        ambiguousMaterialIds.add(alias);
      } else {
        groupKeyByMaterialId.set(alias, groupKey);
      }
    }
  });

  for (const [trackIndex, track] of (Array.isArray(data?.tracks) ? data.tracks : []).entries()) {
    if (String(track?.type || "") !== "video") continue;
    for (const [segmentIndex, segment] of (Array.isArray(track?.segments) ? track.segments : []).entries()) {
      const materialId = String(segment?.material_id || "").trim();
      if (!materialId || ambiguousMaterialIds.has(materialId)) continue;
      const group = groups.get(groupKeyByMaterialId.get(materialId));
      if (!group) continue;
      const targetStart = numeric(segment?.target_timerange?.start) / 1_000_000;
      const targetDuration = numeric(segment?.target_timerange?.duration) / 1_000_000;
      if (targetDuration <= 0) continue;
      const sourceStart = numeric(segment?.source_timerange?.start) / 1_000_000;
      const sourceDuration = numeric(segment?.source_timerange?.duration) / 1_000_000;
      group.trackIndexes.add(trackIndex);
      group.occurrences.push({
        materialId,
        trackId: String(track?.id || trackIndex),
        segmentId: String(segment?.id || segment?.segment_id || segmentIndex),
        trackIndex,
        segmentIndex,
        sourceStart,
        sourceDuration,
        targetStart,
        targetDuration,
      });
    }
  }

  return [...groups.values()]
    .map((group) => ({
      mediaId: group.mediaId,
      path: group.path,
      fileName: group.fileName,
      name: group.name,
      duration: group.duration,
      width: group.width,
      height: group.height,
      materialIds: [...group.materialIds],
      occurrenceCount: group.occurrences.length,
      trackIndexes: [...group.trackIndexes].sort((a, b) => a - b),
      occurrences: group.occurrences.sort((a, b) => a.targetStart - b.targetStart || a.trackIndex - b.trackIndex || a.segmentIndex - b.segmentIndex),
    }))
    .filter((material) => Boolean(material.path || material.name))
    .sort((a, b) => b.occurrenceCount - a.occurrenceCount || a.fileName.localeCompare(b.fileName, "fr") || a.mediaId.localeCompare(b.mediaId));
}

function timelineMappings(data) {
  const materials = new Map();
  const ambiguousMaterialIds = new Set();
  for (const [index, material] of (Array.isArray(data?.materials?.videos) ? data.materials.videos : []).entries()) {
    const mediaPath = String(material?.path || material?.media_path || "");
    for (const alias of materialIdAliases(material, index)) {
      if (ambiguousMaterialIds.has(alias)) continue;
      if (materials.has(alias) && normalizePath(materials.get(alias)) !== normalizePath(mediaPath)) {
        materials.delete(alias);
        ambiguousMaterialIds.add(alias);
      } else {
        materials.set(alias, mediaPath);
      }
    }
  }
  return (Array.isArray(data?.tracks) ? data.tracks : []).map((track, index) => ({
    index,
    id: String(track?.id || index),
    type: String(track?.type || "unknown"),
    segments: (Array.isArray(track?.segments) ? track.segments : []).map((segment) => ({
      materialId: String(segment?.material_id || ""),
      materialPath: ambiguousMaterialIds.has(String(segment?.material_id || "")) ? "" : materials.get(String(segment?.material_id || "")) || "",
      targetStart: numeric(segment?.target_timerange?.start) / 1_000_000,
      targetDuration: numeric(segment?.target_timerange?.duration) / 1_000_000,
      sourceStart: numeric(segment?.source_timerange?.start) / 1_000_000,
      sourceDuration: numeric(segment?.source_timerange?.duration) / 1_000_000,
    })).filter((segment) => segment.targetDuration > 0),
  }));
}

async function readJson(filePath) {
  try {
    return JSON.parse(await readFile(filePath, "utf8"));
  } catch {
    return null;
  }
}

async function readRootMetadata(root) {
  const data = await readJson(path.join(root, ROOT_METADATA_FILE));
  const entries = Array.isArray(data?.all_draft_store) ? data.all_draft_store : [];
  const byPath = new Map();
  const order = new Map();
  for (const [index, entry] of entries.entries()) {
    const projectPath = normalizePath(entry?.draft_fold_path);
    if (!projectPath) continue;
    byPath.set(projectPath, entry);
    if (!order.has(projectPath)) order.set(projectPath, index);
  }
  return { byPath, order };
}

async function isFile(filePath) {
  try {
    return (await stat(filePath)).isFile();
  } catch {
    return false;
  }
}

async function projectFromDirectory(directory, rootMetadata = null) {
  const draftPath = path.join(directory, "draft_content.json");
  if (!(await isFile(draftPath))) return null;
  const data = await readJson(draftPath);
  if (!data || !Array.isArray(data.tracks) || !data.materials) return null;
  const projectPathKey = normalizePath(directory);
  const metadata = rootMetadata?.get(projectPathKey) || await readJson(path.join(directory, "draft_meta_info.json"));
  if (metadata?.draft_is_invisible === true || numeric(metadata?.tm_draft_removed) > 0) return null;
  const entries = [];
  for (const name of TIMELINE_FILES) {
    const candidate = path.join(directory, name);
    if (await isFile(candidate)) entries.push(candidate);
  }
  return {
    projectPath: directory,
    draftPath,
    name: String(metadata?.draft_name || data.name || path.basename(directory)),
    draftId: String(metadata?.draft_id || data.id || ""),
    schemaVersion: numeric(data.version),
    appVersion: String(data.platform?.app_version || data.last_modified_platform?.app_version || ""),
    appSource: String(data.platform?.app_source || ""),
    operatingSystem: String(data.platform?.os || ""),
    duration: numeric(metadata?.tm_duration || data.duration) / 1_000_000,
    fps: numeric(data.fps, 30),
    tracks: data.tracks.filter((track) => track && Array.isArray(track.segments)).map((track, index) => ({
      index,
      id: String(track.id || index),
      type: String(track.type || "unknown"),
      segments: track.segments.length,
    })),
    timelineFiles: entries,
    materials: uniqueMaterials(data),
    timelineMappings: timelineMappings(data),
  };
}

async function findProjectDirectories(root, output, depth = 0, rootMetadata = null) {
  if (!root || depth > 3) return;
  let entries;
  try {
    entries = await readdir(root, { withFileTypes: true });
  } catch {
    return;
  }
  if (entries.some((entry) => entry.isFile() && entry.name === "draft_content.json")) {
    const project = await projectFromDirectory(root, rootMetadata);
    if (project) output.push(project);
    return;
  }
  await Promise.all(entries
    .filter((entry) => entry.isDirectory() && !IGNORED_DIRECTORY_NAMES.has(entry.name.toLowerCase()))
    .map((entry) => findProjectDirectories(path.join(root, entry.name), output, depth + 1, rootMetadata)));
}

export function defaultCapcutRoots() {
  const localAppData = process.env.LOCALAPPDATA || "";
  const appData = process.env.APPDATA || "";
  return [...new Set([
    localAppData && path.join(localAppData, "CapCut", "User Data", "Projects", "com.lveditor.draft"),
    appData && path.join(appData, "CapCut", "User Data", "Projects", "com.lveditor.draft"),
  ].filter(Boolean))];
}

export async function discoverCapcutProjects(roots = defaultCapcutRoots()) {
  const projects = [];
  const metadataOrder = new Map();
  let orderOffset = 0;
  for (const root of roots) {
    const metadata = await readRootMetadata(root);
    for (const [projectPath, index] of metadata.order) metadataOrder.set(projectPath, orderOffset + index);
    orderOffset += metadata.order.size;
    await findProjectDirectories(root, projects, 0, metadata.byPath);
  }
  const unique = new Map(projects.map((project) => [normalizePath(project.projectPath), project]));
  return [...unique.values()].sort((a, b) => {
    const aOrder = metadataOrder.get(normalizePath(a.projectPath));
    const bOrder = metadataOrder.get(normalizePath(b.projectPath));
    if (aOrder !== undefined || bOrder !== undefined) {
      if (aOrder === undefined) return 1;
      if (bOrder === undefined) return -1;
      return aOrder - bOrder;
    }
    return a.name.localeCompare(b.name, "fr") || normalizePath(a.projectPath).localeCompare(normalizePath(b.projectPath));
  });
}

function scoreMaterial(material, source) {
  const sourcePath = normalizePath(source?.path);
  const sourceName = basename(source?.path || source?.name);
  const materialPath = normalizePath(material.path);
  const materialName = basename(material.path || material.name);
  let score = 0;
  const reasons = [];
  if (sourcePath && materialPath && sourcePath === materialPath) {
    score += 65;
    reasons.push("chemin source identique");
  } else if (sourceName && materialName && sourceName === materialName) {
    score += 30;
    reasons.push("nom de fichier identique");
  }
  const sourceDuration = numeric(source?.duration);
  if (sourceDuration > 0 && material.duration > 0 && Math.abs(sourceDuration - material.duration) <= 1.2) {
    score += 25;
    reasons.push("durée correspondante");
  }
  if (numeric(source?.width) > 0 && numeric(source?.width) === material.width && numeric(source?.height) === material.height) {
    score += 10;
    reasons.push("résolution correspondante");
  }
  return { score: Math.min(100, score), reasons };
}

export function matchSourceToCapcut(source, projects) {
  const ranked = projects.flatMap((project) => project.materials.map((material) => {
    const match = scoreMaterial(material, source);
    return { project, material, score: match.score, reasons: match.reasons };
  })).sort((a, b) => b.score - a.score || a.project.projectPath.localeCompare(b.project.projectPath));
  const best = ranked[0] || null;
  const second = ranked[1] || null;
  const exactPath = best?.reasons.includes("chemin source identique") || false;
  const confident = Boolean(best && best.score >= 55 && (exactPath || !second || best.score - second.score >= 10));
  return {
    confident,
    best: best ? { ...best, project: { ...best.project } } : null,
    candidates: ranked.slice(0, 20).map((item) => ({ ...item, project: { ...item.project } })),
  };
}

export function findCapcutMedia(project, mediaId) {
  const requested = String(mediaId || "").trim();
  if (!requested) return null;
  const materials = Array.isArray(project?.materials) ? project.materials : [];
  const canonical = materials.find((material) => String(material?.mediaId || "") === requested);
  if (canonical) return canonical;
  const legacyMatches = materials.filter((material) => Array.isArray(material?.materialIds) && material.materialIds.some((id) => String(id) === requested));
  return legacyMatches.length === 1 ? legacyMatches[0] : null;
}

function videoTrackCandidates(project, materialPath = "") {
  const normalizedMaterialPath = normalizePath(materialPath);
  const videoTracks = (project.timelineMappings || []).filter((track) => track.type === "video");
  const materialTracks = normalizedMaterialPath
    ? videoTracks.filter((track) => track.segments.some((segment) => normalizePath(segment.materialPath) === normalizedMaterialPath))
    : videoTracks;
  // Once a physical source path is known, never map it onto an unrelated
  // video track just because the exact source was not found there.
  return { normalizedMaterialPath, videoTracks, candidates: normalizedMaterialPath ? materialTracks : videoTracks };
}

function sourceOverlap(track, sourceRanges, normalizedMaterialPath) {
  return track.segments.reduce((total, segment) => {
    if (!segment.sourceDuration || (normalizedMaterialPath && normalizePath(segment.materialPath) !== normalizedMaterialPath)) return total;
    const sourceStart = segment.sourceStart;
    const sourceEnd = sourceStart + segment.sourceDuration;
    return total + sourceRanges.reduce((sum, range) => {
      const overlapStart = Math.max(sourceStart, Number(range.start) || 0);
      const overlapEnd = Math.min(sourceEnd, Number(range.end) || 0);
      return sum + Math.max(0, overlapEnd - overlapStart);
    }, 0);
  }, 0);
}

function mergeTimelineRanges(ranges, fps) {
  const sorted = [...ranges].sort((a, b) => a.start - b.start || a.end - b.end);
  const merged = [];
  for (const range of sorted) {
    if (!merged.length || range.start > merged.at(-1).end + 0.001) merged.push({ ...range });
    else merged.at(-1).end = Math.max(merged.at(-1).end, range.end);
  }

  // CapCut edits on frame boundaries. A mapped overlap shorter than one frame
  // would otherwise become an invalid start == end range in the adapter.
  const frameAligned = merged.map((range) => {
    const startFrame = Math.floor(range.start * fps + 0.5);
    const endFrame = Math.floor(range.end * fps + 0.5);
    return { start: startFrame / fps, end: endFrame / fps };
  }).filter((range) => range.end > range.start);

  const alignedMerged = [];
  for (const range of frameAligned) {
    if (!alignedMerged.length || range.start > alignedMerged.at(-1).end) alignedMerged.push({ ...range });
    else alignedMerged.at(-1).end = Math.max(alignedMerged.at(-1).end, range.end);
  }
  return alignedMerged;
}

function mapRangesOnTrack(track, sourceRanges, normalizedMaterialPath, fps) {
  const ranges = [];
  for (const segment of track.segments) {
    if (!segment.sourceDuration || (normalizedMaterialPath && normalizePath(segment.materialPath) !== normalizedMaterialPath)) continue;
    const sourceStart = segment.sourceStart;
    const sourceEnd = sourceStart + segment.sourceDuration;
    for (const range of sourceRanges) {
      const overlapStart = Math.max(sourceStart, Number(range.start) || 0);
      const overlapEnd = Math.min(sourceEnd, Number(range.end) || 0);
      if (overlapEnd <= overlapStart) continue;
      const scale = segment.targetDuration / segment.sourceDuration;
      ranges.push({
        start: segment.targetStart + (overlapStart - sourceStart) * scale,
        end: segment.targetStart + (overlapEnd - sourceStart) * scale,
      });
    }
  }
  return mergeTimelineRanges(ranges, fps);
}

export function mapSourceRangesToTimelines(project, sourceRanges, materialPath = "") {
  const { normalizedMaterialPath, candidates } = videoTrackCandidates(project, materialPath);
  const fps = numeric(project?.fps, 30);
  const trackMappings = candidates.map((track) => ({
    trackIndex: track.index,
    sourceOverlap: sourceOverlap(track, sourceRanges, normalizedMaterialPath),
    ranges: mapRangesOnTrack(track, sourceRanges, normalizedMaterialPath, fps),
  })).filter((mapping) => mapping.ranges.length);
  return {
    trackIndex: trackMappings[0]?.trackIndex ?? null,
    trackIndexes: trackMappings.map((mapping) => mapping.trackIndex),
    trackMappings,
    ranges: mergeTimelineRanges(trackMappings.flatMap((mapping) => mapping.ranges), fps),
  };
}

export function mapSourceRangesToTimeline(project, sourceRanges, materialPath = "", preferredTrackIndex = null) {
  const mapped = mapSourceRangesToTimelines(project, sourceRanges, materialPath);
  const selected = (preferredTrackIndex !== null && preferredTrackIndex !== undefined
    ? mapped.trackMappings.find((mapping) => mapping.trackIndex === Number(preferredTrackIndex))
    : null)
    || [...mapped.trackMappings].sort((a, b) => b.sourceOverlap - a.sourceOverlap)[0];
  return { trackIndex: selected?.trackIndex ?? null, ranges: selected?.ranges || [] };
}

export function capcutProjectSummary(project) {
  return {
    projectPath: project.projectPath,
    name: project.name,
    draftId: project.draftId,
    schemaVersion: project.schemaVersion,
    appVersion: project.appVersion,
    appSource: project.appSource,
    operatingSystem: project.operatingSystem,
    duration: project.duration,
    fps: project.fps,
    tracks: project.tracks,
    timelineFiles: project.timelineFiles,
    materials: project.materials,
    timelineMappings: project.timelineMappings,
  };
}

export { normalizePath };
