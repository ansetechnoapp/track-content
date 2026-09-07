"use client";

import { useEffect, useSyncExternalStore } from "react";
import {
  makeDefaultProductionProject,
  parseContentProductionProject,
  type ContentProductionProject,
} from "../../domain/content-production";
import {
  LUXURY_HOUSE_PROJECT_ID,
  makeLuxuryHouseMaquetteProject,
} from "../../domain/luxury-house-maquette";
import {
  initialThoughtTree,
  parseThoughtTree,
  type ThoughtTree,
} from "../../domain/thought-tree";
import { reconcileProduction } from "../../domain/production-workflow";
import { mergeDocuments, type MergeConflict } from "./merge-documents";
import {
  readDraftRecord,
  resetDraftStorageConnection,
  writeDraftRecord,
} from "./browser-drafts";

type ApiResult = {
  error?: string;
  current?: Document;
  project: ContentProductionProject;
  tree: ThoughtTree;
  projects: ContentProductionProject[];
  trees: ThoughtTree[];
  ownerKey: string;
};
type Document = ContentProductionProject | ThoughtTree;
type Kind = "project" | "idea";
type Draft = {
  kind: Kind;
  id: string;
  base: Document;
  document: Document;
  requestId: string;
};
type Conflict = { draft: Draft; remote: Document; fields: MergeConflict[] };
type SavedCache = {
  projects: ContentProductionProject[];
  trees: ThoughtTree[];
  drafts: Draft[];
  migrated: boolean;
};
export type WorkspaceState = {
  projects: ContentProductionProject[];
  trees: ThoughtTree[];
  owner: string;
  hydrated: boolean;
  phase: "loading" | "synced" | "saving" | "offline" | "conflict";
  error: string;
  cacheError: string;
  cacheRepairing: boolean;
  pending: number;
  conflicts: Record<string, Conflict>;
  migrationNote: string;
};
const initial: WorkspaceState = {
  projects: [],
  trees: [],
  owner: "",
  hydrated: false,
  phase: "loading",
  error: "",
  cacheError: "",
  cacheRepairing: false,
  pending: 0,
  conflicts: {},
  migrationNote: "",
};
let state = initial;
const listeners = new Set<() => void>();
const drafts = new Map<string, Draft>();
const key = (kind: Kind, id: string) => `${kind}:${id}`;
const docId = (doc: Document) =>
  "projectId" in doc ? doc.projectId : doc.ideaId;

function migrationFingerprint(document: Document): string {
  const comparable = JSON.parse(JSON.stringify(document)) as Record<string, unknown>;
  for (const field of ["projectId", "ideaId", "updatedAt", "revision", "archivedAt"])
    delete comparable[field];
  if (typeof comparable.title === "string")
    comparable.title = comparable.title.replace(/\s+· copie locale récupérée$/, "");
  return JSON.stringify(sortMigrationValue(comparable));
}

function sortMigrationValue(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortMigrationValue);
  if (!value || typeof value !== "object") return value;
  return Object.fromEntries(
    Object.entries(value as Record<string, unknown>)
      .sort(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0))
      .map(([key, nested]) => [key, sortMigrationValue(nested)]),
  );
}

function stableMigrationHash(value: string): string {
  let hash = 2166136261;
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index);
    hash = Math.imul(hash, 16777619);
  }
  return (hash >>> 0).toString(16).padStart(8, "0");
}

function recoveryId(kind: Kind, document: Document, fingerprint: string): string {
  const base = kind === "project"
    ? `${docId(document)}-recup-${stableMigrationHash(fingerprint)}`
    : `recup-${stableMigrationHash(fingerprint)}`;
  let candidate = base;
  let suffix = 2;
  while (listFor(kind).some((item) => docId(item) === candidate))
    candidate = `${base}-${suffix++}`;
  return candidate;
}

let started: Promise<void> | undefined;
let running: Promise<void> | undefined;
let timer: ReturnType<typeof setTimeout> | undefined;
let channel: BroadcastChannel | undefined;
let migrated = false;
let refreshing = false;
let savingCache = Promise.resolve();
let cacheRepairTimer: ReturnType<typeof setTimeout> | undefined;
let cacheRepairAttempt = 0;
const CACHE_REPAIR_DELAYS = [2000, 7000, 20000] as const;

function emit(patch: Partial<WorkspaceState>) {
  state = { ...state, ...patch, pending: drafts.size };
  for (const fn of listeners) fn();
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

async function repairBrowserCache(resetAttempts = false) {
  if (!state.owner) return;
  if (resetAttempts) cacheRepairAttempt = 0;
  clearCacheRepairTimer();
  resetDraftStorageConnection();
  emit({ cacheRepairing: true });
  await cache();
}

function listFor(kind: Kind): Document[] {
  return kind === "project" ? state.projects : state.trees;
}
function replace(kind: Kind, document: Document) {
  const list = listFor(kind),
    id = docId(document);
  const next = list.some((d) => docId(d) === id)
    ? list.map((d) => (docId(d) === id ? document : d))
    : [document, ...list];
  emit(
    kind === "project"
      ? { projects: next as ContentProductionProject[] }
      : { trees: next as ThoughtTree[] },
  );
}
function parse(kind: Kind, value: unknown): Document {
  const doc =
    kind === "project"
      ? parseContentProductionProject(value)
      : parseThoughtTree(value);
  if (!doc)
    throw new Error("Document illisible. Sa sauvegarde n’a pas été remplacée.");
  return doc;
}
async function cache() {
  if (!state.owner) return;
  const owner = state.owner;
  const snapshot: SavedCache = structuredClone({
    projects: state.projects,
    trees: state.trees,
    drafts: [...drafts.values()],
    migrated,
  });
  savingCache = savingCache
    .catch(() => undefined)
    .then(() => writeDraftRecord(`workspace:${owner}`, snapshot))
    .then(() => {
      cacheRepairAttempt = 0;
      clearCacheRepairTimer();
      if (state.cacheError || state.cacheRepairing)
        emit({ cacheError: "", cacheRepairing: false });
    })
    .catch((error) => markCacheFailure(error));
  return savingCache;
}
function announce(id: string) {
  channel?.postMessage({ id });
  try {
    localStorage.setItem(
      `track-production-notify:${state.owner}`,
      `${id}:${Date.now()}`,
    );
  } catch {
    /* BroadcastChannel and focus reload remain available. */
  }
}
function enqueue(kind: Kind, document: Document) {
  const id = docId(document),
    k = key(kind, id),
    previous = listFor(kind).find((d) => docId(d) === id);
  const existing = drafts.get(k);
  if (JSON.stringify(previous) === JSON.stringify(document)) return;
  const next =
    kind === "project"
      ? reconcileProduction(
          document as ContentProductionProject,
          previous as ContentProductionProject | undefined,
        )
      : document;
  drafts.set(k, {
    kind,
    id,
    base: existing?.base ?? previous ?? next,
    document: next,
    requestId: crypto.randomUUID(),
  });
  replace(kind, next);
  if(state.conflicts[k]) {
    const conflict=state.conflicts[k], draft=drafts.get(k)!;
    const merge=mergeDocuments(draft.base,draft.document,conflict.remote);
    emit({conflicts:{...state.conflicts,[k]:{...conflict,draft,fields:merge.conflicts}}});
  }
  emit({ phase: Object.keys(state.conflicts).length ? "conflict" : "saving" });
  void cache();
  schedule();
}
function schedule() {
  clearTimeout(timer);
  timer = setTimeout(() => {
    void flush();
  }, 1100);
}

async function saveOne(draft: Draft) {
  const url =
    draft.kind === "project"
      ? `/api/content-production/projects/${encodeURIComponent(draft.id)}`
      : "/api/ideas/trees";
  const response = await fetch(url, {
    method: "PUT",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      [draft.kind === "project" ? "project" : "tree"]: draft.document,
      requestId: draft.requestId,
    }),
  });
  const body = (await response.json()) as ApiResult;
  const k = key(draft.kind, draft.id);
  if (response.status === 409 && body.current) {
    const remote = parse(draft.kind, body.current),
      latest = drafts.get(k) ?? draft;
    const merge = mergeDocuments(latest.base, latest.document, remote);
    if (!merge.conflicts.length) {
      drafts.set(k, {
        ...latest,
        base: remote,
        document: merge.merged,
        requestId: crypto.randomUUID(),
      });
      replace(draft.kind, merge.merged);
      return;
    }
    emit({
      phase: "conflict",
      error: body.error,
      conflicts: {
        ...state.conflicts,
        [k]: { draft: latest, remote, fields: merge.conflicts },
      },
    });
    return;
  }
  if (!response.ok) throw new Error(body.error || "Sauvegarde indisponible.");
  const saved = parse(
    draft.kind,
    body[draft.kind === "project" ? "project" : "tree"],
  );
  const latest = drafts.get(k);
  if (latest?.requestId === draft.requestId) {
    drafts.delete(k);
    replace(draft.kind, saved);
  } else if (latest) {
    const merge = mergeDocuments(draft.document, latest.document, saved);
    drafts.set(k, {
      ...latest,
      base: saved,
      document: merge.merged,
      requestId: crypto.randomUUID(),
    });
    replace(draft.kind, merge.merged);
  }
  announce(draft.id);
}
async function flush() {
  if (running) return running;
  running = (async () => {
    if (!state.hydrated || !state.owner) return;
    try {
      let processed = 0;
      while (processed++ < 30) {
        const next = [...drafts.values()].find(
          (d) => !state.conflicts[key(d.kind, d.id)],
        );
        if (!next) break;
        await saveOne(next);
        await cache();
      }
      emit({
        phase: Object.keys(state.conflicts).length
          ? "conflict"
          : drafts.size
            ? "saving"
            : "synced",
        error: Object.keys(state.conflicts).length ? state.error : "",
      });
    } catch (error) {
      emit({
        phase: "offline",
        error:
          error instanceof Error ? error.message : "Sauvegarde indisponible.",
      });
      await cache();
    }
  })().finally(() => {
    running = undefined;
    if (state.phase === "saving" && drafts.size) schedule();
  });
  return running;
}

async function refresh() {
  if (!state.hydrated || refreshing) return;
  refreshing = true;
  try {
    const responses = await Promise.all([
      fetch("/api/content-production/projects?includeArchived=true", {
        cache: "no-store",
      }),
      fetch("/api/ideas/trees", { cache: "no-store" }),
    ]);
    if (responses.some((r) => !r.ok)) return;
    const [p, t] = await Promise.all(
      responses.map(async (r) => (await r.json()) as ApiResult),
    );
    if (p.ownerKey !== state.owner || t.ownerKey !== state.owner) {
      window.location.reload();
      return;
    }
    for (const [kind, values] of [
      ["project", p.projects],
      ["idea", t.trees],
    ] as const)
      for (const raw of values) {
        const remote = parse(kind, raw),
          k = key(kind, docId(remote)),
          draft = drafts.get(k);
        if (!draft) replace(kind, remote);
        else if (remote.revision !== draft.base.revision) {
          const merge = mergeDocuments(draft.base, draft.document, remote);
          if (merge.conflicts.length)
            emit({
              phase: "conflict",
              conflicts: {
                ...state.conflicts,
                [k]: { draft, remote, fields: merge.conflicts },
              },
            });
          else {
            drafts.set(k, {
              ...draft,
              base: remote,
              document: merge.merged,
              requestId: crypto.randomUUID(),
            });
            replace(kind, merge.merged);
          }
        }
      }
    await cache();
  } catch {
    /* Existing data and unsaved drafts stay visible. */
  } finally {
    refreshing = false;
  }
}

async function initialize() {
  if (started) return started;
  started = (async () => {
    try {
      const responses = await Promise.all([
        fetch("/api/content-production/projects?includeArchived=true", {
          cache: "no-store",
        }),
        fetch("/api/ideas/trees", { cache: "no-store" }),
      ]);
      const [p, t] = await Promise.all(
        responses.map(async (r) => (await r.json()) as ApiResult),
      );
      if (
        responses.some((r) => !r.ok) ||
        !p.ownerKey ||
        p.ownerKey !== t.ownerKey
      )
        throw new Error(
          p.error || t.error || "Connexion à la base indisponible.",
        );
      emit({
        owner: p.ownerKey,
        projects: p.projects.map(
          (v: unknown) => parse("project", v) as ContentProductionProject,
        ),
        trees: t.trees.map((v: unknown) => parse("idea", v) as ThoughtTree),
      });
      // The server data is enough to render the workspace. Do not make the
      // whole studio wait for a browser cache that can be blocked by another
      // tab or unavailable in a restricted browser context.
      emit({ hydrated: true, phase: "synced" });
      let saved: SavedCache | undefined;
      try {
        saved = await readDraftRecord<SavedCache>(`workspace:${state.owner}`);
      } catch (error) {
        markCacheFailure(error);
      }
      migrated = saved?.migrated ?? false;
      for (const draft of Array.isArray(saved?.drafts) ? saved.drafts : []) {
        try {
          const doc = parse(draft.kind, draft.document);
          drafts.set(key(draft.kind, draft.id), { ...draft, document: doc });
          replace(draft.kind, doc);
        } catch {
          emit({
            cacheError:
              "Un brouillon local illisible a été ignoré. Les données D1 restent accessibles.",
          });
        }
      }
      // Legacy unscoped caches are only auto-imported for the explicitly local identity.
      if (!migrated && state.owner === "local-dev-user") {
        let recovered = 0;
        for (const [kind, storageKey] of [
          ["project", "track-content-production-studio-v1"],
          ["idea", "track-content-v3-thought-tree-v1"],
        ] as const) {
          let raw: string | null;
          try {
            raw = localStorage.getItem(storageKey);
          } catch {
            emit({
              migrationNote:
                "L’ancien stockage navigateur est inaccessible. Aucun contenu existant n’a été supprimé.",
            });
            continue;
          }
          if (!raw) continue;
          let values;
          try {
            values = JSON.parse(raw);
            if (kind === "project" && !Array.isArray(values))
              throw new Error("Invalid legacy list");
          } catch {
            emit({
              migrationNote:
                "Une ancienne sauvegarde est illisible et a été conservée sans modification.",
            });
            continue;
          }
          for (const item of kind === "project" ? values : [values]) {
            let doc: Document;
            try {
              doc = parse(kind, item);
            } catch {
              emit({
                migrationNote:
                  "Un ancien dossier est illisible et reste dans sa sauvegarde d’origine.",
              });
              continue;
            }
            const fingerprint = migrationFingerprint(doc);
            if (listFor(kind).some((existing) => migrationFingerprint(existing) === fingerprint))
              continue;
            const remote = listFor(kind).find((d) => docId(d) === docId(doc));
            if (remote) {
              if (kind === "project")
                doc = {
                  ...doc,
                  projectId: recoveryId(kind, doc, fingerprint),
                  revision: 0,
                  origin: null,
                  title: `${(doc as ContentProductionProject).title} · copie locale récupérée`,
                  // This is a new Studio identity with a new title. It must
                  // never inherit the original project's CapCut relationship
                  // or compete with the original for the same draft.
                  capcutDrafts: [],
                  comparison: (doc as ContentProductionProject).comparison
                    ? {
                        ...(doc as ContentProductionProject).comparison!,
                        planStatus: "brouillon",
                        capcutProjectPath: "",
                        capcutDraftId: "",
                        capcutCreatedAt: "",
                        capcutTimelineProfile: undefined,
                      }
                    : null,
                } as ContentProductionProject;
              else
                doc = {
                  ...doc,
                  ideaId: recoveryId(kind, doc, fingerprint),
                  revision: 0,
                } as ThoughtTree;
            }
            enqueue(kind, doc);
            recovered++;
          }
        }
        migrated = true;
        if (recovered)
          emit({
            migrationNote: `${recovered} dossier(s) repris du navigateur. Les anciennes sauvegardes n’ont pas été supprimées.`,
          });
      }
      if (!state.projects.length)
        enqueue("project", makeDefaultProductionProject());
      if (!state.projects.some((project) => project.projectId === LUXURY_HOUSE_PROJECT_ID))
        enqueue("project", makeLuxuryHouseMaquetteProject());
      if (!state.trees.length)
        enqueue("idea", structuredClone(initialThoughtTree));
      if (typeof BroadcastChannel !== "undefined") {
        channel = new BroadcastChannel(`track-production:${state.owner}`);
        channel.onmessage = () => {
          void refresh();
        };
      }
      window.addEventListener("storage", (e) => {
        if (e.key === `track-production-notify:${state.owner}`) void refresh();
      });
      window.addEventListener("focus", () => {
        void refresh().then(flush);
        if (state.cacheError) void repairBrowserCache(true);
      });
      window.addEventListener("online", () => {
        void refresh().then(flush);
        if (state.cacheError) void repairBrowserCache(true);
      });
      window.addEventListener("beforeunload", (e) => {
        if (drafts.size) {
          e.preventDefault();
          e.returnValue = "";
        }
      });
      window.setInterval(() => {
        if (drafts.size && state.phase === "offline") void flush();
      }, 15000);
      await refresh();
      await flush();
      await cache();
    } catch (error) {
      emit({
        hydrated: true,
        phase: "offline",
        error:
          error instanceof Error ? error.message : "Restauration impossible.",
      });
      // Never read another user's cache before the server has established identity.
      started = undefined;
    }
  })();
  return started;
}

export const productionWorkspace = {
  initialize,
  refresh,
  get: () => state,
  subscribe: (fn: () => void) => {
    listeners.add(fn);
    return () => {
      listeners.delete(fn);
    };
  },
  setProjects(
    update:
      | ContentProductionProject[]
      | ((current: ContentProductionProject[]) => ContentProductionProject[]),
  ) {
    const next = typeof update === "function" ? update(state.projects) : update;
    for (const project of next)
      if (
        project !==
        state.projects.find((p) => p.projectId === project.projectId)
      )
        enqueue("project", project);
  },
  saveTree(tree: ThoughtTree) {
    enqueue("idea", tree);
  },
  async flushDocument(kind: Kind, id: string) {
    await initialize();
    await flush();
    if (drafts.has(key(kind, id)))
      throw new Error(
        state.error || "Enregistre ou résous le conflit avant cette action.",
      );
  },
  async retry() {
    if (!state.hydrated) return initialize();
    await refresh();
    await flush();
    await repairBrowserCache(true);
  },
  async resolveConflict(k: string, preference: "local" | "remote") {
    const conflict = state.conflicts[k];
    if (!conflict) return;
    const latest=drafts.get(k)??conflict.draft;
    try { await writeDraftRecord(`recovery:${state.owner}:${Date.now()}`, {...conflict,draft:latest}); }
    catch { emit({cacheError:"La copie locale du conflit est indisponible. Le choix reste enregistré côté serveur ; télécharge le JSON pour conserver les autres brouillons."}); }
    const merge = mergeDocuments(
      latest.base,
      latest.document,
      conflict.remote,
      preference,
    );
    drafts.set(k, {
      ...latest,
      base: conflict.remote,
      document: merge.merged,
      requestId: crypto.randomUUID(),
    });
    const conflicts = { ...state.conflicts };
    delete conflicts[k];
    emit({ conflicts });
    replace(conflict.draft.kind, merge.merged);
    await cache();
    await flush();
  },
  recovery() {
    return JSON.stringify(
      {
        schemaVersion: 1,
        exportedAt: new Date().toISOString(),
        projects: state.projects,
        trees: state.trees,
        pendingDrafts: [...drafts.values()],
        conflicts: state.conflicts,
      },
      null,
      2,
    );
  },
  acceptProject(project: ContentProductionProject) {
    if (!drafts.has(key("project", project.projectId)))
      replace("project", project);
    announce(project.projectId);
    void cache();
  },
  acceptTree(tree: ThoughtTree) {
    if (!drafts.has(key("idea", tree.ideaId))) replace("idea", tree);
    announce(tree.ideaId);
    void cache();
  },
  async command(projectId: string, command: Record<string, unknown>) {
    await this.flushDocument("project", projectId);
    const project = state.projects.find((p) => p.projectId === projectId);
    if (!project) throw new Error("Projet introuvable.");
    const response = await fetch(
      `/api/content-production/projects/${encodeURIComponent(projectId)}/commands`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          expectedRevision: project.revision,
          command: { ...command, id: command.id ?? crypto.randomUUID() },
        }),
      },
    );
    const body = (await response.json()) as ApiResult;
    if (!response.ok) {
      await refresh();
      throw new Error(body.error || "Action non enregistrée.");
    }
    this.acceptProject(
      parse("project", body.project) as ContentProductionProject,
    );
    return body.project as ContentProductionProject;
  },
};

export function useProductionWorkspace() {
  const snapshot = useSyncExternalStore(
    productionWorkspace.subscribe,
    productionWorkspace.get,
    () => initial,
  );
  useEffect(() => {
    void productionWorkspace.initialize();
  }, []);
  return snapshot;
}

export function downloadTextFile(
  name: string,
  text: string,
  type = "application/json",
) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
