import { readdir, readFile, stat } from "node:fs/promises";
import path from "node:path";

const TIMELINE_FILES = new Set(["draft_content.json", "draft_info.json", "template-2.tmp"]);
const IGNORED_DIRECTORY_NAMES = new Set([".recycle_bin"]);
const ROOT_METADATA_FILE = "root_meta_info.json";

function normalizePath(value) {
  if (!value) return "";
  const normalized = String(value).replaceAll("/", "\\").replace(/[\\]+/g, "\\").replace(/^\\\\\?\\/, "").toLowerCase();
  return normalized.length > 3 ? normalized.replace(/[\\]+$/, "") : normalized;
}

function basename(value) {
  return normalizePath(value).split("\\").filter(Boolean).at(-1) || "";
}

function numeric(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function uniqueMaterials(data) {
  const videos = Array.isArray(data?.materials?.videos) ? data.materials.videos : [];
  const seen = new Set();
  return videos.map((material) => ({
    path: String(material?.path || material?.media_path || ""),
    name: String(material?.material_name || path.basename(String(material?.path || ""))),
    duration: numeric(material?.duration) / 1_000_000,
    width: numeric(material?.width),
    height: numeric(material?.height),
  })).filter((material) => {
    const key = `${normalizePath(material.path)}|${material.name}|${material.duration}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return Boolean(material.path || material.name);
  });
}

function timelineMappings(data) {
  const materials = new Map((Array.isArray(data?.materials?.videos) ? data.materials.videos : []).map((material) => [String(material?.id || ""), String(material?.path || material?.media_path || "")]));
  return (Array.isArray(data?.tracks) ? data.tracks : []).map((track, index) => ({
    index,
    id: String(track?.id || index),
    type: String(track?.type || "unknown"),
    segments: (Array.isArray(track?.segments) ? track.segments : []).map((segment) => ({
      materialId: String(segment?.material_id || ""),
      materialPath: materials.get(String(segment?.material_id || "")) || "",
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

export function mapSourceRangesToTimeline(project, sourceRanges, materialPath = "", preferredTrackIndex = null) {
  const normalizedMaterialPath = normalizePath(materialPath);
  const videoTracks = (project.timelineMappings || []).filter((track) => track.type === "video");
  const materialTracks = normalizedMaterialPath
    ? videoTracks.filter((track) => track.segments.some((segment) => normalizePath(segment.materialPath) === normalizedMaterialPath))
    : videoTracks;
  const candidates = materialTracks.length ? materialTracks : videoTracks;
  const sourceOverlap = (track) => track.segments.reduce((total, segment) => {
    if (!segment.sourceDuration || (normalizedMaterialPath && normalizePath(segment.materialPath) !== normalizedMaterialPath)) return total;
    const sourceStart = segment.sourceStart;
    const sourceEnd = sourceStart + segment.sourceDuration;
    return total + sourceRanges.reduce((sum, range) => {
      const overlapStart = Math.max(sourceStart, Number(range.start) || 0);
      const overlapEnd = Math.min(sourceEnd, Number(range.end) || 0);
      return sum + Math.max(0, overlapEnd - overlapStart);
    }, 0);
  }, 0);
  const preferredTrack = (preferredTrackIndex !== null && preferredTrackIndex !== undefined
    ? candidates.find((track) => track.index === Number(preferredTrackIndex))
    : null)
    || [...candidates].sort((a, b) => sourceOverlap(b) - sourceOverlap(a))[0]
    || videoTracks[0];
  if (!preferredTrack) return { trackIndex: null, ranges: [] };
  const ranges = [];
  for (const segment of preferredTrack.segments) {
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
  ranges.sort((a, b) => a.start - b.start);
  const merged = [];
  for (const range of ranges) {
    if (!merged.length || range.start > merged.at(-1).end + 0.001) merged.push({ ...range });
    else merged[merged.length - 1].end = Math.max(merged.at(-1).end, range.end);
  }

  // CapCut edits on frame boundaries. The Python adapter rounds both ends to
  // the nearest frame, so a mapped overlap shorter than one frame would turn
  // into an invalid `start == end` range during the preflight. Quantize here
  // and discard only overlaps that cannot cover a complete editable frame.
  const fps = numeric(project?.fps, 30);
  const frameAligned = merged.map((range) => {
    const startFrame = Math.floor(range.start * fps + 0.5);
    const endFrame = Math.floor(range.end * fps + 0.5);
    return { start: startFrame / fps, end: endFrame / fps };
  }).filter((range) => range.end > range.start);

  const alignedMerged = [];
  for (const range of frameAligned) {
    if (!alignedMerged.length || range.start > alignedMerged.at(-1).end) alignedMerged.push({ ...range });
    else alignedMerged[alignedMerged.length - 1].end = Math.max(alignedMerged.at(-1).end, range.end);
  }
  return { trackIndex: preferredTrack.index, ranges: alignedMerged };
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
