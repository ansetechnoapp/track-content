/**
 * Catalogue de médias persistant · schemaVersion 4.
 *
 * La classification par média devient la seule source de vérité : le projet ne
 * stocke plus de classification manuelle globale. `contentOrigin` (v3) reste
 * uniquement lisible en restauration via le parseur hérité.
 */

export type MediaSurface = "asset" | "workflow" | "tool" | "capcut";
import type { ProductionMedia } from "./production-workflow.ts";
import type { ProductionAsset } from "./content-production.ts";
import type { MediaAsset, ToolArtifact } from "./tools-workspace.ts";

export type MediaKind = "video" | "image" | "audio" | "other";

/** Détail d'un segment de source existante (contenu trouvé quelque part). */
export type ExistingSourceDetail = "brut" | "reposte" | "compilation" | "spiral-hypnose" | "histoire";
/** Détail d'un segment de source IA. */
export type AiSourceDetail = "trouvee-ailleurs" | "creee-par-toi";

export type MediaOriginSegment =
  | { id: string; kind: "source-existante"; detail: ExistingSourceDetail; note: string; addedAt: string }
  | { id: string; kind: "source-ia"; detail: AiSourceDetail; note: string; addedAt: string };

export type MediaOriginKind = MediaOriginSegment["kind"];

/**
 * Traitements reconnus par le catalogue de règles adaptatives versionné.
 * L'ordre du tableau `treatments` du média est l'ordre du pipeline.
 */
export type MediaTreatment =
  | "montage-improvement"
  | "compilation"
  | "reuse-adaptation"
  | "narrative-adaptation"
  | "immersive-text"
  | "reaction"
  | "mashup"
  | "template-reusable"
  | "satisfying-loop"
  | "before-after"
  | "listicle"
  | "quote-cards"
  | "derivative-generation"
  | "voiceover-addition"
  | "ai-voicing"
  | "other";

export type MediaTreatmentStep = {
  id: string;
  treatment: MediaTreatment;
  note: string;
  addedAt: string;
};

export type MediaLineage = {
  parentMediaId: string;
  parentSourceRef: string;
  treatment: MediaTreatment;
};

/** Classification par média : `unclassified` tant qu'aucun segment d'origine n'est déclaré. */
export type MediaClassification = "unclassified" | "classified";

/**
 * Enregistrement commun à toutes les surfaces :
 * `ProductionAsset` (surface asset), `ProductionMedia` (surface workflow),
 * les médias d'outils (surface tool) et les médias visibles du projet CapCut
 * lié (surface capcut).
 */
export type ContentMediaRecord = {
  /** Référence source stable (chemin physique, identifiant matériel ou id métier). */
  mediaId: string;
  sourceRef: string;
  label: string;
  kind: MediaKind;
  surface: MediaSurface;
  /** Lignée du média dérivé ; null pour un média racine. */
  lineage: MediaLineage | null;
  classification: MediaClassification;
  /** Segments d'origine complets; hybrid exige une source réutilisée et une création pour ce projet. */
  segments: MediaOriginSegment[];
  /** Pipeline ordonné de traitements appliqués au média. */
  treatments: MediaTreatmentStep[];
  addedAt: string;
  updatedAt: string;
};

/** Résumé d'origine calculé d'un média, en lecture seule. */
export type MediaOriginSummary = "unclassified" | "original" | "reused" | "hybrid";

/** Résumé calculé du projet, en lecture seule depuis ses médias. */
export type ProjectClassificationSummary = {
  classification: MediaOriginSummary;
  mediaCount: number;
  classifiedCount: number;
  unclassifiedCount: number;
  originalCount: number;
  reusedCount: number;
  hybridCount: number;
};

/** Serializable D1 projection returned by the media filter endpoint. */
export type MediaProjectionRow = {
  ownerUserId: string;
  projectId: string;
  mediaId: string;
  sourceRef: string;
  label: string;
  kind: string;
  surface: MediaSurface;
  classification: MediaClassification;
  originSummary: MediaOriginSummary;
  segmentKinds: string;
  segmentDetails: string;
  treatments: string;
  parentMediaId: string;
  addedAt: string;
  updatedAt: string;
};

export const MEDIA_KINDS: readonly MediaKind[] = ["video", "image", "audio", "other"];
export const MEDIA_SURFACES: readonly MediaSurface[] = ["asset", "workflow", "tool", "capcut"];
export const EXISTING_SOURCE_DETAILS: readonly ExistingSourceDetail[] = ["brut", "reposte", "compilation", "spiral-hypnose", "histoire"];
export const AI_SOURCE_DETAILS: readonly AiSourceDetail[] = ["trouvee-ailleurs", "creee-par-toi"];
export const MEDIA_TREATMENTS: readonly MediaTreatment[] = [
  "montage-improvement",
  "compilation",
  "reuse-adaptation",
  "derivative-generation",
  "narrative-adaptation",
  "voiceover-addition",
  "immersive-text",
  "reaction",
  "mashup",
  "template-reusable",
  "satisfying-loop",
  "before-after",
  "listicle",
  "quote-cards",
  "ai-voicing",
  "other",
];

export const MEDIA_TREATMENT_LABELS: Record<MediaTreatment, string> = {
  "montage-improvement": "Amélioration du montage",
  compilation: "Compilation",
  "reuse-adaptation": "Réutilisation / adaptation",
  "derivative-generation": "Génération dérivée",
  "narrative-adaptation": "Adaptation narrative",
  "voiceover-addition": "Ajout de voix off",
  "immersive-text": "Texte immersif",
  reaction: "Réaction",
  mashup: "Mashup",
  "template-reusable": "Template réutilisable",
  "satisfying-loop": "Boucle satisfaisante",
  "before-after": "Avant / après",
  listicle: "Listicle",
  "quote-cards": "Cartes de citations",
  "ai-voicing": "Voix IA",
  other: "Autre",
};

export const MEDIA_ORIGIN_LABELS: Record<MediaOriginSummary, string> = {
  unclassified: "À classer",
  original: "Contenu original",
  reused: "Contenu réutilisé",
  hybrid: "Hybride",
};

const SEGMENT_ID_PATTERN = /^[a-zA-Z0-9][a-zA-Z0-9._-]{0,99}$/;

export function isMediaTreatment(value: unknown): value is MediaTreatment {
  return typeof value === "string" && (MEDIA_TREATMENTS as readonly string[]).includes(value);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function cleanText(value: unknown, max: number, fallback = ""): string {
  return typeof value === "string" ? value.slice(0, max) : fallback;
}

function safeTimestamp(value: unknown, fallback: string): string {
  return typeof value === "string" && Number.isFinite(Date.parse(value)) ? value : fallback;
}

function safeId(value: unknown, fallback: string): string {
  const id = typeof value === "string" ? value.trim() : "";
  return SEGMENT_ID_PATTERN.test(id) ? id : fallback;
}

export function parseMediaOriginSegment(value: unknown, index: number, now: string): MediaOriginSegment | null {
  if (!isRecord(value)) return null;
  const kind = value.kind === "source-ia" ? "source-ia" : value.kind === "source-existante" ? "source-existante" : null;
  if (!kind) return null;
  const detail = cleanText(value.detail, 40);
  if (kind === "source-existante") {
    if (!(EXISTING_SOURCE_DETAILS as readonly string[]).includes(detail)) return null;
    return { id: safeId(value.id, `segment-${index + 1}`), kind, detail: detail as ExistingSourceDetail, note: cleanText(value.note, 500), addedAt: safeTimestamp(value.addedAt, now) };
  }
  if (!(AI_SOURCE_DETAILS as readonly string[]).includes(detail)) return null;
  return { id: safeId(value.id, `segment-${index + 1}`), kind, detail: detail as AiSourceDetail, note: cleanText(value.note, 500), addedAt: safeTimestamp(value.addedAt, now) };
}

export function parseMediaTreatmentStep(value: unknown, index: number, now: string): MediaTreatmentStep | null {
  if (!isRecord(value) || !isMediaTreatment(value.treatment)) return null;
  return {
    id: safeId(value.id, `traitement-${index + 1}`),
    treatment: value.treatment,
    note: cleanText(value.note, 500),
    addedAt: safeTimestamp(value.addedAt, now),
  };
}

function parseLineage(value: unknown): MediaLineage | null {
  if (!isRecord(value)) return null;
  const parentMediaId = cleanText(value.parentMediaId, 200).trim();
  const treatment = isMediaTreatment(value.treatment) ? value.treatment : null;
  if (!parentMediaId || !treatment) return null;
  return {
    parentMediaId,
    parentSourceRef: cleanText(value.parentSourceRef, 400),
    treatment,
  };
}

export function parseContentMediaRecord(value: unknown, now: string): ContentMediaRecord | null {
  if (!isRecord(value)) return null;
  const mediaId = cleanText(value.mediaId, 200).trim();
  const sourceRef = cleanText(value.sourceRef, 400).trim();
  if (!mediaId || !sourceRef) return null;
  const kind = (MEDIA_KINDS as readonly string[]).includes(cleanText(value.kind, 20)) ? cleanText(value.kind, 20) as MediaKind : "other";
  const surface = (MEDIA_SURFACES as readonly string[]).includes(cleanText(value.surface, 20)) ? cleanText(value.surface, 20) as MediaSurface : "workflow";
  const seenSegmentIds = new Set<string>();
  const segments: MediaOriginSegment[] = [];
  if (Array.isArray(value.segments)) {
    for (const [index, raw] of value.segments.entries()) {
      const segment = parseMediaOriginSegment(raw, index, now);
      if (!segment || seenSegmentIds.has(segment.id)) continue;
      seenSegmentIds.add(segment.id);
      segments.push(segment);
    }
  }
  const seenTreatmentIds = new Set<string>();
  const treatments: MediaTreatmentStep[] = [];
  if (Array.isArray(value.treatments)) {
    for (const [index, raw] of value.treatments.entries()) {
      const step = parseMediaTreatmentStep(raw, index, now);
      if (!step || seenTreatmentIds.has(step.id)) continue;
      seenTreatmentIds.add(step.id);
      treatments.push(step);
    }
  }
  return {
    mediaId,
    sourceRef,
    label: cleanText(value.label, 300) || sourceRef,
    kind,
    surface,
    lineage: parseLineage(value.lineage),
    classification: segments.length ? "classified" : "unclassified",
    segments,
    treatments,
    addedAt: safeTimestamp(value.addedAt, now),
    updatedAt: safeTimestamp(value.updatedAt, now),
  };
}

export function parseMediaList(value: unknown, now: string): ContentMediaRecord[] {
  if (!Array.isArray(value)) return [];
  const seen = new Set<string>();
  const media: ContentMediaRecord[] = [];
  for (const raw of value) {
    const record = parseContentMediaRecord(raw, now);
    if (!record || seen.has(record.mediaId)) continue;
    seen.add(record.mediaId);
    media.push(record);
  }
  return media;
}

function mediaKindFromProductionMedia(kind: ProductionMedia["kind"]): MediaKind {
  if (kind === "image") return "image";
  if (kind === "clip" || kind === "final") return "video";
  return "other";
}

function mediaKindFromToolAsset(kind: MediaAsset["kind"]): MediaKind {
  if (kind === "image") return "image";
  if (kind === "audio") return "audio";
  if (kind === "video") return "video";
  return "other";
}

function mediaKindFromToolArtifact(kind: ToolArtifact["kind"]): MediaKind {
  if (kind === "image") return "image";
  if (kind === "audio") return "audio";
  if (kind === "video") return "video";
  return "other";
}

function preserveMediaClassification(existing: ContentMediaRecord | undefined, next: ContentMediaRecord): ContentMediaRecord {
  if (!existing) return next;
  return {
    ...next,
    classification: existing.classification,
    segments: existing.segments,
    treatments: existing.treatments,
    lineage: existing.lineage,
    addedAt: existing.addedAt,
    updatedAt: existing.updatedAt,
  };
}

/**
 * Registers the project-owned assets and workflow media in the common v4
 * catalog. Existing classifications are preserved by their stable prefixed
 * media id; records from tools and CapCut remain untouched.
 */
export function mergeProjectMediaCatalog(
  existing: readonly ContentMediaRecord[],
  assets: readonly ProductionAsset[],
  workflowMedia: readonly ProductionMedia[],
  now: string,
): ContentMediaRecord[] {
  const records = new Map(existing.map((record) => [record.mediaId, record]));
  const add = (record: ContentMediaRecord) => records.set(record.mediaId, preserveMediaClassification(records.get(record.mediaId), record));

  for (const asset of assets) {
    const sourceRef = asset.src.trim() || `asset:${asset.id}`;
    add({
      mediaId: `asset:${asset.id}`,
      sourceRef,
      label: asset.fileName,
      kind: "image",
      surface: "asset",
      lineage: null,
      classification: "unclassified",
      segments: [],
      treatments: [],
      addedAt: now,
      updatedAt: now,
    });
  }

  for (const media of workflowMedia) {
    add({
      mediaId: `workflow:${media.id}`,
      sourceRef: `workflow:${media.id}`,
      label: media.fileName,
      kind: mediaKindFromProductionMedia(media.kind),
      surface: "workflow",
      lineage: null,
      classification: "unclassified",
      segments: [],
      treatments: [],
      addedAt: media.createdAt || now,
      updatedAt: now,
    });
  }

  return [...records.values()];
}

/**
 * Registers the media assets emitted by `/tools` for the active Studio
 * project. Tool assets are local Redux records, so the project catalog is the
 * durable bridge that lets the classifier see them and keeps their origin
 * classification attached to the project.
 */
export function mergeToolMediaCatalog(
  existing: readonly ContentMediaRecord[],
  assets: readonly MediaAsset[] | undefined,
  projectId: string,
  now: string,
  artifacts?: readonly ToolArtifact[],
): ContentMediaRecord[] {
  const scopedAssets = assets?.filter((asset) => asset.projectId === projectId) || [];
  const scopedArtifacts = artifacts?.filter((artifact) => artifact.projectId === projectId) || [];
  const activeIds = new Set([
    ...scopedAssets.map((asset) => `tool:${asset.assetId}`),
    ...scopedArtifacts.map((artifact) => `tool-artifact:${artifact.artifactId}`),
  ]);
  const records = new Map(
    existing
      .filter((record) => record.surface !== "tool"
        || (record.mediaId.startsWith("tool:") && (assets === undefined || activeIds.has(record.mediaId)))
        || (record.mediaId.startsWith("tool-artifact:") && (artifacts === undefined || activeIds.has(record.mediaId)))
        || (!record.mediaId.startsWith("tool:") && !record.mediaId.startsWith("tool-artifact:")))
      .map((record) => [record.mediaId, record]),
  );
  for (const asset of assets === undefined ? [] : scopedAssets) {
    const mediaId = `tool:${asset.assetId}`;
    const sourceRef = asset.storageRef.trim() || mediaId;
    records.set(mediaId, preserveMediaClassification(records.get(mediaId), {
      mediaId,
      sourceRef,
      label: asset.name,
      kind: mediaKindFromToolAsset(asset.kind),
      surface: "tool",
      lineage: null,
      classification: "unclassified",
      segments: [],
      treatments: [],
      addedAt: asset.createdAt || now,
      updatedAt: now,
    }));
  }
  for (const artifact of artifacts === undefined ? [] : scopedArtifacts) {
    const mediaId = `tool-artifact:${artifact.artifactId}`;
    records.set(mediaId, preserveMediaClassification(records.get(mediaId), {
      mediaId,
      sourceRef: mediaId,
      label: artifact.name,
      kind: mediaKindFromToolArtifact(artifact.kind),
      surface: "tool",
      lineage: null,
      classification: "unclassified",
      segments: [],
      treatments: [],
      addedAt: artifact.createdAt || now,
      updatedAt: artifact.updatedAt || now,
    }));
  }
  return [...records.values()];
}

/**
 * Résumé d'origine d'un média. `hybrid` signifie que le même média combine
 * une source réutilisée et un élément créé pour le projet courant.
 */
export function mediaOriginSummary(media: Pick<ContentMediaRecord, "classification" | "segments">): MediaOriginSummary {
  const segments = media.segments || [];
  if (media.classification !== "classified" || !segments.length) return "unclassified";
  const hasReused = segments.some((segment) => segment.kind === "source-existante" || segment.detail === "trouvee-ailleurs");
  const hasCreatedHere = segments.some((segment) => segment.kind === "source-ia" && segment.detail === "creee-par-toi");
  if (hasReused && hasCreatedHere) return "hybrid";
  return hasReused ? "reused" : "original";
}

/** Résumé calculé du projet, en lecture seule depuis ses médias. */
export function computeProjectClassification(media: readonly ContentMediaRecord[]): ProjectClassificationSummary {
  const summary = { unclassifiedCount: 0, originalCount: 0, reusedCount: 0, hybridCount: 0 };
  for (const record of media) {
    const origin = mediaOriginSummary(record);
    if (origin === "unclassified") summary.unclassifiedCount += 1;
    else if (origin === "original") summary.originalCount += 1;
    else if (origin === "reused") summary.reusedCount += 1;
    else summary.hybridCount += 1;
  }
  const mediaCount = media.length;
  const classifiedCount = mediaCount - summary.unclassifiedCount;
  let classification: MediaOriginSummary = "unclassified";
  if (classifiedCount > 0) {
    if (summary.hybridCount > 0) classification = "hybrid";
    else if (summary.originalCount > 0 && summary.reusedCount > 0) classification = "hybrid";
    else classification = summary.originalCount > 0 ? "original" : "reused";
  }
  return {
    classification,
    mediaCount,
    classifiedCount,
    unclassifiedCount: summary.unclassifiedCount,
    originalCount: summary.originalCount,
    reusedCount: summary.reusedCount,
    hybridCount: summary.hybridCount,
  };
}

export function makeMediaOriginSegment(
  input: { kind: MediaOriginKind; detail: ExistingSourceDetail | AiSourceDetail; note?: string },
  now: string,
): MediaOriginSegment {
  const id = `segment-${crypto.randomUUID().slice(0, 8)}`;
  if (input.kind === "source-ia") {
    return { id, kind: "source-ia", detail: input.detail as AiSourceDetail, note: (input.note || "").slice(0, 500), addedAt: now };
  }
  return { id, kind: "source-existante", detail: input.detail as ExistingSourceDetail, note: (input.note || "").slice(0, 500), addedAt: now };
}

export function makeMediaTreatmentStep(treatment: MediaTreatment, note = "", now = new Date().toISOString()): MediaTreatmentStep {
  return { id: `traitement-${crypto.randomUUID().slice(0, 8)}`, treatment, note: note.slice(0, 500), addedAt: now };
}

/**
 * Crée un média dérivé : il hérite automatiquement de l'origine du média
 * parent (segments) et ajoute le traitement qui a produit le dérivé.
 */
export function deriveContentMedia(
  parent: ContentMediaRecord,
  input: { mediaId: string; sourceRef: string; label: string; kind?: MediaKind; surface: MediaSurface; treatment: MediaTreatment; note?: string },
  now: string,
): ContentMediaRecord {
  const inheritedSegments = structuredClone(parent.segments);
  return {
    mediaId: input.mediaId,
    sourceRef: input.sourceRef,
    label: input.label,
    kind: input.kind || parent.kind,
    surface: input.surface,
    lineage: {
      parentMediaId: parent.mediaId,
      parentSourceRef: parent.sourceRef,
      treatment: input.treatment,
    },
    classification: inheritedSegments.length ? "classified" : "unclassified",
    segments: inheritedSegments,
    treatments: [...structuredClone(parent.treatments), makeMediaTreatmentStep(input.treatment, input.note || "", now)],
    addedAt: now,
    updatedAt: now,
  };
}

export type CapcutVisibleMediaInput = {
  mediaId: unknown;
  name?: unknown;
  fileName?: unknown;
  path?: unknown;
};

/** Convertit les médias vidéo visibles d'un rapport CapCut en enregistrements classifiables. */
export function capcutReportToMediaRecords(report: unknown, now: string): ContentMediaRecord[] {
  const media = isRecord(report) && Array.isArray(report.catalog)
    ? report.catalog
    : isRecord(report) && Array.isArray(report.media)
      ? report.media
      : [];
  const records: ContentMediaRecord[] = [];
  const seen = new Set<string>();
  for (const raw of media) {
    if (!isRecord(raw)) continue;
    const mediaId = cleanText(raw.mediaId, 200).trim();
    const sourceRef = cleanText(raw.path, 400).trim() || mediaId;
    if (!mediaId || !sourceRef || seen.has(mediaId)) continue;
    seen.add(mediaId);
    const rawKind = cleanText(raw.kind, 20);
    const kind: MediaKind = (MEDIA_KINDS as readonly string[]).includes(rawKind) ? rawKind as MediaKind : "video";
    records.push({
      mediaId,
      sourceRef,
      label: cleanText(raw.name, 300) || cleanText(raw.fileName, 300) || sourceRef,
      kind,
      surface: "capcut",
      lineage: null,
      classification: "unclassified",
      segments: [],
      treatments: [],
      addedAt: now,
      updatedAt: now,
    });
  }
  return records;
}

/**
 * Fusionne les médias CapCut visibles dans le catalogue du projet :
 * les classifications éditées sont préservées, seuls les médias inconnus
 * sont ajoutés et les médias disparus de la timeline visible sont retirés.
 */
export function mergeCapcutMedia(projectMedia: readonly ContentMediaRecord[], visibleMedia: readonly ContentMediaRecord[]): ContentMediaRecord[] {
  const visibleIds = new Set(visibleMedia.map((media) => media.mediaId));
  const known = projectMedia
    .filter((media) => media.surface !== "capcut" || visibleIds.has(media.mediaId))
    .map((media) => {
      const fresh = visibleMedia.find((item) => item.mediaId === media.mediaId);
      if (!fresh) return media;
      return { ...fresh, segments: media.segments, treatments: media.treatments, classification: media.classification, lineage: media.lineage, addedAt: media.addedAt };
    });
  const knownIds = new Set(known.map((media) => media.mediaId));
  const added = visibleMedia.filter((media) => !knownIds.has(media.mediaId));
  return [...known, ...added];
}
