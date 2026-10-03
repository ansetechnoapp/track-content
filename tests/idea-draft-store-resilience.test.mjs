import assert from "node:assert/strict";
import test from "node:test";
import { createIdeaDraft } from "../app/domain/idea-draft.ts";
import { resetDraftStorageConnection } from "../app/features/production/browser-drafts.ts";
import { parseCachedDraftRecord } from "../app/features/ideas/idea-draft-store.ts";

function response(status, body) {
  return { ok: status >= 200 && status < 300, status, json: async () => body };
}

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => { resolve = res; reject = rej; });
  return { promise, resolve, reject };
}

function fixtureDraft(overrides = {}) {
  const now = "2026-10-03T10:00:00.000Z";
  return {
    ...createIdeaDraft("blank"),
    draftId: "draft-race-fixture",
    title: "Version D1",
    revision: 1,
    createdAt: now,
    updatedAt: now,
    ...overrides,
  };
}

function installIndexedDb({ failOpen = false, failWriteKey = null, seed = {} } = {}) {
  const stores = new Map(Object.entries(seed));
  let db;
  const makeStore = (name) => {
    if (!stores.has(name)) stores.set(name, new Map());
    return stores.get(name);
  };
  class FakeDatabase {
    objectStoreNames = { contains: (name) => stores.has(name) };
    createObjectStore(name) { makeStore(name); }
    close() {}
    transaction(name) {
      const values = makeStore(name);
      const tx = { error: null, oncomplete: null, onerror: null, onabort: null };
      tx.objectStore = () => ({
        get(key) {
          const request = { result: undefined, error: null, onsuccess: null, onerror: null };
          setTimeout(() => {
            request.result = values.get(key);
            request.onsuccess?.();
            tx.oncomplete?.();
          }, 0);
          return request;
        },
        put(value, key) {
          setTimeout(() => {
            if (failWriteKey && failWriteKey(String(key))) {
              tx.error = new Error("Fixture IndexedDB : quota dépassé");
              tx.onerror?.();
              tx.onabort?.();
              return;
            }
            values.set(key, structuredClone(value));
            tx.oncomplete?.();
          }, 0);
        },
        delete(key) {
          setTimeout(() => {
            values.delete(key);
            tx.oncomplete?.();
          }, 0);
        },
      });
      return tx;
    }
  }
  const previous = Object.getOwnPropertyDescriptor(globalThis, "indexedDB");
  Object.defineProperty(globalThis, "indexedDB", {
    configurable: true,
    value: {
      open() {
        const request = { result: null, error: null, onupgradeneeded: null, onsuccess: null, onerror: null, onblocked: null };
        setTimeout(() => {
          if (failOpen) {
            request.error = new Error("Fixture IndexedDB indisponible");
            request.onerror?.();
            return;
          }
          db ??= new FakeDatabase();
          request.result = db;
          request.onupgradeneeded?.();
          request.onsuccess?.();
        }, 0);
        return request;
      },
    },
  });
  return () => {
    resetDraftStorageConnection();
    if (previous) Object.defineProperty(globalThis, "indexedDB", previous);
    else Reflect.deleteProperty(globalThis, "indexedDB");
  };
}

function installFetch(fetcher) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, "fetch");
  Object.defineProperty(globalThis, "fetch", { configurable: true, value: fetcher });
  return () => {
    if (previous) Object.defineProperty(globalThis, "fetch", previous);
    else Reflect.deleteProperty(globalThis, "fetch");
  };
}

function installWindow() {
  const previous = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", { configurable: true, value: { addEventListener() {}, location: { reload() {} } } });
  return () => {
    if (previous) Object.defineProperty(globalThis, "window", previous);
    else Reflect.deleteProperty(globalThis, "window");
  };
}

async function importFreshStore() {
  return import(`../app/features/ideas/idea-draft-store.ts?case=${crypto.randomUUID()}`);
}

test("une édition lente conserve la dernière version et la rebascule sur la révision D1 acceptée", async (t) => {
  const restoreDb = installIndexedDb();
  const serverDraft = fixtureDraft();
  const firstStarted = deferred();
  const releaseFirst = deferred();
  let patchCount = 0;
  let secondExpectedRevision;
  const restoreFetch = installFetch(async (url, init = {}) => {
    if (String(url).startsWith("/api/idea-drafts?")) return response(200, { ownerKey: "owner-a", drafts: [serverDraft] });
    patchCount += 1;
    const body = JSON.parse(init.body);
    if (patchCount === 1) {
      firstStarted.resolve(body);
      return releaseFirst.promise;
    }
    secondExpectedRevision = body.expectedRevision;
    return response(200, { draft: { ...body.draft, revision: 3, updatedAt: "2026-10-03T10:00:03.000Z" } });
  });
  t.after(() => { restoreFetch(); restoreDb(); });

  const { ideaDraftStore } = await importFreshStore();
  await ideaDraftStore.initialize();
  const first = { ...serverDraft, title: "Édition en cours", updatedAt: "2026-10-03T10:00:01.000Z" };
  ideaDraftStore.save(first);
  const saving = ideaDraftStore.flush();
  await firstStarted.promise;
  ideaDraftStore.save({ ...first, title: "Édition la plus récente", updatedAt: "2026-10-03T10:00:02.000Z" });
  releaseFirst.resolve(response(200, { draft: { ...first, revision: 2 } }));
  await saving;

  assert.equal(patchCount, 2);
  assert.equal(secondExpectedRevision, 2);
  assert.equal(ideaDraftStore.get().pending, 0);
  assert.equal(ideaDraftStore.get().phase, "synced");
  assert.equal(ideaDraftStore.get().drafts[0]?.title, "Édition la plus récente");
  assert.equal(ideaDraftStore.get().drafts[0]?.revision, 3);
});

test("un 409 obsolète ne remplace pas la dernière édition et le conflit porte sur sa valeur", async (t) => {
  const restoreDb = installIndexedDb();
  const serverDraft = fixtureDraft();
  const firstStarted = deferred();
  const releaseFirst = deferred();
  const remote = { ...serverDraft, title: "Version distante", revision: 2, updatedAt: "2026-10-03T10:01:00.000Z" };
  let patchCount = 0;
  const restoreFetch = installFetch(async (url, init = {}) => {
    if (String(url).startsWith("/api/idea-drafts?")) return response(200, { ownerKey: "owner-a", drafts: [serverDraft] });
    patchCount += 1;
    const body = JSON.parse(init.body);
    if (patchCount === 1) {
      firstStarted.resolve(body);
      return releaseFirst.promise;
    }
    return response(409, { current: remote, error: "Révision distante plus récente." });
  });
  t.after(() => { restoreFetch(); restoreDb(); });

  const { ideaDraftStore } = await importFreshStore();
  await ideaDraftStore.initialize();
  const first = { ...serverDraft, title: "Ancienne édition locale", updatedAt: "2026-10-03T10:00:01.000Z" };
  ideaDraftStore.save(first);
  const saving = ideaDraftStore.flush();
  await firstStarted.promise;
  const latest = { ...first, title: "Dernière édition locale", updatedAt: "2026-10-03T10:00:02.000Z" };
  ideaDraftStore.save(latest);
  releaseFirst.resolve(response(409, { current: remote, error: "Révision distante plus récente." }));
  await saving;

  const state = ideaDraftStore.get();
  assert.equal(patchCount, 2);
  assert.equal(state.phase, "conflict");
  assert.equal(state.drafts[0]?.title, latest.title);
  assert.equal(state.conflicts[serverDraft.draftId]?.local.title, latest.title);
  assert.equal(state.conflicts[serverDraft.draftId]?.remote.title, remote.title);
});

test("D1 et IndexedDB indisponibles gardent les deux erreurs; cache réellement absent garde seulement l’erreur D1", async (t) => {
  const restoreDb = installIndexedDb({ failOpen: true });
  const restoreFetch = installFetch(async () => { throw new Error("D1 indisponible"); });
  t.after(() => { restoreFetch(); restoreDb(); });

  const { ideaDraftStore } = await importFreshStore();
  await ideaDraftStore.initialize();
  assert.equal(ideaDraftStore.get().phase, "offline");
  assert.match(ideaDraftStore.get().error, /D1 indisponible/);
  assert.match(ideaDraftStore.get().cacheError, /IndexedDB indisponible/);
});

test("D1 indisponible avec une base IndexedDB lisible et vide ne signale pas un échec de cache", async (t) => {
  const restoreDb = installIndexedDb();
  const restoreFetch = installFetch(async () => response(503, { error: "D1 indisponible" }));
  t.after(() => { restoreFetch(); restoreDb(); });

  const { ideaDraftStore } = await importFreshStore();
  await ideaDraftStore.initialize();
  assert.equal(ideaDraftStore.get().phase, "offline");
  assert.match(ideaDraftStore.get().error, /D1 indisponible/);
  assert.equal(ideaDraftStore.get().cacheError, "");
  assert.equal(ideaDraftStore.get().drafts.length, 0);
});

test("l’échec d’un snapshot IndexedDB est visible même si la copie principale peut être écrite", async (t) => {
  const restoreDb = installIndexedDb({ failWriteKey: (key) => key.startsWith("idea-draft-snapshots:") });
  const serverDraft = fixtureDraft({ revision: 2 });
  const restoreFetch = installFetch(async (url, init = {}) => {
    if (String(url).startsWith("/api/idea-drafts?")) return response(200, { ownerKey: "owner-a", drafts: [serverDraft] });
    const body = JSON.parse(init.body);
    return response(200, { draft: { ...body.draft, revision: 3, updatedAt: "2026-10-03T10:00:06.000Z" } });
  });
  t.after(() => { restoreFetch(); restoreDb(); });

  const { ideaDraftStore } = await importFreshStore();
  await ideaDraftStore.initialize();
  ideaDraftStore.save({ ...serverDraft, title: "Édition avec snapshot", updatedAt: "2026-10-03T10:00:05.000Z" });
  for (let attempt = 0; attempt < 50 && !ideaDraftStore.get().cacheError; attempt += 1) await new Promise((resolve) => setTimeout(resolve, 2));

  assert.match(ideaDraftStore.get().cacheError, /quota dépassé/);
  assert.equal(ideaDraftStore.get().drafts[0]?.title, "Édition avec snapshot");
  await ideaDraftStore.flush();
  assert.equal(ideaDraftStore.get().pending, 0);
});

test("un cache partiellement illisible garde ses cartes valides et planifie sa réparation après le propriétaire offline", async (t) => {
  const valid = fixtureDraft({ draftId: "draft-valid-offline", title: "Copie locale valide" });
  const records = new Map([
    ["idea-drafts:last-owner", "owner-a"],
    ["idea-drafts:owner-a", { owner: "owner-a", drafts: [valid, { draftId: 17 }], pending: [] }],
  ]);
  const restoreDb = installIndexedDb({ seed: { records } });
  const restoreWindow = installWindow();
  const restoreFetch = installFetch(async () => { throw new Error("D1 indisponible"); });
  let ideaDraftStore;
  t.after(async () => {
    if (ideaDraftStore) await ideaDraftStore.retryLocalCache().catch(() => undefined);
    restoreFetch();
    restoreWindow();
    restoreDb();
  });

  ({ ideaDraftStore } = await importFreshStore());
  await ideaDraftStore.initialize();
  const state = ideaDraftStore.get();
  assert.equal(state.owner, "owner-a");
  assert.equal(state.phase, "offline");
  assert.equal(state.drafts.length, 1);
  assert.equal(state.drafts[0]?.title, "Copie locale valide");
  assert.match(state.cacheError, /carte de la copie locale est illisible/);
  assert.equal(state.cacheRepairing, true);
  await ideaDraftStore.retryLocalCache();
  assert.equal(ideaDraftStore.get().cacheRepairing, false);
});

test("un cache malformé est rapporté sans faire basculer hors ligne des données D1 saines", async (t) => {
  const cached = { owner: "owner-a", drafts: [{ draftId: 4, title: "invalide" }], pending: [] };
  const restoreDb = installIndexedDb({ seed: { records: new Map([["idea-drafts:owner-a", cached]]) } });
  const serverDraft = fixtureDraft();
  const restoreFetch = installFetch(async () => response(200, { ownerKey: "owner-a", drafts: [serverDraft] }));
  t.after(() => { restoreFetch(); restoreDb(); });

  const { ideaDraftStore } = await importFreshStore();
  await ideaDraftStore.initialize();
  const state = ideaDraftStore.get();
  assert.equal(state.phase, "synced");
  assert.equal(state.error, "");
  assert.match(state.cacheError, /carte de la copie locale est illisible/);
  assert.equal(state.drafts.length, 1);
  assert.equal(state.drafts[0]?.draftId, serverDraft.draftId);
});

test("le parseur de cache conserve les cartes lisibles et rapporte les entrées corrompues", () => {
  const valid = fixtureDraft();
  const parsed = parseCachedDraftRecord({ owner: "owner-a", drafts: [valid, { draftId: 12 }], pending: [] }, "owner-a");
  assert.equal(parsed?.drafts.length, 1);
  assert.equal(parsed?.drafts[0]?.draftId, valid.draftId);
  assert.match(parsed?.errors.join(" ") || "", /carte de la copie locale est illisible/);
});
