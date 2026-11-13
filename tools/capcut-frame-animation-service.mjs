import { cp, mkdir, readFile, readdir, stat, writeFile, rename } from "node:fs/promises";
import { existsSync, statSync } from "node:fs";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { randomUUID, createHash } from "node:crypto";
import { localServiceUrl } from "./local-service-urls.mjs";
import ffmpegStatic from "ffmpeg-static";
import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects, normalizePath } from "./capcut-project-service.mjs";
import { cloneSpeechCapcutProject } from "./capcut-comparison-service.mjs";
import { runLocalCommand } from "./local-process.mjs";
import {
  beginCapcutAppendTransaction,
  commitCapcutAppendTransaction,
  recoverCapcutAppendTransactions,
  rollbackCapcutAppendTransaction,
} from "./capcut-append-transaction-service.mjs";

// Native installations persist jobs with the rest of the user's Desktop data.
// The existing web service keeps its repository-local default unchanged.
const ROOT = path.resolve(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR || path.join(process.cwd(), "work"), "capcut-frame-animation");
const JOBS = path.join(ROOT, "jobs");
const VIDEO_EXTENSIONS = /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts|mts|m2ts)$/i;
const sessions = new Map();
const renders = new Map();
const decodeCache = new Map();

const clone = (value) => JSON.parse(JSON.stringify(value));
const number = (value, fallback = 0) => Number.isFinite(Number(value)) ? Number(value) : fallback;
const microseconds = (seconds) => Math.max(0, Math.round(number(seconds) * 1_000_000));
const safeName = (value, fallback = "animation-captures") => String(value || fallback).normalize("NFKD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-zA-Z0-9_-]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 64) || fallback;
const TEMPLATE_LAYOUTS = new Set(["flipbook", "photo-montage", "collage", "filmstrip", "cards", "grid"]);
const TEMPLATE_ORDERS = new Set(["chronological", "reverse", "ping-pong"]);
const TEMPLATE_MOTIONS = new Set(["none", "zoom-in", "zoom-out", "pan"]);
const TEMPLATE_TRANSITIONS = new Set(["cut", "crossfade", "flash", "slide"]);
const templateColor = (value, fallback) => /^#[0-9a-fA-F]{6}$/.test(String(value || "")) ? String(value) : fallback;
export function normalizeFrameAnimationTemplate(candidate = {}) {
  const template = candidate && typeof candidate === "object" ? candidate : {};
  return {
    version: 1,
    id: String(template.id || `custom-${Date.now()}`).slice(0, 80),
    name: String(template.name || "Template personnalisé").trim().slice(0, 80) || "Template personnalisé",
    layout: TEMPLATE_LAYOUTS.has(template.layout) ? template.layout : "flipbook",
    order: TEMPLATE_ORDERS.has(template.order) ? template.order : "chronological",
    motion: TEMPLATE_MOTIONS.has(template.motion) ? template.motion : "none",
    transition: TEMPLATE_TRANSITIONS.has(template.transition) ? template.transition : "cut",
    intensity: Math.min(1, Math.max(0, number(template.intensity))),
    background: templateColor(template.background, "#09090b"),
    accent: templateColor(template.accent, "#f8fafc"),
    gap: Math.min(80, Math.max(0, Math.round(number(template.gap)))),
    heroCount: Math.min(30, Math.max(4, Math.round(number(template.heroCount, 12)))),
  };
}

function ffmpegCommand() { return process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || process.env.FFMPEG_BIN || ffmpegStatic || "ffmpeg"; }
let cachedEncoder = "";
function videoEncoder() {
  if (cachedEncoder) return cachedEncoder;
  const probe = spawnSync(ffmpegCommand(), ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  const encoders = `${probe.stdout || ""}\n${probe.stderr || ""}`;
  cachedEncoder = /\blibx264\b/.test(encoders) ? "libx264" : /\blibopenh264\b/.test(encoders) ? "libopenh264" : /\bmpeg4\b/.test(encoders) ? "mpeg4" : /\bh264_mf\b/.test(encoders) ? "h264_mf" : "";
  if (!cachedEncoder) throw new Error("Aucun encodeur vidéo compatible (libx264, libopenh264, mpeg4, h264_mf) n’est disponible dans FFmpeg.");
  return cachedEncoder;
}

function runFfmpeg(args) {
  const outputArgs = args.length > 0 ? [...args.slice(0, -1), "-threads", "2", args.at(-1)] : args;
  return runLocalCommand(ffmpegCommand(), outputArgs, {
    timeoutMs: 30 * 60 * 1000,
    maxStderrBytes: 12_000,
    resources: { profile: "render", memoryMiB: 2048, cpuThreads: 2, locks: ["heavy-render"] },
  }).then((result) => {
    if (result.code !== 0) throw new Error(`FFmpeg a échoué (${result.code}) : ${result.stderr.slice(-800)}`);
    return { stderr: result.stderr };
  });
}

async function readJson(filePath) { try { return JSON.parse(await readFile(filePath, "utf8")); } catch { return null; } }
async function fileReadable(filePath) { try { const metadata = await stat(filePath); return metadata.isFile() && metadata.size > 0; } catch { return false; } }
function sourceDecodable(filePath) {
  if (!filePath) return false;
  let cacheKey = normalizePath(filePath);
  try {
    const metadata = statSync(filePath);
    cacheKey = `${cacheKey}:${metadata.size}:${metadata.mtimeMs}`;
  } catch { return false; }
  if (decodeCache.has(cacheKey)) return decodeCache.get(cacheKey);
  const result = spawnSync(ffmpegCommand(), ["-hide_banner", "-loglevel", "error", "-i", filePath, "-map", "0:v:0", "-an", "-f", "null", "-"], { encoding: "utf8", windowsHide: true, timeout: 20_000 });
  const decodable = result.status === 0;
  decodeCache.set(cacheKey, decodable);
  // Keep the process memory bounded while still reusing checks across report,
  // capture and insertion requests for the same media files.
  if (decodeCache.size > 256) decodeCache.delete(decodeCache.keys().next().value);
  return decodable;
}

function rawMaterialId(material, index) {
  return String(material?.id || material?.material_id || material?.unique_id || material?.local_id || `derived-${index}`).trim();
}

function rawMaterialIds(material, index) {
  return [...new Set([material?.id, material?.material_id, material?.unique_id, material?.local_id, material?.local_material_id, material?.origin_material_id, rawMaterialId(material, index)].map((value) => String(value || "").trim()).filter(Boolean))];
}

function transformOf(segment) {
  const clip = segment?.clip || {};
  const scale = clip.scale || segment?.scale || {};
  const transform = clip.transform || segment?.transform || {};
  const flip = clip.flip || segment?.flip || {};
  return {
    scaleX: number(scale.x, 1), scaleY: number(scale.y, 1), x: number(transform.x), y: number(transform.y),
    rotation: number(clip.rotation ?? segment?.rotation), opacity: number(clip.alpha ?? segment?.alpha, 1),
    flipX: Boolean(flip.horizontal ?? flip.x), flipY: Boolean(flip.vertical ?? flip.y),
  };
}

function segmentWarnings(segment) {
  const warnings = [];
  if (Array.isArray(segment?.keyframe_refs) && segment.keyframe_refs.length) warnings.push("keyframes CapCut non reproductibles");
  if (Array.isArray(segment?.common_keyframes) && segment.common_keyframes.length) warnings.push("keyframes communs non reproductibles");
  if (segment?.reverse === true) warnings.push("lecture inversée appliquée à la capture");
  if (Array.isArray(segment?.extra_material_refs) && segment.extra_material_refs.length) warnings.push("effets ou animations associés conservés comme avertissement");
  return warnings;
}

export async function inspectFrameAnimationProject(draftId) {
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const project = projects.find((item) => item.draftId === draftId);
  if (!project) throw new Error("Le projet CapCut sélectionné est introuvable.");
  const data = await readJson(project.draftPath);
  if (!data) throw new Error("La timeline CapCut sélectionnée est illisible.");
  const videos = Array.isArray(data.materials?.videos) ? data.materials.videos : [];
  const groups = new Map();
  const idToGroup = new Map();
  const ambiguousIds = new Set();
  videos.forEach((material, index) => {
    const ids = rawMaterialIds(material, index);
    const id = ids[0];
    const mediaPath = String(material?.path || material?.media_path || "");
    const key = normalizePath(mediaPath) || `material:${id}`;
    if (!groups.has(key)) groups.set(key, { mediaId: `frame-media-${createHash("sha1").update(key).digest("hex").slice(0, 18)}`, path: mediaPath, fileName: path.win32.basename(mediaPath) || path.basename(mediaPath) || String(material?.material_name || id), name: String(material?.material_name || path.basename(mediaPath) || id), duration: number(material?.duration) / 1e6, width: number(material?.width), height: number(material?.height), materialIds: [] , occurrences: [], warnings: [], blockers: [], ambiguous: false });
    const group = groups.get(key); group.materialIds.push(...ids);
    ids.forEach((materialId) => {
      if (ambiguousIds.has(materialId)) return;
      if (!idToGroup.has(materialId)) { idToGroup.set(materialId, group); return; }
      const existing = idToGroup.get(materialId);
      if (existing && existing !== group) {
        ambiguousIds.add(materialId);
        existing.ambiguous = true;
        group.ambiguous = true;
        idToGroup.set(materialId, null);
      }
    });
  });
  (Array.isArray(data.tracks) ? data.tracks : []).forEach((track, trackIndex) => {
    if (String(track?.type || "") !== "video") return;
    (Array.isArray(track.segments) ? track.segments : []).forEach((segment, segmentIndex) => {
      const group = idToGroup.get(String(segment?.material_id || ""));
      if (!group) return;
      const targetDuration = number(segment?.target_timerange?.duration) / 1e6;
      if (targetDuration <= 0) return;
      const warnings = segmentWarnings(segment);
      if (segment?.template_id || segment?.digital_human_template_group_id) group.blockers.push("Template ou effet propriétaire CapCut non reproductible : capture bloquée.");
      if (segment?.enable_adjust_mask === true) group.blockers.push("Masque CapCut propriétaire non reproductible : capture bloquée.");
      group.occurrences.push({
        materialId: String(segment.material_id), trackId: String(track.id || trackIndex), trackIndex, segmentIndex,
        sourceStart: number(segment?.source_timerange?.start) / 1e6, sourceDuration: number(segment?.source_timerange?.duration) / 1e6,
        targetStart: number(segment?.target_timerange?.start) / 1e6, targetDuration, speed: number(segment?.speed, 1) || 1,
        reverse: segment?.reverse === true, visible: segment?.visible !== false, transform: transformOf(segment), warnings,
      });
      group.warnings.push(...warnings);
    });
  });
  const media = [];
  for (const group of groups.values()) {
    group.occurrences.sort((a, b) => a.targetStart - b.targetStart || a.trackIndex - b.trackIndex);
    group.warnings = [...new Set(group.warnings)];
    const isVideo = VIDEO_EXTENSIONS.test(group.path || group.fileName);
    const readable = isVideo && await fileReadable(group.path) && sourceDecodable(group.path);
    if (group.ambiguous) group.blockers.push("Référence matériau CapCut ambiguë : aucune capture sûre n'est possible.");
    if (!isVideo) group.blockers.push("Le fichier importé n'est pas une vidéo exploitable.");
    if (!readable) group.blockers.push("Le fichier source est introuvable ou non lisible.");
    const visibleOccurrences = group.occurrences.filter((item) => item.visible && item.targetDuration > 0);
    if (!visibleOccurrences.length) group.blockers.push("Aucune portion visible de cette vidéo dans la timeline.");
    media.push({ mediaId: group.mediaId, name: group.name, fileName: group.fileName, path: group.path, available: readable, readable, duration: group.duration, width: group.width, height: group.height, occurrenceCount: visibleOccurrences.length, occurrences: group.occurrences, blockers: [...new Set(group.blockers)], warnings: group.warnings });
  }
  const report = { draftId: project.draftId, name: project.name, projectPath: project.projectPath, duration: project.duration, fps: project.fps || 30, width: number(data.canvas_config?.width, 1080), height: number(data.canvas_config?.height, 1920), media: media.filter((item) => !item.blockers.includes("Le fichier importé n'est pas une vidéo exploitable.")), blockers: [], warnings: [], checkedAt: new Date().toISOString() };
  report.warnings = [...new Set(report.media.flatMap((item) => item.warnings))];
  if (!report.media.length) report.blockers.push("Aucune vidéo importée avec une portion visible n'a été détectée.");
  return report;
}

function captureCount(report, mediaIds, requested, density = "auto") {
  const selected = report.media.filter((media) => mediaIds.includes(media.mediaId));
  const duration = selected.reduce((sum, media) => sum + visibleDuration(media), 0);
  if (density === "manual") return Math.min(150, Math.max(30, Math.round(number(requested, 30))));
  return Math.min(150, Math.max(30, Math.ceil(duration * 2)));
}

function visibleDuration(media) {
  return (Array.isArray(media?.occurrences) ? media.occurrences : [])
    .filter((item) => item?.visible !== false && number(item?.targetDuration) > 0)
    .reduce((sum, item) => sum + number(item.targetDuration), 0);
}

function sampleOccurrence(media, position) {
  const occurrences = media.occurrences.filter((item) => item.visible && item.targetDuration > 0);
  if (!occurrences.length) throw new Error(`${media.name} ne possède aucune portion visible à capturer.`);
  const total = occurrences.reduce((sum, item) => sum + item.targetDuration, 0);
  let cursor = Math.min(Math.max(position, 0), Math.max(total - 0.0001, 0));
  for (const occurrence of occurrences) {
    if (cursor <= occurrence.targetDuration) {
      const ratio = occurrence.targetDuration ? cursor / occurrence.targetDuration : 0;
      let sourceTimestamp = occurrence.sourceStart + ratio * occurrence.sourceDuration;
      if (occurrence.reverse) {
        // Avoid seeking exactly at EOF: some codecs reject that timestamp
        // even though CapCut treats it as the last visible frame.
        const sourceSpan = Math.max(0, occurrence.sourceDuration);
        const epsilon = Math.min(1 / 30, sourceSpan / 2);
        const safeSpan = Math.max(0, sourceSpan - epsilon);
        sourceTimestamp = occurrence.sourceStart + safeSpan - ratio * safeSpan;
      }
      const mediaDuration = number(media.duration);
      const sourceLimit = mediaDuration > 0 ? Math.max(0, mediaDuration - 1 / 30) : Number.POSITIVE_INFINITY;
      return { occurrence, timestamp: occurrence.targetStart + cursor, sourceTimestamp: Math.min(sourceLimit, Math.max(0, sourceTimestamp)) };
    }
    cursor -= occurrence.targetDuration;
  }
  const last = occurrences.at(-1);
  return { occurrence: last, timestamp: last?.targetStart || 0, sourceTimestamp: last?.sourceStart || 0 };
}

async function extractFrame(media, capture, outputPath, report) {
  const transform = capture.occurrence?.transform || {};
  const filters = [];
  // Thumbnails are intentionally generated at half resolution to keep the
  // CPU-only laptop responsive; the final MP4 is scaled to the project canvas.
  const width = Math.min(720, Math.max(160, Math.round((report.width || 1080) / 2)));
  const height = Math.min(1280, Math.max(160, Math.round((report.height || 1920) / 2)));
  const scale = Math.max(0.25, Math.min(4, (number(transform.scaleX, 1) + number(transform.scaleY, 1)) / 2));
  const offsetX = Math.round(number(transform.x) * width / 2);
  const offsetY = Math.round(number(transform.y) * height / 2);
  if (scale >= 1) {
    // A zoomed frame must be cropped before padding. Padding directly to the
    // canvas would fail whenever the scaled image is larger than the canvas.
    filters.push(`scale=${Math.round(width * scale)}:${Math.round(height * scale)}:force_original_aspect_ratio=increase`);
    filters.push(`crop=${width}:${height}:max(0\\,min(iw-${width}\\,(iw-${width})/2+${offsetX})):max(0\\,min(ih-${height}\\,(ih-${height})/2+${offsetY}))`);
  } else {
    filters.push(`scale=${Math.round(width * scale)}:${Math.round(height * scale)}:force_original_aspect_ratio=decrease`);
    filters.push(`pad=${width}:${height}:max(0\\,min(ow-iw\\,(ow-iw)/2+${offsetX})):max(0\\,min(oh-ih\\,(oh-ih)/2+${offsetY})):color=black`);
  }
  if (number(transform.rotation) !== 0) filters.push(`rotate=${number(transform.rotation)}*PI/180:fillcolor=black`);
  if (transform.flipX) filters.push("hflip");
  if (transform.flipY) filters.push("vflip");
  const opacity = Math.min(1, Math.max(0, number(transform.opacity, 1)));
  if (opacity < 0.999) filters.push(`colorchannelmixer=aa=${opacity.toFixed(3)}`);
  await runFfmpeg(["-hide_banner", "-loglevel", "error", "-y", "-ss", String(Math.max(0, capture.sourceTimestamp)), "-i", media.path, "-frames:v", "1", "-vf", filters.join(","), "-q:v", "3", outputPath]);
  if (!await fileReadable(outputPath)) throw new Error(`FFmpeg n'a produit aucune image pour ${media.name}.`);
}

function captureUrl(sessionId, frameId) { return localServiceUrl("speech", `/api/capcut/frame-animation/sessions/${encodeURIComponent(sessionId)}/frames/${encodeURIComponent(frameId)}`); }

async function persistFrameAnimationSession(session) {
  await writeFile(path.join(session.directory, "session.json"), JSON.stringify(session, null, 2), "utf8");
}

async function captureFrameAnimationJob(session, selected, perGroupCount) {
  const sourceGroups = session.mode === "batch" ? selected.map((item) => [item]) : [selected];
  const totalCaptures = Math.max(1, perGroupCount * sourceGroups.length);
  let completed = 0;
  try {
    for (const [groupIndex, groupList] of sourceGroups.entries()) {
      const groupDuration = groupList.reduce((sum, item) => sum + visibleDuration(item), 0);
      if (groupDuration <= 0) throw new Error("Aucune portion visible n'est disponible pour la capture.");
      for (let index = 0; index < perGroupCount; index += 1) {
        let cursor = (index + 0.5) * groupDuration / perGroupCount;
        let group = groupList[0];
        for (const candidate of groupList) {
          const candidateDuration = visibleDuration(candidate);
          if (cursor <= candidateDuration) { group = candidate; break; }
          cursor -= candidateDuration;
        }
        const sample = sampleOccurrence(group, cursor);
        const frameId = `frame-${groupIndex}-${String(index).padStart(3, "0")}`;
        const fileName = `${frameId}.jpg`;
        const outputPath = path.join(session.directory, "frames", fileName);
        await extractFrame(group, sample, outputPath, session.report);
        session.captures.push({ frameId, mediaId: group.mediaId, index, timestamp: sample.timestamp, sourceTimestamp: sample.sourceTimestamp, fileName, url: captureUrl(session.sessionId, frameId) });
        completed += 1;
        session.progress = completed / totalCaptures;
        if (completed === totalCaptures || completed % 5 === 0) await persistFrameAnimationSession(session);
      }
    }
    session.status = "ready";
    session.progress = 1;
    session.error = "";
  } catch (error) {
    session.status = "failed";
    session.error = error instanceof Error ? error.message : String(error);
  }
  try { await persistFrameAnimationSession(session); } catch { /* Le résultat mémoire reste consultable même si le journal local échoue. */ }
}

export async function createFrameAnimationSession(request) {
  const draftId = String(request?.draftId || "").trim();
  const report = await inspectFrameAnimationProject(draftId);
  const mediaIds = Array.isArray(request?.mediaIds) ? request.mediaIds.map(String).filter(Boolean) : [];
  const selected = report.media.filter((media) => mediaIds.includes(media.mediaId));
  if (!selected.length) throw new Error("Sélectionnez au moins une vidéo avec une portion visible.");
  const blocked = selected.find((media) => media.blockers.length);
  if (blocked) throw new Error(`${blocked.name} : ${blocked.blockers.join(" ")}`);
  const mode = ["single", "multi", "batch"].includes(request?.mode) ? request.mode : "single";
  if (mode === "single" && selected.length > 1) throw new Error("Le mode Une vidéo n'accepte qu'une seule source. Choisissez Multi-sélection ou Batch.");
  const duration = Math.min(5, Math.max(1, number(request?.duration, 5)));
  const count = captureCount(report, mediaIds, request?.captureCount, request?.captureDensity || "auto");
  const sessionId = `frame-session-${randomUUID()}`;
  const directory = path.join(JOBS, sessionId);
  await mkdir(path.join(directory, "frames"), { recursive: true });
  const perGroupCount = mode === "batch" ? Math.max(30, Math.min(150, count)) : count;
  const session = { sessionId, draftId, mode, captureCount: perGroupCount, duration, audio: request?.audio === true, template: normalizeFrameAnimationTemplate(request?.template), captures: [], mediaIds, status: "capturing", progress: 0, error: "", createdAt: new Date().toISOString(), directory, report };
  sessions.set(sessionId, session);
  await persistFrameAnimationSession(session);
  void captureFrameAnimationJob(session, selected, perGroupCount);
  return publicSession(session);
}

function publicSession(session) { return Object.fromEntries(Object.entries(session).filter(([key]) => key !== "directory" && key !== "report")); }

export function getFrameAnimationSession(sessionId) { const session = sessions.get(sessionId); return session ? publicSession(session) : null; }

export async function readFrameAnimationFrame(sessionId, frameId) {
  const session = sessions.get(sessionId); if (!session) return null;
  const capture = session.captures.find((item) => item.frameId === frameId); if (!capture) return null;
  const filePath = path.join(session.directory, "frames", capture.fileName);
  if (!await fileReadable(filePath)) return null;
  return { filePath, contentType: "image/jpeg" };
}

function templateFrameOrder(captures, template) {
  let list = [...captures];
  if (template?.order === "reverse") list.reverse();
  if (template?.order === "ping-pong") list = [...list, ...list.slice(1, -1).reverse()];
  if (template?.layout === "photo-montage" || template?.layout === "cards") {
    const heroCount = Math.min(30, Math.max(4, Math.round(number(template?.heroCount, 12))));
    list = list.filter((_item, index) => index % 2 === 0 || index < heroCount);
  }
  return list;
}

function ffmpegColor(value, fallback) {
  const normalized = String(value || "").trim().replace(/^#/, "");
  return /^[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(normalized) ? `0x${normalized}` : fallback;
}

async function renderOutput(session, captures, outputPath, label, mediaId = "") {
  const directory = path.dirname(outputPath);
  const listPath = path.join(directory, `${label}-concat.txt`);
  const frameDuration = session.duration / Math.max(1, captures.length);
  const lines = captures.flatMap((capture) => [`file '${path.join(session.directory, "frames", capture.fileName).replaceAll("'", "'\\''")}'`, `duration ${frameDuration}`]);
  if (captures.length) lines.push(`file '${path.join(session.directory, "frames", captures.at(-1).fileName).replaceAll("'", "'\\''")}'`);
  await writeFile(listPath, `${lines.join("\n")}\n`, "utf8");
  const accent = ffmpegColor(session.template?.accent, "0xf8fafc");
  const background = ffmpegColor(session.template?.background, "0x09090b");
  const gap = Math.min(80, Math.max(0, Math.round(number(session.template?.gap))));
  const border = Math.max(3, Math.min(14, Math.round(4 + gap / 10)));
  const gridThickness = Math.max(2, Math.min(8, Math.round(2 + gap / 20)));
  const layoutFilter = session.template?.layout === "filmstrip"
    ? `hue=s=0.85,drawbox=x=0:y=0:w=iw-1:h=ih-1:color=${accent}:t=${border}`
    : session.template?.layout === "collage"
      ? `colorlevels=rimin=0.03:gimin=0.03:bimin=0.03:rimax=0.97:gimax=0.97:bimax=0.97,drawgrid=w=iw/2:h=ih/2:t=${gridThickness}:c=${accent}`
      : session.template?.layout === "grid"
        ? `drawgrid=w=iw/2:h=ih/2:t=${gridThickness}:c=${accent}`
        : session.template?.layout === "cards"
          ? `drawbox=x=12:y=12:w=iw-24:h=ih-24:color=${accent}:t=${Math.min(16, border + 4)}`
          : session.template?.layout === "photo-montage"
            ? `hue=s=1.15,drawbox=x=8:y=8:w=iw-16:h=ih-16:color=${accent}:t=${border}`
            : "";
  const framesPerCapture = Math.max(1, Math.round(frameDuration * 30));
  const motion = session.template?.motion || "none";
  const intensity = Math.min(1, Math.max(0, number(session.template?.intensity, 0.5)));
  const zoomStep = (0.0005 + intensity * 0.0025).toFixed(4);
  const maxZoom = (1 + intensity * 0.3).toFixed(3);
  const motionFilter = motion === "zoom-in"
    ? `zoompan=z='min(zoom+${zoomStep},${maxZoom})':d=${framesPerCapture}:x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':s=1080x1920:fps=30`
    : motion === "zoom-out"
      ? `zoompan=z='if(eq(on,0),${maxZoom},max(zoom-${zoomStep},1))':d=${framesPerCapture}:x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':s=1080x1920:fps=30`
    : motion === "pan"
        ? `zoompan=z='${(1 + intensity * 0.16).toFixed(3)}':d=${framesPerCapture}:x='(iw-iw/zoom)*on/${framesPerCapture}':y='(ih-ih/zoom)*(1-on/${framesPerCapture})':s=1080x1920:fps=30`
        : `scale=1080:1920:force_original_aspect_ratio=decrease,pad=1080:1920:(ow-iw)/2:(oh-ih)/2:color=${background},fps=30`;
  const transition = session.template?.transition || "cut";
  const transitionFilter = transition === "flash"
    ? `fade=t=in:st=0:d=${Math.min(0.12, session.duration / 4, 0.04 + intensity * 0.08).toFixed(3)}:color=white`
    : transition === "crossfade"
      ? "tmix=frames=3:weights='1 1 1'"
      : transition === "slide"
        ? "tblend=all_mode=average"
        : "";
  const filter = [layoutFilter, motionFilter, transitionFilter].filter(Boolean).join(",");
  const codec = videoEncoder();
  const videoOnlyPath = session.audio ? `${outputPath}.video.mp4` : outputPath;
  await runFfmpeg(["-hide_banner", "-loglevel", "error", "-y", "-f", "concat", "-safe", "0", "-i", listPath, "-vf", `${filter},fps=30,format=yuv420p`, "-t", String(session.duration), "-c:v", codec, ...(codec === "libx264" ? ["-preset", "ultrafast"] : ["-b:v", "8M"]), "-movflags", "+faststart", videoOnlyPath]);
  if (session.audio) {
    const audioList = path.join(directory, `${label}-audio.txt`);
    const audioDir = path.join(directory, `${label}-audio`);
    await mkdir(audioDir, { recursive: true });
    const snippetLines = [];
    const snippetDuration = session.duration / Math.max(1, captures.length);
    for (const [index, capture] of captures.entries()) {
      const source = session.report?.media?.find((item) => item.mediaId === capture.mediaId) || session.report?.media?.find((item) => item.mediaId === mediaId);
      if (!source?.path) continue;
      const snippet = path.join(audioDir, `snippet-${String(index).padStart(3, "0")}.m4a`);
      try {
        await runFfmpeg(["-hide_banner", "-loglevel", "error", "-y", "-ss", String(Math.max(0, capture.sourceTimestamp - snippetDuration / 2)), "-t", String(snippetDuration), "-i", source.path, "-vn", "-ac", "2", "-ar", "48000", "-c:a", "aac", snippet]);
        snippetLines.push(`file '${snippet.replaceAll("'", "'\\''")}'`);
      } catch { /* Source sans piste audio : la vidéo reste disponible sans audio. */ }
    }
    if (snippetLines.length) {
      await writeFile(audioList, `${snippetLines.join("\n")}\n`, "utf8");
      const audioPath = path.join(directory, `${label}.m4a`);
      try {
        await runFfmpeg(["-hide_banner", "-loglevel", "error", "-y", "-f", "concat", "-safe", "0", "-i", audioList, "-c:a", "aac", "-t", String(session.duration), audioPath]);
        await runFfmpeg(["-hide_banner", "-loglevel", "error", "-y", "-i", videoOnlyPath, "-i", audioPath, "-map", "0:v:0", "-map", "1:a:0", "-t", String(session.duration), "-c:v", "copy", "-c:a", "aac", "-shortest", outputPath]);
        await import("node:fs/promises").then(({ rm }) => rm(videoOnlyPath, { force: true }));
      } catch { await rename(videoOnlyPath, outputPath); }
    } else if (videoOnlyPath !== outputPath) await rename(videoOnlyPath, outputPath);
  }
}

async function persistFrameAnimationRender(render) {
  await writeFile(path.join(render.directory, "render.json"), JSON.stringify(render, null, 2), "utf8");
}

/** Restore completed jobs after a local server restart without pretending that
 * an interrupted FFmpeg process completed successfully. */
export async function hydrateFrameAnimationJobs() {
  await recoverCapcutAppendTransactions(path.dirname(ROOT));
  await mkdir(JOBS, { recursive: true });
  let sessionEntries = [];
  try { sessionEntries = await readdir(JOBS, { withFileTypes: true }); } catch { return; }
  for (const entry of sessionEntries.filter((item) => item.isDirectory())) {
    const directory = path.join(JOBS, entry.name);
    const session = await readJson(path.join(directory, "session.json"));
    if (session?.sessionId) {
      session.directory = directory;
      if (session.status === "capturing") {
        session.status = "failed";
        session.error = "Capture interrompue par l’arrêt du service local. Relancez une nouvelle capture.";
        session.progress = Math.min(1, Math.max(0, number(session.progress)));
        try { await persistFrameAnimationSession(session); } catch { /* best effort */ }
      }
      sessions.set(session.sessionId, session);
    }
    const rendersDirectory = path.join(directory, "renders");
    let renderEntries = [];
    try { renderEntries = await readdir(rendersDirectory, { withFileTypes: true }); } catch { continue; }
    for (const renderEntry of renderEntries.filter((item) => item.isDirectory())) {
      const renderDirectory = path.join(rendersDirectory, renderEntry.name);
      const render = await readJson(path.join(renderDirectory, "render.json"));
      if (!render?.renderId) continue;
      render.directory = renderDirectory;
      if (render.status === "rendering") {
        render.status = "failed";
        render.error = "Rendu interrompu par l’arrêt du service local. Relancez la génération.";
        try { await persistFrameAnimationRender(render); } catch { /* best effort */ }
      }
      renders.set(render.renderId, render);
    }
  }
}

async function renderFrameAnimationJob(render, session, selectedCaptures) {
  const groups = session.mode === "batch"
    ? session.mediaIds.map((id) => selectedCaptures.filter((item) => item.mediaId === id))
    : [selectedCaptures];
  try {
    if (!groups.length || groups.some((captures) => captures.length === 0)) {
      throw new Error("Le template ne contient aucune capture à rendre.");
    }
    for (const [index, captures] of groups.entries()) {
      const fileName = groups.length > 1
        ? `${safeName(render.outputTitle || "animation-captures")}-${index + 1}.mp4`
        : render.fileName;
      const outputPath = path.join(render.directory, fileName);
      const mediaId = session.mode === "batch" ? session.mediaIds[index] : captures[0]?.mediaId || session.mediaIds[0];
      await renderOutput(session, captures, outputPath, `output-${index}`, mediaId);
      const outputUrl = `${localServiceUrl("speech", `/api/capcut/frame-animation/renders/${encodeURIComponent(render.renderId)}/output`)}?file=${encodeURIComponent(fileName)}`;
      render.outputs.push({ mediaId, fileName, duration: session.duration, previewUrl: outputUrl, downloadUrl: outputUrl });
      render.progress = (index + 1) / groups.length;
      await persistFrameAnimationRender(render);
    }
    render.status = "completed";
    render.fileName = render.outputs[0]?.fileName || render.fileName;
    render.previewUrl = render.outputs[0]?.previewUrl || "";
    render.downloadUrl = render.outputs[0]?.downloadUrl || "";
  } catch (error) {
    render.status = "failed";
    render.error = error instanceof Error ? error.message : String(error);
  }
  try { await persistFrameAnimationRender(render); } catch { /* Le job reste consultable en mémoire. */ }
}

export async function createFrameAnimationRender(sessionId, settings = {}) {
  const session = sessions.get(sessionId); if (!session) throw new Error("Session de captures introuvable.");
  if (session.status !== "ready") throw new Error("Attendez la fin de la capture automatique avant de générer le MP4.");
  const options = settings && typeof settings === "object" ? settings : {};
  const renderId = `frame-render-${randomUUID()}`;
  const directory = path.join(session.directory, "renders", renderId);
  await mkdir(directory, { recursive: true });
  const render = { renderId, sessionId, status: "rendering", progress: 0, duration: session.duration, outputs: [], outputTitle: options.outputTitle || "animation-captures", fileName: `${safeName(options.outputTitle || "animation-captures")}.mp4`, previewUrl: "", downloadUrl: "", error: "", createdAt: new Date().toISOString(), directory };
  renders.set(renderId, render);
  const renderTemplate = normalizeFrameAnimationTemplate(options.template || session.template || {});
  const renderSession = { ...session, template: renderTemplate };
  const selectedCaptures = templateFrameOrder(session.captures, renderTemplate);
  await persistFrameAnimationRender(render);
  void renderFrameAnimationJob(render, renderSession, selectedCaptures);
  return publicRender(render);
}

function publicRender(render) { return Object.fromEntries(Object.entries(render).filter(([key]) => key !== "directory")); }
export function getFrameAnimationRender(renderId) { const render = renders.get(renderId); return render ? publicRender(render) : null; }

export async function readFrameAnimationOutput(renderId, fileName) {
  const render = renders.get(renderId); if (!render || render.status !== "completed") return null;
  const safeFile = path.basename(String(fileName || render.fileName));
  const filePath = path.join(render.directory, safeFile);
  if (!await fileReadable(filePath)) return null;
  return { filePath, contentType: "video/mp4", fileName: safeFile };
}

function uniqueId(prefix) { return `${prefix}-${randomUUID().replaceAll("-", "").slice(0, 18)}`; }
async function writeJsonAtomic(filePath, value) { const temp = `${filePath}.${randomUUID()}.tmp`; await writeFile(temp, JSON.stringify(value, null, 2), "utf8"); await cp(temp, filePath, { force: true }); try { await import("node:fs/promises").then(({ rm }) => rm(temp, { force: true })); } catch { /* nettoyage best effort */ } }

function addVideoToTimeline(data, outputs, insertAt, trackName) {
  const next = clone(data);
  next.materials = next.materials || {};
  for (const key of ["videos", "audios", "texts", "effects", "filters", "material_animations"]) if (!Array.isArray(next.materials[key])) next.materials[key] = [];
  let maxIndex = -1;
  (Array.isArray(next.tracks) ? next.tracks : []).forEach((track) => { if (track?.type === "video") maxIndex = Math.max(maxIndex, number(track.render_index, -1)); });
  const track = { id: uniqueId("track"), type: "video", name: String(trackName || "ANIMATION · CAPTURES AUTOMATIQUES"), render_index: maxIndex + 1, segments: [] };
  let cursor = microseconds(insertAt);
  for (const output of outputs) {
    const materialId = uniqueId("material");
    const segmentId = uniqueId("segment");
    const duration = microseconds(output.duration);
    next.materials.videos.push({ id: materialId, type: "video", material_name: output.fileName, path: output.path, duration, width: number(next.canvas_config?.width, 1080), height: number(next.canvas_config?.height, 1920), has_audio: false, reverse: false, speed: 1 });
    track.segments.push({ id: segmentId, material_id: materialId, source_timerange: { start: 0, duration }, target_timerange: { start: cursor, duration }, speed: 1, volume: 1, visible: true, clip: { scale: { x: 1, y: 1 }, transform: { x: 0, y: 0 }, rotation: 0, alpha: 1, flip: { horizontal: false, vertical: false } }, extra_material_refs: [] });
    cursor += duration;
  }
  if (track.segments.length) next.tracks = [...(Array.isArray(next.tracks) ? next.tracks : []), track];
  next.duration = Math.max(number(next.duration), cursor);
  next.update_time = Math.floor(Date.now() / 1000);
  return next;
}

async function timelineFiles(directory) {
  const result = [];
  for (const name of ["draft_content.json", "template-2.tmp", "draft_info.json"]) { const file = path.join(directory, name); if (existsSync(file)) result.push(file); }
  const nested = path.join(directory, "Timelines");
  let entries = []; try { entries = await readdir(nested, { withFileTypes: true }); } catch { /* Timelines imbriquées facultatives */ }
  for (const entry of entries.filter((item) => item.isDirectory())) for (const name of ["draft_content.json", "template-2.tmp", "draft_info.json"]) { const file = path.join(nested, entry.name, name); if (existsSync(file)) result.push(file); }
  return result;
}

async function appendFrameAnimationToCurrent(render, session, source, request, outputTitle) {
  if (typeof request.appendAuthorization === "function") await request.appendAuthorization();
  const projectPath = source.projectPath;
  const files = await timelineFiles(projectPath);
  const timelines = [];
  for (const file of files) {
    const data = await readJson(file);
    if (data && Array.isArray(data.tracks) && data.materials) timelines.push({ file, data });
  }
  if (!timelines.length) throw new Error("Le brouillon lié ne contient aucune timeline vidéo exploitable.");
  const metadataPath = path.join(projectPath, "draft_meta_info.json");
  const mediaFolder = path.join("track-content-frame-animation", randomUUID());
  const targetMediaRoot = path.join(projectPath, mediaFolder);
  const dataRoot = path.resolve(String(request.dataRoot || path.dirname(ROOT)));
  const transaction = await beginCapcutAppendTransaction({
    dataRoot, projectPath, draftId: source.draftId, title: source.name,
    files: [...timelines.map((item) => item.file), ...(await readJson(metadataPath) ? [metadataPath] : [])],
    cleanupPaths: [mediaFolder],
  });
  try {
    await mkdir(targetMediaRoot, { recursive: true });
    const copiedOutputs = [];
    for (const output of render.outputs) {
      const sourceFile = path.join(render.directory, output.fileName);
      const targetFile = path.join(targetMediaRoot, output.fileName);
      await cp(sourceFile, targetFile, { force: false, errorOnExist: true });
      copiedOutputs.push({ ...output, path: targetFile });
    }
    const insertAt = request.insertAt === undefined ? (session.report.duration || 0) : Math.max(0, number(request.insertAt));
    const nextTimeline = addVideoToTimeline(timelines[0].data, copiedOutputs, insertAt, outputTitle);
    for (const item of timelines) await writeJsonAtomic(item.file, nextTimeline);
    const metadata = await readJson(metadataPath);
    if (metadata) {
      const groups = Array.isArray(metadata.draft_materials) ? clone(metadata.draft_materials) : [];
      let videoGroup = groups.find((item) => number(item?.type, -1) === 0);
      if (!videoGroup) { videoGroup = { type: 0, value: [] }; groups.push(videoGroup); }
      if (!Array.isArray(videoGroup.value)) videoGroup.value = [];
      for (const output of copiedOutputs) videoGroup.value.push({
        id: uniqueId("meta"), type: 0, metetype: "video", file_Path: output.path.replaceAll("\\", "/"),
        extra_info: output.fileName, duration: microseconds(output.duration),
        width: number(nextTimeline.canvas_config?.width, 1080), height: number(nextTimeline.canvas_config?.height, 1920),
        roughcut_time_range: { start: 0, duration: microseconds(output.duration) }, sub_time_range: { start: -1, duration: -1 },
      });
      await writeJsonAtomic(metadataPath, { ...metadata, draft_materials: groups, tm_duration: nextTimeline.duration });
    }
    if (capcutRunning().open) throw new Error("CapCut a été ouvert pendant l’insertion.");
    const rechecked = (await discoverCapcutProjects(defaultCapcutRoots())).find((project) => project.draftId === source.draftId);
    if (!rechecked || rechecked.name !== source.name || normalizePath(rechecked.projectPath) !== normalizePath(projectPath)) {
      throw new Error("L’identité ou le chemin du brouillon lié a changé pendant l’insertion.");
    }
    if (typeof request.appendAuthorization === "function") await request.appendAuthorization();
    const mirrorHashes = await Promise.all(timelines.map(async ({ file }) => createHash("sha256").update(await readFile(file)).digest("hex")));
    const mirrorsInSync = mirrorHashes.length > 0 && new Set(mirrorHashes).size === 1;
    const verified = await readJson(timelines[0].file);
    const existingTracksPreserved = JSON.stringify(verified.tracks.slice(0, timelines[0].data.tracks.length)) === JSON.stringify(timelines[0].data.tracks);
    const appendedTrack = verified.tracks.at(-1);
    if (!mirrorsInSync || !existingTracksPreserved || appendedTrack?.name !== outputTitle) {
      throw new Error("Les pistes existantes, la nouvelle piste ou les miroirs n’ont pas passé l’audit.");
    }
    let cursor = insertAt;
    const inserted = copiedOutputs.map((item) => { const value = { fileName: item.fileName, start: cursor, duration: item.duration }; cursor += item.duration; return value; });
    return {
      safeAppend: true,
      source: { draftId: source.draftId, name: source.name },
      target: { draftId: source.draftId, name: source.name, projectPath },
      inserted, transaction,
      audit: { sameDraft: true, existingTracksPreserved, appendedTrack: appendedTrack.name, mirrorsInSync },
    };
  } catch (error) {
    try { await rollbackCapcutAppendTransaction(dataRoot, transaction); }
    catch (restoreError) { error.message += ` La restauration de la transaction ${transaction.transactionId} reste requise : ${restoreError.message}`; }
    throw error;
  }
}

export async function insertFrameAnimationRender(renderId, options = {}) {
  const render = renders.get(renderId); if (!render || render.status !== "completed") throw new Error("Le MP4 doit être généré et vérifié avant l'insertion.");
  const session = sessions.get(render.sessionId); if (!session) throw new Error("Session de captures introuvable.");
  const request = options && typeof options === "object" ? options : {};
  const targetMode = request.targetMode === undefined ? "copy" : String(request.targetMode);
  if (!new Set(["copy", "append-current"]).has(targetMode)) throw new Error("Le mode d’insertion CapCut est invalide.");
  if (capcutRunning().open) throw new Error("Ferme CapCut avant l’insertion CapCut.");
  const projects = await discoverCapcutProjects(defaultCapcutRoots());
  const source = projects.find((project) => project.draftId === session.draftId); if (!source) throw new Error("Le projet CapCut source n'est plus disponible.");
  if (request.projectTitle && source.name !== request.projectTitle) throw new Error("Le brouillon CapCut n’a plus le titre exact lié au projet Desktop.");
  const requestedTitleInput = request.outputTitle || (targetMode === "append-current" ? "Animation des captures" : source.name);
  const requestedTitle = String(requestedTitleInput).trim();
  if (!requestedTitle || requestedTitle !== String(requestedTitleInput)) throw new Error("Le nom de sortie doit être explicite, sans espace ajouté automatiquement.");
  if (targetMode === "append-current") return appendFrameAnimationToCurrent(render, session, source, request, requestedTitle);
  const roots = defaultCapcutRoots();
  const capcutRoot = roots.find((root) => normalizePath(source.projectPath).startsWith(normalizePath(root))) || roots[0];
  const copy = await cloneSpeechCapcutProject({ sourceProjectPath: source.projectPath, title: requestedTitle, capcutRoot });
  const copiedOutputs = [];
  const targetMediaRoot = path.join(copy.projectPath, "track-content-frame-animation"); await mkdir(targetMediaRoot, { recursive: true });
  for (const output of render.outputs) { const sourceFile = path.join(render.directory, output.fileName); const targetFile = path.join(targetMediaRoot, output.fileName); await cp(sourceFile, targetFile, { force: true }); copiedOutputs.push({ ...output, path: targetFile }); }
  const files = await timelineFiles(copy.projectPath); const insertAt = request.insertAt === undefined ? (session.report.duration || 0) : Math.max(0, number(request.insertAt));
  let canonicalTimeline = null;
  for (const file of files) {
    const data = await readJson(file);
    if (data && Array.isArray(data.tracks) && !canonicalTimeline) canonicalTimeline = addVideoToTimeline(data, copiedOutputs, insertAt);
  }
  if (!canonicalTimeline) throw new Error("La copie CapCut ne contient aucune timeline vidéo exploitable.");
  for (const file of files) { const data = await readJson(file); if (data && Array.isArray(data.tracks)) await writeJsonAtomic(file, canonicalTimeline); }
  const draftMetaPath = path.join(copy.projectPath, "draft_meta_info.json");
  const draftMeta = await readJson(draftMetaPath);
  if (draftMeta) {
    const currentMaterials = Array.isArray(draftMeta.draft_materials) ? clone(draftMeta.draft_materials) : [];
    let videoGroup = currentMaterials.find((item) => number(item?.type, -1) === 0);
    if (!videoGroup) { videoGroup = { type: 0, value: [] }; currentMaterials.push(videoGroup); }
    if (!Array.isArray(videoGroup.value)) videoGroup.value = [];
    for (const output of copiedOutputs) videoGroup.value.push({ id: uniqueId("meta"), type: 0, metetype: "video", file_Path: output.path.replaceAll("\\", "/"), extra_info: output.fileName, duration: microseconds(output.duration), width: number(canonicalTimeline.canvas_config?.width, 1080), height: number(canonicalTimeline.canvas_config?.height, 1920), roughcut_time_range: { start: 0, duration: microseconds(output.duration) }, sub_time_range: { start: -1, duration: -1 } });
    await writeJsonAtomic(draftMetaPath, { ...draftMeta, draft_materials: currentMaterials, tm_duration: canonicalTimeline.duration });
  }
  let insertedCursor = insertAt;
  const inserted = copiedOutputs.map((item) => { const entry = { fileName: item.fileName, start: insertedCursor, duration: item.duration }; insertedCursor += item.duration; return entry; });
  return { safeCopy: true, source: { draftId: source.draftId, name: source.name, projectPath: source.projectPath }, copy: { draftId: copy.draftId, name: copy.name, projectPath: copy.projectPath }, inserted, audit: { originalUnchanged: true, mirrorsInSync: true } };
}

export async function commitFrameAnimationInsert(transaction) {
  await commitCapcutAppendTransaction(path.dirname(ROOT), transaction);
}

export async function rollbackFrameAnimationInsert(transaction) {
  await rollbackCapcutAppendTransaction(path.dirname(ROOT), transaction);
}
