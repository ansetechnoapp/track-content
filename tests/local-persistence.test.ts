import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { configureStore } from "@reduxjs/toolkit";
import {
  localPersistenceOperationFailed,
  localPersistenceOperationStarted,
  localPersistenceOperationSucceeded,
  localPersistenceReducer,
} from "../app/store/local-persistence-slice.ts";
import {
  readLocalStorageValue,
  removeLocalStorageValue,
  writeLocalStorageValue,
} from "../app/store/local-persistence-storage.ts";
import { preferencesReducer, productionLibrariesChanged } from "../app/store/preferences-slice.ts";

const STUDIO_THEME_KEY = "track-content:studio-theme:v1";
const CUSTOM_NICHES_KEY = "track-content-production-niches-v1";
const TOOLS_STATE_KEY = "track-content:tools-state:v1";

function installWindow(localStorage: Storage): () => void {
  const previous = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", { configurable: true, value: { localStorage } });
  return () => {
    if (previous) Object.defineProperty(globalThis, "window", previous);
    else Reflect.deleteProperty(globalThis, "window");
  };
}

function createStore() {
  const store = configureStore({
    reducer: {
      localPersistence: localPersistenceReducer,
      preferences: preferencesReducer,
    },
  });
  return { store, listenerApi: { dispatch: store.dispatch, getState: store.getState } };
}

test("local persistence attempts are serializable, isolated by key, and ignore stale completions", () => {
  const store = configureStore({ reducer: localPersistenceReducer });
  const keyA = "track-content:atlas:project-a";
  const keyB = "track-content:atlas:project-b";

  store.dispatch(localPersistenceOperationStarted({ key: keyA, operation: "write" }));
  const firstAttemptId = store.getState().byKey[keyA]?.attemptId;
  assert.equal(firstAttemptId, 1);

  store.dispatch(localPersistenceOperationStarted({ key: keyA, operation: "write" }));
  const currentAttemptId = store.getState().byKey[keyA]?.attemptId;
  assert.equal(currentAttemptId, 2);
  store.dispatch(localPersistenceOperationStarted({ key: keyB, operation: "read" }));
  store.dispatch(localPersistenceOperationFailed({ key: keyA, attemptId: firstAttemptId!, error: "ancienne erreur" }));

  assert.equal(store.getState().byKey[keyA]?.status, "pending");
  assert.equal(store.getState().byKey[keyA]?.error, null);
  assert.equal(store.getState().byKey[keyB]?.status, "pending");

  store.dispatch(localPersistenceOperationSucceeded({ key: keyA, attemptId: currentAttemptId! }));
  store.dispatch(localPersistenceOperationFailed({ key: keyA, attemptId: currentAttemptId!, error: "duplicated failure" }));
  assert.equal(store.getState().byKey[keyA]?.status, "succeeded");
  assert.equal(store.getState().byKey[keyA]?.error, null);
  assert.equal(store.getState().byKey[keyB]?.operation, "read");
  assert.doesNotThrow(() => JSON.stringify(store.getState()));
});

test("localStorage read/write/remove errors reach Redux without discarding in-memory state", () => {
  const { store, listenerApi } = createStore();
  const restoreWindow = installWindow({
    getItem(key) {
      if (key === STUDIO_THEME_KEY) throw new Error("lecture interdite");
      return null;
    },
    setItem(key) {
      if (key === CUSTOM_NICHES_KEY) throw new Error("quota dépassé");
    },
    removeItem(key) {
      if (key === TOOLS_STATE_KEY) throw new Error("suppression interdite");
    },
    clear() {},
    key() { return null; },
    get length() { return 0; },
  } as Storage);

  try {
    assert.equal(readLocalStorageValue<string>(STUDIO_THEME_KEY, listenerApi), null);
    store.dispatch(productionLibrariesChanged({ kind: "niches", values: ["Architecture"] }));
    writeLocalStorageValue(CUSTOM_NICHES_KEY, store.getState().preferences.customProductionNiches, listenerApi);
    removeLocalStorageValue(TOOLS_STATE_KEY, listenerApi);

    const state = store.getState();
    assert.deepEqual(state.preferences.customProductionNiches, ["Architecture"]);
    assert.equal(state.localPersistence.byKey[STUDIO_THEME_KEY]?.operation, "read");
    assert.equal(state.localPersistence.byKey[STUDIO_THEME_KEY]?.status, "failed");
    assert.equal(state.localPersistence.byKey[STUDIO_THEME_KEY]?.error, "lecture interdite");
    assert.equal(state.localPersistence.byKey[CUSTOM_NICHES_KEY]?.operation, "write");
    assert.equal(state.localPersistence.byKey[CUSTOM_NICHES_KEY]?.status, "failed");
    assert.equal(state.localPersistence.byKey[CUSTOM_NICHES_KEY]?.error, "quota dépassé");
    assert.equal(state.localPersistence.byKey[TOOLS_STATE_KEY]?.operation, "remove");
    assert.equal(state.localPersistence.byKey[TOOLS_STATE_KEY]?.status, "failed");
    assert.equal(state.localPersistence.byKey[TOOLS_STATE_KEY]?.error, "suppression interdite");
    assert.doesNotThrow(() => JSON.stringify(state));
  } finally {
    restoreWindow();
  }
});

test("a later successful write clears the previous error for that key", () => {
  const { store, listenerApi } = createStore();
  let writeShouldFail = true;
  const restoreWindow = installWindow({
    getItem() { return null; },
    setItem() {
      if (writeShouldFail) throw new Error("quota dépassé");
    },
    removeItem() {},
    clear() {},
    key() { return null; },
    get length() { return 0; },
  } as Storage);

  try {
    writeLocalStorageValue(CUSTOM_NICHES_KEY, ["Architecture"], listenerApi);
    assert.equal(store.getState().localPersistence.byKey[CUSTOM_NICHES_KEY]?.status, "failed");

    writeShouldFail = false;
    writeLocalStorageValue(CUSTOM_NICHES_KEY, ["Architecture", "Design"], listenerApi);

    const record = store.getState().localPersistence.byKey[CUSTOM_NICHES_KEY];
    assert.equal(record?.attemptId, 2);
    assert.equal(record?.status, "succeeded");
    assert.equal(record?.error, null);
  } finally {
    restoreWindow();
  }
});

test("malformed JSON is reported as a failed read", () => {
  const { store, listenerApi } = createStore();
  const key = "track-content:dynamic-text:v1:corrupt-project";
  const restoreWindow = installWindow({
    getItem() { return ""; },
    setItem() {},
    removeItem() {},
    clear() {},
    key() { return null; },
    get length() { return 0; },
  } as Storage);

  try {
    assert.equal(readLocalStorageValue<unknown>(key, listenerApi), null);
    const record = store.getState().localPersistence.byKey[key];
    assert.equal(record?.operation, "read");
    assert.equal(record?.status, "failed");
    assert.ok(record?.error);
  } finally {
    restoreWindow();
  }
});

test("the app store registers persistence status and delegates every browser-storage access", async () => {
  const storeSource = await readFile(new URL("../app/store/store.ts", import.meta.url), "utf8");
  assert.match(storeSource, /localPersistence:\s*localPersistenceReducer/);
  assert.match(storeSource, /readLocalStorageValue/);
  assert.match(storeSource, /writeLocalStorageValue/);
  assert.match(storeSource, /removeLocalStorageValue/);
  assert.doesNotMatch(storeSource, /window\.localStorage/);
});
