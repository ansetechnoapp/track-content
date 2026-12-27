import { createHash, randomUUID } from "node:crypto";
import { localServiceUrl } from "./local-service-urls.mjs";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { mkdir, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import ffmpegStatic from "ffmpeg-static";
import { discoverCapcutProjects } from "./capcut-project-service.mjs";
import { runLocalCommand, terminateProcessTree } from "./local-process.mjs";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

const EXPORT_ROOT = path.join(process.cwd(), "work", "capcut-exports");
const JOB_ID_PATTERN = /^capcut-export-[a-f0-9-]{36}$/;
const SUPPORTED_SCHEMA = 360000;
const MAX_OUTPUT_BYTES = 2 * 1024 * 1024 * 1024;
const JOB_TIMEOUT_MS = Number.parseInt(process.env.TRACK_CAPCUT_EXPORT_TIMEOUT_MS || String(45 * 60 * 1000), 10);
const MAX_AUTO_REPAIRS = 1;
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
// Only an exact CapCut render is allowed.  The former "recovery" mode used
// FFmpeg to approximate proprietary elements; that output can never be the
// edited result and must not be exposed as an export.
const EXPORT_MODES = Object.freeze({ strict: "strict" });
const EXACT_ENGINE_UNAVAILABLE = "Export exact refusé : le moteur de rendu CapCut local n’est pas initialisé dans ce service. Aucune approximation ni aucun remplacement ne sera produit.";

// Kept as a single capability gate so a future, documented native bridge can
// replace it without ever falling back to an approximate renderer.
function nativeExactEngineReady() {
  return false;
}

function assertExactExportMode(mode) {
  if (mode && mode !== EXPORT_MODES.strict) {
    throw new CapcutExportError("Le mode de récupération approximatif est désactivé : l’export doit rester strictement identique au montage.", 422);
  }
}

function assertExactJob(job) {
  if (job?.exactEngine !== true) {
    throw new CapcutExportError("Ce résultat local n’est pas certifié par le moteur CapCut exact et reste masqué.", 410);
  }
}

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
  throw new CapcutExportError("FFmpeg est introuvable. Consulte docs/OUTILS_VIDEO_OPEN_SOURCE.md pour l’installation locale gratuite.", 503);
}

function inspectMedia(command, inputPath) {
  let result;
  try {
    result = spawnSync(command, ["-hide_banner", "-i", inputPath], {
      encoding: "utf8",
      windowsHide: true,
      timeout: 30_000,
    });
  } catch (error) {
    result = { stdout: "", stderr: error instanceof Error ? error.message : "Échec de l’inspection média." };
  }
  const output = `${result.stdout || ""}\n${result.stderr || ""}`;
  const durationMatch = output.match(/Duration:\s+(\d+):(\d+):(\d+(?:\.\d+)?)/i);
  const videoMatch = output.match(/Video:[^\r\n]*?(\d{2,5})x(\d{2,5})/i);
  const fpsMatch = output.match(/(?:^|\s)(\d+(?:\.\d+)?)\s+(?:fps|tbr)\b/i);
  const formatMatch = output.match(/^Input #\d+,\s*([^,\r\n]+)/im);
  const duration = durationMatch
    ? Number(durationMatch[1]) * 3600 + Number(durationMatch[2]) * 60 + Number(durationMatch[3])
    : 0;
  return {
    readable: /Video:|Audio:/i.test(output),
    duration,
    hasVideo: /Video:/i.test(output),
    hasAudio: /Audio:/i.test(output),
    width: videoMatch ? Number(videoMatch[1]) : 0,
    height: videoMatch ? Number(videoMatch[2]) : 0,
    fps: fpsMatch ? Number(fpsMatch[1]) : 0,
    format: formatMatch ? formatMatch[1].trim().toLowerCase() : "",
    probeError: /Invalid data found|No such file|Error opening input|Permission denied/i.test(output)
      ? output.trim().slice(-1000)
      : "",
  };
}

function auditCheck(name, passed, message, expected = null, actual = null, options = {}) {
  return {
    name,
    status: passed ? "passed" : "failed",
    message,
    expected,
    actual,
    severity: options.severity || (passed ? "info" : "error"),
    repairable: options.repairable === true,
  };
}

/**
 * Senior audit of the in-memory reconstruction plan. This is deliberately
 * independent from FFmpeg so it can run during preflight and before every
 * automatic repair attempt.
 */
export function auditCapcutExportPlan(plan, sourceMetadata = new Map()) {
  const checks = [];
  const errors = [];
  const warnings = [];
  const fatalErrors = [];
  const duration = finite(plan?.duration);
  const fps = finite(plan?.fps, 30);
  const frameTolerance = 1 / Math.max(1, fps) + 0.01;
  const sourceMap = sourceMetadata instanceof Map ? sourceMetadata : new Map();
  const addError = (message, repairable = false) => {
    errors.push(message);
    if (!repairable) fatalErrors.push(message);
  };
  const addCheck = (name, passed, message, expected, actual, options = {}) => {
    checks.push(auditCheck(name, passed, message, expected, actual, options));
    if (!passed && options.repairable !== true) fatalErrors.push(message);
  };
  const numeric = (value) => Number(value);
  const metadataFor = (sourcePath) => sourceMap.get(sourcePath) || null;

  addCheck("duration", duration > 0, duration > 0 ? "Durée de timeline positive." : "La timeline n’a pas de durée exploitable.", "> 0 s", duration);
  addCheck("dimensions", Number.isInteger(plan?.width) && Number.isInteger(plan?.height) && plan.width >= 2 && plan.height >= 2 && plan.width % 2 === 0 && plan.height % 2 === 0,
    "Dimensions de sortie paires et décodables.", "largeur/hauteur paires", `${plan?.width || 0}×${plan?.height || 0}`, { repairable: true });
  addCheck("frame-rate", fps >= 1 && fps <= 60, "Cadence comprise entre 1 et 60 fps.", "1–60 fps", plan?.fps || 0);

  const timeline = Array.isArray(plan?.timeline) ? plan.timeline : [];
  let cursor = 0;
  let timelineValid = timeline.length > 0;
  let timelineHasUnrepresentedGap = false;
  for (const [index, piece] of timeline.entries()) {
    const start = numeric(piece?.targetStart);
    const pieceDuration = numeric(piece?.targetDuration);
    const hasFiniteRange = Number.isFinite(start) && Number.isFinite(pieceDuration) && pieceDuration > 0;
    if (!hasFiniteRange) {
      timelineValid = false;
      addError(`Le bloc ${index + 1} de la timeline possède une durée ou une position invalide.`);
      continue;
    }
    const end = start + pieceDuration;
    const startOutOfBounds = start < -frameTolerance;
    const endOutOfBounds = end > duration + frameTolerance;
    if (startOutOfBounds) addError(`Le bloc ${index + 1} commence avant la timeline.`);
    else if (start < 0) addError(`Le bloc ${index + 1} commence légèrement avant zéro et doit être recalé.`, true);
    if (endOutOfBounds) addError(`Le bloc ${index + 1} dépasse la durée de la timeline.`);
    else if (end > duration) addError(`Le bloc ${index + 1} dépasse légèrement la durée et doit être tronqué.`, true);
    if (start < cursor - frameTolerance) {
      timelineValid = false;
      addError(`Chevauchement de timeline autour de ${compact(start, 3)} s.`);
    } else if (start < cursor) {
      addError(`Chevauchement inférieur à une image autour de ${compact(start, 3)} s ; recalage possible.`, true);
    } else if (start > cursor + frameTolerance) {
      timelineValid = false;
      timelineHasUnrepresentedGap = true;
      addError(`Trou non matérialisé dans la timeline entre ${compact(cursor, 3)} s et ${compact(start, 3)} s.`);
    }
    cursor = Math.max(cursor, end);
    if (piece?.kind === "video" && (!piece.sourcePath || !existsSync(piece.sourcePath))) {
      addError(`Le média du plan ${index + 1} est introuvable.`);
    }
  }
  const timelineDelta = Math.abs(cursor - duration);
  if (timelineDelta > frameTolerance) timelineValid = false;
  addCheck("timeline-coverage", timelineValid, timelineValid
    ? (timelineHasUnrepresentedGap ? "La timeline contient un trou non rendu." : "La timeline couvre la durée déclarée sans chevauchement.")
    : "La timeline contient un chevauchement ou une couverture incohérente.",
  `écart ≤ ${compact(frameTolerance, 3)} s`, compact(timelineDelta, 3), { repairable: timelineDelta <= frameTolerance && !timelineHasUnrepresentedGap });

  const sourcePaths = Array.isArray(plan?.sourcePaths) ? plan.sourcePaths : [];
  const missing = sourcePaths.filter((sourcePath) => !sourcePath || !existsSync(sourcePath));
  addCheck("source-files", missing.length === 0, missing.length ? `${missing.length} média(s) source sont absents.` : "Tous les médias sources sont accessibles.", 0, missing.length);
  if (missing.length) missing.forEach((sourcePath) => addError(`Média local manquant : ${path.basename(sourcePath || "inconnu")}.`));

  const videoSourcePaths = [...new Set((Array.isArray(plan?.videoSegments) ? plan.videoSegments : []).map((segment) => segment.sourcePath).filter(Boolean))];
  const invalidSourceGeometry = videoSourcePaths.filter((sourcePath) => {
    const metadata = metadataFor(sourcePath);
    return metadata && metadata.hasVideo && (!Number.isInteger(metadata.width) || !Number.isInteger(metadata.height) || metadata.width < 2 || metadata.height < 2);
  });
  addCheck("source-geometry", invalidSourceGeometry.length === 0, invalidSourceGeometry.length ? "La géométrie d’un média vidéo est illisible." : "La géométrie de chaque média vidéo est lisible.", "largeur/hauteur connues", invalidSourceGeometry.length ? invalidSourceGeometry.join(", ") : "ok");
  invalidSourceGeometry.forEach((sourcePath) => addError(`Géométrie vidéo illisible : ${path.basename(sourcePath)}.`));

  const rangeErrors = [];
  let sourceRangesValid = true;
  let sourceRangesRepairable = true;
  const auditSegmentRanges = (segments, kind) => {
    for (const [index, segment] of (Array.isArray(segments) ? segments : []).entries()) {
      const targetStart = numeric(segment?.targetStart);
      const targetDuration = numeric(segment?.targetDuration);
      const sourceStart = numeric(segment?.sourceStart);
      const sourceDuration = numeric(segment?.sourceDuration);
      const speed = numeric(segment?.speed);
      if (!Number.isFinite(targetStart) || !Number.isFinite(targetDuration) || targetDuration <= 0 || targetStart < -frameTolerance || targetStart + targetDuration > duration + frameTolerance) {
        sourceRangesValid = false;
        sourceRangesRepairable = false;
        addError(`${kind} ${index + 1} possède une plage de timeline hors limites.`);
      }
      if (!Number.isFinite(sourceStart) || !Number.isFinite(sourceDuration) || sourceStart < -frameTolerance || sourceDuration <= 0) {
        sourceRangesValid = false;
        sourceRangesRepairable = false;
        addError(`${kind} ${index + 1} possède une plage source invalide.`);
      }
      if (!Number.isFinite(speed) || speed <= 0) {
        addError(`${kind} ${index + 1} possède une vitesse invalide.`);
      } else if (Number.isFinite(sourceDuration) && Number.isFinite(targetDuration)) {
        const expectedTargetDuration = sourceDuration / speed;
        if (Math.abs(expectedTargetDuration - targetDuration) > frameTolerance * 2) {
          addError(`${kind} ${index + 1} a une vitesse incohérente avec ses durées source/cible.`);
        }
      }
      const metadata = metadataFor(segment?.sourcePath);
      if (!metadata) {
        if (segment?.sourcePath && existsSync(segment.sourcePath)) warnings.push(`La durée décodable de « ${path.basename(segment.sourcePath)} » n’a pas pu être contrôlée.`);
        continue;
      }
      if (!metadata.readable) addError(`Le média « ${path.basename(segment.sourcePath || "inconnu")} » ne peut pas être inspecté.`);
      if (!metadata.readable) { sourceRangesValid = false; sourceRangesRepairable = false; }
      if (kind === "Segment vidéo" && !metadata.hasVideo) { sourceRangesValid = false; sourceRangesRepairable = false; addError(`Le média vidéo « ${path.basename(segment.sourcePath)} » ne contient aucune piste vidéo décodable.`); }
      if (kind === "Segment audio" && !metadata.hasAudio) { sourceRangesValid = false; sourceRangesRepairable = false; addError(`Le média audio « ${path.basename(segment.sourcePath)} » ne contient aucune piste audio décodable.`); }
      const sourceEnd = sourceStart + sourceDuration;
      const sourceOverflow = sourceEnd - finite(metadata.duration);
      if (sourceStart < 0 && sourceStart >= -frameTolerance) { sourceRangesValid = false; addError(`${kind} ${index + 1} commence légèrement avant le média source et doit être recalé.`, true); }
      if (sourceOverflow > frameTolerance) { sourceRangesValid = false; sourceRangesRepairable = false; addError(`${kind} ${index + 1} dépasse la durée réelle du média source.`); }
      else if (sourceOverflow > 0) {
        rangeErrors.push(`${kind} ${index + 1} sera tronqué de ${compact(sourceOverflow, 3)} s pour rester dans le média source.`);
        sourceRangesValid = false;
        addError(rangeErrors.at(-1), true);
      }
    }
  };
  auditSegmentRanges(plan?.videoSegments, "Segment vidéo");
  auditSegmentRanges(plan?.audioSegments, "Segment audio");
  addCheck("source-ranges", sourceRangesValid, sourceRangesValid ? "Les plages source restent dans les médias décodés." : "Une ou plusieurs plages source sont invalides ou dépassent légèrement les médias.", "bornes source respectées", sourceRangesValid ? 0 : rangeErrors.length || "à corriger", { repairable: !sourceRangesValid && sourceRangesRepairable });

  const textSegments = Array.isArray(plan?.textSegments) ? plan.textSegments : [];
  const invalidTextRanges = textSegments.filter((segment) => {
    const start = numeric(segment?.targetStart);
    const end = start + numeric(segment?.targetDuration);
    return !Number.isFinite(start) || !Number.isFinite(end) || end <= start || start < -frameTolerance || end > duration + frameTolerance;
  });
  addCheck("text-ranges", invalidTextRanges.length === 0, invalidTextRanges.length ? `${invalidTextRanges.length} texte(s) sortent de la timeline.` : "Les textes restent dans la durée exportée.", 0, invalidTextRanges.length);
  if (invalidTextRanges.length) invalidTextRanges.forEach((segment) => addError(`Le texte « ${String(segment?.value || "sans contenu").slice(0, 40)} » est hors timeline.`));

  const blockers = Array.isArray(plan?.blockers) ? [...new Set(plan.blockers.filter(Boolean))] : [];
  addCheck("unsupported-features", blockers.length === 0, blockers.length ? "Des fonctions CapCut propriétaires empêchent une reconstruction fidèle." : "Aucune fonction propriétaire bloquante détectée.", 0, blockers.length);
  blockers.forEach((blocker) => addError(blocker));
  warnings.push(...(Array.isArray(plan?.warnings) ? plan.warnings : []));
  return {
    status: errors.length || checks.some((check) => check.status === "failed") ? "failed" : "passed",
    checkedAt: new Date().toISOString(),
    checks,
    errors: [...new Set(errors)],
    warnings: [...new Set(warnings)],
    autoRepairable: errors.length > 0 && fatalErrors.length === 0 && checks.filter((check) => check.status === "failed").every((check) => check.repairable),
    correctionsAvailable: [...new Set([...rangeErrors, ...errors.filter((message) => /recal|tronqué|refermé/i.test(message))])],
  };
}

/**
 * Repairs only numerical corruption that cannot represent a deliberate edit:
 * sub-frame negative starts, sub-frame overflows and rounding gaps/overlaps.
 * Missing media, unsupported CapCut features and real overlaps are never
 * repaired automatically because doing so would silently change the edit.
 */
export function repairCapcutExportPlan(plan, sourceMetadata = new Map()) {
  const repaired = JSON.parse(JSON.stringify(plan || {}));
  const corrections = [];
  const unresolved = [];
  const fps = Math.max(1, finite(repaired.fps, 30));
  const tolerance = 1 / fps + 0.01;
  const sourceMap = sourceMetadata instanceof Map ? sourceMetadata : new Map();
  const number = (value) => Number(value);

  if (Number.isInteger(repaired.width) && repaired.width > 1 && repaired.width % 2 !== 0) {
    repaired.width -= 1;
    corrections.push("Largeur de sortie arrondie à un nombre pair.");
  }
  if (Number.isInteger(repaired.height) && repaired.height > 1 && repaired.height % 2 !== 0) {
    repaired.height -= 1;
    corrections.push("Hauteur de sortie arrondie à un nombre pair.");
  }

  const repairSegment = (segment, label) => {
    const next = { ...segment };
    const targetStart = number(next.targetStart);
    const targetDuration = number(next.targetDuration);
    if (Number.isFinite(targetStart) && targetStart < 0 && targetStart >= -tolerance) {
      next.targetStart = 0;
      corrections.push(`${label} recalé à 0 s.`);
    }
    if (Number.isFinite(next.targetStart) && Number.isFinite(targetDuration) && next.targetStart + targetDuration > repaired.duration) {
      const overflow = next.targetStart + targetDuration - repaired.duration;
      if (overflow <= tolerance) {
        next.targetDuration = Math.max(0, repaired.duration - next.targetStart);
        corrections.push(`${label} tronqué de ${compact(overflow, 3)} s à la fin de la timeline.`);
      } else {
        unresolved.push(`${label} dépasse la durée de la timeline de ${compact(overflow, 3)} s.`);
      }
    }
    const sourceStart = number(next.sourceStart);
    const sourceDuration = number(next.sourceDuration);
    if (Number.isFinite(sourceStart) && sourceStart < 0 && sourceStart >= -tolerance) {
      next.sourceStart = 0;
      corrections.push(`${label} recalé au début du média source.`);
    }
    const metadata = sourceMap.get(next.sourcePath);
    if (metadata && Number.isFinite(next.sourceStart) && Number.isFinite(sourceDuration) && next.sourceStart + sourceDuration > metadata.duration) {
      const overflow = next.sourceStart + sourceDuration - metadata.duration;
      if (overflow <= tolerance) {
        next.sourceDuration = Math.max(0, metadata.duration - next.sourceStart);
        corrections.push(`${label} borné à la durée décodable du média source.`);
        if (next.targetDuration > 0 && next.sourceDuration > 0) next.speed = next.sourceDuration / next.targetDuration;
      } else {
        unresolved.push(`${label} dépasse la durée du média source de ${compact(overflow, 3)} s.`);
      }
    }
    return next;
  };

  repaired.videoSegments = (Array.isArray(repaired.videoSegments) ? repaired.videoSegments : [])
    .map((segment, index) => repairSegment(segment, `Segment vidéo ${index + 1}`))
    .sort((left, right) => finite(left.targetStart) - finite(right.targetStart) || finite(left.trackIndex) - finite(right.trackIndex));
  repaired.audioSegments = (Array.isArray(repaired.audioSegments) ? repaired.audioSegments : [])
    .map((segment, index) => repairSegment(segment, `Segment audio ${index + 1}`));

  const timeline = [];
  let cursor = 0;
  for (const segment of repaired.videoSegments) {
    const originalStart = finite(segment.targetStart);
    const originalEnd = originalStart + finite(segment.targetDuration);
    if (originalStart < cursor) {
      const overlap = cursor - originalStart;
      if (overlap <= tolerance) {
        segment.targetStart = cursor;
        segment.targetDuration = Math.max(0, originalEnd - cursor);
        corrections.push(`Chevauchement inférieur à une image recalé autour de ${compact(cursor, 3)} s.`);
      } else {
        unresolved.push(`Chevauchement vidéo de ${compact(overlap, 3)} s autour de ${compact(originalStart, 3)} s.`);
      }
    } else if (originalStart > cursor) {
      const gap = originalStart - cursor;
      if (gap <= tolerance) {
        segment.targetStart = cursor;
        corrections.push(`Trou inférieur à une image refermé autour de ${compact(originalStart, 3)} s.`);
      } else {
        timeline.push({ kind: "gap", targetStart: cursor, targetDuration: gap });
      }
    }
    if (segment.targetDuration > 0) {
      timeline.push({ kind: "video", ...segment });
      cursor = Math.max(cursor, finite(segment.targetStart) + finite(segment.targetDuration));
    }
  }
  if (cursor < repaired.duration) timeline.push({ kind: "gap", targetStart: cursor, targetDuration: repaired.duration - cursor });
  if (cursor > repaired.duration + tolerance) unresolved.push(`La timeline réparée dépasse encore la durée de ${compact(cursor - repaired.duration, 3)} s.`);
  repaired.timeline = timeline;
  return { plan: repaired, corrections: [...new Set(corrections)], unresolved: [...new Set(unresolved)] };
}

/**
 * Senior audit of the actual MP4. It checks container readability, geometry,
 * duration, first-frame decoding and audio presence before exposing a link.
 */
export async function auditCapcutExportOutput(ffmpeg, plan, outputPath) {
  const checks = [];
  const errors = [];
  let sizeBytes = 0;
  try { sizeBytes = (await stat(outputPath)).size; } catch { /* reported below */ }
  checks.push(auditCheck("file-size", sizeBytes > 0 && sizeBytes <= MAX_OUTPUT_BYTES, sizeBytes > 0 ? "Le fichier produit est non vide." : "Le fichier produit est absent ou vide.", `1–${MAX_OUTPUT_BYTES} octets`, sizeBytes));
  const info = inspectMedia(ffmpeg, outputPath);
  const containerOk = /^(mov|mp4|m4a|3gp|3g2|mj2)/i.test(info.format);
  checks.push(auditCheck("container", containerOk, containerOk ? "Le conteneur MP4 est lisible." : "Le conteneur produit n’est pas identifié comme MP4 lisible.", "mov/mp4", info.format || "inconnu"));
  if (!containerOk) errors.push(`Conteneur de sortie inattendu : ${info.format || "inconnu"}.`);
  const geometryOk = info.hasVideo && info.width === plan.width && info.height === plan.height;
  checks.push(auditCheck("video-geometry", geometryOk, geometryOk ? "La résolution produite correspond à la demande." : "La résolution produite ne correspond pas à la demande.", `${plan.width}×${plan.height}`, `${info.width || 0}×${info.height || 0}`));
  if (!geometryOk) errors.push(`Résolution produite inattendue : ${info.width || 0}×${info.height || 0}, attendu ${plan.width}×${plan.height}.`);
  const durationTolerance = Math.max(0.12, 3 / Math.max(1, finite(plan.fps, 30)));
  const durationOk = info.duration > 0 && Math.abs(info.duration - plan.duration) <= durationTolerance;
  checks.push(auditCheck("duration", durationOk, durationOk ? "La durée produite correspond à la timeline." : "La durée produite ne correspond pas à la timeline.", `±${compact(durationTolerance, 3)} s de ${compact(plan.duration, 3)} s`, compact(info.duration, 3)));
  if (!durationOk) errors.push(`Durée produite inattendue : ${compact(info.duration, 3)} s, attendu ${compact(plan.duration, 3)} s.`);
  const fpsOk = info.fps > 0 && Math.abs(info.fps - finite(plan.fps, 30)) <= 0.5;
  checks.push(auditCheck("frame-rate", fpsOk, fpsOk ? "La cadence produite correspond à la timeline." : "La cadence produite est absente ou différente de la timeline.", `${finite(plan.fps, 30)} fps`, info.fps || 0));
  if (!fpsOk) errors.push(`Cadence produite inattendue : ${info.fps || 0} fps, attendu ${finite(plan.fps, 30)} fps.`);
  const audioExpected = plan.audioSegments?.length > 0;
  const audioOk = !audioExpected || info.hasAudio;
  checks.push(auditCheck("audio-stream", audioOk, audioOk ? "La piste audio attendue est présente." : "La piste audio attendue est absente.", audioExpected ? "présente" : "facultative", info.hasAudio ? "présente" : "absente"));
  if (!audioOk) errors.push("La piste audio attendue est absente du fichier produit.");
  const decodedVideo = await runLocalCommand(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", outputPath, "-map", "0:v:0", "-frames:v", "1", "-f", "null", "-"], { timeoutMs: 60_000, maxStderrBytes: 6000 });
  const firstFrameOk = decodedVideo.code === 0;
  checks.push(auditCheck("first-frame", firstFrameOk, firstFrameOk ? "La première image se décode correctement." : "La première image est illisible.", "code 0", decodedVideo.code));
  if (!firstFrameOk) errors.push(`Première image illisible : ${decodedVideo.stderr.trim()}`);
  const fullDecodeTimeout = Math.min(10 * 60 * 1000, Math.max(60_000, Math.round(finite(plan.duration) * 8_000)));
  const decodedAll = await runLocalCommand(ffmpeg, ["-hide_banner", "-loglevel", "error", "-i", outputPath, "-map", "0:v:0", "-map", "0:a:0?", "-f", "null", "-"], { timeoutMs: fullDecodeTimeout, maxStderrBytes: 12_000 });
  const fullDecodeOk = decodedAll.code === 0;
  checks.push(auditCheck("full-decode", fullDecodeOk, fullDecodeOk ? "La vidéo et ses pistes sont décodables jusqu’à la fin." : "Le décodage complet du fichier échoue.", "code 0", decodedAll.code));
  if (!fullDecodeOk) errors.push(`Décodage complet impossible : ${decodedAll.stderr.trim()}`);
  return {
    status: errors.length || checks.some((check) => check.status === "failed") ? "failed" : "passed",
    checkedAt: new Date().toISOString(),
    checks,
    errors: [...new Set(errors)],
    warnings: [],
    media: { ...info, sizeBytes },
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

/**
 * A text-track segment can point either directly at materials.texts or at a
 * materials.text_templates entry.  In the latter form CapCut stores the
 * editable text material inside text_info_resources, so looking it up only by
 * segment.material_id falsely reports the template text as empty.
 */
function resolveTextMaterial(textMaterials, textTemplates, materialId) {
  const direct = textMaterials.get(materialId);
  if (direct) return { material: direct, template: null, templateResource: null };

  const template = textTemplates.get(materialId);
  if (!template) return { material: null, template: null, templateResource: null };

  const templateResource = (Array.isArray(template.text_info_resources) ? template.text_info_resources : [])
    .find((resource) => textMaterials.has(String(resource?.text_material_id || "").trim())) || null;
  const textMaterialId = String(templateResource?.text_material_id || "").trim();
  return {
    material: textMaterialId ? textMaterials.get(textMaterialId) || null : null,
    template,
    templateResource,
  };
}

function templateClip(segment, templateResource) {
  // For template-backed text, attach_info.clip contains the transform applied
  // by the template.  Keep the segment clip as a fallback for older drafts.
  return templateResource?.attach_info?.clip || segment?.clip || {};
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
  assertExactExportMode(options.mode);
  const resolution = Object.hasOwn(RESOLUTIONS, options.resolution) ? options.resolution : "1080p";
  const quality = Object.hasOwn(QUALITY_PRESETS, options.quality) ? options.quality : "standard";
  const mode = EXPORT_MODES.strict;
  const dimensions = outputDimensions(data, resolution);
  const fps = Math.min(60, Math.max(1, Math.round(finite(data?.fps, project?.fps || 30))));
  const totalDuration = Math.max(0, seconds(data?.duration) || finite(project?.duration));
  const materials = data?.materials || {};
  const videoMaterials = mapById(materials.videos);
  const audioMaterials = mapById(materials.audios);
  const textMaterials = mapById(materials.texts);
  const textTemplates = mapById(materials.text_templates);
  const references = materialReferenceGroups(materials);
  const blockers = [];
  const unsupportedFeatures = [];
  const warnings = [];
  const addUnsupported = (message) => {
    unsupportedFeatures.push(message);
    blockers.push(message);
  };

  if (finite(data?.version) !== SUPPORTED_SCHEMA) blockers.push(`Schéma CapCut ${data?.version || "inconnu"} non pris en charge (attendu ${SUPPORTED_SCHEMA}).`);
  if (!Array.isArray(data?.tracks)) blockers.push("La timeline CapCut ne contient aucune liste de pistes lisible.");
  for (const [group, label] of Object.entries(BLOCKING_MATERIAL_GROUPS)) {
    const count = Array.isArray(materials?.[group]) ? materials[group].length : 0;
    if (count) addUnsupported(`${count} élément(s) « ${label} » ne peuvent pas être reproduits sans le moteur CapCut.`);
  }
  const animationCount = activeAnimationCount(materials);
  if (animationCount) addUnsupported(`${animationCount} animation(s) CapCut active(s) ne peuvent pas être reproduites fidèlement.`);

  const videoSegments = [];
  const audioSegments = [];
  const textSegments = [];
  const captionMaterialIds = new Set();
  const nativeRecognitionCaptionMaterialIds = new Set();
  const nonPortableElements = [];
  const unknownElements = [];
  const tracks = Array.isArray(data?.tracks) ? data.tracks : [];
  for (const [trackIndex, track] of tracks.entries()) {
    const type = String(track?.type || "");
    for (const [segmentIndex, segment] of (Array.isArray(track?.segments) ? track.segments : []).entries()) {
      const targetStart = seconds(segment?.target_timerange?.start);
      const targetDuration = seconds(segment?.target_timerange?.duration);
      if (targetDuration <= 0 || segment?.visible === false) continue;
      const common = { trackIndex, segmentIndex, targetStart, targetDuration };
      const referenceBlocks = unsupportedReferences(segment, references);
      if (referenceBlocks.length) addUnsupported(`Segment ${trackIndex + 1}.${segmentIndex + 1} : ${[...new Set(referenceBlocks)].join(", ")}.`);
      if (Array.isArray(segment?.keyframe_refs) && segment.keyframe_refs.length) addUnsupported(`Segment ${trackIndex + 1}.${segmentIndex + 1} : les images clés CapCut ne sont pas encore prises en charge.`);
      if (Array.isArray(segment?.common_keyframes) && segment.common_keyframes.length) addUnsupported(`Segment ${trackIndex + 1}.${segmentIndex + 1} : les images clés communes ne sont pas encore prises en charge.`);
      if (segment?.reverse === true) addUnsupported(`Segment ${trackIndex + 1}.${segmentIndex + 1} : la lecture inversée n’est pas encore prise en charge.`);
      if (Math.abs(finite(segment?.clip?.rotation)) > 0.001) addUnsupported(`Segment ${trackIndex + 1}.${segmentIndex + 1} : la rotation libre n’est pas encore prise en charge.`);

      if (type === "video") {
        const material = videoMaterials.get(String(segment?.material_id || ""));
        const sourcePath = String(material?.path || material?.media_path || "");
        if (!material || !sourcePath) {
          blockers.push(`Segment vidéo ${trackIndex + 1}.${segmentIndex + 1} : média source introuvable dans le brouillon.`);
          unknownElements.push({
            kind: "material-reference",
            group: "videos",
            trackIndex,
            segmentIndex,
            materialId: String(segment?.material_id || ""),
            status: "unknown",
          });
        }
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
        if (!material || !sourcePath) {
          blockers.push(`Segment audio ${trackIndex + 1}.${segmentIndex + 1} : média source introuvable dans le brouillon.`);
          unknownElements.push({
            kind: "material-reference",
            group: "audios",
            trackIndex,
            segmentIndex,
            materialId: String(segment?.material_id || ""),
            status: "unknown",
          });
        }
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
        const materialId = String(segment?.material_id || "");
        const resolved = resolveTextMaterial(textMaterials, textTemplates, materialId);
        const textMaterial = resolved.material;
        const textTemplate = resolved.template;
        const value = textValue(textMaterial);
        const template = textMaterial?.caption_template_info || {};
        const clip = templateClip(segment, resolved.templateResource);
        const proprietaryText = Boolean(textTemplate || template.resource_id || template.third_resource_id || template.effect_id || template.path);
        if (!textMaterial) {
          unknownElements.push({
            kind: "material-reference",
            group: "texts",
            trackIndex,
            segmentIndex,
            materialId,
            status: "unknown",
          });
        }
        if (proprietaryText) {
          addUnsupported(`Texte ${trackIndex + 1}.${segmentIndex + 1} : un modèle CapCut propriétaire est actif.`);
        }
        const templateReferenceBlocks = unsupportedReferences(
          { extra_material_refs: resolved.templateResource?.extra_material_refs },
          references,
        );
        if (templateReferenceBlocks.length) {
          addUnsupported(`Segment ${trackIndex + 1}.${segmentIndex + 1} : ${[...new Set(templateReferenceBlocks)].join(", ")}.`);
        }
        if (!value) warnings.push(`Le texte ${trackIndex + 1}.${segmentIndex + 1} est vide et sera ignoré.`);
        // A subtitle with real content is a caption candidate even when a
        // copied CapCut draft no longer contains recognize_task_id.
        const automaticCaption = String(textMaterial?.type || "").toLowerCase() === "subtitle"
          && Boolean(value);
        if (automaticCaption) {
          const captionId = String(textMaterial?.id || materialId).trim();
          if (captionId) captionMaterialIds.add(captionId);
          if (String(textMaterial?.recognize_task_id || "").trim()) nativeRecognitionCaptionMaterialIds.add(captionId);
        }
        if (value) textSegments.push({
          ...common,
          templateId: String(textTemplate?.id || ""),
          textMaterialId: String(textMaterial?.id || ""),
          value,
          automaticCaption,
          proprietary: proprietaryText,
          fontSize: Math.max(26, Math.min(120, finite(textMaterial?.text_size || textMaterial?.font_size, 32) * finite(clip?.scale?.x, 1) * 1.5 * dimensions.width / 1080)),
          sourceFontSize: Math.max(1, finite(textMaterial?.text_size || textMaterial?.font_size, 32) * finite(clip?.scale?.x, 1) * 1.5 * dimensions.sourceWidth / 1080),
          color: String(textMaterial?.text_color || "#ffffff").slice(0, 7),
          textAlpha: Math.min(1, Math.max(0, finite(textMaterial?.text_alpha, 1))),
          backgroundColor: String(textMaterial?.background_color || "#000000"),
          backgroundAlpha: Math.min(1, Math.max(0, finite(textMaterial?.background_alpha, 0))),
          borderColor: String(textMaterial?.border_color || "#000000"),
          borderWidth: Math.max(0, finite(textMaterial?.border_width, 0) * 70 * dimensions.width / 1080),
          x: dimensions.width / 2 + finite(clip?.transform?.x) * dimensions.width / 2,
          y: dimensions.height / 2 - finite(clip?.transform?.y) * dimensions.height / 2,
          sourceX: dimensions.sourceWidth / 2 + finite(clip?.transform?.x) * dimensions.sourceWidth / 2,
          sourceY: dimensions.sourceHeight / 2 - finite(clip?.transform?.y) * dimensions.sourceHeight / 2,
        });
      } else if (!new Set(["effect"]).has(type)) {
        warnings.push(`La piste « ${type || "inconnue"} » n’a pas de rendu utile dans cet export.`);
      }
    }
  }

  const automaticCaptionCount = captionMaterialIds.size;
  if (nativeRecognitionCaptionMaterialIds.size) {
    addUnsupported(`${nativeRecognitionCaptionMaterialIds.size} légende(s) automatique(s) issues de la reconnaissance CapCut nécessitent la vérification de l’autorisation d’export native.`);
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
  if (finite(data?.version) !== SUPPORTED_SCHEMA) {
    unknownElements.push({ kind: "schema", version: finite(data?.version), expected: SUPPORTED_SCHEMA, status: "unknown" });
  }
  const knownMaterialGroups = new Set([
    "videos", "audios", "texts", "effects", "video_effects", "text_templates",
    "material_animations", "speeds", "canvases", "beats", "placeholder_infos",
    "sound_channel_mappings", "material_colors", "vocal_separations",
  ]);
  for (const [group, entries] of Object.entries(materials)) {
    if (!Array.isArray(entries) || knownMaterialGroups.has(group)) continue;
    if (entries.length) unknownElements.push({ kind: "material-group", group, count: entries.length, status: "unknown" });
  }
  for (const [group, entries] of Object.entries(materials)) {
    if (!Array.isArray(entries) || !BLOCKING_MATERIAL_GROUPS[group]) continue;
    for (const [index, entry] of entries.entries()) {
      nonPortableElements.push({
        kind: group === "text_templates" ? "text-template" : group === "video_effects" ? "video-effect" : String(entry?.type || "effect"),
        group,
        id: String(entry?.id || `${group}-${index + 1}`),
        name: String(entry?.name || entry?.category_name || "Élément CapCut"),
        status: "left-intact",
        reason: "Dépend d’un paquet ou du moteur CapCut ; aucune conversion automatique n’est appliquée.",
      });
    }
  }
  for (const [index, entry] of (Array.isArray(materials.material_animations) ? materials.material_animations : []).entries()) {
    const animations = Array.isArray(entry?.animations) ? entry.animations : [];
    if (!animations.length) continue;
    nonPortableElements.push({
      kind: "animation",
      group: "material_animations",
      id: String(entry?.id || `material-animations-${index + 1}`),
      name: String(animations[0]?.name || animations[0]?.type || "Animation CapCut"),
      status: "left-intact",
      reason: "Animation dépendante du moteur CapCut ; aucune réécriture de comportement n’est tentée.",
    });
  }
  for (const segment of textSegments) {
    if (!segment.proprietary || segment.templateId) continue;
    nonPortableElements.push({
      kind: "text-style",
      group: "texts",
      id: String(segment.textMaterialId || `text-${segment.trackIndex + 1}-${segment.segmentIndex + 1}`),
      name: `Texte ${segment.trackIndex + 1}.${segment.segmentIndex + 1}`,
      status: "left-intact",
      reason: "Le style de ce texte dépend d’une ressource CapCut non documentée ; le texte reste disponible sans conversion spéculative.",
    });
  }
  const portableTrackTypes = new Set(["video", "audio", "text"]);
  const knownNonPortableTrackTypes = new Set(["effect", "filter"]);
  for (const [trackIndex, track] of tracks.entries()) {
    const type = String(track?.type || "");
    if (portableTrackTypes.has(type)) continue;
    if (knownNonPortableTrackTypes.has(type)) {
      nonPortableElements.push({
        kind: "track",
        group: type,
        id: `track-${trackIndex + 1}`,
        name: `Piste ${trackIndex + 1} (${type})`,
        status: "left-intact",
        reason: "Cette piste dépend du moteur CapCut et n’est pas réécrite dans le manifeste.",
      });
      continue;
    }
    unknownElements.push({ kind: "track", trackIndex, type: type || "unknown", status: "unknown" });
  }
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
    canvasWidth: dimensions.sourceWidth,
    canvasHeight: dimensions.sourceHeight,
    fps,
    duration: Math.max(totalDuration, cursor),
    videoSegments,
    audioSegments,
    textSegments,
    automaticCaptionCount,
    timeline,
    sourcePaths,
    missingSources,
    mode,
    unsupportedFeatures: [...new Set(unsupportedFeatures)],
    blockers: unsupported,
    warnings: [...new Set(warnings)],
    nonPortableElements,
    unknownElements,
  };
}

function reuseSource(sourcePath, sourceMetadata) {
  const metadata = sourceMetadata instanceof Map ? sourceMetadata.get(sourcePath) || {} : {};
  return {
    name: path.basename(sourcePath || "média-inconnu"),
    path: String(sourcePath || ""),
    available: existsSync(sourcePath),
    readable: metadata.readable === true,
    hasVideo: metadata.hasVideo === true,
    hasAudio: metadata.hasAudio === true,
    duration: compact(metadata.duration, 3),
    width: metadata.width || 0,
    height: metadata.height || 0,
    fps: compact(metadata.fps, 3),
  };
}

function reusableSource(sourcePath, sourceMetadata, kind) {
  if (!(sourceMetadata instanceof Map) || sourceMetadata.size === 0) return true;
  const metadata = sourceMetadata.get(sourcePath);
  if (!metadata || metadata.readable !== true) return false;
  return kind === "video" ? metadata.hasVideo === true : kind === "audio" ? metadata.hasAudio === true : true;
}

function reuseStatus(plan) {
  const hasPortableTimeline = Boolean(plan?.textSegments?.length || plan?.videoSegments?.length || plan?.audioSegments?.length);
  if (plan.unknownElements?.length) return hasPortableTimeline ? "partial" : "unknown";
  if (plan.nonPortableElements?.length || plan.missingSources?.length || plan.blockers?.length) {
    return hasPortableTimeline ? "partial" : "invalid";
  }
  return "ready";
}

/**
 * Build a read-only, metadata-only handoff for the elements that can be
 * reused without copying or rewriting a CapCut draft. Proprietary packages
 * are described for the UI but never exported as raw resources.
 */
export function buildCapcutReuseManifest(plan, sourceMetadata = new Map(), fingerprint = "") {
  const videoSegments = Array.isArray(plan?.videoSegments) ? plan.videoSegments : [];
  const audioSegments = Array.isArray(plan?.audioSegments) ? plan.audioSegments : [];
  const textSegments = Array.isArray(plan?.textSegments) ? plan.textSegments : [];
  const reusableVideoSegments = videoSegments.filter((segment) => reusableSource(segment.sourcePath, sourceMetadata, "video"));
  const reusableAudioSegments = audioSegments.filter((segment) => reusableSource(segment.sourcePath, sourceMetadata, "audio"));
  const portableTextSegments = textSegments.filter((segment) => !segment.templateId && segment.proprietary !== true);
  const portable = [
    ...reusableVideoSegments.map((segment) => ({
      kind: "video-segment",
      trackIndex: segment.trackIndex,
      segmentIndex: segment.segmentIndex,
      targetStart: compact(segment.targetStart, 6),
      targetDuration: compact(segment.targetDuration, 6),
      source: reuseSource(segment.sourcePath, sourceMetadata),
      sourceStart: compact(segment.sourceStart, 6),
      sourceDuration: compact(segment.sourceDuration, 6),
      speed: compact(segment.speed, 6),
      volume: compact(segment.volume, 6),
      transform: { x: compact(segment.transformX, 6), y: compact(segment.transformY, 6), scaleX: compact(segment.scaleX, 6), scaleY: compact(segment.scaleY, 6), alpha: compact(segment.alpha, 6), flipHorizontal: segment.flipHorizontal, flipVertical: segment.flipVertical },
    })),
    ...reusableAudioSegments.map((segment) => ({
      kind: "audio-segment",
      trackIndex: segment.trackIndex,
      segmentIndex: segment.segmentIndex,
      targetStart: compact(segment.targetStart, 6),
      targetDuration: compact(segment.targetDuration, 6),
      source: reuseSource(segment.sourcePath, sourceMetadata),
      sourceStart: compact(segment.sourceStart, 6),
      sourceDuration: compact(segment.sourceDuration, 6),
      speed: compact(segment.speed, 6),
      volume: compact(segment.volume, 6),
    })),
    ...portableTextSegments.map((segment) => ({
      kind: segment.automaticCaption ? "automatic-caption" : "text",
      trackIndex: segment.trackIndex,
      segmentIndex: segment.segmentIndex,
      targetStart: compact(segment.targetStart, 6),
      targetDuration: compact(segment.targetDuration, 6),
      value: segment.value,
      style: {
        fontSize: compact(segment.sourceFontSize || segment.fontSize, 3),
        color: segment.color,
        textAlpha: compact(segment.textAlpha, 6),
        backgroundColor: segment.backgroundColor,
        backgroundAlpha: compact(segment.backgroundAlpha, 6),
        borderColor: segment.borderColor,
        borderWidth: compact(segment.borderWidth, 3),
        x: compact(Number.isFinite(segment.sourceX) ? segment.sourceX : segment.x, 3),
        y: compact(Number.isFinite(segment.sourceY) ? segment.sourceY : segment.y, 3),
      },
      automaticCaption: segment.automaticCaption === true,
      templateId: segment.templateId || null,
    })),
  ];
  const nonPortable = Array.isArray(plan.nonPortableElements) ? plan.nonPortableElements : [];
  const unknown = Array.isArray(plan.unknownElements) ? plan.unknownElements : [];
  return {
    manifestVersion: 1,
    generatedAt: new Date().toISOString(),
    status: reuseStatus(plan),
    sourceFingerprint: fingerprint,
    project: {
      draftId: String(plan?.project?.draftId || ""),
      name: String(plan?.project?.name || "Projet CapCut"),
      appVersion: String(plan?.project?.appVersion || ""),
      schemaVersion: finite(plan?.project?.schemaVersion),
      duration: compact(plan?.duration, 6),
      fps: finite(plan?.fps, 30),
      width: finite(plan?.canvasWidth || plan?.width),
      height: finite(plan?.canvasHeight || plan?.height),
    },
    counts: {
      portable: portable.length,
      videoSegments: videoSegments.length,
      audioSegments: audioSegments.length,
      textSegments: textSegments.length,
      automaticCaptions: finite(plan?.automaticCaptionCount),
      nonPortable: nonPortable.length,
      unknown: unknown.length,
      sourceFiles: Array.isArray(plan?.sourcePaths) ? plan.sourcePaths.length : 0,
    },
    portable,
    nonPortable,
    unknown,
    blockers: [...new Set(Array.isArray(plan?.blockers) ? plan.blockers : [])],
    warnings: [...new Set(Array.isArray(plan?.warnings) ? plan.warnings : [])],
    policy: "metadata-only; original CapCut draft and local media are never modified or copied",
  };
}

export async function preflightCapcutReuse(draftId, options = {}) {
  const loaded = await loadPlan(draftId, options);
  return buildCapcutReuseManifest(loaded.plan, loaded.sourceMetadata, loaded.fingerprint);
}

export async function getCapcutReuseManifest(draftId, options = {}) {
  const manifest = await preflightCapcutReuse(draftId, options);
  return { draftId: manifest.project.draftId, name: manifest.project.name, manifest, json: `${JSON.stringify(manifest, null, 2)}\n` };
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

function publicPreflight(plan, fingerprint, sourceMetadata, audit = auditCapcutExportPlan(plan, sourceMetadata), corrections = [], initialAudit = audit) {
  const sources = plan.sourcePaths.map((sourcePath) => ({
    name: path.basename(sourcePath),
    kind: plan.audioSegments.some((segment) => segment.sourcePath === sourcePath) && !plan.videoSegments.some((segment) => segment.sourcePath === sourcePath) ? "audio" : "video",
    available: existsSync(sourcePath),
    readable: sourceMetadata.get(sourcePath)?.readable === true,
    hasVideo: sourceMetadata.get(sourcePath)?.hasVideo === true,
    hasAudio: sourceMetadata.get(sourcePath)?.hasAudio === true,
    duration: compact(sourceMetadata.get(sourcePath)?.duration, 3),
    width: sourceMetadata.get(sourcePath)?.width || 0,
    height: sourceMetadata.get(sourcePath)?.height || 0,
    fps: compact(sourceMetadata.get(sourcePath)?.fps, 3),
  }));
  return {
    draftId: plan.project.draftId,
    name: plan.project.name,
    appVersion: plan.project.appVersion,
    schemaVersion: plan.project.schemaVersion,
    fingerprint,
    mode: plan.mode,
    fidelity: "exact-engine-required",
    ready: false,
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
      automaticCaptions: plan.automaticCaptionCount || 0,
      sourceFiles: sources.length,
    },
    unsupportedFeatures: plan.unsupportedFeatures || [],
    supportedFeatures: [
      "Découpes et ordre des plans",
      "Vitesses fixes",
      "Recadrage, échelle, position et miroir",
      "Volumes des plans et pistes audio",
      "Sous-titres simples avec fond et bordure",
    ],
    sources,
    blockers: [...new Set([...plan.blockers, EXACT_ENGINE_UNAVAILABLE])],
    warnings: [
      ...plan.warnings,
      ...(corrections.length ? [`Correction technique automatique disponible : ${corrections.join(" ")}`] : []),
      ...(initialAudit.status !== audit.status ? ["Le plan a été normalisé avant le rendu sans modifier le brouillon CapCut source."] : []),
      EXACT_ENGINE_UNAVAILABLE,
      "Les filigranes ou textes déjà intégrés aux pixels des médias sources restent inchangés.",
    ],
    audit,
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
    .update(JSON.stringify({ resolution: plan.resolution, quality: plan.quality, mode: plan.mode }))
    .digest("hex");
  return { ffmpeg, plan, sourceMetadata, fingerprint };
}

function prepareLoadedPlan(loaded) {
  const initialAudit = auditCapcutExportPlan(loaded.plan, loaded.sourceMetadata);
  if (initialAudit.status === "passed") return { ...loaded, planAudit: initialAudit, initialAudit, corrections: [] };
  if (initialAudit.autoRepairable !== true) return { ...loaded, planAudit: initialAudit, initialAudit, corrections: [], repairFailure: initialAudit.errors };
  const repaired = repairCapcutExportPlan(loaded.plan, loaded.sourceMetadata);
  if (repaired.unresolved.length) {
    const repairFailure = [...initialAudit.errors, ...repaired.unresolved];
    return { ...loaded, planAudit: initialAudit, initialAudit, corrections: repaired.corrections, repairFailure };
  }
  const repairedLoaded = { ...loaded, plan: repaired.plan };
  const repairedAudit = auditCapcutExportPlan(repairedLoaded.plan, repairedLoaded.sourceMetadata);
  if (repairedAudit.status !== "passed") {
    return { ...repairedLoaded, planAudit: repairedAudit, initialAudit, corrections: repaired.corrections, repairFailure: repairedAudit.errors };
  }
  return { ...repairedLoaded, planAudit: repairedAudit, initialAudit, corrections: repaired.corrections };
}

export async function preflightCapcutExport(draftId, options = {}) {
  assertExactExportMode(options.mode);
  const loaded = await loadPlan(draftId, options);
  const prepared = prepareLoadedPlan(loaded);
  return publicPreflight(prepared.plan, prepared.fingerprint, prepared.sourceMetadata, prepared.planAudit, prepared.corrections, prepared.initialAudit);
}

function srtTime(value) {
  const totalMilliseconds = Math.max(0, Math.round(finite(value) * 1000));
  const hours = Math.floor(totalMilliseconds / 3_600_000);
  const minutes = Math.floor((totalMilliseconds % 3_600_000) / 60_000);
  const secondsValue = Math.floor((totalMilliseconds % 60_000) / 1000);
  const milliseconds = totalMilliseconds % 1000;
  return `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}:${String(secondsValue).padStart(2, "0")},${String(milliseconds).padStart(3, "0")}`;
}

/**
 * Create a standard subtitle handoff for CapCut Desktop/Web. This does not
 * alter the draft and deliberately carries only recognition-backed captions;
 * the user imports the file into a copy through CapCut's supported UI.
 */
export function buildCapcutCaptionSrt(plan, { automaticOnly = true } = {}) {
  const segments = (Array.isArray(plan?.textSegments) ? plan.textSegments : [])
    .filter((segment) => !automaticOnly || segment?.automaticCaption === true)
    .filter((segment) => String(segment?.value || "").trim())
    .map((segment) => ({
      start: Math.max(0, finite(segment?.targetStart)),
      end: Math.max(0, finite(segment?.targetStart) + finite(segment?.targetDuration)),
      value: String(segment.value).replace(/\r?\n/g, " ").trim(),
      trackIndex: finite(segment?.trackIndex),
      segmentIndex: finite(segment?.segmentIndex),
    }))
    .sort((left, right) => left.start - right.start || left.trackIndex - right.trackIndex || left.segmentIndex - right.segmentIndex);
  return `${segments.map((segment, index) => {
    const end = Math.max(segment.start + 0.001, segment.end);
    return `${index + 1}\n${srtTime(segment.start)} --> ${srtTime(end)}\n${segment.value}\n`;
  }).join("\n")}\n`;
}

export async function getCapcutCaptionHandoff(draftId, options = {}) {
  const loaded = await projectAndDraft(draftId, options);
  const plan = buildCapcutExportPlan(loaded.data, loaded.project, { mode: "strict" });
  const srt = buildCapcutCaptionSrt(plan);
  const captionCount = plan.textSegments.filter((segment) => segment.automaticCaption === true && String(segment.value || "").trim()).length;
  if (!captionCount) throw new CapcutExportError("Aucune légende automatique exploitable n’a été trouvée dans ce projet.", 404);
  return {
    draftId: plan.project.draftId,
    name: plan.project.name,
    captionCount,
    srt,
    warning: "Fichier de transfert local : importe-le dans une copie du projet CapCut Desktop/Web. Le texte et les minutages sont conservés ; le style exact des légendes automatiques doit être vérifié dans CapCut.",
  };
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

export function buildFfmpegExport(plan, sourceMetadata, assPath, outputPath, ffmpeg, renderOptions = {}) {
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
  const preferredCodec = /\blibx264\b/.test(encoders) ? "libx264" : /\bmpeg4\b/.test(encoders) ? "mpeg4" : "h264_mf";
  const codec = renderOptions.safeMode === true && /\bmpeg4\b/.test(encoders) ? "mpeg4" : preferredCodec;
  const quality = QUALITY_PRESETS[plan.quality];
  args.push(
    "-filter_complex_threads", renderOptions.safeMode === true ? "1" : "2",
    "-filter_complex", chains.join(";"),
    "-map", "[vout]", "-map", "[aout]",
    "-t", String(compact(plan.duration, 6)), "-r", String(plan.fps), "-fps_mode", "cfr",
    "-threads:v", renderOptions.safeMode === true ? "1" : "2", "-c:v", codec,
    ...(codec === "libx264"
      ? ["-preset", quality.preset, "-crf", String(quality.crf), "-maxrate", plan.resolution === "1080p" ? "14M" : "8M", "-bufsize", plan.resolution === "1080p" ? "28M" : "16M"]
      : ["-b:v", plan.resolution === "1080p" ? "10M" : "6M"]),
    "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", quality.audioBitrate, "-ar", "48000", "-ac", "2",
    ...(renderOptions.safeMode === true ? ["-max_muxing_queue_size", "4096"] : []),
    ...(renderOptions.safeMode === true ? [] : ["-movflags", "+faststart"]),
    "-progress", "pipe:1", "-nostats", outputPath,
  );
  return { args, codec, filterCount: chains.length, safeMode: renderOptions.safeMode === true };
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
    mode: job.mode,
    fidelity: "strict-compatible",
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
    attemptCount: job.attemptCount || 0,
    correctionsApplied: Array.isArray(job.correctionsApplied) ? job.correctionsApplied : [],
    audit: job.audit || null,
    downloadUrl: job.status === "completed" ? localServiceUrl("speech", `/api/capcut/export/jobs/${encodeURIComponent(job.jobId)}/file`) : "",
  };
}

async function persistJob(job) {
  try {
    await writeFile(path.join(job.directory, "job.json"), JSON.stringify(publicJob(job), null, 2), "utf8");
  } catch {
    // The in-memory status remains authoritative while the local service runs.
  }
}

async function runFfmpegAttempt(job, loaded, assPath, outputPath, renderOptions = {}) {
  const { ffmpeg, plan, sourceMetadata } = loaded;
  await rm(outputPath, { force: true });
  const command = buildFfmpegExport(plan, sourceMetadata, assPath, outputPath, ffmpeg, renderOptions);
  job.status = "running";
  job.phase = renderOptions.safeMode ? "Correction automatique · encodage de secours" : "Encodage vidéo et audio";
  if (!job.startedAt) job.startedAt = new Date().toISOString();
  job.progress = Math.min(job.progress, 0.01) || 0.01;
  await persistJob(job);
  await withResourceLease({ profile: "capcut-export", memoryMiB: 6144, cpuThreads: 3, locks: ["heavy-render"] }, () => new Promise((resolve, reject) => {
    let settled = false;
    let terminationError = null;
    let unregisterChild = () => undefined;
    let stdoutBuffer = "";
    let stderr = "";
    const child = spawn(ffmpeg, command.args, { cwd: job.directory, env: resourceLeaseEnvironment(), windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    job.child = child;
    const finish = (callback) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      job.child = null;
      callback();
    };
    const timeout = setTimeout(() => {
      terminationError = new Error("L’export CapCut local a dépassé le délai maximal autorisé.");
      terminateProcessTree(child);
    }, JOB_TIMEOUT_MS);
    if (child.pid) void registerResourceProcess(child.pid).then((release) => { unregisterChild = release; }).catch(() => undefined);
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
      void unregisterChild();
      finish(() => reject(error));
    });
    child.once("close", (code) => finish(() => {
      void unregisterChild();
      if (terminationError) reject(terminationError);
      else if (code === 0) resolve();
      else reject(new Error(`FFmpeg a interrompu l’export (${code ?? "code inconnu"}). ${stderr.trim()}`));
    }));
  }), {
    onWaiting: () => {
      job.status = "queued";
      job.phase = "En attente du budget RAM/CPU partagé";
      void persistJob(job);
    },
    onAcquired: () => {
      job.status = "running";
      job.phase = "Encodage vidéo et audio";
      void persistJob(job);
    },
  });
  return command;
}

async function runExportJob(job, loaded) {
  if (!nativeExactEngineReady()) throw new Error(EXACT_ENGINE_UNAVAILABLE);
  let currentLoaded = loaded;
  const assPath = path.join(job.directory, "captions.ass");
  const outputPath = path.join(job.directory, job.fileName);
  const attempts = [];
  const planAudit = currentLoaded.planAudit || auditCapcutExportPlan(currentLoaded.plan, currentLoaded.sourceMetadata);
  job.audit = {
    status: planAudit.status,
    plan: planAudit,
    initialPlan: currentLoaded.initialAudit || planAudit,
    output: null,
    attempts: [],
    correctionsApplied: currentLoaded.corrections || [],
    sourceFingerprint: currentLoaded.fingerprint,
  };
  if (planAudit.status === "failed") throw new Error(`Audit de la timeline échoué : ${planAudit.errors.join(" ")}`);

  for (let attemptIndex = 0; attemptIndex <= MAX_AUTO_REPAIRS; attemptIndex += 1) {
    const safeMode = attemptIndex > 0;
    const attempt = { number: attemptIndex + 1, mode: safeMode ? "compatibility-repair" : "normal", startedAt: new Date().toISOString(), error: "", outputAudit: null };
    job.attemptCount = attemptIndex + 1;
    if (safeMode) {
      job.phase = `Correction automatique · nouvelle tentative (${attemptIndex}/${MAX_AUTO_REPAIRS})`;
      job.correctionsApplied = [...new Set([...(job.correctionsApplied || []), "Relecture du brouillon et encodage FFmpeg en mode de compatibilité."])]
        ;
      try {
        const refreshed = await loadPlan(job.draftId, { resolution: job.resolution, quality: job.quality, mode: job.mode });
        if (refreshed.fingerprint !== currentLoaded.fingerprint) {
          throw new Error("La timeline CapCut a changé pendant l’export ; la reprise automatique est arrêtée pour éviter de mélanger deux versions du montage.");
        }
        currentLoaded = prepareLoadedPlan(refreshed);
        const refreshedAudit = currentLoaded.planAudit || auditCapcutExportPlan(currentLoaded.plan, currentLoaded.sourceMetadata);
        job.audit.plan = refreshedAudit;
        job.audit.sourceFingerprint = currentLoaded.fingerprint;
        if (currentLoaded.plan.blockers.length || refreshedAudit.status === "failed") {
          throw new Error(`La correction automatique a retrouvé une timeline invalide : ${[...currentLoaded.plan.blockers, ...refreshedAudit.errors].join(" ")}`);
        }
        job.correctionsApplied = [...new Set([...(job.correctionsApplied || []), ...(currentLoaded.corrections || [])])];
      } catch (error) {
        attempt.error = error instanceof Error ? error.message : "La relecture automatique a échoué.";
        attempts.push(attempt);
        job.audit.attempts = attempts;
        await persistJob(job);
        throw error;
      }
    }
    await writeFile(assPath, buildAssSubtitles(currentLoaded.plan), "utf8");
    await writeFile(path.join(job.directory, "render-plan.json"), JSON.stringify({
      draftId: currentLoaded.plan.project.draftId,
      fingerprint: currentLoaded.fingerprint,
      resolution: currentLoaded.plan.resolution,
      quality: currentLoaded.plan.quality,
      width: currentLoaded.plan.width,
      height: currentLoaded.plan.height,
      fps: currentLoaded.plan.fps,
      duration: currentLoaded.plan.duration,
      videoSegments: currentLoaded.plan.videoSegments.length,
      audioSegments: currentLoaded.plan.audioSegments.length,
      textSegments: currentLoaded.plan.textSegments.length,
      sourceFiles: currentLoaded.plan.sourcePaths.map((sourcePath) => path.basename(sourcePath)),
      renderer: "Aucun fichier produit : le moteur CapCut exact est requis",
      automaticRepair: safeMode,
      correctionsApplied: job.correctionsApplied || [],
      sourceFingerprint: currentLoaded.fingerprint,
      auditChecks: (job.audit.plan?.checks || []).map((check) => ({ name: check.name, status: check.status })),
    }, null, 2), "utf8");
    try {
      await runFfmpegAttempt(job, currentLoaded, assPath, outputPath, { safeMode });
      job.status = "verifying";
      job.phase = safeMode ? "Audit après correction automatique" : "Vérification du fichier";
      job.progress = 0.99;
      await persistJob(job);
      attempt.outputAudit = await auditCapcutExportOutput(currentLoaded.ffmpeg, currentLoaded.plan, outputPath);
      if (!attempts.includes(attempt)) attempts.push(attempt);
      job.audit = {
        status: attempt.outputAudit.status,
        plan: job.audit.plan,
        initialPlan: job.audit.initialPlan || job.audit.plan,
        output: attempt.outputAudit,
        attempts,
        correctionsApplied: job.correctionsApplied || [],
        sourceFingerprint: job.audit.sourceFingerprint || currentLoaded.fingerprint,
      };
      await persistJob(job);
      if (attempt.outputAudit.status !== "passed") throw new Error(`Audit du MP4 échoué : ${attempt.outputAudit.errors.join(" ")}`);
      const outputStats = await stat(outputPath);
      job.status = "completed";
      job.phase = safeMode ? "Export corrigé, audité et prêt à télécharger" : "Export vérifié et prêt à télécharger";
      job.progress = 1;
      job.fileSizeBytes = outputStats.size;
      job.outputPath = outputPath;
      job.completedAt = new Date().toISOString();
      await persistJob(job);
      return;
    } catch (error) {
      attempt.error = error instanceof Error ? error.message.slice(0, 2000) : "Le rendu local a échoué.";
      if (!attempts.includes(attempt)) attempts.push(attempt);
      job.audit = {
        status: "failed",
        plan: job.audit.plan,
        initialPlan: job.audit.initialPlan || job.audit.plan,
        output: attempt.outputAudit,
        attempts,
        correctionsApplied: job.correctionsApplied || [],
        sourceFingerprint: job.audit.sourceFingerprint || currentLoaded.fingerprint,
      };
      await persistJob(job);
      if (job.status === "cancelled" || attemptIndex >= MAX_AUTO_REPAIRS) throw error;
    }
  }
}

export async function startCapcutExport(draftId, options = {}) {
  assertExactExportMode(options.mode);
  if (options.rightsConfirmed !== true) {
    throw new CapcutExportError("Confirme que tu as le droit d’utiliser tous les médias avant de lancer l’export.", 422);
  }
  const resolution = Object.hasOwn(RESOLUTIONS, options.resolution) ? options.resolution : "1080p";
  const quality = Object.hasOwn(QUALITY_PRESETS, options.quality) ? options.quality : "standard";
  const mode = EXPORT_MODES.strict;
  if (activeJobId) {
    const active = jobs.get(activeJobId);
    if (active && active.draftId === draftId && active.resolution === resolution && active.quality === quality && active.mode === mode) return publicJob(active);
    throw new CapcutExportError(`Un export local est déjà en cours${active?.name ? ` pour « ${active.name} »` : ""}.`, 409);
  }
  const loaded = await loadPlan(draftId, { resolution, quality, mode });
  const prepared = prepareLoadedPlan(loaded);
  if (!nativeExactEngineReady()) throw new CapcutExportError(EXACT_ENGINE_UNAVAILABLE, 503);
  if (prepared.plan.blockers.length) {
    throw new CapcutExportError(`Export refusé : ${prepared.plan.blockers.join(" ")}`, 422);
  }
  const planAudit = prepared.planAudit || auditCapcutExportPlan(prepared.plan, prepared.sourceMetadata);
  if (planAudit.status === "failed") {
    throw new CapcutExportError(`Export refusé par l’audit de sécurité : ${(prepared.repairFailure || planAudit.errors).join(" ")}`, 422);
  }
  const jobId = `capcut-export-${randomUUID()}`;
  const directory = path.join(EXPORT_ROOT, jobId);
  await mkdir(directory, { recursive: true });
  const job = {
    jobId,
    draftId: prepared.plan.project.draftId,
    name: prepared.plan.project.name,
    status: "queued",
    phase: "Préparation du rendu local",
    progress: 0,
    resolution,
    quality,
    mode,
    width: prepared.plan.width,
    height: prepared.plan.height,
    fps: prepared.plan.fps,
    duration: prepared.plan.duration,
    fileName: `${safeName(prepared.plan.project.name)}-${resolution}.mp4`,
    fileSizeBytes: 0,
    directory,
    outputPath: "",
    createdAt: new Date().toISOString(),
    startedAt: "",
    completedAt: "",
    error: "",
    attemptCount: 0,
    correctionsApplied: prepared.corrections || [],
    audit: {
      status: "pending",
      plan: planAudit,
      initialPlan: prepared.initialAudit || planAudit,
      output: null,
      attempts: [],
      correctionsApplied: prepared.corrections || [],
      sourceFingerprint: prepared.fingerprint,
    },
    child: null,
  };
  jobs.set(jobId, job);
  activeJobId = jobId;
  await persistJob(job);
  void runExportJob(job, prepared)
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
  let job = jobs.get(requested);
  if (!job) job = hydratePersistedJob(requested);
  if (!job) throw new CapcutExportError("Cet export local est introuvable ou le service a été redémarré.", 404);
  assertExactJob(job);
  return publicJob(job);
}

export async function getLatestCapcutExportJob(draftId, options = {}) {
  const requestedDraftId = String(draftId || "").trim();
  if (!requestedDraftId) throw new CapcutExportError("Projet CapCut invalide.", 400);
  let entries;
  try {
    entries = await readdir(EXPORT_ROOT, { withFileTypes: true });
  } catch (error) {
    if (error?.code === "ENOENT") return null;
    throw error;
  }
  const candidates = [];
  for (const entry of entries) {
    if (!entry.isDirectory() || !JOB_ID_PATTERN.test(entry.name)) continue;
    let snapshot;
    try {
      snapshot = JSON.parse(await readFile(path.join(EXPORT_ROOT, entry.name, "job.json"), "utf8"));
    } catch {
      continue;
    }
    if (!snapshot || snapshot.draftId !== requestedDraftId) continue;
    if (snapshot.exactEngine !== true) continue;
    if (options.mode && snapshot.mode !== options.mode) continue;
    if (options.resolution && snapshot.resolution !== options.resolution) continue;
    if (options.quality && snapshot.quality !== options.quality) continue;
    const job = jobs.get(entry.name) || hydratePersistedJob(entry.name);
    if (job) candidates.push(job);
  }
  candidates.sort((left, right) => String(right.createdAt || "").localeCompare(String(left.createdAt || "")));
  return candidates[0] ? publicJob(candidates[0]) : null;
}

function hydratePersistedJob(jobId) {
  const directory = path.join(EXPORT_ROOT, jobId);
  const jobFile = path.join(directory, "job.json");
  if (!existsSync(jobFile)) return null;
  let snapshot;
  try {
    snapshot = JSON.parse(readFileSync(jobFile, "utf8"));
  } catch {
    return null;
  }
  if (!snapshot || snapshot.jobId !== jobId || typeof snapshot.fileName !== "string" || path.basename(snapshot.fileName) !== snapshot.fileName) return null;
  const job = {
    ...snapshot,
    directory,
    outputPath: snapshot.status === "completed" ? path.join(directory, snapshot.fileName) : "",
    child: null,
  };
  if (!["completed", "failed", "cancelled"].includes(job.status)) {
    job.status = "failed";
    job.phase = "Export interrompu après redémarrage du service";
    job.error = "Le service local a redémarré avant la fin du rendu. Relance l’export pour produire un fichier vérifié.";
    job.completedAt = new Date().toISOString();
    try { writeFileSync(jobFile, JSON.stringify(publicJob(job), null, 2), "utf8"); } catch { /* best effort */ }
  }
  jobs.set(jobId, job);
  return job;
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
