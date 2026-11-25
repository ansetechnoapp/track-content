import { TOOL_IDS } from "./tool-catalog.ts";
import type { ToolId } from "./tool-catalog.ts";
export type { ToolId } from "./tool-catalog.ts";

export type ToolContext = {
  projectId: string;
  draftId: string;
  ownerKey: string;
  ownerGeneration: number;
};

export type MediaAssetKind = "video" | "audio" | "image" | "subtitle" | "document";

export type MediaAsset = {
  assetId: string;
  ownerKey: string;
  ownerGeneration: number;
  projectId: string;
  name: string;
  kind: MediaAssetKind;
  fingerprint: string;
  metadata: Record<string, string | number | boolean | null>;
  storageRef: string;
  derivedAssetIds: string[];
  createdAt: string;
  updatedAt: string;
};

export type ToolRunStatus = "queued" | "running" | "completed" | "failed" | "cancelled" | "interrupted";
/** `reuse` and `scripts` are accepted only to keep archived result history readable; they are no longer navigable web tools. */
export type ToolOrigin = ToolId | "reuse" | "scripts";

export type ToolRun = {
  operationId: string;
  ownerKey: string;
  ownerGeneration: number;
  toolId: ToolOrigin;
  projectId: string;
  draftId: string;
  inputAssetIds: string[];
  inputFingerprints: string[];
  settings: Record<string, string | number | boolean | null>;
  status: ToolRunStatus;
  outputIds: string[];
  proof?: Record<string, string | number | boolean | null>;
  error?: string;
  nextAction?: string;
  createdAt: string;
  updatedAt: string;
};

export type ToolArtifactKind = "image" | "audio" | "video" | "subtitle" | "text" | "json" | "report";

export type ToolArtifactReview = {
  status: "pending" | "approved" | "rejected";
  groupId: string;
  choiceId: string;
  requestedAt: string;
  decidedAt?: string;
};

export type ToolArtifactJsonValue = string | number | boolean | null | ToolArtifactJsonValue[] | { [key: string]: ToolArtifactJsonValue };

export type ToolArtifact = {
  artifactId: string;
  projectId: string;
  toolId: ToolOrigin;
  name: string;
  kind: ToolArtifactKind;
  mimeType: string;
  data: unknown;
  prompt?: string;
  review?: ToolArtifactReview;
  metadata: Record<string, ToolArtifactJsonValue>;
  createdAt: string;
  updatedAt: string;
  downloadUrl: string;
};

const TOOL_ARTIFACT_KINDS: readonly ToolArtifactKind[] = ["image", "audio", "video", "subtitle", "text", "json", "report"];
const TOOL_ARTIFACT_REVIEW_STATUSES: readonly ToolArtifactReview["status"][] = ["pending", "approved", "rejected"];

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function isToolArtifactJsonValue(value: unknown): value is ToolArtifactJsonValue {
  if (value === null || typeof value === "string" || typeof value === "boolean") return true;
  if (typeof value === "number") return Number.isFinite(value);
  if (Array.isArray(value)) return value.every(isToolArtifactJsonValue);
  if (!isRecord(value)) return false;
  return Object.values(value).every(isToolArtifactJsonValue);
}

function invalidToolArtifact(path: string): never {
  throw new Error(`Le registre des résultats a renvoyé un format invalide (${path}).`);
}

function requiredArtifactString(value: unknown, path: string): string {
  if (typeof value !== "string" || !value.trim()) return invalidToolArtifact(path);
  return value;
}

function validArtifactTimestamp(value: unknown, path: string): string {
  const timestamp = requiredArtifactString(value, path);
  if (!Number.isFinite(Date.parse(timestamp))) return invalidToolArtifact(path);
  return timestamp;
}

function validateToolArtifactReview(value: unknown, path: string): void {
  const review = isRecord(value) ? value : invalidToolArtifact(path);
  if (!TOOL_ARTIFACT_REVIEW_STATUSES.includes(review.status as ToolArtifactReview["status"])) invalidToolArtifact(`${path}.status`);
  requiredArtifactString(review.groupId, `${path}.groupId`);
  requiredArtifactString(review.choiceId, `${path}.choiceId`);
  validArtifactTimestamp(review.requestedAt, `${path}.requestedAt`);
  if (review.decidedAt !== undefined) validArtifactTimestamp(review.decidedAt, `${path}.decidedAt`);
}

function validateToolArtifact(value: unknown, path: string): ToolArtifact {
  const artifact = isRecord(value) ? value : invalidToolArtifact(path);
  requiredArtifactString(artifact.artifactId, `${path}.artifactId`);
  requiredArtifactString(artifact.projectId, `${path}.projectId`);
  if (!(TOOL_IDS as readonly string[]).includes(String(artifact.toolId)) && artifact.toolId !== "reuse" && artifact.toolId !== "scripts") invalidToolArtifact(`${path}.toolId`);
  requiredArtifactString(artifact.name, `${path}.name`);
  if (!TOOL_ARTIFACT_KINDS.includes(artifact.kind as ToolArtifactKind)) invalidToolArtifact(`${path}.kind`);
  requiredArtifactString(artifact.mimeType, `${path}.mimeType`);
  if (!Object.prototype.hasOwnProperty.call(artifact, "data") || !isToolArtifactJsonValue(artifact.data)) invalidToolArtifact(`${path}.data`);
  if (artifact.prompt !== undefined && typeof artifact.prompt !== "string") invalidToolArtifact(`${path}.prompt`);
  if (artifact.review !== undefined) validateToolArtifactReview(artifact.review, `${path}.review`);
  if (!isRecord(artifact.metadata) || !Object.values(artifact.metadata).every(isToolArtifactJsonValue)) invalidToolArtifact(`${path}.metadata`);
  validArtifactTimestamp(artifact.createdAt, `${path}.createdAt`);
  validArtifactTimestamp(artifact.updatedAt, `${path}.updatedAt`);
  requiredArtifactString(artifact.downloadUrl, `${path}.downloadUrl`);
  return artifact as unknown as ToolArtifact;
}

export function parseToolArtifactListResponse(payload: unknown): ToolArtifact[] {
  const response = isRecord(payload) ? payload : invalidToolArtifact("response");
  if (!Array.isArray(response.artifacts)) invalidToolArtifact("artifacts");
  return response.artifacts.map((artifact, index) => validateToolArtifact(artifact, `artifacts[${index}]`));
}

export function parseToolArtifactResponse(payload: unknown): ToolArtifact {
  const response = isRecord(payload) ? payload : invalidToolArtifact("response");
  return validateToolArtifact(response.artifact, "artifact");
}

export function toolScope(projectId: string): string {
  const normalized = projectId.trim();
  if (!normalized) throw new Error("Un projet Studio est obligatoire pour enregistrer un résultat d’outil.");
  return normalized;
}

export function createToolRun(
  toolId: ToolId,
  context: ToolContext,
  inputFingerprints: string[] = [],
  settings: Record<string, string | number | boolean | null> = {},
): ToolRun {
  const now = new Date().toISOString();
  return {
    operationId: `tool-${crypto.randomUUID()}`,
    ownerKey: context.ownerKey,
    ownerGeneration: context.ownerGeneration,
    toolId,
    projectId: context.projectId,
    draftId: context.draftId,
    inputAssetIds: [],
    inputFingerprints,
    settings,
    status: "queued",
    outputIds: [],
    createdAt: now,
    updatedAt: now,
  };
}
