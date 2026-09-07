import { createAsyncThunk } from "@reduxjs/toolkit";
import { ideaDraftStore } from "../features/ideas/idea-draft-store";
import { parseIdeaDraft, type IdeaDraft } from "../domain/idea-draft";
import type { ThoughtTree } from "../domain/thought-tree";

export const initializeIdeaDrafts = createAsyncThunk(
  "ideaDrafts/initialize",
  async () => {
    await ideaDraftStore.initialize();
    return ideaDraftStore.get();
  },
);

export const saveIdeaDraft = createAsyncThunk(
  "ideaDrafts/save",
  async (draft: IdeaDraft) => {
    ideaDraftStore.save(parseIdeaDraft(draft));
    return ideaDraftStore.get();
  },
);

export const createIdeaDraft = createAsyncThunk(
  "ideaDrafts/create",
  async (template: Parameters<typeof ideaDraftStore.create>[0] = "blank") => {
    const draft = ideaDraftStore.create(template);
    return { draft, state: ideaDraftStore.get() };
  },
);

export const acceptIdeaDraft = createAsyncThunk(
  "ideaDrafts/accept",
  async (draft: IdeaDraft) => {
    ideaDraftStore.accept(parseIdeaDraft(draft));
    return ideaDraftStore.get();
  },
);

export const flushIdeaDrafts = createAsyncThunk(
  "ideaDrafts/flush",
  async () => {
    await ideaDraftStore.flush();
    return ideaDraftStore.get();
  },
);

export const retryIdeaDraftCache = createAsyncThunk(
  "ideaDrafts/retryLocalCache",
  async () => {
    await ideaDraftStore.retryLocalCache();
    return ideaDraftStore.get();
  },
);

export const mergeIdeaDrafts = createAsyncThunk(
  "ideaDrafts/mergeRemote",
  async (payload: { draftId: string; ids: string[]; expectedRevisions: Record<string, number> }) => {
    const response = await fetch(`/api/idea-drafts/${encodeURIComponent(payload.draftId)}/merge`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        ids: payload.ids,
        expectedRevisions: payload.expectedRevisions,
        requestId: crypto.randomUUID(),
      }),
    });
    const body = await response.json() as { draft?: unknown; error?: string };
    if (!response.ok || !body.draft) throw new Error(body.error || "Fusion impossible.");
    return parseIdeaDraft(body.draft);
  },
);

export const promoteIdeaDraft = createAsyncThunk(
  "ideaDrafts/promoteRemote",
  async (payload: { draftId: string; expectedRevision: number }) => {
    const response = await fetch(`/api/idea-drafts/${encodeURIComponent(payload.draftId)}/promote`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ expectedRevision: payload.expectedRevision, requestId: crypto.randomUUID() }),
    });
    const body = await response.json() as { draft?: unknown; tree?: ThoughtTree; error?: string };
    if (!response.ok || !body.draft || !body.tree) throw new Error(body.error || "Transformation impossible.");
    return { draft: parseIdeaDraft(body.draft), tree: body.tree };
  },
);

export const importIdeaDrafts = createAsyncThunk(
  "ideaDrafts/importRemote",
  async (payload: { format: "md" | "json"; content: string }) => {
    const response = await fetch("/api/idea-drafts/import", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ...payload, requestId: crypto.randomUUID() }),
    });
    const body = await response.json() as { drafts?: unknown[]; error?: string };
    if (!response.ok || !Array.isArray(body.drafts)) {
      const error = new Error(body.error || "Import impossible.") as Error & { status?: number };
      error.status = response.status;
      throw error;
    }
    return body.drafts.map(parseIdeaDraft);
  },
);

export const resolveIdeaDraftConflict = createAsyncThunk(
  "ideaDrafts/resolveConflict",
  async (payload: { draftId: string; preference: "local" | "remote" }) => {
    await ideaDraftStore.resolveConflict(payload.draftId, payload.preference);
    return ideaDraftStore.get();
  },
);
