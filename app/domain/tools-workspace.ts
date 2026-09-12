export type ToolId =
  | "speech"
  | "captures"
  | "voice"
  | "capcut"
  | "reuse"
  | "comparison"
  | "motion"
  | "frame-animation";

export type ToolContextMode = "project" | "quick";

export type ToolContext = {
  projectId?: string;
  draftId?: string;
  mode: ToolContextMode;
};

export type MediaAssetKind = "video" | "audio" | "image" | "subtitle" | "document";

export type MediaAsset = {
  assetId: string;
  projectId?: string;
  name: string;
  kind: MediaAssetKind;
  fingerprint: string;
  metadata: Record<string, string | number | boolean | null>;
  storageRef: string;
  derivedAssetIds: string[];
  createdAt: string;
  updatedAt: string;
};

export type ToolRunStatus = "queued" | "running" | "completed" | "failed" | "cancelled";

export type ToolRun = {
  operationId: string;
  toolId: ToolId;
  projectId?: string;
  draftId?: string;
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

export type ToolArtifact = {
  artifactId: string;
  projectId?: string;
  toolId: ToolId;
  name: string;
  kind: ToolArtifactKind;
  mimeType: string;
  data: unknown;
  prompt?: string;
  metadata: Record<string, string | number | boolean | null>;
  createdAt: string;
  updatedAt: string;
};

export function toolScope(projectId?: string): string {
  return projectId?.trim() || "quick";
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
