import { createHash, randomUUID } from "node:crypto";
import { cp, readdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import path from "node:path";

import { capcutRunning } from "./capcut-control-service.mjs";
import { cloneSpeechCapcutProject } from "./capcut-comparison-service.mjs";
import { defaultCapcutRoots, discoverCapcutProjects } from "./capcut-project-service.mjs";

const TIMELINE_NAMES = new Set(["draft_content.json", "template-2.tmp"]);
const OPERATION_ID_PATTERN = /^caption-conversion-[a-z0-9-]{8,120}$/i;
const DEFAULT_COPY_SUFFIX = " — textes standards";
const IDEMPOTENCY_TTL_MS = 10 * 60 * 1000;
const SUPPORTED_SCHEMA = 360000;
const CONVERSION_FIELDS = Object.freeze(["materials.texts[].type", "materials.texts[].recognize_task_id"]);

let conversionLock = Promise.resolve();
const conversionRequests = new Map();

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function finite(value, fallback = 0) {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function seconds(value) {
  return finite(value) / 1_000_000;
}

function safeTitle(value, sourceName = "Projet CapCut") {
  const raw = String(value || `${sourceName}${DEFAULT_COPY_SUFFIX}`);
  const requested = raw.trim();
  if (!requested) throw new Error("Le nom de la copie CapCut est obligatoire.");
  if (raw !== requested) throw new Error("Le nom de la copie ne doit pas commencer ou finir par un espace.");
  if (requested.length > 120) throw new Error("Le nom de la copie CapCut ne peut pas dépasser 120 caractères.");
  return requested;
}

async function readJson(filePath) {
  try {
    return JSON.parse(await readFile(filePath, "utf8"));
  } catch {
    return null;
  }
}

async function writeJsonAtomic(filePath, value) {
  const temporaryPath = `${filePath}.caption-conversion-${process.pid}-${Date.now()}.tmp`;
  try {
    await writeFile(temporaryPath, `${JSON.stringify(value)}\n`, "utf8");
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
    try {
      entries = await readdir(directory, { withFileTypes: true });
    } catch {
      return;
    }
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
  const hash = createHash("sha256");
  for (const filePath of files) {
    hash.update(path.basename(filePath));
    hash.update(await readFile(filePath));
  }
  return hash.digest("hex");
}

function isAutomaticCaption(material) {
  return String(material?.type || "").toLowerCase() === "subtitle"
    && Boolean(String(material?.recognize_task_id || "").trim());
}

function textMaterialIds(data) {
  const materials = new Map((Array.isArray(data?.materials?.texts) ? data.materials.texts : [])
    .map((material) => [String(material?.id || "").trim(), material])
    .filter(([id]) => Boolean(id)));
  // Only convert captions that are directly referenced by a text segment.
  // Template-backed or orphaned recognition materials are deliberately left
  // untouched because changing a material that is not rendered (or is
  // rendered through a template) could silently alter another element.
  const ids = new Set();
  for (const track of Array.isArray(data?.tracks) ? data.tracks : []) {
    if (String(track?.type || "") !== "text") continue;
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) {
      const id = String(segment?.material_id || "").trim();
      if (id && isAutomaticCaption(materials.get(id))) ids.add(id);
    }
  }
  return ids;
}

function stripRecognitionFields(material) {
  // These are the two fields proven on the local CapCut 9.5 project to
  // control the automatic-caption entitlement. Keep every other property,
  // including text content, style, word data and local resources, so the
  // visual and timing behaviour is preserved as closely as possible.
  return { ...material, type: "text", recognize_task_id: "" };
}

/**
 * Convert recognition-backed subtitle materials into ordinary text materials
 * without changing timing, tracks, position, or style. The input is cloned.
 */
export function convertCapcutCaptionData(data) {
  if (finite(data?.version) !== SUPPORTED_SCHEMA) {
    throw new Error(`Schéma CapCut ${data?.version || "inconnu"} non pris en charge pour une écriture sûre (attendu ${SUPPORTED_SCHEMA}).`);
  }
  const captionIds = textMaterialIds(data);
  if (!captionIds.size) return { data: clone(data), captionMaterialCount: 0, captionSegmentCount: 0 };

  const next = clone(data);
  const texts = Array.isArray(next?.materials?.texts) ? next.materials.texts : [];
  let captionMaterialCount = 0;
  for (const [index, material] of texts.entries()) {
    if (!captionIds.has(String(material?.id || ""))) continue;
    texts[index] = stripRecognitionFields(material);
    captionMaterialCount += 1;
  }
  let captionSegmentCount = 0;
  for (const track of Array.isArray(next?.tracks) ? next.tracks : []) {
    if (String(track?.type || "") !== "text") continue;
    for (const segment of Array.isArray(track?.segments) ? track.segments : []) {
      if (captionIds.has(String(segment?.material_id || ""))) captionSegmentCount += 1;
    }
  }
  return { data: next, captionMaterialCount, captionSegmentCount };
}

function projectForDraft(projects, draftId) {
  return projects.find((project) => String(project.draftId) === String(draftId));
}

async function sourceForDraft(draftId, options = {}) {
  const requested = String(draftId || "").trim();
  if (!requested) throw new Error("Sélectionne un projet CapCut.");
  const projects = await discoverCapcutProjects(options.roots || defaultCapcutRoots());
  const project = projectForDraft(projects, requested);
  if (!project) throw new Error("Le projet CapCut sélectionné n’est plus disponible dans la bibliothèque locale.");
  const data = await readJson(project.draftPath);
  if (!data || !Array.isArray(data.tracks) || !data.materials || typeof data.materials !== "object") {
    throw new Error("La timeline CapCut source est illisible.");
  }
  return { project, data };
}

function countCaptions(data) {
  const ids = textMaterialIds(data);
  let segments = 0;
  for (const track of Array.isArray(data?.tracks) ? data.tracks : []) {
    if (String(track?.type || "") !== "text") continue;
    segments += (Array.isArray(track?.segments) ? track.segments : [])
      .filter((segment) => ids.has(String(segment?.material_id || ""))).length;
  }
  return { captionMaterialCount: ids.size, captionSegmentCount: segments };
}

function suggestedCopyTitle(name) {
  return safeTitle(`${String(name || "Projet CapCut").trim()}${DEFAULT_COPY_SUFFIX}`);
}

export async function preflightCapcutCaptionConversion(draftId, options = {}) {
  const { project, data } = await sourceForDraft(draftId, options);
  if (finite(data.version) !== SUPPORTED_SCHEMA) {
    throw new Error(`Schéma CapCut ${data.version || "inconnu"} non pris en charge pour une écriture sûre (attendu ${SUPPORTED_SCHEMA}).`);
  }
  const files = await timelineFiles(project.projectPath);
  if (!files.length) throw new Error("Aucune timeline CapCut exploitable n’a été trouvée.");
  const counts = countCaptions(data);
  const capcut = capcutRunning();
  const sourceFingerprint = await fingerprintFiles(files);
  return {
    draftId: project.draftId,
    name: project.name,
    projectPath: project.projectPath,
    duration: seconds(data.duration),
    fps: finite(data.fps, 30),
    schemaVersion: finite(data.version),
    timelineCount: files.length,
    sourceFingerprint,
    suggestedTitle: suggestedCopyTitle(project.name),
    captionMaterialCount: counts.captionMaterialCount,
    captionSegmentCount: counts.captionSegmentCount,
    capcut,
    ready: counts.captionSegmentCount > 0 && !capcut.open,
  };
}

async function rollbackCopy(copy) {
  if (!copy?.projectPath) return;
  await rm(copy.projectPath, { recursive: true, force: true }).catch(() => undefined);
  if (copy.rootMetadataBackup) {
    const rootMetaPath = path.join(path.dirname(copy.projectPath), "root_meta_info.json");
    await cp(copy.rootMetadataBackup, rootMetaPath, { force: true }).catch(() => undefined);
    await rm(copy.rootMetadataBackup, { force: true }).catch(() => undefined);
  }
}

async function applyUnlocked(options) {
  const draftId = String(options?.draftId || "").trim();
  const preflight = await preflightCapcutCaptionConversion(draftId, options);
  if (preflight.capcut.open) throw new Error("CapCut est ouvert. Ferme-le avant de créer la copie sûre.");
  if (!preflight.captionSegmentCount) throw new Error("Aucune légende automatique exploitable n’a été trouvée dans ce projet.");
  const title = safeTitle(options?.outputTitle, preflight.name);
  const copy = await cloneSpeechCapcutProject({ sourceProjectPath: preflight.projectPath, title });
  try {
    const sourceFingerprintAfterClone = await fingerprintFiles(await timelineFiles(preflight.projectPath));
    if (sourceFingerprintAfterClone !== preflight.sourceFingerprint) {
      throw new Error("Le brouillon source a changé pendant le contrôle ; aucune conversion n’a été conservée.");
    }
    const copiedFiles = await timelineFiles(copy.projectPath);
    if (copiedFiles.length !== preflight.timelineCount) throw new Error("Le nombre de miroirs de timeline a changé dans la copie CapCut.");
    let captionMaterialCount = 0;
    let captionSegmentCount = 0;
    for (const filePath of copiedFiles) {
      const data = await readJson(filePath);
      if (!data) throw new Error("Un miroir de timeline CapCut est devenu illisible dans la copie.");
      const converted = convertCapcutCaptionData(data);
      captionMaterialCount = Math.max(captionMaterialCount, converted.captionMaterialCount);
      captionSegmentCount = Math.max(captionSegmentCount, converted.captionSegmentCount);
      await writeJsonAtomic(filePath, converted.data);
    }
    if (!captionSegmentCount) throw new Error("La copie ne contient plus de légendes automatiques convertibles.");
    const remaining = [];
    for (const filePath of copiedFiles) {
      const data = await readJson(filePath);
      remaining.push(...(Array.isArray(data?.materials?.texts) ? data.materials.texts : []).filter(isAutomaticCaption));
    }
    if (remaining.length) throw new Error("La vérification a trouvé des métadonnées de légende automatique restantes dans la copie.");
    const sourceFingerprintAfterWrite = await fingerprintFiles(await timelineFiles(preflight.projectPath));
    if (sourceFingerprintAfterWrite !== preflight.sourceFingerprint) {
      throw new Error("Le brouillon source a changé pendant l’écriture ; la copie a été supprimée par sécurité.");
    }
    const copyFingerprint = await fingerprintFiles(copiedFiles);
    return {
      operationId: options.operationId,
      safeCopy: true,
      source: { draftId: preflight.draftId, name: preflight.name, projectPath: preflight.projectPath, fingerprint: preflight.sourceFingerprint },
      copy: { draftId: copy.draftId, name: copy.name, projectPath: copy.projectPath, fingerprint: copyFingerprint },
      conversion: { timelineCount: copiedFiles.length, captionMaterialCount, captionSegmentCount, audit: { ok: true, mirrorsInSync: true, automaticCaptionsRemaining: 0, changedFields: [...CONVERSION_FIELDS] } },
    };
  } catch (error) {
    await rollbackCopy(copy);
    throw error;
  }
}

/** Create one protected copy and coalesce repeated clicks for the same source/title. */
export async function applyCapcutCaptionConversion(options = {}) {
  const requestedOperationId = String(options.operationId || `caption-conversion-${randomUUID()}`);
  if (!OPERATION_ID_PATTERN.test(requestedOperationId)) throw new Error("L’identifiant de conversion CapCut est invalide.");
  // Keep the raw title in the idempotency key. A valid title and the same
  // title padded with spaces must not coalesce, otherwise the first request
  // could accidentally make an invalid second request appear successful.
  const titleKey = String(options.outputTitle || "");
  const requestKey = `${String(options.draftId || "").trim()}|${titleKey}`;
  const existing = conversionRequests.get(requestKey);
  if (existing) {
    if (existing.operationId !== requestedOperationId && titleKey.trim()) return existing.promise;
    return existing.promise;
  }
  const previous = conversionLock;
  let release;
  conversionLock = new Promise((resolve) => { release = resolve; });
  const entry = { operationId: requestedOperationId, promise: null };
  entry.promise = (async () => {
    await previous;
    try {
      return await applyUnlocked({ ...options, operationId: requestedOperationId });
    } finally {
      release();
    }
  })();
  conversionRequests.set(requestKey, entry);
  void entry.promise.then(
    () => setTimeout(() => { if (conversionRequests.get(requestKey) === entry) conversionRequests.delete(requestKey); }, IDEMPOTENCY_TTL_MS).unref?.(),
    () => { if (conversionRequests.get(requestKey) === entry) conversionRequests.delete(requestKey); },
  );
  return entry.promise;
}

export { DEFAULT_COPY_SUFFIX };
