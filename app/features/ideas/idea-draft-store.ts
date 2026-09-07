"use client";

import { useEffect, useSyncExternalStore } from "react";
import {
  createIdeaDraft,
  DRAFT_FILE_LIMIT,
  parseIdeaDraft,
  type IdeaDraft,
} from "../../domain/idea-draft";
import {
  deleteDraftFile,
  readDraftFile,
  readDraftRecord,
  resetDraftStorageConnection,
  writeDraftFile,
  writeDraftRecord,
} from "../production/browser-drafts";

type DraftPending = { base: IdeaDraft | null; document: IdeaDraft; requestId: string };
type DraftConflict = { local: IdeaDraft; remote: IdeaDraft };
type CachedDrafts = { owner: string; drafts: IdeaDraft[]; pending: DraftPending[] };
export type DraftStoreState = {
  drafts: IdeaDraft[];
  owner: string;
  hydrated: boolean;
  phase: "loading" | "synced" | "saving" | "offline" | "conflict";
  error: string;
  cacheError: string;
  cacheRepairing: boolean;
  pending: number;
  conflicts: Record<string, DraftConflict>;
};

const initial: DraftStoreState = {
  drafts: [],
  owner: "",
  hydrated: false,
  phase: "loading",
  error: "",
  cacheError: "",
  cacheRepairing: false,
  pending: 0,
  conflicts: {},
};
let state = initial;
const listeners = new Set<() => void>();
const pending = new Map<string, DraftPending>();
const key = (id: string) => `draft:${id}`;
let started: Promise<void> | undefined;
let timer: ReturnType<typeof setTimeout> | undefined;
let flushing: Promise<void> | undefined;
let cacheQueue = Promise.resolve();
let cacheRepairTimer: ReturnType<typeof setTimeout> | undefined;
let cacheRepairAttempt = 0;
let networkListenersBound = false;
const CACHE_REPAIR_DELAYS = [2000, 7000, 20000] as const;

function emit(patch: Partial<DraftStoreState>) {
  state = { ...state, ...patch, pending: pending.size };
  listeners.forEach((listener) => listener());
}

function replace(draft: IdeaDraft) {
  const next = state.drafts.some((item) => item.draftId === draft.draftId)
    ? state.drafts.map((item) => item.draftId === draft.draftId ? draft : item)
    : [draft, ...state.drafts];
  emit({ drafts: next });
}

function sortDrafts(items: IdeaDraft[]) {
  return [...items].sort((a, b) => (b.pinned ? 1 : 0) - (a.pinned ? 1 : 0) || a.position - b.position || b.updatedAt.localeCompare(a.updatedAt));
}

function clearCacheRepairTimer() {
  if (!cacheRepairTimer) return;
  clearTimeout(cacheRepairTimer);
  cacheRepairTimer = undefined;
}

function cacheFailureMessage(error: unknown): string {
  if (error instanceof Error && error.message.trim()) return error.message.trim();
  return "La copie locale du navigateur est momentanément indisponible. Les données D1 restent accessibles.";
}

function scheduleCacheRepair() {
  if (!state.owner || cacheRepairAttempt >= CACHE_REPAIR_DELAYS.length) return;
  if (cacheRepairTimer) {
    if (!state.cacheRepairing) emit({ cacheRepairing: true });
    return;
  }
  const delay = CACHE_REPAIR_DELAYS[cacheRepairAttempt];
  cacheRepairAttempt += 1;
  emit({ cacheRepairing: true });
  cacheRepairTimer = setTimeout(() => {
    cacheRepairTimer = undefined;
    resetDraftStorageConnection();
    void cache();
  }, delay);
}

function markCacheFailure(error: unknown) {
  emit({ cacheError: cacheFailureMessage(error), cacheRepairing: false });
  scheduleCacheRepair();
}

async function cache() {
  if (!state.owner) return;
  const snapshot: CachedDrafts = { owner: state.owner, drafts: state.drafts, pending: [...pending.values()] };
  cacheQueue = cacheQueue
    .catch(() => undefined)
    .then(() => writeDraftRecord(`idea-drafts:${state.owner}`, structuredClone(snapshot)))
    .then(() => {
      cacheRepairAttempt = 0;
      clearCacheRepairTimer();
      if (state.cacheError || state.cacheRepairing)
        emit({ cacheError: "", cacheRepairing: false });
    })
    .catch((error) => markCacheFailure(error));
  return cacheQueue;
}

async function saveSnapshot(draft: IdeaDraft) {
  if (!state.owner || draft.revision === 0) return;
  const snapshotKey = `idea-draft-snapshots:${state.owner}:${draft.draftId}`;
  const existing = (await readDraftRecord<IdeaDraft[]>(snapshotKey)) || [];
  const next = [draft, ...existing.filter((item) => item.revision !== draft.revision)].slice(0, 20);
  await writeDraftRecord(snapshotKey, next);
}

function enqueue(document: IdeaDraft) {
  const id = document.draftId;
  const previous = state.drafts.find((draft) => draft.draftId === id) || null;
  const current = pending.get(key(id));
  if (current && JSON.stringify(current.document) === JSON.stringify(document)) return;
  const next = { base: current?.base ?? previous, document, requestId: crypto.randomUUID() };
  pending.set(key(id), next);
  replace(document);
  emit({ phase: Object.keys(state.conflicts).length ? "conflict" : "saving" });
  void saveSnapshot(document).catch(() => undefined);
  void cache();
  clearTimeout(timer);
  timer = setTimeout(() => void flush(), 250);
}

async function flushOne(item: DraftPending) {
  const isNew = !item.base && item.document.revision === 0;
  const endpoint = isNew ? "/api/idea-drafts" : `/api/idea-drafts/${encodeURIComponent(item.document.draftId)}`;
  const response = await fetch(endpoint, {
    method: isNew ? "POST" : "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ draft: item.document, requestId: item.requestId, expectedRevision: item.base?.revision ?? item.document.revision }),
  });
  const body = (await response.json()) as { draft?: unknown; current?: unknown; error?: string };
  if (response.status === 409 && body.current) {
    const remote = parseIdeaDraft(body.current);
    emit({ phase: "conflict", conflicts: { ...state.conflicts, [item.document.draftId]: { local: item.document, remote } }, error: body.error || "Conflit de sauvegarde." });
    return;
  }
  if (!response.ok || !body.draft) throw new Error(body.error || "Sauvegarde impossible.");
  const saved = parseIdeaDraft(body.draft);
  const current = pending.get(key(saved.draftId));
  if (current?.requestId === item.requestId) pending.delete(key(saved.draftId));
  replace(saved);
}

async function flush() {
  if (flushing || !state.owner || !pending.size) return flushing;
  flushing = (async () => {
    try {
      for (const item of [...pending.values()]) await flushOne(item);
      emit({ phase: Object.keys(state.conflicts).length ? "conflict" : "synced", error: "" });
      await cache();
    } catch (error) {
      emit({ phase: "offline", error: error instanceof Error ? error.message : "La sauvegarde est indisponible." });
      await cache();
    } finally {
      flushing = undefined;
      if (pending.size && state.phase !== "conflict") timer = setTimeout(() => void flush(), 15000);
    }
  })();
  return flushing;
}

function bindNetworkRecovery() {
  if (networkListenersBound || typeof window === "undefined") return;
  networkListenersBound = true;
  const retry = () => {
    started = undefined;
    void initialize().catch(() => undefined);
  };
  window.addEventListener("online", retry);
  window.addEventListener("focus", retry);
}

async function initialize() {
  if (started) return started;
  started = (async () => {
    try {
      const response = await fetch("/api/idea-drafts?includeArchived=true&includeDeleted=true", { cache: "no-store" });
      const body = (await response.json()) as { drafts?: unknown[]; ownerKey?: string; error?: string };
      if (!response.ok || !body.ownerKey || !Array.isArray(body.drafts)) throw new Error(body.error || "La boîte de brouillons est indisponible.");
      const owner = body.ownerKey;
      emit({ owner, drafts: sortDrafts(body.drafts.map(parseIdeaDraft)), hydrated: true, phase: "synced", error: "" });
      await writeDraftRecord("idea-drafts:last-owner", owner).catch((error) => markCacheFailure(error));
      const saved = await readDraftRecord<CachedDrafts>(`idea-drafts:${owner}`).catch((error) => {
        markCacheFailure(error);
        return undefined;
      });
      for (const draft of saved?.drafts || []) {
        const remote = state.drafts.find((item) => item.draftId === draft.draftId);
        const local = parseIdeaDraft(draft);
        if (!remote || draft.updatedAt > remote.updatedAt) {
          replace(local);
          if (remote && draft.updatedAt > remote.updatedAt) {
            pending.set(key(local.draftId), {
              base: remote,
              document: local,
              requestId: crypto.randomUUID(),
            });
          } else if (!remote && local.revision === 0) {
            pending.set(key(local.draftId), {
              base: null,
              document: local,
              requestId: crypto.randomUUID(),
            });
          }
        }
      }
      for (const item of saved?.pending || []) {
        const parsed = { base: item.base ? parseIdeaDraft(item.base) : null, document: parseIdeaDraft(item.document), requestId: item.requestId };
        pending.set(key(parsed.document.draftId), parsed);
        replace(parsed.document);
      }
      emit({ drafts: sortDrafts(state.drafts), phase: pending.size ? "saving" : "synced" });
      bindNetworkRecovery();
      await flush();
    } catch (error) {
      const message = error instanceof Error ? error.message : "La boîte de brouillons est indisponible.";
      const lastOwner = await readDraftRecord<string>("idea-drafts:last-owner").catch(() => undefined);
      const cached = lastOwner ? await readDraftRecord<CachedDrafts>(`idea-drafts:${lastOwner}`).catch(() => undefined) : undefined;
      if (cached) {
        const local = cached.drafts.map(parseIdeaDraft);
        const localById = new Map(local.map((draft) => [draft.draftId, draft]));
        cached.pending.forEach((item) => {
          const parsed = { base: item.base ? parseIdeaDraft(item.base) : null, document: parseIdeaDraft(item.document), requestId: item.requestId };
          pending.set(key(parsed.document.draftId), parsed);
          localById.set(parsed.document.draftId, parsed.document);
        });
        emit({ owner: cached.owner, drafts: sortDrafts([...localById.values()]), phase: "offline", hydrated: true, error: message });
      } else {
        emit({ phase: "offline", error: message, hydrated: true });
      }
      bindNetworkRecovery();
    }
  })();
  return started;
}

export const ideaDraftStore = {
  initialize,
  get: () => state,
  subscribe: (listener: () => void) => { listeners.add(listener); return () => listeners.delete(listener); },
  create(template: Parameters<typeof createIdeaDraft>[0] = "blank") {
    const draft = createIdeaDraft(template);
    enqueue(draft);
    return draft;
  },
  save(draft: IdeaDraft) { enqueue(parseIdeaDraft(draft)); },
  accept(draft: IdeaDraft) {
    const parsed = parseIdeaDraft(draft);
    pending.delete(key(parsed.draftId));
    replace(parsed);
    emit({ phase: "synced", error: "" });
    void cache();
  },
  async refresh() {
    started = undefined;
    await initialize();
  },
  async flush() { await initialize(); await flush(); },
  async retryLocalCache() {
    if (!state.owner) return;
    cacheRepairAttempt = 0;
    clearCacheRepairTimer();
    resetDraftStorageConnection();
    emit({ cacheRepairing: true });
    await cache();
  },
  async resolveConflict(draftId: string, preference: "local" | "remote") {
    const conflict = state.conflicts[draftId];
    if (!conflict) return;
    const draft = preference === "local" ? conflict.local : conflict.remote;
    pending.set(key(draftId), { base: preference === "local" ? conflict.remote : null, document: draft, requestId: crypto.randomUUID() });
    replace(draft);
    const conflicts = { ...state.conflicts };
    delete conflicts[draftId];
    emit({ conflicts, phase: "saving" });
    await cache();
    await flush();
  },
  async attachFile(draft: IdeaDraft, file: File) {
    if (file.size > DRAFT_FILE_LIMIT) throw new Error("Ce fichier dépasse la limite de 25 Mo.");
    const id = `attachment-${crypto.randomUUID()}`;
    const localKey = `idea-draft-file:${state.owner || "local"}:${draft.draftId}:${id}`;
    await writeDraftFile(localKey, file);
    const next = parseIdeaDraft({ ...draft, attachments: [...draft.attachments, { id, name: file.name, mime: file.type || "application/octet-stream", size: file.size, localKey, createdAt: new Date().toISOString() }] });
    enqueue(next);
    return next;
  },
  async readFile(draft: IdeaDraft, attachmentId: string) {
    const attachment = draft.attachments.find((item) => item.id === attachmentId);
    if (!attachment) return undefined;
    try {
      return await readDraftFile(attachment.localKey);
    } catch (error) {
      markCacheFailure(error);
      return undefined;
    }
  },
  async removeFile(draft: IdeaDraft, attachmentId: string) {
    const attachment = draft.attachments.find((item) => item.id === attachmentId);
    if (attachment) {
      try {
        await deleteDraftFile(attachment.localKey);
      } catch (error) {
        markCacheFailure(error);
      }
    }
    const next = parseIdeaDraft({ ...draft, attachments: draft.attachments.filter((item) => item.id !== attachmentId) });
    enqueue(next);
    return next;
  },
  async snapshots(draftId: string) {
    try {
      return (await readDraftRecord<IdeaDraft[]>(`idea-draft-snapshots:${state.owner}:${draftId}`)) || [];
    } catch (error) {
      markCacheFailure(error);
      return [];
    }
  },
  async restoreSnapshot(draft: IdeaDraft, snapshot: IdeaDraft) {
    const next = parseIdeaDraft({ ...snapshot, draftId: draft.draftId, revision: draft.revision, updatedAt: new Date().toISOString() });
    enqueue(next);
    return next;
  },
};

export function useIdeaDraftStore() {
  const snapshot = useSyncExternalStore(ideaDraftStore.subscribe, ideaDraftStore.get, () => initial);
  useEffect(() => { void ideaDraftStore.initialize(); }, []);
  return snapshot;
}
