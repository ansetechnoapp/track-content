import { createHash, randomUUID } from "node:crypto";
import { readdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { capcutRunning } from "./capcut-control-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";

const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);
const OPERATION_ID_PATTERN = /^caption-conversion-[a-z0-9-]{8,120}$/i;
const IDEMPOTENCY_TTL_MS = 10 * 60 * 1000;
const SUPPORTED_SCHEMA = 360000;
const TRACK_NAME_PREFIX = "Track Content · Textes standards";
const CONVERSION_FIELDS = Object.freeze([
  "tracks[].new-text-track",
  "materials.texts[].id",
  "materials.texts[].type",
  "materials.texts[].recognize_task_id",
  "materials.texts[].simple-text-markers",
  "materials.texts[].layout.fixed_width",
  "tracks[].source-caption.visible",
]);

let conversionLock = Promise.resolve();
const conversionRequests = new Map();

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function finite(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

export function capcutProcessIsKnownClosed(status) {
  return status?.detectable === true && status.open === false;
}

export function requireCapcutProcessKnownClosed(status) {
  if (capcutProcessIsKnownClosed(status)) return;
  if (status?.open === true) throw new Error("CapCut est ouvert. Ferme-le avant d’ajouter la piste au projet lié.");
  const detail = String(status?.detectionError || "").trim();
  throw new Error(`Impossible de confirmer que CapCut est fermé${detail ? ` : ${detail}` : ""}. Aucune écriture du brouillon n’a été lancée.`);
}

function seconds(value) {
  return finite(value) / 1_000_000;
}

function captionText(material) {
  if (material?.content && typeof material.content === "object") {
    return String(material.content.text || material.content.value || material.recognize_text || "").trim();
  }
  try {
    const content = JSON.parse(String(material?.content || "{}"));
    return String(content?.text || material?.recognize_text || "").trim();
  } catch {
    return String(material?.recognize_text || material?.content || "").trim();
  }
}

function isCaptionMaterial(material) {
  const type = String(material?.type || "").toLowerCase();
  if (type === "subtitle") return Boolean(captionText(material));
  if (type !== "text" || !captionText(material)) return false;
  // CapCut sometimes strips the `subtitle` type while leaving its recognition
  // markers on a text material. Treat those markers as the source signal, but
  // keep ordinary authored text out of the conversion.
  return [material.recognize_task_id, material.recognize_model, material.group_id, material.language, material.recognize_text]
    .some((value) => String(value || "").trim())
    || finite(material.sub_type) > 0;
}

function textMaterials(data) {
  return new Map((Array.isArray(data?.materials?.texts) ? data.materials.texts : [])
    .map((material) => [String(material?.id || "").trim(), material])
    .filter(([id]) => Boolean(id)));
}

function captionEntries(data) {
  const materials = textMaterials(data);
  const entries = [];
  for (const [trackIndex, track] of (Array.isArray(data?.tracks) ? data.tracks : []).entries()) {
    if (String(track?.type || "") !== "text" || String(track?.name || "").startsWith(TRACK_NAME_PREFIX)) continue;
    for (const [segmentIndex, segment] of (Array.isArray(track?.segments) ? track.segments : []).entries()) {
      const materialId = String(segment?.material_id || "").trim();
      const material = materials.get(materialId);
      const targetDuration = seconds(segment?.target_timerange?.duration);
      if (!material || !isCaptionMaterial(material) || targetDuration <= 0) continue;
      entries.push({
        trackIndex,
        segmentIndex,
        trackId: String(track?.id || trackIndex),
        segmentId: String(segment?.id || `${trackIndex}-${segmentIndex}`),
        materialId,
        text: captionText(material),
        targetStart: seconds(segment?.target_timerange?.start),
        targetDuration,
      });
    }
  }
  return entries;
}

function hash(value) {
  return createHash("sha256").update(String(value)).digest("hex");
}

function deterministicUuid(seed) {
  const hex = hash(seed).slice(0, 32).split("");
  hex[12] = "5";
  hex[16] = ((Number.parseInt(hex[16], 16) & 0x3) | 0x8).toString(16);
  return `${hex.slice(0, 8).join("")}-${hex.slice(8, 12).join("")}-${hex.slice(12, 16).join("")}-${hex.slice(16, 20).join("")}-${hex.slice(20).join("")}`.toUpperCase();
}

function captionSignature(data) {
  return hash(JSON.stringify(captionEntries(data).map((entry) => ({
    trackId: entry.trackId,
    segmentId: entry.segmentId,
    materialId: entry.materialId,
    text: entry.text,
    targetStart: entry.targetStart,
    targetDuration: entry.targetDuration,
  }))));
}

function generatedTrackName(signature) {
  return `${TRACK_NAME_PREFIX} · ${signature.slice(0, 12)}`;
}

function generatedTrackId(draftId, signature) {
  return deterministicUuid(`${draftId}|caption-track|${signature}`);
}

function generatedMaterialId(draftId, signature, sourceMaterialId) {
  return deterministicUuid(`${draftId}|caption-material|${signature}|${sourceMaterialId}`);
}

function generatedSegmentId(draftId, signature, sourceSegmentId) {
  return deterministicUuid(`${draftId}|caption-segment|${signature}|${sourceSegmentId}`);
}

function allIds(data) {
  const ids = new Set();
  for (const entries of Object.values(data?.materials || {})) {
    if (!Array.isArray(entries)) continue;
    for (const entry of entries) if (entry?.id) ids.add(String(entry.id));
  }
  for (const track of Array.isArray(data?.tracks) ? data.tracks : []) {
    if (track?.id) ids.add(String(track.id));
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) if (segment?.id) ids.add(String(segment.id));
  }
  return ids;
}

function findGeneratedTrack(data, signature) {
  const name = generatedTrackName(signature);
  return (Array.isArray(data?.tracks) ? data.tracks : []).find((track) => String(track?.type || "") === "text" && String(track?.name || "") === name) || null;
}

function maxSegmentNumber(data, field) {
  return (Array.isArray(data?.tracks) ? data.tracks : [])
    .flatMap((track) => Array.isArray(track?.segments) ? track.segments : [])
    .reduce((maximum, segment) => Math.max(maximum, finite(segment?.[field])), 0);
}

function withoutKeys(value, keys) {
  const copy = { ...(value || {}) };
  for (const key of keys) delete copy[key];
  return copy;
}

function sameJson(left, right) {
  return JSON.stringify(left) === JSON.stringify(right);
}

function simpleTextMaterial(material, id, { canvasWidth = 0 } = {}) {
  const normalized = clone(material || {});
  normalized.id = id;
  normalized.type = "text";
  normalized.recognize_task_id = "";
  normalized.recognize_text = "";
  normalized.group_id = "";
  normalized.language = "";
  normalized.sub_type = 0;
  const lineMaxWidth = finite(material?.line_max_width);
  if (normalized.fixed_width === -1 && canvasWidth > 0 && lineMaxWidth > 0 && lineMaxWidth <= 1) {
    normalized.fixed_width = Number((canvasWidth * lineMaxWidth).toFixed(6));
  }
  return normalized;
}

function canvasWidth(data) {
  return finite(data?.canvas_config?.width || data?.width);
}

function normalizeGeneratedTrackMaterials(data, signature, expectedEntries, draftId) {
  const track = findGeneratedTrack(data, signature);
  if (!track || !Array.isArray(track.segments)) return false;
  const materials = Array.isArray(data?.materials?.texts) ? data.materials.texts : [];
  const materialIndexes = new Map(materials.map((material, index) => [String(material?.id || ""), index]));
  let changed = false;
  for (const [index, entry] of expectedEntries.entries()) {
    const segment = track.segments[index];
    const expectedMaterialId = generatedMaterialId(draftId, signature, entry.materialId);
    const materialIndex = materialIndexes.get(expectedMaterialId);
    const sourceMaterial = textMaterials(data).get(entry.materialId);
    if (!segment || String(segment.material_id || "") !== expectedMaterialId || materialIndex === undefined || !sourceMaterial) continue;
    const normalized = simpleTextMaterial(sourceMaterial, expectedMaterialId, { canvasWidth: canvasWidth(data) });
    if (!sameJson(materials[materialIndex], normalized)) {
      materials[materialIndex] = normalized;
      changed = true;
    }
  }
  return changed;
}

function generatedTrackNeedsSimpleTextRepair(data, signature) {
  const track = findGeneratedTrack(data, signature);
  if (!track || !Array.isArray(track.segments)) return false;
  const materials = textMaterials(data);
  return track.segments.some((segment) => {
    const material = materials.get(String(segment?.material_id || ""));
    const expectedFixedWidth = material && material.fixed_width === -1 && canvasWidth(data) > 0 && finite(material.line_max_width) > 0 && finite(material.line_max_width) <= 1
      ? Number((canvasWidth(data) * finite(material.line_max_width)).toFixed(6))
      : material?.fixed_width;
    return !material
      || String(material.type || "").toLowerCase() !== "text"
      || material.recognize_task_id !== ""
      || material.recognize_text !== ""
      || material.group_id !== ""
      || material.language !== ""
      || material.sub_type !== 0
      || (expectedFixedWidth !== undefined && material.fixed_width !== expectedFixedWidth);
  });
}

function generatedTrackAudit(data, signature, expectedEntries, draftId) {
  const track = findGeneratedTrack(data, signature);
  if (!track) return { ok: false, reason: "La piste de textes standards est absente." };
  const expected = Array.isArray(expectedEntries) ? expectedEntries : [];
  if (!Array.isArray(track.segments) || track.segments.length !== expected.length) return { ok: false, reason: "La piste de textes standards ne contient pas le nombre attendu de segments." };
  const materials = textMaterials(data);
  for (const [index, segment] of track.segments.entries()) {
    const entry = expected[index];
    const material = materials.get(String(segment?.material_id || ""));
    if (!material || String(material.type || "").toLowerCase() !== "text" || String(material.recognize_task_id || "").trim() || String(material.recognize_text || "").trim() || String(material.group_id || "").trim() || String(material.language || "").trim() || finite(material.sub_type) !== 0) return { ok: false, reason: "La piste de textes standards référence encore un sous-titre Pro/bilingue." };
    const sourceMaterial = materials.get(entry.materialId);
    const sourceSegment = data.tracks?.[entry.trackIndex]?.segments?.[entry.segmentIndex];
    const expectedMaterialId = generatedMaterialId(draftId, signature, entry.materialId);
    const expectedSegmentId = generatedSegmentId(draftId, signature, entry.segmentId);
    if (!sourceMaterial || !sourceSegment || String(material.id || "") !== expectedMaterialId || String(segment.id || "") !== expectedSegmentId) return { ok: false, reason: "La piste de textes standards contient un identifiant incohérent." };
    if (captionText(material) !== entry.text || Math.abs(seconds(segment.target_timerange?.start) - entry.targetStart) > 1e-9 || Math.abs(seconds(segment.target_timerange?.duration) - entry.targetDuration) > 1e-9) return { ok: false, reason: "La piste de textes standards ne conserve pas le texte ou le minutage source." };
    if (!sameJson(material, simpleTextMaterial(sourceMaterial, expectedMaterialId, { canvasWidth: canvasWidth(data) }))) return { ok: false, reason: "Le matériau généré conserve des marqueurs de sous-titre Pro ou un cadrage différent de la source." };
    if (!sameJson(withoutKeys(segment, ["id", "material_id", "track_render_index", "render_index", "visible"]), withoutKeys(sourceSegment, ["id", "material_id", "track_render_index", "render_index", "visible"]))) return { ok: false, reason: "Le style ou les propriétés du segment source n’ont pas été conservés." };
  }
  return { ok: true, trackId: String(track.id || ""), trackName: String(track.name || ""), segmentCount: track.segments.length };
}

function hideSourceCaptionSegments(data, entries) {
  let changed = false;
  for (const entry of entries) {
    const segment = data.tracks?.[entry.trackIndex]?.segments?.[entry.segmentIndex];
    if (!segment || segment.visible === false) continue;
    segment.visible = false;
    changed = true;
  }
  return changed;
}

function sourceCaptionVisibilityAudit(data, entries) {
  for (const entry of entries) {
    const segment = data.tracks?.[entry.trackIndex]?.segments?.[entry.segmentIndex];
    if (!segment || segment.visible !== false) return { ok: false, reason: "Les anciennes légendes sources ne sont pas masquées." };
  }
  return { ok: true };
}

/** Append one ordinary-text track while preserving source data and hiding duplicate source captions. */
export function appendCapcutCaptionTrackData(source, { draftId } = {}) {
  if (finite(source?.version) !== SUPPORTED_SCHEMA) throw new Error(`Schéma CapCut ${source?.version || "inconnu"} non pris en charge pour une écriture sûre (attendu ${SUPPORTED_SCHEMA}).`);
  const signature = captionSignature(source);
  const entries = captionEntries(source);
  if (!entries.length) return { data: clone(source), created: false, signature, track: null, captionMaterialCount: 0, captionSegmentCount: 0 };
  const existing = findGeneratedTrack(source, signature);
  if (existing) {
    const next = clone(source);
    const visibilityChanged = hideSourceCaptionSegments(next, entries);
    const simpleTextChanged = normalizeGeneratedTrackMaterials(next, signature, entries, draftId);
    const audit = generatedTrackAudit(next, signature, entries, draftId);
    if (!audit.ok) throw new Error(audit.reason);
    const sourceAudit = sourceCaptionVisibilityAudit(next, entries);
    if (!sourceAudit.ok) throw new Error(sourceAudit.reason);
    return { data: next, created: false, changed: visibilityChanged || simpleTextChanged, visibilityChanged, simpleTextChanged, idempotent: !(visibilityChanged || simpleTextChanged), signature, track: audit, captionMaterialCount: new Set(entries.map((entry) => entry.materialId)).size, captionSegmentCount: entries.length };
  }

  const next = clone(source);
  const visibilityChanged = hideSourceCaptionSegments(next, entries);
  const ids = allIds(next);
  const trackId = generatedTrackId(draftId, signature);
  if (ids.has(trackId)) throw new Error("Un identifiant réservé à la nouvelle piste existe déjà dans ce brouillon.");
  const sourceMaterials = textMaterials(source);
  const newMaterials = [];
  const newMaterialIds = new Map();
  for (const entry of entries) {
    if (newMaterialIds.has(entry.materialId)) continue;
    const id = generatedMaterialId(draftId, signature, entry.materialId);
    if (ids.has(id)) throw new Error("Un identifiant réservé à un texte standard existe déjà dans ce brouillon.");
    newMaterialIds.set(entry.materialId, id);
    newMaterials.push(simpleTextMaterial(sourceMaterials.get(entry.materialId), id, { canvasWidth: canvasWidth(source) }));
  }

  const renderTrackIndex = maxSegmentNumber(source, "track_render_index") + 1;
  const renderIndexStart = maxSegmentNumber(source, "render_index") + 1;
  const sourceTextTrack = (Array.isArray(source?.tracks) ? source.tracks : []).find((track) => String(track?.type || "") === "text");
  const segments = entries.map((entry, index) => {
    const originalSegment = source.tracks[entry.trackIndex]?.segments?.[entry.segmentIndex];
    const id = generatedSegmentId(draftId, signature, entry.segmentId);
    if (ids.has(id)) throw new Error("Un identifiant réservé à un segment standard existe déjà dans ce brouillon.");
    return { ...clone(originalSegment), id, material_id: newMaterialIds.get(entry.materialId), track_render_index: renderTrackIndex, render_index: renderIndexStart + index, visible: true };
  });
  const newTrack = {
    ...clone(sourceTextTrack || { type: "text", flag: 1, attribute: 0, name: "", is_default_name: true }),
    id: trackId,
    type: "text",
    name: generatedTrackName(signature),
    is_default_name: false,
    segments,
  };
  next.materials = { ...(next.materials || {}), texts: [...(Array.isArray(next.materials?.texts) ? next.materials.texts : []), ...newMaterials] };
  next.tracks = [...(Array.isArray(next.tracks) ? next.tracks : []), newTrack];
  const audit = generatedTrackAudit(next, signature, entries, draftId);
  if (!audit.ok) throw new Error(audit.reason);
  return { data: next, created: true, changed: true, visibilityChanged, signature, track: audit, captionMaterialCount: newMaterials.length, captionSegmentCount: entries.length };
}

async function readJson(filePath) {
  try { return JSON.parse(await readFile(filePath, "utf8")); } catch { return null; }
}

async function writeJsonAtomic(filePath, value) {
  const temporaryPath = `${filePath}.caption-track-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temporaryPath, `${JSON.stringify(value)}\n`, "utf8");
    await rename(temporaryPath, filePath);
  } catch (error) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function writeBytesAtomic(filePath, bytes) {
  const temporaryPath = `${filePath}.caption-track-restore-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temporaryPath, bytes);
    await rename(temporaryPath, filePath);
  } catch (error) {
    await rm(temporaryPath, { force: true }).catch(() => undefined);
    throw error;
  }
}

async function timelineFiles(root) {
  const files = [];
  async function visit(directory, depth = 0) {
    if (depth > 4) return;
    let entries = [];
    try { entries = await readdir(directory, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      const candidate = path.join(directory, entry.name);
      if (entry.isDirectory()) await visit(candidate, depth + 1);
      else if (TIMELINE_NAMES.has(entry.name) && await readJson(candidate)) files.push(candidate);
    }
  }
  await visit(root);
  return files.sort((left, right) => left.localeCompare(right));
}

async function fingerprintFiles(files) {
  const fingerprint = createHash("sha256");
  for (const filePath of files) {
    fingerprint.update(path.basename(filePath));
    fingerprint.update(await readFile(filePath));
  }
  return fingerprint.digest("hex");
}

function projectForDraft(projects, draftId) {
  return projects.find((project) => String(project.draftId) === String(draftId));
}

async function sourceForDraft(draftId, options = {}) {
  const requested = String(draftId || "").trim();
  if (!requested) throw new Error("Sélectionne le projet CapCut lié.");
  const projects = await discoverCapcutProjects(options.roots || defaultCapcutRoots());
  const project = projectForDraft(projects, requested);
  if (!project) throw new Error("Le projet CapCut lié n’est plus disponible dans la bibliothèque locale.");
  const data = await readJson(project.draftPath);
  if (!data || !Array.isArray(data.tracks) || !data.materials || typeof data.materials !== "object") throw new Error("La timeline CapCut source est illisible.");
  return { project, data };
}

function countCaptions(data) {
  const entries = captionEntries(data);
  return {
    captionMaterialCount: new Set(entries.map((entry) => entry.materialId)).size,
    captionSegmentCount: entries.length,
    captionSegments: entries.map((entry) => ({
      text: entry.text,
      start_seconds: entry.targetStart,
      duration_seconds: entry.targetDuration,
    })),
  };
}

export async function preflightCapcutCaptionConversion(draftId, options = {}) {
  const { project, data } = await sourceForDraft(draftId, options);
  if (finite(data.version) !== SUPPORTED_SCHEMA) throw new Error(`Schéma CapCut ${data.version || "inconnu"} non pris en charge pour une écriture sûre (attendu ${SUPPORTED_SCHEMA}).`);
  const files = await timelineFiles(project.projectPath);
  if (!files.length) throw new Error("Aucune timeline CapCut exploitable n’a été trouvée.");
  const counts = countCaptions(data);
  const signature = captionSignature(data);
  const capcut = capcutRunning();
  const sourceFingerprint = await fingerprintFiles(files);
  const existingTrack = findGeneratedTrack(data, signature);
  const needsSimpleTextRepair = generatedTrackNeedsSimpleTextRepair(data, signature);
  return { draftId: project.draftId, name: project.name, projectPath: project.projectPath, duration: seconds(data.duration), fps: finite(data.fps, 30), schemaVersion: finite(data.version), timelineCount: files.length, sourceFingerprint, captionSignature: signature, targetTrackName: generatedTrackName(signature), existingTrackId: existingTrack ? String(existingTrack.id || "") : "", needsSimpleTextRepair, captionMaterialCount: counts.captionMaterialCount, captionSegmentCount: counts.captionSegmentCount, captionSegments: counts.captionSegments, capcut, ready: capcutProcessIsKnownClosed(capcut) && (counts.captionSegmentCount > 0 || needsSimpleTextRepair) };
}

async function restoreSnapshots(snapshots) {
  for (const [filePath, snapshot] of snapshots) await writeBytesAtomic(filePath, snapshot.bytes);
}

async function applyUnlocked(options) {
  const draftId = String(options?.draftId || "").trim();
  const preflight = await preflightCapcutCaptionConversion(draftId, options);
  requireCapcutProcessKnownClosed(preflight.capcut);
  if (!preflight.captionSegmentCount && !preflight.needsSimpleTextRepair) throw new Error("Aucune légende exploitable n’a été trouvée dans le projet lié.");
  const files = await timelineFiles(preflight.projectPath);
  const snapshots = new Map();
  const parsed = [];
  for (const filePath of files) {
    const bytes = await readFile(filePath);
    const data = JSON.parse(bytes.toString("utf8"));
    if (finite(data?.version) !== SUPPORTED_SCHEMA) throw new Error(`Schéma CapCut ${data?.version || "inconnu"} non pris en charge dans ${path.basename(filePath)}.`);
    if (captionSignature(data) !== preflight.captionSignature) throw new Error(`Les légendes du miroir ${path.basename(filePath)} ne correspondent pas au projet lié.`);
    snapshots.set(filePath, { bytes, data });
    parsed.push({ filePath, data });
  }
  const currentFingerprint = await fingerprintFiles(files);
  if (currentFingerprint !== preflight.sourceFingerprint) throw new Error("Le projet CapCut a changé pendant le contrôle ; aucune écriture n’a été conservée.");

  const updated = [];
  let created = false;
  let trackAudit = null;
  for (const item of parsed) {
    const result = appendCapcutCaptionTrackData(item.data, { draftId });
    created = created || result.created;
    trackAudit = result.track || trackAudit;
    updated.push({ ...item, result });
  }
  const changed = updated.filter((item) => item.result.changed);
  const sourceCaptionsHidden = updated.some((item) => item.result.visibilityChanged);
  try {
    for (const item of changed) await writeJsonAtomic(item.filePath, item.result.data);
    const afterFiles = await timelineFiles(preflight.projectPath);
    if (afterFiles.length !== preflight.timelineCount) throw new Error("Le nombre de miroirs de timeline a changé pendant l’écriture.");
    const afterParsed = [];
    for (const filePath of afterFiles) {
      const data = await readJson(filePath);
      if (!data || captionSignature(data) !== preflight.captionSignature) throw new Error(`Le miroir ${path.basename(filePath)} est incohérent après l’écriture.`);
      const audit = generatedTrackAudit(data, preflight.captionSignature, captionEntries(data), draftId);
      if (!audit.ok) throw new Error(audit.reason);
      const sourceAudit = sourceCaptionVisibilityAudit(data, captionEntries(data));
      if (!sourceAudit.ok) throw new Error(sourceAudit.reason);
      afterParsed.push({ filePath, audit });
    }
    const afterFingerprint = await fingerprintFiles(afterFiles);
    const canonicalAudit = afterParsed[0]?.audit || trackAudit;
    return {
      operationId: options.operationId,
      target: { draftId: preflight.draftId, name: preflight.name, projectPath: preflight.projectPath, fingerprint: afterFingerprint },
      track: { id: canonicalAudit?.trackId || "", name: canonicalAudit?.trackName || preflight.targetTrackName, type: "text", created, segmentCount: preflight.captionSegmentCount },
      conversion: { timelineCount: afterFiles.length, captionMaterialCount: preflight.captionMaterialCount, captionSegmentCount: preflight.captionSegmentCount, captionSegments: preflight.captionSegments, audit: { ok: true, mirrorsInSync: true, existingTracksUntouched: !sourceCaptionsHidden, existingTracksPreserved: true, appendedTrack: true, sourceCaptionsPreserved: true, sourceCaptionSegmentsHidden: true, proMarkersCleared: true, automaticCaptionsRemaining: preflight.captionSegmentCount, changedFields: [...CONVERSION_FIELDS] } },
    };
  } catch (error) {
    await restoreSnapshots(snapshots).catch((restoreError) => {
      throw new Error(`${error instanceof Error ? error.message : "L’écriture CapCut a échoué."} La restauration automatique a également échoué : ${restoreError instanceof Error ? restoreError.message : String(restoreError)}`);
    });
    throw error;
  }
}

/** Append one idempotent standard-text track to the linked CapCut draft. */
export async function applyCapcutCaptionConversion(options = {}) {
  const requestedOperationId = String(options.operationId || `caption-conversion-${randomUUID()}`);
  if (!OPERATION_ID_PATTERN.test(requestedOperationId)) throw new Error("L’identifiant de conversion CapCut est invalide.");
  const requestKey = String(options.draftId || "").trim();
  const existing = conversionRequests.get(requestKey);
  if (existing) return existing.promise;
  const previous = conversionLock;
  let release;
  conversionLock = new Promise((resolve) => { release = resolve; });
  const entry = { operationId: requestedOperationId, promise: null };
  entry.promise = (async () => {
    await previous;
    try { return await applyUnlocked({ ...options, operationId: requestedOperationId }); }
    finally { release(); }
  })();
  conversionRequests.set(requestKey, entry);
  void entry.promise.then(
    () => setTimeout(() => { if (conversionRequests.get(requestKey) === entry) conversionRequests.delete(requestKey); }, IDEMPOTENCY_TTL_MS).unref?.(),
    () => { if (conversionRequests.get(requestKey) === entry) conversionRequests.delete(requestKey); },
  );
  return entry.promise;
}

export { TRACK_NAME_PREFIX };
