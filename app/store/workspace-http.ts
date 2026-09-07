import type { ContentProductionProject } from "../domain/content-production";

type WorkspaceResponse = { project: ContentProductionProject; error?: string };

async function readWorkspaceResponse(response: Response): Promise<WorkspaceResponse> {
  const body = await response.json() as WorkspaceResponse;
  if (!response.ok) throw new Error(body.error || "Action impossible.");
  return body;
}

export async function downloadWorkspaceArchive(input: {
  projectId: string;
  mode: "backup" | "capcut";
  partial: boolean;
  expectedRevision: number;
}): Promise<Blob> {
  const response = await fetch(`/api/content-production/projects/${encodeURIComponent(input.projectId)}/archive`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ mode: input.mode, partial: input.partial, expectedRevision: input.expectedRevision }),
  });
  if (!response.ok) await readWorkspaceResponse(response);
  return response.blob();
}

export async function restoreWorkspaceBackup(file: File): Promise<WorkspaceResponse> {
  return readWorkspaceResponse(await fetch("/api/content-production/restore", { method: "POST", body: file }));
}

export async function uploadWorkspaceMedia(input: {
  projectId: string;
  file: File;
  kind: "image" | "clip" | "final";
  revision: number;
  attemptId?: string;
  sceneId?: string;
}): Promise<WorkspaceResponse> {
  const params = new URLSearchParams({
    id: crypto.randomUUID(),
    kind: input.kind,
    revision: String(input.revision),
    ...(input.attemptId ? { attemptId: input.attemptId } : {}),
    ...(input.sceneId ? { sceneId: input.sceneId } : {}),
  });
  return readWorkspaceResponse(await fetch(`/api/content-production/projects/${encodeURIComponent(input.projectId)}/media?${params}`, {
    method: "POST",
    headers: { "X-File-Name": encodeURIComponent(input.file.name) },
    body: input.file,
  }));
}

