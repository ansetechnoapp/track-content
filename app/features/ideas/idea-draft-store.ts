"use client";

import { useEffect, useSyncExternalStore } from "react";
import {
  createIdeaDraft,
  DRAFT_FILE_LIMIT,
  parseIdeaDraft,
  type IdeaDraft,
} from "../../domain/idea-draft.ts";
import {
  deleteDraftFile,
  readDraftFile,
  readDraftRecord,
  resetDraftStorageConnection,
  writeDraftFile,
  writeDraftRecord,
} from "../production/browser-drafts.ts";

type DraftPending = { base: IdeaDraft | null; document: IdeaDraft; requestId: string };
type DraftConflict = { local: IdeaDraft; remote: IdeaDraft };
type CachedDrafts = { owner: string; drafts: IdeaDraft[]; pending: DraftPending[] };
export type ParsedCachedDrafts = { owner: string; drafts: IdeaDraft[]; pending: DraftPending[]; errors: string[] };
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
let initializationGeneration = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let flushing: Promise<void> | undefined;
let cacheQueue = Promise.resolve();
let lastOwnerQueue = Promise.resolve();
let cacheRepairTimer: ReturnType<typeof setTimeout> | undefined;
let cacheRepairAttempt = 0;
let networkListenersBound = false;
const CACHE_REPAIR_DELAYS = [2000, 7000, 20000] as const;

export function classifyCachedDraft(
  local: IdeaDraft,
  remote: IdeaDraft | undefined,
): "new" | "restore" | "conflict" | "orphan" | "ignore" {
  if (!remote) return local.revision === 0 ? "new" : "orphan";
  if (local.revision !== remote.revision) return "conflict";
  return local.updatedAt > remote.updatedAt ? "restore" : "ignore";
}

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
  if (typeof window !== "undefined") scheduleCacheRepair();
}

async function cache() {
  const owner = state.owner;
  if (!owner) return;
  const snapshot: CachedDrafts = structuredClone({ owner, drafts: state.drafts, pending: [...pending.values()] });
  cacheQueue = cacheQueue
    .catch(() => undefined)
    .then(async () => {
      if (state.owner !== owner) return;
      await writeDraftRecord(`idea-drafts:${owner}`, snapshot);
      if (state.owner !== owner) return;
      cacheRepairAttempt = 0;
      clearCacheRepairTimer();
      if (state.cacheError || state.cacheRepairing)
        emit({ cacheError: "", cacheRepairing: false });
    })
    .catch((error) => {
      if (state.owner === owner) markCacheFailure(error);
    });
  return cacheQueue;
}

function isCurrentInitialization(generation: number, owner?: string) {
  return generation === initializationGeneration && (!owner || state.owner === owner);
}

function persistLastOwner(owner: string, generation: number) {
  lastOwnerQueue = lastOwnerQueue
    .catch(() => undefined)
    .then(async () => {
      if (!isCurrentInitialization(generation, owner)) return;
      await writeDraftRecord("idea-drafts:last-owner", owner);
    });
  return lastOwnerQueue;
}

function parseCachedDraftEntry(value: unknown): IdeaDraft {
  if (!value || typeof value !== "object" || Array.isArray(value) || typeof (value as { draftId?: unknown }).draftId !== "string") {
    throw new Error("Une carte de la copie locale est illisible.");
  }
  return parseIdeaDraft(value);
}

export function parseCachedDraftRecord(value: unknown, expectedOwner?: string): ParsedCachedDrafts | null {
  if (value === undefined || value === null) return null;
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return { owner: "", drafts: [], pending: [], errors: ["La copie locale des brouillons a un format illisible."] };
  }
  const source = value as { owner?: unknown; drafts?: unknown; pending?: unknown };
  const owner = typeof source.owner === "string" ? source.owner : "";
  if (expectedOwner && owner && owner !== expectedOwner) return null;
  const errors: string[] = [];
  const drafts: IdeaDraft[] = [];
  const pendingDrafts: DraftPending[] = [];
  const draftIds = new Set<string>();

  if (!owner) errors.push("La copie locale des brouillons n’a pas de propriétaire valide.");
  if (!Array.isArray(source.drafts)) errors.push("La liste de cartes de la copie locale est illisible.");
  else {
    for (const item of source.drafts) {
      try {
        const draft = parseCachedDraftEntry(item);
        if (draftIds.has(draft.draftId)) throw new Error("La copie locale contient une carte en double.");
        draftIds.add(draft.draftId);
        drafts.push(draft);
      } catch (error) {
        errors.push(error instanceof Error ? error.message : "Une carte de la copie locale est illisible.");
      }
    }
  }

  if (!Array.isArray(source.pending)) errors.push("La file de sauvegarde locale est illisible.");
  else {
    const pendingIds = new Set<string>();
    for (const item of source.pending) {
      try {
        if (!item || typeof item !== "object" || Array.isArray(item)) throw new Error("Une sauvegarde locale en attente est illisible.");
        const pending = item as { base?: unknown; document?: unknown; requestId?: unknown };
        if (typeof pending.requestId !== "string" || !pending.requestId) throw new Error("Une sauvegarde locale n’a pas d’identifiant de requête valide.");
        const document = parseCachedDraftEntry(pending.document);
        const base = pending.base === null ? null : parseCachedDraftEntry(pending.base);
        if (base && base.draftId !== document.draftId) throw new Error("La sauvegarde locale associe deux cartes différentes.");
        if (pendingIds.has(document.draftId)) throw new Error("La file locale contient deux sauvegardes de la même carte.");
        pendingIds.add(document.draftId);
        pendingDrafts.push({ base, document, requestId: pending.requestId });
      } catch (error) {
        errors.push(error instanceof Error ? error.message : "Une sauvegarde locale en attente est illisible.");
      }
    }
  }

  return { owner, drafts, pending: pendingDrafts, errors };
}

async function saveSnapshot(draft: IdeaDraft) {
  const owner = state.owner;
  if (!owner || draft.revision === 0) return;
  const snapshotKey = `idea-draft-snapshots:${owner}:${draft.draftId}`;
  const existing = (await readDraftRecord<IdeaDraft[]>(snapshotKey)) || [];
  const next = [draft, ...existing.filter((item) => item.revision !== draft.revision)].slice(0, 20);
  if (state.owner !== owner) return;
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
  const owner = state.owner;
  void saveSnapshot(document).catch((error) => {
    if (state.owner === owner) markCacheFailure(error);
  });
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
    const current = pending.get(key(item.document.draftId));
    if (current?.requestId !== item.requestId) return;
    const remote = parseIdeaDraft(body.current);
    emit({ phase: "conflict", conflicts: { ...state.conflicts, [item.document.draftId]: { local: current.document, remote } }, error: body.error || "Conflit de sauvegarde." });
    return;
  }
  if (!response.ok || !body.draft) throw new Error(body.error || "Sauvegarde impossible.");
  const saved = parseIdeaDraft(body.draft);
  const draftKey = key(item.document.draftId);
  const current = pending.get(draftKey);
  if (current?.requestId === item.requestId) {
    pending.delete(draftKey);
    replace(saved);
    return;
  }
  if (current && JSON.stringify(current.base) === JSON.stringify(item.base)) {
    // A newer local edit was based on the version just accepted by D1. Move
    // its compare-and-swap base forward without replacing that newer document.
    pending.set(draftKey, { ...current, base: saved });
  }
}

async function flush() {
  if (flushing || !state.owner || !pending.size || state.phase === "conflict") return flushing;
  clearTimeout(timer);
  timer = undefined;
  flushing = (async () => {
    try {
      const attempted = new Set<string>();
      while (true) {
        const item = [...pending.values()].find((candidate) => !attempted.has(candidate.requestId));
        if (!item) break;
        attempted.add(item.requestId);
        await flushOne(item);
      }
      const hasConflict = Object.keys(state.conflicts).length > 0;
      emit({ phase: hasConflict ? "conflict" : pending.size ? "saving" : "synced", error: hasConflict ? state.error : "" });
      await cache();
    } catch (error) {
      emit({ phase: "offline", error: error instanceof Error ? error.message : "La sauvegarde est indisponible." });
      await cache();
    } finally {
      flushing = undefined;
      if (pending.size && state.phase !== "conflict") timer = setTimeout(() => void flush(), state.phase === "offline" ? 15000 : 250);
    }
  })();
  return flushing;
}

function bindNetworkRecovery() {
  if (networkListenersBound || typeof window === "undefined") return;
  networkListenersBound = true;
  const retry = () => {
    void startInitialization(true).catch(() => undefined);
  };
  window.addEventListener("online", retry);
  window.addEventListener("focus", retry);
}

function startInitialization(force: boolean) {
  if (!force && started) return started;
  const generation = ++initializationGeneration;
  started = (async () => {
    try {
      const response = await fetch("/api/idea-drafts?includeArchived=true&includeDeleted=true", { cache: "no-store" });
      if (!isCurrentInitialization(generation)) return;
      const body = (await response.json()) as { drafts?: unknown[]; ownerKey?: string; error?: string };
      if (!isCurrentInitialization(generation)) return;
      if (!response.ok || !body.ownerKey || !Array.isArray(body.drafts)) throw new Error(body.error || "La boîte de brouillons est indisponible.");
      const owner = body.ownerKey;
      if (state.owner && state.owner !== owner) {
        if (typeof window !== "undefined") window.location.reload();
        return;
      }
      emit({ owner, drafts: sortDrafts(body.drafts.map(parseIdeaDraft)), hydrated: true, phase: "synced", error: "" });
      await persistLastOwner(owner, generation).catch((error) => {
        if (isCurrentInitialization(generation, owner)) markCacheFailure(error);
      });
      if (!isCurrentInitialization(generation, owner)) return;
      const cached = await readDraftRecord<unknown>(`idea-drafts:${owner}`).catch((error) => {
        if (isCurrentInitialization(generation, owner)) markCacheFailure(error);
        return undefined;
      });
      if (!isCurrentInitialization(generation, owner)) return;
      const saved = parseCachedDraftRecord(cached, owner);
      if (saved?.errors.length) markCacheFailure(new Error(saved.errors.join(" ")));
      const cachedPending = saved?.owner === owner ? saved.pending : [];
      const cachedPendingIds = new Set(cachedPending.map((item) => item.document.draftId));
      const conflicts = { ...state.conflicts };
      let orphanedCacheDraft = false;
      for (const draft of saved?.owner === owner ? saved.drafts : []) {
        if (!isCurrentInitialization(generation, owner)) return;
        const local = parseIdeaDraft(draft);
        const id = key(local.draftId);
        if (cachedPendingIds.has(local.draftId) || pending.has(id)) continue;
        const remote = state.drafts.find((item) => item.draftId === local.draftId);
        switch (classifyCachedDraft(local, remote)) {
          case "new":
            pending.set(id, { base: null, document: local, requestId: crypto.randomUUID() });
            replace(local);
            break;
          case "restore":
            // Matching revisions prove which D1 version this local edit saw.
            pending.set(id, { base: remote!, document: local, requestId: crypto.randomUUID() });
            replace(local);
            break;
          case "conflict":
            // Keep both versions visible. Never silently reset the local base to current D1.
            replace(local);
            if (remote) conflicts[local.draftId] = { local, remote };
            break;
          case "orphan":
            // Preserve a non-new local copy if its D1 row disappeared; do not POST/PATCH it blindly.
            replace(local);
            orphanedCacheDraft = true;
            break;
          case "ignore":
            break;
        }
      }
      for (const parsed of cachedPending) {
        if (!isCurrentInitialization(generation, owner)) return;
        const id = key(parsed.document.draftId);
        if (pending.has(id)) {
          replace(pending.get(id)!.document);
          continue;
        }
        // Retain the exact base revision saved with this pending edit. flushOne
        // will let D1 report a conflict if the server has since advanced.
        pending.set(id, parsed);
        replace(parsed.document);
      }
      if (!isCurrentInitialization(generation, owner)) return;
      emit({
        drafts: sortDrafts(state.drafts),
        conflicts,
        phase: Object.keys(conflicts).length ? "conflict" : orphanedCacheDraft ? "offline" : pending.size ? "saving" : "synced",
        error: orphanedCacheDraft ? "Une copie locale existe pour une carte absente de D1. Elle est conservée sans écriture automatique." : "",
      });
      bindNetworkRecovery();
      if (!isCurrentInitialization(generation, owner)) return;
      await flush();
    } catch (error) {
      if (!isCurrentInitialization(generation)) return;
      const message = error instanceof Error ? error.message : "La boîte de brouillons est indisponible.";
      let cacheReadError: unknown;
      let lastOwner: string | undefined;
      try {
        const cachedOwner = await readDraftRecord<unknown>("idea-drafts:last-owner");
        if (cachedOwner !== undefined && cachedOwner !== null && typeof cachedOwner !== "string") {
          cacheReadError = new Error("Le propriétaire de la copie locale est illisible.");
        } else if (typeof cachedOwner === "string" && cachedOwner) {
          lastOwner = cachedOwner;
        }
      } catch (cacheError) {
        cacheReadError = cacheError;
      }
      if (cacheReadError !== undefined && isCurrentInitialization(generation)) markCacheFailure(cacheReadError);
      if (!isCurrentInitialization(generation)) return;
      let cached: unknown;
      if (lastOwner) {
        try {
          cached = await readDraftRecord<unknown>(`idea-drafts:${lastOwner}`);
        } catch (error) {
          cacheReadError = error;
        }
      }
      if (cacheReadError !== undefined && isCurrentInitialization(generation)) markCacheFailure(cacheReadError);
      if (!isCurrentInitialization(generation)) return;
      const saved = parseCachedDraftRecord(cached, lastOwner);
      if (saved?.errors.length) markCacheFailure(new Error(saved.errors.join(" ")));
      const needsCacheRepair = Boolean(lastOwner && (cacheReadError !== undefined || saved?.errors.length));
      if (saved && saved.owner === lastOwner) {
        if (state.owner && state.owner !== saved.owner) {
          if (typeof window !== "undefined") window.location.reload();
          return;
        }
        const local = saved.drafts;
        const localById = new Map(local.map((draft) => [draft.draftId, draft]));
        saved.pending.forEach((item) => {
          pending.set(key(item.document.draftId), item);
          localById.set(item.document.draftId, item.document);
        });
        emit({ owner: saved.owner, drafts: sortDrafts([...localById.values()]), phase: "offline", hydrated: true, error: message });
      } else {
        if (lastOwner && state.owner && state.owner !== lastOwner) {
          if (typeof window !== "undefined") window.location.reload();
          return;
        }
        emit({ ...(lastOwner ? { owner: lastOwner } : {}), phase: "offline", error: message, hydrated: true });
      }
      if (needsCacheRepair && typeof window !== "undefined") scheduleCacheRepair();
      bindNetworkRecovery();
    }
  })();
  return started;
}

function initialize() {
  return startInitialization(false);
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
    await startInitialization(true);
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
    const conflicts = { ...state.conflicts };
    delete conflicts[draftId];
    if (preference === "remote") {
      pending.delete(key(draftId));
      replace(conflict.remote);
      emit({ conflicts, phase: Object.keys(conflicts).length ? "conflict" : pending.size ? "saving" : "synced" });
      await cache();
      return;
    }
    pending.set(key(draftId), { base: conflict.remote, document: conflict.local, requestId: crypto.randomUUID() });
    replace(conflict.local);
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
