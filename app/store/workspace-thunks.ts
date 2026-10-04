import { createAsyncThunk } from "@reduxjs/toolkit";
import {
  activeCapCutLinkRequirementError,
  archiveAfterCapCutDeletion,
  linkedCapCutDraftIds,
  type CapCutDraftLink,
  type ContentProductionProject,
} from "../domain/content-production";
import { mergeCapcutMedia, mergeToolMediaCatalog, type ContentMediaRecord } from "../domain/content-media";
import type { MediaAsset } from "../domain/tools-workspace";
import type { ThoughtTree } from "../domain/thought-tree";
import { productionWorkspace } from "../features/production/workspace-store";
import { workspaceSnapshotReceived } from "./workspace-slice";

export const readWorkspaceSnapshot = createAsyncThunk(
  "workspace/readSnapshot",
  async (_, { dispatch }) => {
    const snapshot = productionWorkspace.get();
    dispatch(workspaceSnapshotReceived(snapshot));
    return snapshot;
  },
);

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

export const patchProject = createAsyncThunk(
  "workspace/patchProject",
  async (payload: { projectId: string; patch: Partial<Omit<ContentProductionProject, "projectId">> }) => {
    const current = productionWorkspace.get().projects.find((project) => project.projectId === payload.projectId);
    if (!current) throw new Error(`Le projet Studio « ${payload.projectId} » est introuvable.`);
    const updated = { ...current, ...payload.patch, projectId: current.projectId };
    const linkError = activeCapCutLinkRequirementError(updated);
    if (linkError) throw new Error(linkError);
    productionWorkspace.setProjects((projects) => projects.map((project) => project.projectId === current.projectId
      ? { ...project, ...payload.patch, projectId: project.projectId }
      : project));
    return productionWorkspace.get();
  },
);

export const linkCapcutDraftAtomically = createAsyncThunk(
  "workspace/linkCapcutDraftAtomically",
  async (payload: {
    projectId: string;
    expectedStudioTitle: string;
    draft: CapCutDraftLink;
    visibleMedia?: ContentMediaRecord[];
  }) => {
    productionWorkspace.setProjects((projects) => {
      const current = projects.find((project) => project.projectId === payload.projectId);
      if (!current) throw new Error(`Le projet Studio « ${payload.projectId} » est introuvable ou n’est pas encore enregistré.`);
      if (current.archivedAt) throw new Error("Impossible de lier un brouillon CapCut à un projet Studio archivé.");
      if (current.title !== payload.expectedStudioTitle) {
        throw new Error("Le titre du projet Studio a changé pendant la liaison. Actualisez le projet puis recommencez.");
      }
      if (current.title !== payload.draft.label) {
        throw new Error(`Liaison refusée : le titre CapCut « ${payload.draft.label} » doit être exactement identique au titre Studio « ${current.title} ».`);
      }

      const targetLinks = linkedCapCutDraftIds(current);
      if (targetLinks.length > 1 || current.capcutDrafts.length > 1) {
        throw new Error("Le projet Studio contient déjà plusieurs liaisons CapCut. Corrigez-les explicitement avant de continuer.");
      }
      if (targetLinks.length === 1 && targetLinks[0] !== payload.draft.draftId) {
        throw new Error(`Le projet Studio « ${current.title} » est déjà lié à un autre projet CapCut. Détachez-le explicitement avant d’en choisir un autre.`);
      }

      const otherOwner = projects.find((project) => project.projectId !== current.projectId
        && linkedCapCutDraftIds(project).includes(payload.draft.draftId));
      if (otherOwner) {
        throw new Error(`Ce projet CapCut est déjà lié au projet Studio « ${otherOwner.title} ». Détachez-le explicitement avant de le déplacer.`);
      }

      const existing = current.capcutDrafts.find((draft) => draft.draftId === payload.draft.draftId);
      const canonicalLink = existing
        ? { ...existing, label: payload.draft.label, linkedAt: payload.draft.linkedAt, relation: existing.relation || payload.draft.relation }
        : payload.draft;
      const next: ContentProductionProject = {
        ...current,
        capcutDrafts: [canonicalLink],
        ...(payload.visibleMedia ? { media: mergeCapcutMedia(current.media, payload.visibleMedia) } : {}),
        updatedAt: payload.draft.linkedAt,
      };
      const linkError = activeCapCutLinkRequirementError(next);
      if (linkError) throw new Error(linkError);
      return projects.map((project) => project.projectId === current.projectId ? next : project);
    });
    const updatedProject = productionWorkspace.get().projects.find((project) => project.projectId === payload.projectId) || null;
    if (!updatedProject) throw new Error("La liaison CapCut n’a pas été enregistrée.");
    return updatedProject;
  },
);

export const replaceCapcutDraftAtomically = createAsyncThunk(
  "workspace/replaceCapcutDraftAtomically",
  async (payload: {
    projectId: string;
    previousDraftId: string;
    expectedPreviousLinkedAt: string;
    nextDraftId: string;
    expectedStudioTitle: string;
    nextLabel: string;
    projectPath: string;
    changedAt: string;
  }) => {
    productionWorkspace.setProjects((projects) => {
      const current = projects.find((project) => project.projectId === payload.projectId);
      if (!current) throw new Error(`Le projet Studio « ${payload.projectId} » est introuvable.`);
      if (current.archivedAt) throw new Error("Impossible de remplacer la liaison CapCut d’un projet Studio archivé.");
      if (current.title !== payload.expectedStudioTitle || current.title !== payload.nextLabel) {
        throw new Error("Le titre du projet Studio a changé pendant le remplacement ou ne correspond pas exactement au nouveau brouillon CapCut.");
      }

      const currentLinks = linkedCapCutDraftIds(current);
      if (currentLinks.length !== 1 || currentLinks[0] !== payload.previousDraftId) {
        throw new Error("La liaison CapCut source a changé pendant le remplacement. Actualisez le projet puis recommencez.");
      }
      const oldLink = current.capcutDrafts.find((draft) => draft.draftId === payload.previousDraftId);
      const oldLinkedAt = oldLink?.linkedAt
        || (current.comparison?.capcutDraftId === payload.previousDraftId
          ? current.comparison.capcutCreatedAt || current.updatedAt
          : "");
      if (oldLinkedAt !== payload.expectedPreviousLinkedAt) {
        throw new Error("La liaison CapCut source a été modifiée pendant le remplacement. Actualisez le projet puis recommencez.");
      }

      const otherOwner = projects.find((project) => project.projectId !== current.projectId
        && linkedCapCutDraftIds(project).includes(payload.nextDraftId));
      if (otherOwner) throw new Error(`La copie CapCut est déjà liée au projet Studio « ${otherOwner.title} ».`);

      const nextLink: CapCutDraftLink = {
        draftId: payload.nextDraftId,
        label: payload.nextLabel,
        linkedAt: payload.changedAt,
        relation: "created",
      };
      const comparison = current.comparison?.capcutDraftId === payload.previousDraftId
        ? {
            ...current.comparison,
            capcutDraftId: payload.nextDraftId,
            capcutProjectPath: payload.projectPath || current.comparison.capcutProjectPath,
            capcutCreatedAt: payload.changedAt,
            planStatus: "monté dans CapCut" as const,
          }
        : current.comparison;
      const next: ContentProductionProject = {
        ...current,
        capcutDrafts: [nextLink],
        comparison,
        updatedAt: payload.changedAt,
      };
      const linkError = activeCapCutLinkRequirementError(next);
      if (linkError) throw new Error(linkError);
      return projects.map((project) => project.projectId === current.projectId ? next : project);
    });
    const updatedProject = productionWorkspace.get().projects.find((project) => project.projectId === payload.projectId) || null;
    if (!updatedProject) throw new Error("Le remplacement du brouillon CapCut n’a pas été enregistré.");
    return updatedProject;
  },
);

export const archiveCapcutDraftIfStillMissing = createAsyncThunk(
  "workspace/archiveCapcutDraftIfStillMissing",
  async (payload: { projectId: string; draftId: string; availableDraftIds: string[]; inventoryCheckedAt: string; archivedAt: string }) => {
    productionWorkspace.setProjects((projects) => {
      if (payload.availableDraftIds.includes(payload.draftId)) return projects;
      const current = projects.find((project) => project.projectId === payload.projectId);
      if (!current || current.archivedAt || !linkedCapCutDraftIds(current).includes(payload.draftId)) return projects;
      const inventoryTime = Date.parse(payload.inventoryCheckedAt);
      const linkTime = current.capcutDrafts.find((draft) => draft.draftId === payload.draftId)?.linkedAt
        || (current.comparison?.capcutDraftId === payload.draftId ? current.comparison.capcutCreatedAt : "");
      const createdTime = Date.parse(linkTime || "");
      if (Number.isFinite(inventoryTime) && Number.isFinite(createdTime) && createdTime > inventoryTime) return projects;
      const archived = archiveAfterCapCutDeletion(current, payload.draftId, payload.archivedAt);
      if (!archived) return projects;
      return projects.map((project) => project.projectId === current.projectId ? archived : project);
    });
    const project = productionWorkspace.get().projects.find((item) => item.projectId === payload.projectId) || null;
    return project?.archivedAt === payload.archivedAt ? project : null;
  },
);

export const syncToolMediaCatalog = createAsyncThunk(
  "workspace/syncToolMediaCatalog",
  async (payload: { projectId: string; assets: MediaAsset[]; updatedAt: string }) => {
    productionWorkspace.setProjects((projects) => {
      const current = projects.find((project) => project.projectId === payload.projectId);
      if (!current) return projects;
      const media = mergeToolMediaCatalog(current.media, payload.assets, current.projectId, payload.updatedAt);
      const changed = media.length !== current.media.length || media.some((record, index) => {
        const previous = current.media[index];
        return !previous || previous.mediaId !== record.mediaId || previous.sourceRef !== record.sourceRef
          || previous.label !== record.label || previous.kind !== record.kind;
      });
      if (!changed) return projects;
      const next = { ...current, media, updatedAt: payload.updatedAt };
      return projects.map((project) => project.projectId === current.projectId ? next : project);
    });
    return productionWorkspace.get().projects.find((project) => project.projectId === payload.projectId) || null;
  },
);

function mergeEditedMedia(current: ContentMediaRecord[], base: ContentMediaRecord[], edited: ContentMediaRecord[]): ContentMediaRecord[] {
  const baseById = new Map(base.map((media) => [media.mediaId, media]));
  const editedById = new Map(edited.map((media) => [media.mediaId, media]));
  const currentById = new Map(current.map((media) => [media.mediaId, media]));
  const next = current.map((latest) => {
    const before = baseById.get(latest.mediaId);
    const requested = editedById.get(latest.mediaId);
    if (!before || !requested) return latest;
    const merged = { ...latest } as ContentMediaRecord;
    for (const key of Object.keys(requested) as Array<keyof ContentMediaRecord>) {
      if (key === "mediaId" || key === "updatedAt" || JSON.stringify(requested[key]) === JSON.stringify(before[key])) continue;
      if (JSON.stringify(latest[key]) !== JSON.stringify(before[key]) && JSON.stringify(latest[key]) !== JSON.stringify(requested[key])) {
        throw new Error(`Le média « ${latest.label} » a été modifié en parallèle. Actualisez le catalogue avant de réessayer.`);
      }
      Object.assign(merged, { [key]: requested[key] });
    }
    return merged;
  });
  for (const requested of edited) {
    if (!baseById.has(requested.mediaId) && !currentById.has(requested.mediaId)) next.push(requested);
  }
  return next;
}

export const saveProjectMediaEdits = createAsyncThunk(
  "workspace/saveProjectMediaEdits",
  async (payload: { projectId: string; baseMedia: ContentMediaRecord[]; editedMedia: ContentMediaRecord[]; updatedAt: string }) => {
    productionWorkspace.setProjects((projects) => {
      const current = projects.find((project) => project.projectId === payload.projectId);
      if (!current) throw new Error(`Le projet Studio « ${payload.projectId} » est introuvable.`);
      const next = { ...current, media: mergeEditedMedia(current.media, payload.baseMedia, payload.editedMedia), updatedAt: payload.updatedAt };
      return projects.map((project) => project.projectId === current.projectId ? next : project);
    });
    const updatedProject = productionWorkspace.get().projects.find((project) => project.projectId === payload.projectId) || null;
    if (!updatedProject) throw new Error("Le catalogue média n’a pas été enregistré.");
    return updatedProject;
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
