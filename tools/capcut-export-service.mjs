import { createHash, randomUUID } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { discoverCapcutProjects } from "./capcut-project-service.mjs";
import { runLocalCommand, terminateProcessTree } from "./local-process.mjs";

const EXPORT_ROOT = path.join(process.cwd(), "work", "capcut-exports");
const JOB_ID_PATTERN = /^capcut-export-[a-f0-9-]{36}$/;
const SUPPORTED_SCHEMA = 360000;
const MAX_OUTPUT_BYTES = 2 * 1024 * 1024 * 1024;
const JOB_TIMEOUT_MS = Number.parseInt(process.env.TRACK_CAPCUT_EXPORT_TIMEOUT_MS || String(45 * 60 * 1000), 10);
const RESOLUTIONS = Object.freeze({
  "1080p": 1080,
  "720p": 720,
});
const QUALITY_PRESETS = Object.freeze({
  standard: { label: "Standard", crf: 21, preset: "veryfast", audioBitrate: "160k" },
  high: { label: "Haute", crf: 18, preset: "fast", audioBitrate: "192k" },
});
const BLOCKING_MATERIAL_GROUPS = Object.freeze({
  effects: "effets visuels CapCut",
  video_effects: "effets vidéo CapCut",
  transitions: "transitions CapCut",
  stickers: "stickers CapCut",
  text_templates: "modèles de texte CapCut",
  audio_effects: "effets audio CapCut",
  audio_fades: "fondus audio CapCut",
  audio_pannings: "panoramiques audio CapCut",
  audio_pitch_shifts: "changements de hauteur audio CapCut",
  vocal_beautifys: "améliorations vocales CapCut",
  realtime_denoises: "réduction de bruit CapCut",
  green_screens: "détourages CapCut",
  common_mask: "masques CapCut",
  chromas: "incrustations chromatiques CapCut",
  plugin_effects: "modules d’effet CapCut",
  drafts: "séquences imbriquées CapCut",
});

const jobs = new Map();
let activeJobId = "";

export class CapcutExportError extends Error {
  constructor(message, status = 409) {
    super(message);
    this.name = "CapcutExportError";
    this.status = status;
  }
}

function finite(value, fallback = 0) {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
}

function seconds(value) {
  return finite(value) / 1_000_000;
}

function compact(value, digits = 6) {
  return Number(finite(value).toFixed(digits));
}

function safeName(value, fallback = "projet-capcut") {
  const controlSafe = Array.from(String(value || ""), (character) => character.charCodeAt(0) < 32 ? "-" : character).join("");
  const normalized = controlSafe
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[<>:"/\\|?*]/g, "-")
    .replace(/\s+/g, "-")
    .replace(/-+/g, "-")
    .replace(/^[.-]+|[.-]+$/g, "")
    .slice(0, 100);
  return normalized || fallback;
}

function resolveFfmpegCommand() {
  const configured = process.env.FFMPEG_BIN;
  for (const candidate of [configured, ffmpegStatic, "ffmpeg"].filter(Boolean)) {
    const result = spawnSync(candidate, ["-version"], { stdio: "ignore", windowsHide: true, timeout: 5000 });
    if (!result.error && result.status === 0) return candidate;
  }
  throw new CapcutExportError("FFmpeg est introuvable. Consulte OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation locale gratuite.", 503);
}

function inspectMedia(command, inputPath) {
  const result = spawnSync(command, ["-hide_banner", "-i", inputPath], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 30_000,
  });
  const output = `${result.stdout || ""}\n${result.stderr || ""}`;
  const durationMatch = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  const videoMatch = output.match(/Video:[^\r\n]*?(\d{2,5})x(\d{2,5})/i);
  const duration = durationMatch
    ? Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3])
    : 0;
  return {
    duration,
    hasVideo: /Video:/i.test(output),
    hasAudio: /Audio:/i.test(output),
    width: videoMatch ? Number(videoMatch[1]) : 0,
    height: videoMatch ? Number(videoMatch[2]) : 0,
  };
}

function mapById(items) {
  return new Map((Array.isArray(items) ? items : [])
    .map((item) => [String(item?.id || "").trim(), item])
    .filter(([id]) => Boolean(id)));
}

function materialReferenceGroups(materials) {
  const groups = new Map();
  for (const [group, entries] of Object.entries(materials || {})) {
    if (!Array.isArray(entries)) continue;
    for (const entry of entries) {
      const id = String(entry?.id || "").trim();
      if (id) groups.set(id, { group, entry });
    }
  }
  return groups;
}

function textValue(material) {
  try {
    const content = JSON.parse(String(material?.content || "{}"));
    return String(content?.text || material?.recognize_text || "").trim();
  } catch {
    return String(material?.recognize_text || material?.content || "").trim();
  }
}

function segmentSpeed(segment) {
  const sourceDuration = seconds(segment?.source_timerange?.duration);
  const targetDuration = seconds(segment?.target_timerange?.duration);
  if (sourceDuration > 0 && targetDuration > 0) return sourceDuration / targetDuration;
  return Math.max(0.01, finite(segment?.speed, 1));
}

function activeAnimationCount(materials) {
  return (Array.isArray(materials?.material_animations) ? materials.material_animations : [])
    .filter((item) => Array.isArray(item?.animations) && item.animations.length > 0)
    .length;
}

function outputDimensions(data, resolution) {
  const sourceWidth = Math.max(2, Math.round(finite(data?.canvas_config?.width, 1080)));
  const sourceHeight = Math.max(2, Math.round(finite(data?.canvas_config?.height, 1920)));
  const requestedWidth = RESOLUTIONS[resolution] || RESOLUTIONS["1080p"];
  const width = Math.min(sourceWidth, requestedWidth);
  const height = Math.max(2, Math.round((width * sourceHeight) / sourceWidth / 2) * 2);
  return { width: Math.round(width / 2) * 2, height, sourceWidth, sourceHeight };
}

function unsupportedReferences(segment, referenceGroups) {
  const blocked = [];
  for (const reference of Array.isArray(segment?.extra_material_refs) ? segment.extra_material_refs : []) {
    const hit = referenceGroups.get(String(reference));
    if (hit && BLOCKING_MATERIAL_GROUPS[hit.group]) blocked.push(BLOCKING_MATERIAL_GROUPS[hit.group]);
  }
  return blocked;
}

export function buildCapcutExportPlan(data, project, options = {}) {
  const resolution = Object.hasOwn(RESOLUTIONS, options.resolution) ? options.resolution : "1080p";
  const quality = Object.hasOwn(QUALITY_PRESETS, options.quality) ? options.quality : "standard";
  const dimensions = outputDimensions(data, resolution);
  const fps = Math.min(60, Math.max(1, Math.round(finite(data?.fps, project?.fps || 30))));
  const totalDuration = Math.max(0, seconds(data?.duration) || finite(project?.duration));
  const materials = data?.materials || {};
  const videoMaterials = mapById(materials.videos);
  const audioMaterials = mapById(materials.audios);
  const textMaterials = mapById(materials.texts);
  const references = materialReferenceGroups(materials);
  const blockers = [];
  const warnings = [];

  if (finite(data?.version) !== SUPPORTED_SCHEMA) blockers.push(`Schéma CapCut ${data?.version || "inconnu"} non pris en charge (attendu ${SUPPORTED_SCHEMA}).`);
  if (!Array.isArray(data?.tracks)) blockers.push("La timeline CapCut ne contient aucune liste de pistes lisible.");
  for (const [group, label] of Object.entries(BLOCKING_MATERIAL_GROUPS)) {
    const count = Array.isArray(materials?.[group]) ? materials[group].length : 0;
    if (count) blockers.push(`${count} élément(s) « ${label} » ne peuvent pas être reproduits sans le moteur CapCut.`);
  }
  const animationCount = activeAnimationCount(materials);
  if (animationCount) blockers.push(`${animationCount} animation(s) CapCut active(s) ne peuvent pas être reproduites fidèlement.`);

  const videoSegments = [];
  const audioSegments = [];
  const textSegments = [];
  const tracks = Array.isArray(data?.tracks) ? data.tracks : [];
  for (const [trackIndex, track] of tracks.entries()) {
    const type = String(track?.type || "");
    for (const [segmentIndex, segment] of (Array.isArray(track?.segments) ? track.segments : []).entries()) {
      const targetStart = seconds(segment?.target_timerange?.start);
      const targetDuration = seconds(segment?.target_timerange?.duration);
      if (targetDuration <= 0 || segment?.visible === false) continue;
      const common = { trackIndex, segmentIndex, targetStart, targetDuration };
      const referenceBlocks = unsupportedReferences(segment, references);
      if (referenceBlocks.length) blockers.push(`Segment ${trackIndex + 1}.${segmentIndex + 1} : ${[...new Set(referenceBlocks)].join(", ")}.`);
      if (Array.isArray(segment?.keyframe_refs) && segment.keyframe_refs.length) blockers.push(`Segment ${trackIndex + 1}.${segmentIndex + 1} : les images clés CapCut ne sont pas encore prises en charge.`);
      if (Array.isArray(segment?.common_keyframes) && segment.common_keyframes.length) blockers.push(`Segment ${trackIndex + 1}.${segmentIndex + 1} : les images clés communes ne sont pas encore prises en charge.`);
      if (segment?.reverse === true) blockers.push(`Segment ${trackIndex + 1}.${segmentIndex + 1} : la lecture inversée n’est pas encore prise en charge.`);
      if (Math.abs(finite(segment?.clip?.rotation)) > 0.001) blockers.push(`Segment ${trackIndex + 1}.${segmentIndex + 1} : la rotation libre n’est pas encore prise en charge.`);

      if (type === "video") {
        const material = videoMaterials.get(String(segment?.material_id || ""));
        const sourcePath = String(material?.path || material?.media_path || "");
        if (!material || !sourcePath) blockers.push(`Segment vidéo ${trackIndex + 1}.${segmentIndex + 1} : média source introuvable dans le brouillon.`);
        videoSegments.push({
          ...common,
          materialId: String(segment?.material_id || ""),
          sourcePath,
          sourceName: path.basename(sourcePath) || String(material?.material_name || material?.name || "Média vidéo"),
          sourceStart: seconds(segment?.source_timerange?.start),
          sourceDuration: seconds(segment?.source_timerange?.duration) || targetDuration,
          speed: segmentSpeed(segment),
          volume: Math.max(0, finite(segment?.volume, 1)),
          scaleX: Math.max(0.01, finite(segment?.clip?.scale?.x, 1)),
          scaleY: Math.max(0.01, finite(segment?.clip?.scale?.y, 1)),
          transformX: finite(segment?.clip?.transform?.x),
          transformY: finite(segment?.clip?.transform?.y),
          flipHorizontal: segment?.clip?.flip?.horizontal === true,
          flipVertical: segment?.clip?.flip?.vertical === true,
          alpha: Math.min(1, Math.max(0, finite(segment?.clip?.alpha, 1))),
        });
      } else if (type === "audio") {
        const material = audioMaterials.get(String(segment?.material_id || ""));
        const sourcePath = String(material?.path || material?.media_path || "");
        if (!material || !sourcePath) blockers.push(`Segment audio ${trackIndex + 1}.${segmentIndex + 1} : média source introuvable dans le brouillon.`);
        audioSegments.push({
          ...common,
          materialId: String(segment?.material_id || ""),
          sourcePath,
          sourceName: path.basename(sourcePath) || String(material?.name || "Média audio"),
          sourceStart: seconds(segment?.source_timerange?.start),
          sourceDuration: seconds(segment?.source_timerange?.duration) || targetDuration,
          speed: segmentSpeed(segment),
          volume: Math.max(0, finite(segment?.volume, 1)),
        });
      } else if (type === "text") {
        const material = textMaterials.get(String(segment?.material_id || ""));
        const value = textValue(material);
        const template = material?.caption_template_info || {};
        if (template.resource_id || template.third_resource_id || template.effect_id || template.path) {
          blockers.push(`Texte ${trackIndex + 1}.${segmentIndex + 1} : un modèle CapCut propriétaire est actif.`);
        }
        if (!value) warnings.push(`Le texte ${trackIndex + 1}.${segmentIndex + 1} est vide et sera ignoré.`);
        if (value) textSegments.push({
          ...common,
          value,
          fontSize: Math.max(26, Math.min(120, finite(material?.text_size || material?.font_size, 32) * finite(segment?.clip?.scale?.x, 1) * 1.5 * dimensions.width / 1080)),
          color: String(material?.text_color || "#ffffff"),
          textAlpha: Math.min(1, Math.max(0, finite(material?.text_alpha, 1))),
          backgroundColor: String(material?.background_color || "#000000"),
          backgroundAlpha: Math.min(1, Math.max(0, finite(material?.background_alpha, 0))),
          borderColor: String(material?.border_color || "#000000"),
          borderWidth: Math.max(0, finite(material?.border_width, 0) * 70 * dimensions.width / 1080),
          x: dimensions.width / 2 + finite(segment?.clip?.transform?.x) * dimensions.width / 2,
          y: dimensions.height / 2 - finite(segment?.clip?.transform?.y) * dimensions.height / 2,
        });
      } else if (!new Set(["effect"]).has(type)) {
        warnings.push(`La piste « ${type || "inconnue"} » n’a pas de rendu utile dans cet export.`);
      }
    }
  }

  videoSegments.sort((left, right) => left.targetStart - right.targetStart || left.trackIndex - right.trackIndex || left.segmentIndex - right.segmentIndex);
  let cursor = 0;
  const timeline = [];
  const frameTolerance = 1 / fps + 0.002;
  for (const segment of videoSegments) {
    if (segment.targetStart < cursor - frameTolerance) {
      blockers.push(`Chevauchement vidéo à ${compact(segment.targetStart, 3)} s : les compositions multipistes doivent rester exportées par CapCut.`);
      continue;
    }
    if (segment.targetStart > cursor + frameTolerance) timeline.push({ kind: "gap", targetStart: cursor, targetDuration: segment.targetStart - cursor });
    timeline.push({ kind: "video", ...segment });
    cursor = Math.max(cursor, segment.targetStart + segment.targetDuration);
  }
  if (cursor < totalDuration - frameTolerance) timeline.push({ kind: "gap", targetStart: cursor, targetDuration: totalDuration - cursor });
  if (!videoSegments.length) blockers.push("Aucun segment vidéo visible n’a été trouvé.");
  if (cursor > totalDuration + frameTolerance) warnings.push("La durée calculée dépasse légèrement la durée déclarée du projet ; la timeline visible est prioritaire.");

  const sourcePaths = [...new Set([...videoSegments, ...audioSegments].map((segment) => segment.sourcePath).filter(Boolean))];
  const missingSources = sourcePaths.filter((sourcePath) => !existsSync(sourcePath));
  for (const sourcePath of missingSources) blockers.push(`Média local manquant : ${path.basename(sourcePath)}.`);
  const unsupported = [...new Set(blockers)];
  return {
    project: {
      draftId: String(project?.draftId || ""),
      name: String(project?.name || "Projet CapCut"),
      projectPath: String(project?.projectPath || ""),
      appVersion: String(project?.appVersion || data?.platform?.app_version || ""),
      schemaVersion: finite(data?.version),
    },
    resolution,
    quality,
    width: dimensions.width,
    height: dimensions.height,
    fps,
    duration: Math.max(totalDuration, cursor),
    videoSegments,
    audioSegments,
    textSegments,
    timeline,
    sourcePaths,
    missingSources,
    blockers: unsupported,
    warnings: [...new Set(warnings)],
  };
}

async function projectAndDraft(draftId, options = {}) {
  const requested = String(draftId || "").trim();
  if (!requested) throw new CapcutExportError("Sélectionne un projet CapCut.", 400);
  const projects = await discoverCapcutProjects(options.roots);
  const project = projects.find((item) => item.draftId === requested);
  if (!project) throw new CapcutExportError("Le projet CapCut sélectionné n’est plus disponible dans la bibliothèque locale.", 404);
  let raw;
  let data;
  try {
    raw = await readFile(project.draftPath, "utf8");
    data = JSON.parse(raw);
  } catch {
    throw new CapcutExportError("La timeline CapCut ne peut pas être lue.", 422);
  }
  return { project, data, raw };
}

function publicPreflight(plan, fingerprint, sourceMetadata) {
  const sources = plan.sourcePaths.map((sourcePath) => ({
    name: path.basename(sourcePath),
    kind: plan.audioSegments.some((segment) => segment.sourcePath === sourcePath) && !plan.videoSegments.some((segment) => segment.sourcePath === sourcePath) ? "audio" : "video",
    available: existsSync(sourcePath),
    hasAudio: sourceMetadata.get(sourcePath)?.hasAudio === true,
  }));
  return {
    draftId: plan.project.draftId,
    name: plan.project.name,
    appVersion: plan.project.appVersion,
    schemaVersion: plan.project.schemaVersion,
    fingerprint,
    ready: plan.blockers.length === 0,
    resolution: plan.resolution,
    quality: plan.quality,
    width: plan.width,
    height: plan.height,
    fps: plan.fps,
    duration: compact(plan.duration, 3),
    counts: {
      videoSegments: plan.videoSegments.length,
      audioSegments: plan.audioSegments.length,
      textSegments: plan.textSegments.length,
      sourceFiles: sources.length,
    },
    supportedFeatures: [
      "Découpes et ordre des plans",
      "Vitesses fixes",
      "Recadrage, échelle, position et miroir",
      "Volumes des plans et pistes audio",
      "Sous-titres simples avec fond et bordure",
    ],
    sources,
    blockers: plan.blockers,
    warnings: [
      ...plan.warnings,
      "Le rendu est une reconstruction locale des éléments compatibles, pas un déverrouillage de CapCut.",
      "Les filigranes ou textes déjà intégrés aux pixels des médias sources restent inchangés.",
    ],
  };
}

async function loadPlan(draftId, options = {}) {
  const ffmpeg = resolveFfmpegCommand();
  const { project, data, raw } = await projectAndDraft(draftId, options);
  const plan = buildCapcutExportPlan(data, project, options);
  const sourceMetadata = new Map();
  for (const sourcePath of plan.sourcePaths) {
    if (!existsSync(sourcePath)) continue;
    const metadata = inspectMedia(ffmpeg, sourcePath);
    sourceMetadata.set(sourcePath, metadata);
    const usedAsVideo = plan.videoSegments.some((segment) => segment.sourcePath === sourcePath);
    const usedAsAudio = plan.audioSegments.some((segment) => segment.sourcePath === sourcePath);
    if (usedAsVideo && !metadata.hasVideo) plan.blockers.push(`Le média « ${path.basename(sourcePath)} » ne contient aucune piste vidéo décodable.`);
    if (usedAsAudio && !metadata.hasAudio) plan.blockers.push(`Le média « ${path.basename(sourcePath)} » ne contient aucune piste audio décodable.`);
  }
  plan.blockers = [...new Set(plan.blockers)];
  const fingerprint = createHash("sha256")
    .update(raw)
    .update(JSON.stringify({ resolution: plan.resolution, quality: plan.quality }))
    .digest("hex");
  return { ffmpeg, plan, sourceMetadata, fingerprint };
}

export async function preflightCapcutExport(draftId, options = {}) {
  const loaded = await loadPlan(draftId, options);
  return publicPreflight(loaded.plan, loaded.fingerprint, loaded.sourceMetadata);
}

function assColor(value, alpha = 1) {
  const match = String(value || "").match(/^#?([0-9a-f]{6})$/i);
  const hex = match ? match[1] : "ffffff";
  const rr = hex.slice(0, 2);
  const gg = hex.slice(2, 4);
  const bb = hex.slice(4, 6);
  const aa = Math.round((1 - Math.min(1, Math.max(0, alpha))) * 255).toString(16).padStart(2, "0");
  return `&H${aa}${bb}${gg}${rr}`.toUpperCase();
}

function assTime(value) {
  const totalCentiseconds = Math.max(0, Math.round(finite(value) * 100));
  const hours = Math.floor(totalCentiseconds / 360000);
  const minutes = Math.floor((totalCentiseconds % 360000) / 6000);
  const secondsValue = Math.floor((totalCentiseconds % 6000) / 100);
  const centiseconds = totalCentiseconds % 100;
  return `${hours}:${String(minutes).padStart(2, "0")}:${String(secondsValue).padStart(2, "0")}.${String(centiseconds).padStart(2, "0")}`;
}

function assText(value) {
  return String(value || "")
    .replaceAll("\\", "\\\\")
    .replaceAll("{", "\\{")
    .replaceAll("}", "\\}")
    .replace(/\r?\n/g, "\\N");
}

export function buildAssSubtitles(plan) {
  const header = [
    "[Script Info]",
    "ScriptType: v4.00+",
    `PlayResX: ${plan.width}`,
    `PlayResY: ${plan.height}`,
    "ScaledBorderAndShadow: yes",
    "WrapStyle: 0",
    "",
    "[V4+ Styles]",
    "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding",
    `Style: Default,Arial,54,&H00FFFFFF,&H00FFFFFF,&H80000000,&H80000000,0,0,0,0,100,100,0,0,3,6,0,5,70,70,40,1`,
    "",
    "[Events]",
    "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text",
  ];
  const events = plan.textSegments.map((segment) => {
    const outlineColor = segment.backgroundAlpha > 0 ? assColor(segment.backgroundColor, segment.backgroundAlpha) : assColor(segment.borderColor, 1);
    const outline = Math.max(segment.backgroundAlpha > 0 ? 8 : 0, segment.borderWidth);
    const tags = [
      "\\an5",
      `\\pos(${Math.round(segment.x)},${Math.round(segment.y)})`,
      `\\fs${Math.round(segment.fontSize)}`,
      `\\c${assColor(segment.color, segment.textAlpha)}`,
      `\\3c${outlineColor}`,
      `\\bord${compact(outline, 2)}`,
    ].join("");
    return `Dialogue: ${segment.trackIndex},${assTime(segment.targetStart)},${assTime(segment.targetStart + segment.targetDuration)},Default,,0,0,0,,{${tags}}${assText(segment.value)}`;
  });
  return `${[...header, ...events].join("\n")}\n`;
}

function atempoFilters(speed) {
  let remaining = Math.max(0.01, finite(speed, 1));
  const values = [];
  while (remaining > 2) {
    values.push(2);
    remaining /= 2;
  }
  while (remaining < 0.5) {
    values.push(0.5);
    remaining /= 0.5;
  }
  values.push(remaining);
  return values.map((value) => `atempo=${compact(value, 8)}`).join(",");
}

function filterPath(filePath) {
  return String(filePath).replaceAll("\\", "/").replace(/^([A-Za-z]):/, "$1\\:").replaceAll("'", "\\'");
}

export function buildFfmpegExport(plan, sourceMetadata, assPath, outputPath, ffmpeg) {
  const args = ["-hide_banner", "-loglevel", "error", "-y"];
  const inputIndexes = new Map();
  let inputIndex = 0;
  for (const [pieceIndex, piece] of plan.timeline.entries()) {
    if (piece.kind !== "video") continue;
    args.push("-ss", String(compact(piece.sourceStart, 6)), "-t", String(compact(piece.sourceDuration + 0.08, 6)), "-i", piece.sourcePath);
    inputIndexes.set(`video:${pieceIndex}`, inputIndex++);
  }
  for (const [audioIndex, segment] of plan.audioSegments.entries()) {
    args.push("-ss", String(compact(segment.sourceStart, 6)), "-t", String(compact(segment.sourceDuration + 0.08, 6)), "-i", segment.sourcePath);
    inputIndexes.set(`audio:${audioIndex}`, inputIndex++);
  }

  const chains = [];
  const concatLabels = [];
  for (const [pieceIndex, piece] of plan.timeline.entries()) {
    const duration = compact(piece.targetDuration, 6);
    const videoLabel = `v${pieceIndex}`;
    const audioLabel = `a${pieceIndex}`;
    if (piece.kind === "gap") {
      chains.push(`color=c=black:s=${plan.width}x${plan.height}:r=${plan.fps}:d=${duration},format=yuv420p[${videoLabel}]`);
      chains.push(`anullsrc=channel_layout=stereo:sample_rate=48000:d=${duration}[${audioLabel}]`);
    } else {
      const sourceIndex = inputIndexes.get(`video:${pieceIndex}`);
      const scaledWidth = Math.max(2, Math.round(plan.width * piece.scaleX / 2) * 2);
      const scaledHeight = Math.max(2, Math.round(plan.height * piece.scaleY / 2) * 2);
      const overlayX = compact((plan.width - scaledWidth) / 2 + piece.transformX * plan.width / 2, 3);
      const overlayY = compact((plan.height - scaledHeight) / 2 - piece.transformY * plan.height / 2, 3);
      const flips = `${piece.flipHorizontal ? ",hflip" : ""}${piece.flipVertical ? ",vflip" : ""}`;
      chains.push(`[${sourceIndex}:v:0]setpts=(PTS-STARTPTS)/${compact(piece.speed, 8)},scale=${plan.width}:${plan.height}:force_original_aspect_ratio=increase,crop=${plan.width}:${plan.height}${flips},scale=${scaledWidth}:${scaledHeight},format=rgba,colorchannelmixer=aa=${compact(piece.alpha, 4)},setsar=1[clip${pieceIndex}]`);
      chains.push(`color=c=black:s=${plan.width}x${plan.height}:r=${plan.fps}:d=${duration}[bg${pieceIndex}]`);
      chains.push(`[bg${pieceIndex}][clip${pieceIndex}]overlay=x=${overlayX}:y=${overlayY}:shortest=1,trim=duration=${duration},fps=${plan.fps},format=yuv420p[${videoLabel}]`);
      if (sourceMetadata.get(piece.sourcePath)?.hasAudio) {
        chains.push(`[${sourceIndex}:a:0]asetpts=PTS-STARTPTS,${atempoFilters(piece.speed)},volume=${compact(piece.volume, 8)},aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,apad=pad_dur=${duration},atrim=duration=${duration}[${audioLabel}]`);
      } else {
        chains.push(`anullsrc=channel_layout=stereo:sample_rate=48000:d=${duration}[${audioLabel}]`);
      }
    }
    concatLabels.push(`[${videoLabel}][${audioLabel}]`);
  }
  chains.push(`${concatLabels.join("")}concat=n=${plan.timeline.length}:v=1:a=1[vbase][abase]`);
  if (plan.textSegments.length) chains.push(`[vbase]ass=filename='${filterPath(assPath)}'[vout]`);
  else chains.push("[vbase]null[vout]");

  const mixLabels = ["[abase]"];
  for (const [audioIndex, segment] of plan.audioSegments.entries()) {
    const sourceIndex = inputIndexes.get(`audio:${audioIndex}`);
    const duration = compact(segment.targetDuration, 6);
    const delayMs = Math.max(0, Math.round(segment.targetStart * 1000));
    const label = `mix${audioIndex}`;
    chains.push(`[${sourceIndex}:a:0]asetpts=PTS-STARTPTS,${atempoFilters(segment.speed)},atrim=duration=${duration},volume=${compact(segment.volume, 8)},aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,adelay=${delayMs}|${delayMs},apad=pad_dur=${compact(plan.duration, 6)},atrim=duration=${compact(plan.duration, 6)}[${label}]`);
    mixLabels.push(`[${label}]`);
  }
  if (mixLabels.length > 1) chains.push(`${mixLabels.join("")}amix=inputs=${mixLabels.length}:duration=longest:dropout_transition=0,atrim=duration=${compact(plan.duration, 6)},aresample=48000[aout]`);
  else chains.push("[abase]anull[aout]");

  const codecProbe = spawnSync(ffmpeg, ["-hide_banner", "-encoders"], { encoding: "utf8", windowsHide: true, timeout: 10_000 });
  const encoders = `${codecProbe.stdout || ""}\n${codecProbe.stderr || ""}`;
  // Media Foundation's h264_mf encoder can remain alive without advancing on
  // some Windows machines; prefer the broadly available software MPEG-4
  // encoder before falling back to it. libx264 remains the best option when
  // the local FFmpeg build provides it.
  const codec = /\blibx264\b/.test(encoders) ? "libx264" : /\bmpeg4\b/.test(encoders) ? "mpeg4" : "h264_mf";
  const quality = QUALITY_PRESETS[plan.quality];
  args.push(
    "-filter_complex", chains.join(";"),
    "-map", "[vout]", "-map", "[aout]",
    "-t", String(compact(plan.duration, 6)), "-r", String(plan.fps), "-fps_mode", "cfr",
    "-c:v", codec,
    ...(codec === "libx264"
      ? ["-preset", quality.preset, "-crf", String(quality.crf), "-maxrate", plan.resolution === "1080p" ? "14M" : "8M", "-bufsize", plan.resolution === "1080p" ? "28M" : "16M"]
      : ["-b:v", plan.resolution === "1080p" ? "10M" : "6M"]),
    "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", quality.audioBitrate, "-ar", "48000", "-ac", "2",
    "-movflags", "+faststart", "-progress", "pipe:1", "-nostats", outputPath,
  );
  return { args, codec, filterCount: chains.length };
}

function publicJob(job) {
  return {
    jobId: job.jobId,
    draftId: job.draftId,
    name: job.name,
    status: job.status,
    phase: job.phase,
    progress: compact(job.progress, 3),
    resolution: job.resolution,
    quality: job.quality,
    width: job.width,
    height: job.height,
    fps: job.fps,
    duration: compact(job.duration, 3),
    fileName: job.fileName,
    fileSizeBytes: job.fileSizeBytes || 0,
    createdAt: job.createdAt,
    startedAt: job.startedAt || null,
    completedAt: job.completedAt || null,
    error: job.error || "",
    downloadUrl: job.status === "completed" ? `http://127.0.0.1:8789/api/capcut/export/jobs/${encodeURIComponent(job.jobId)}/file` : "",
  };
}

async function persistJob(job) {
  try {
    await writeFile(path.join(job.directory, "job.json"), JSON.stringify(publicJob(job), null, 2), "utf8");
  } catch {
    // The in-memory status remains authoritative while the local service runs.
  }
}

async function validateOutput(ffmpeg, plan, outputPath) {
  const info = inspectMedia(ffmpeg, outputPath);
  if (!info.hasVideo || info.width !== plan.width || info.height !== plan.height) {
    throw new Error(`Le fichier produit n’a pas la résolution attendue (${plan.width}×${plan.height}).`);
  }
  if (Math.abs(info.duration - plan.duration) > 0.8) throw new Error("La durée du fichier produit ne correspond pas à la timeline CapCut.");
  const decoded = await runLocalCommand(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", outputPath, "-map", "0:v:0", "-frames:v", "1", "-f", "null", "-"], {
    timeoutMs: 60_000,
    maxStderrBytes: 6000,
  });
  if (decoded.code !== 0) throw new Error(`La première image de l’export est illisible. ${decoded.stderr.trim()}`);
  return info;
}

async function runExportJob(job, loaded) {
  const { ffmpeg, plan, sourceMetadata } = loaded;
  const assPath = path.join(job.directory, "captions.ass");
  const outputPath = path.join(job.directory, job.fileName);
  await writeFile(assPath, buildAssSubtitles(plan), "utf8");
  const command = buildFfmpegExport(plan, sourceMetadata, assPath, outputPath, ffmpeg);
  await writeFile(path.join(job.directory, "render-plan.json"), JSON.stringify({
    draftId: plan.project.draftId,
    fingerprint: loaded.fingerprint,
    resolution: plan.resolution,
    quality: plan.quality,
    width: plan.width,
    height: plan.height,
    fps: plan.fps,
    duration: plan.duration,
    videoSegments: plan.videoSegments.length,
    audioSegments: plan.audioSegments.length,
    textSegments: plan.textSegments.length,
    sourceFiles: plan.sourcePaths.map((sourcePath) => path.basename(sourcePath)),
    renderer: "FFmpeg local · éléments CapCut compatibles uniquement",
  }, null, 2), "utf8");

  job.status = "running";
  job.phase = "Encodage vidéo et audio";
  job.startedAt = new Date().toISOString();
  job.progress = 0.01;
  await persistJob(job);
  await new Promise((resolve, reject) => {
    let settled = false;
    let stdoutBuffer = "";
    let stderr = "";
    const child = spawn(ffmpeg, command.args, { cwd: job.directory, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    job.child = child;
    const timeout = setTimeout(() => {
      terminateProcessTree(child);
      reject(new Error("L’export CapCut local a dépassé le délai maximal autorisé."));
    }, JOB_TIMEOUT_MS);
    child.stdout.on("data", (chunk) => {
      stdoutBuffer += chunk.toString();
      const lines = stdoutBuffer.split(/\r?\n/);
      stdoutBuffer = lines.pop() || "";
      for (const line of lines) {
        const match = line.match(/^out_time_(?:us|ms)=(\d+)$/);
        if (!match) continue;
        const elapsed = Number(match[1]) / 1_000_000;
        job.progress = Math.min(0.985, Math.max(job.progress, elapsed / Math.max(0.1, plan.duration)));
      }
    });
    child.stderr.on("data", (chunk) => {
      stderr = `${stderr}${chunk.toString()}`.slice(-24_000);
    });
    child.once("error", (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      reject(error);
    });
    child.once("close", (code) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      if (code === 0) resolve();
      else reject(new Error(`FFmpeg a interrompu l’export (${code ?? "code inconnu"}). ${stderr.trim()}`));
    });
  });
  job.child = null;
  job.status = "verifying";
  job.phase = "Vérification du fichier";
  job.progress = 0.99;
  await persistJob(job);
  await validateOutput(ffmpeg, plan, outputPath);
  const outputStats = await stat(outputPath);
  if (!outputStats.size || outputStats.size > MAX_OUTPUT_BYTES) throw new Error("Le fichier produit est vide ou dépasse 2 Go.");
  job.status = "completed";
  job.phase = "Export vérifié et prêt à télécharger";
  job.progress = 1;
  job.fileSizeBytes = outputStats.size;
  job.outputPath = outputPath;
  job.completedAt = new Date().toISOString();
  await persistJob(job);
}

export async function startCapcutExport(draftId, options = {}) {
  if (options.rightsConfirmed !== true) {
    throw new CapcutExportError("Confirme que tu as le droit d’utiliser tous les médias avant de lancer l’export.", 422);
  }
  const resolution = Object.hasOwn(RESOLUTIONS, options.resolution) ? options.resolution : "1080p";
  const quality = Object.hasOwn(QUALITY_PRESETS, options.quality) ? options.quality : "standard";
  if (activeJobId) {
    const active = jobs.get(activeJobId);
    if (active && active.draftId === draftId && active.resolution === resolution && active.quality === quality) return publicJob(active);
    throw new CapcutExportError(`Un export local est déjà en cours${active?.name ? ` pour « ${active.name} »` : ""}.`, 409);
  }
  const loaded = await loadPlan(draftId, { resolution, quality });
  if (loaded.plan.blockers.length) {
    throw new CapcutExportError(`Export refusé : ${loaded.plan.blockers.join(" ")}`, 422);
  }
  const jobId = `capcut-export-${randomUUID()}`;
  const directory = path.join(EXPORT_ROOT, jobId);
  await mkdir(directory, { recursive: true });
  const job = {
    jobId,
    draftId: loaded.plan.project.draftId,
    name: loaded.plan.project.name,
    status: "queued",
    phase: "Préparation du rendu local",
    progress: 0,
    resolution,
    quality,
    width: loaded.plan.width,
    height: loaded.plan.height,
    fps: loaded.plan.fps,
    duration: loaded.plan.duration,
    fileName: `${safeName(loaded.plan.project.name)}-${resolution}.mp4`,
    fileSizeBytes: 0,
    directory,
    outputPath: "",
    createdAt: new Date().toISOString(),
    startedAt: "",
    completedAt: "",
    error: "",
    child: null,
  };
  jobs.set(jobId, job);
  activeJobId = jobId;
  await persistJob(job);
  void runExportJob(job, loaded)
    .catch(async (error) => {
      job.status = job.status === "cancelled" ? "cancelled" : "failed";
      job.phase = job.status === "cancelled" ? "Export annulé" : "Échec du rendu local";
      job.error = error instanceof Error ? error.message.slice(0, 2000) : "Le rendu local a échoué.";
      job.child = null;
      await persistJob(job);
    })
    .finally(() => {
      if (activeJobId === jobId) activeJobId = "";
    });
  return publicJob(job);
}

export function getCapcutExportJob(jobId) {
  const requested = String(jobId || "");
  if (!JOB_ID_PATTERN.test(requested)) throw new CapcutExportError("Identifiant d’export invalide.", 400);
  const job = jobs.get(requested);
  if (!job) throw new CapcutExportError("Cet export local est introuvable ou le service a été redémarré.", 404);
  return publicJob(job);
}

export function getCapcutExportFile(jobId) {
  const snapshot = getCapcutExportJob(jobId);
  const job = jobs.get(jobId);
  if (snapshot.status !== "completed" || !job?.outputPath || !existsSync(job.outputPath)) {
    throw new CapcutExportError("Le fichier d’export n’est pas encore disponible.", 409);
  }
  return { path: job.outputPath, fileName: job.fileName, snapshot };
}

export async function cancelCapcutExport(jobId) {
  getCapcutExportJob(jobId);
  const job = jobs.get(jobId);
  if (["completed", "failed", "cancelled"].includes(job.status)) return publicJob(job);
  job.status = "cancelled";
  job.phase = "Export annulé";
  job.error = "";
  terminateProcessTree(job.child);
  job.child = null;
  if (activeJobId === jobId) activeJobId = "";
  await persistJob(job);
  return publicJob(job);
}
