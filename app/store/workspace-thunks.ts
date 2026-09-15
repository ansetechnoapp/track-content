import { createAsyncThunk } from "@reduxjs/toolkit";
import { activeCapCutLinkRequirementError, type ContentProductionProject } from "../domain/content-production";
import type { ThoughtTree } from "../domain/thought-tree";
import { productionWorkspace } from "../features/production/workspace-store";

export const initializeWorkspace = createAsyncThunk(
  "workspace/initialize",
  async () => {
    await productionWorkspace.initialize();
    return productionWorkspace.get();
  },
);

export const refreshWorkspace = createAsyncThunk(
  "workspace/refresh",
  async () => {
    await productionWorkspace.refresh();
    return productionWorkspace.get();
  },
);

export const saveProject = createAsyncThunk(
  "workspace/saveProject",
  async (project: ContentProductionProject) => {
    const linkError = activeCapCutLinkRequirementError(project);
    if (linkError) throw new Error(linkError);
    productionWorkspace.setProjects((projects) => projects.map((current) =>
      current.projectId === project.projectId ? project : current,
    ));
    return productionWorkspace.get();
  },
);

export const upsertProject = createAsyncThunk(
  "workspace/upsertProject",
  async (project: ContentProductionProject) => {
    const linkError = activeCapCutLinkRequirementError(project);
    if (linkError) throw new Error(linkError);
    productionWorkspace.setProjects((projects) => projects.some((current) => current.projectId === project.projectId)
      ? projects.map((current) => current.projectId === project.projectId ? project : current)
      : [project, ...projects]);
    return productionWorkspace.get();
  },
);

export const acceptProject = createAsyncThunk(
  "workspace/acceptProject",
  async (project: ContentProductionProject) => {
    productionWorkspace.acceptProject(project);
    return productionWorkspace.get();
  },
);

export const acceptTree = createAsyncThunk(
  "workspace/acceptTree",
  async (tree: ThoughtTree) => {
    productionWorkspace.acceptTree(tree);
    return productionWorkspace.get();
  },
);

export const saveTree = createAsyncThunk(
  "workspace/saveTree",
  async (tree: ThoughtTree) => {
    productionWorkspace.saveTree(tree);
    return productionWorkspace.get();
  },
);

export const flushWorkspaceDocument = createAsyncThunk(
  "workspace/flushDocument",
  async (payload: { kind: "project" | "idea"; id: string }) => {
    await productionWorkspace.flushDocument(payload.kind, payload.id);
    return productionWorkspace.get();
  },
);

export const retryWorkspace = createAsyncThunk(
  "workspace/retry",
  async () => {
    await productionWorkspace.retry();
    return productionWorkspace.get();
  },
);

export const resolveWorkspaceConflict = createAsyncThunk(
  "workspace/resolveConflict",
  async (payload: { key: string; preference: "local" | "remote" }) => {
    await productionWorkspace.resolveConflict(payload.key, payload.preference);
    return productionWorkspace.get();
  },
);

export const runWorkspaceCommand = createAsyncThunk(
  "workspace/runCommand",
  async (payload: { projectId: string; command: Record<string, unknown> }) => {
    await productionWorkspace.command(payload.projectId, payload.command);
    return productionWorkspace.get();
  },
);

export const promoteWorkspaceIdea = createAsyncThunk(
  "workspace/promoteIdea",
  async (payload: { ideaId: string; variantId?: string; expectedRevision: number; targetProjectId?: string }) => {
    const response = await fetch(`/api/ideas/trees/${encodeURIComponent(payload.ideaId)}/promote`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ variantId: payload.variantId, expectedRevision: payload.expectedRevision, targetProjectId: payload.targetProjectId || undefined }),
    });
    const body = (await response.json()) as { project?: ContentProductionProject; error?: string };
    if (!response.ok || !body.project) throw new Error(body.error || "Transfert impossible.");
    productionWorkspace.acceptProject(body.project);
    return productionWorkspace.get();
  },
);

export const createWorkspaceRecovery = createAsyncThunk(
  "workspace/createRecovery",
  async () => productionWorkspace.recovery(),
);

export const restoreWorkspaceText = createAsyncThunk(
  "workspace/restoreText",
  async (content: string) => {
    const response = await fetch("/api/content-production/restore-text", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: content,
    });
    const body = await response.json() as { projects?: ContentProductionProject[]; trees?: ThoughtTree[]; error?: string };
    if (!response.ok) throw new Error(body.error || "Récupération impossible.");
    return { projects: body.projects || [], trees: body.trees || [] };
  },
);

export const loadWorkspaceHistory = createAsyncThunk(
  "workspace/loadHistory",
  async (projectId: string) => {
    const response = await fetch(`/api/content-production/projects/${encodeURIComponent(projectId)}/history`);
    const body = await response.json() as { revisions?: Array<{ revision: number; createdAt: string }>; error?: string };
    if (!response.ok) throw new Error(body.error || "Historique indisponible.");
    return body.revisions || [];
  },
);

export const loadWorkspaceHistorySnapshot = createAsyncThunk(
  "workspace/loadHistorySnapshot",
  async (payload: { projectId: string; revision: number }) => {
    const response = await fetch(`/api/content-production/projects/${encodeURIComponent(payload.projectId)}/history?revision=${payload.revision}`);
    const body = await response.json() as { project?: ContentProductionProject; error?: string };
    if (!response.ok || !body.project) throw new Error(body.error || "Révision indisponible.");
    return body;
  },
);
