import assert from "node:assert/strict";
import test from "node:test";
import { knownTrackContentLocalStorageKeys, resetLocalNavigationState } from "../app/features/production/local-cache-reset.ts";

type StorageOptions = {
  failRemovals?: string[];
};

function createStorage(initial: Record<string, string>, options: StorageOptions = {}) {
  const values = new Map(Object.entries(initial));
  const failedRemovals = new Set(options.failRemovals ?? []);
  return {
    get length() {
      return values.size;
    },
    key(index: number) {
      return Array.from(values.keys())[index] ?? null;
    },
    getItem(key: string) {
      return values.get(key) ?? null;
    },
    setItem(key: string, value: string) {
      values.set(key, value);
    },
    removeItem(key: string) {
      if (failedRemovals.has(key)) throw new Error("suppression refusée");
      values.delete(key);
    },
    values,
  };
}

function installBrowser(localStorage: ReturnType<typeof createStorage>, sessionStorage: ReturnType<typeof createStorage>) {
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  const previousIndexedDb = Object.getOwnPropertyDescriptor(globalThis, "indexedDB");
  let indexedDbDeleteCalls = 0;
  Object.defineProperty(globalThis, "window", {
    configurable: true,
    value: { localStorage, sessionStorage },
  });
  Object.defineProperty(globalThis, "indexedDB", {
    configurable: true,
    value: { deleteDatabase: () => { indexedDbDeleteCalls += 1; } },
  });
  return {
    get indexedDbDeleteCalls() {
      return indexedDbDeleteCalls;
    },
    restore() {
      if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
      else Reflect.deleteProperty(globalThis, "window");
      if (previousIndexedDb) Object.defineProperty(globalThis, "indexedDB", previousIndexedDb);
      else Reflect.deleteProperty(globalThis, "indexedDB");
    },
  };
}

test("l’export sélectionne les seules clés localStorage reconnues par Desktop v1", () => {
  const localStorage = createStorage({
    "track-content:motion-studio:v2:project-a": "draft",
    "content-atlas:v2:project-a": "snapshot",
    "unrelated:application": "keep",
  });
  const sessionStorage = createStorage({
    "track-content:studio-session:v3": "route",
    "track-content:tools-session:v1": "tools-route",
    "track-content:pending-draft:v1": "keep",
  });
  const browser = installBrowser(localStorage, sessionStorage);

  try {
    assert.deepEqual(knownTrackContentLocalStorageKeys(), [
      "track-content:motion-studio:v2:project-a",
      "content-atlas:v2:project-a",
    ]);
  } finally {
    browser.restore();
  }
});

test("la remise à zéro supprime seulement les clés de navigation présentes et signale séparément l’échec", async () => {
  const localStorage = createStorage({
    "track-content:production-draft:v1:project-a": "draft",
    "track-content:pending:v1": "pending",
    "track-content:preset:v1": "preset",
  });
  const sessionStorage = createStorage({
    "track-content:studio-session:v3": "route",
    "track-content:tools-session:v1": "tools-route",
    "track-content:pending-draft:v1": "must stay",
  }, { failRemovals: ["track-content:tools-session:v1"] });
  const browser = installBrowser(localStorage, sessionStorage);

  try {
    const report = await resetLocalNavigationState();

    assert.deepEqual(report, {
      removedSessionStorageKeys: ["track-content:studio-session:v3"],
      failures: [{
        storage: "sessionStorage",
        key: "track-content:tools-session:v1",
        reason: "suppression refusée",
      }],
    });
    assert.deepEqual(Array.from(localStorage.values.entries()), [
      ["track-content:production-draft:v1:project-a", "draft"],
      ["track-content:pending:v1", "pending"],
      ["track-content:preset:v1", "preset"],
    ]);
    assert.equal(sessionStorage.getItem("track-content:studio-session:v3"), null);
    assert.equal(sessionStorage.getItem("track-content:tools-session:v1"), "tools-route");
    assert.equal(sessionStorage.getItem("track-content:pending-draft:v1"), "must stay");
    assert.equal(browser.indexedDbDeleteCalls, 0);
  } finally {
    browser.restore();
  }
});
