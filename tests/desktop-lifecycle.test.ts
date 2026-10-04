import assert from "node:assert/strict";
import test from "node:test";
import { configureStore } from "@reduxjs/toolkit";
import {
  localPersistenceOperationFailed,
  localPersistenceOperationStarted,
  localPersistenceReducer,
  localPersistenceOperationSucceeded,
} from "../app/store/local-persistence-slice.ts";
import { desktopLifecycleToolsBlock } from "../app/store/desktop-lifecycle.ts";
import { readLocalStorageValue } from "../app/store/local-persistence-storage.ts";
import { selectLocalPersistenceRecord } from "../app/store/local-persistence-slice.ts";
import {
  TOOLS_STATE_STORAGE_KEY,
  toolsHydrateRequested,
  toolsHydrated,
  toolsReducer,
  toolsStorageReadConfirmed,
} from "../app/store/tools-slice.ts";

test("desktop lifecycle fails closed while tools local storage is still hydrating", () => {
  const persistence = localPersistenceReducer(undefined, localPersistenceOperationStarted({
    key: TOOLS_STATE_STORAGE_KEY,
    operation: "read",
  }));

  const block = desktopLifecycleToolsBlock({
    toolsHydrated: false,
    toolsPersistence: persistence.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: [],
  });

  assert.ok(block);
  assert.equal(block.pendingCount, 1);
  assert.match(block.notice, /chargement.*en cours/i);

  let tools = toolsReducer(undefined, toolsHydrated({ assets: [], runs: [] }));
  assert.equal(tools.hydrated, true);
  tools = toolsReducer(tools, toolsHydrateRequested());
  assert.equal(tools.hydrated, false);
});

test("desktop lifecycle never treats a failed tools local storage read as an empty queue", () => {
  let persistence = localPersistenceReducer(undefined, localPersistenceOperationStarted({
    key: TOOLS_STATE_STORAGE_KEY,
    operation: "read",
  }));
  const attemptId = persistence.byKey[TOOLS_STATE_STORAGE_KEY]!.attemptId;
  persistence = localPersistenceReducer(persistence, localPersistenceOperationFailed({
    key: TOOLS_STATE_STORAGE_KEY,
    attemptId,
    error: "lecture interdite",
  }));

  const block = desktopLifecycleToolsBlock({
    toolsHydrated: false,
    toolsPersistence: persistence.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: [],
  });

  assert.ok(block);
  assert.equal(toolsStorageReadConfirmed(persistence.byKey[TOOLS_STATE_STORAGE_KEY]), false);
  assert.equal(block.pendingCount, 1);
  assert.match(block.notice, /lecture de l’état outils a échoué/i);
  assert.match(block.notice, /lecture interdite/);

  // A later unrelated storage operation cannot make an unhydrated tools state reliable.
  persistence = localPersistenceReducer(persistence, localPersistenceOperationStarted({
    key: TOOLS_STATE_STORAGE_KEY,
    operation: "write",
  }));
  const writeAttemptId = persistence.byKey[TOOLS_STATE_STORAGE_KEY]!.attemptId;
  persistence = localPersistenceReducer(persistence, localPersistenceOperationSucceeded({
    key: TOOLS_STATE_STORAGE_KEY,
    attemptId: writeAttemptId,
  }));
  assert.ok(desktopLifecycleToolsBlock({
    toolsHydrated: false,
    toolsPersistence: persistence.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: [],
  }));
});

test("a real tools localStorage read failure cannot hydrate or approve the lifecycle", () => {
  const store = configureStore({ reducer: { localPersistence: localPersistenceReducer } });
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", {
    configurable: true,
    value: {
      localStorage: {
        getItem() { throw new Error("accès refusé"); },
        setItem() {},
        removeItem() {},
      },
    },
  });

  try {
    const saved = readLocalStorageValue(TOOLS_STATE_STORAGE_KEY, {
      dispatch: store.dispatch,
      getState: store.getState,
    });
    const record = selectLocalPersistenceRecord(store.getState(), TOOLS_STATE_STORAGE_KEY);

    assert.equal(saved, null);
    assert.equal(record?.operation, "read");
    assert.equal(record?.status, "failed");
    assert.equal(toolsStorageReadConfirmed(record ?? undefined), false);
    assert.ok(desktopLifecycleToolsBlock({
      toolsHydrated: false,
      toolsPersistence: record,
      activeRunCount: 0,
      toolRunStatuses: [],
    }));
    const falselyHydratedBlock = desktopLifecycleToolsBlock({
      toolsHydrated: true,
      toolsPersistence: record,
      activeRunCount: 0,
      toolRunStatuses: [],
    });
    assert.ok(falselyHydratedBlock);
    assert.match(falselyHydratedBlock.notice, /lecture de l’état outils a échoué/i);
  } finally {
    if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
    else Reflect.deleteProperty(globalThis, "window");
  }
});

test("desktop lifecycle blocks saved while a tools snapshot write is pending or failed", () => {
  let persistence = localPersistenceReducer(undefined, localPersistenceOperationStarted({
    key: TOOLS_STATE_STORAGE_KEY,
    operation: "write",
  }));

  assert.match(desktopLifecycleToolsBlock({
    toolsHydrated: true,
    toolsPersistence: persistence.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: [],
  })?.notice ?? "", /écriture.*en cours/i);

  const attemptId = persistence.byKey[TOOLS_STATE_STORAGE_KEY]!.attemptId;
  persistence = localPersistenceReducer(persistence, localPersistenceOperationFailed({
    key: TOOLS_STATE_STORAGE_KEY,
    attemptId,
    error: "quota dépassé",
  }));
  const block = desktopLifecycleToolsBlock({
    toolsHydrated: true,
    toolsPersistence: persistence.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: [],
  });

  assert.ok(block);
  assert.equal(block.pendingCount, 1);
  assert.match(block.notice, /écriture.*échoué/i);
  assert.match(block.notice, /quota dépassé/);
});

test("desktop lifecycle allows a confirmed empty tools queue and blocks active runs", () => {
  const persistence = localPersistenceReducer(undefined, localPersistenceOperationStarted({
    key: TOOLS_STATE_STORAGE_KEY,
    operation: "read",
  }));
  const attemptId = persistence.byKey[TOOLS_STATE_STORAGE_KEY]!.attemptId;
  const readSucceeded = localPersistenceReducer(persistence, localPersistenceOperationSucceeded({
    key: TOOLS_STATE_STORAGE_KEY,
    attemptId,
  }));
  assert.equal(toolsStorageReadConfirmed(readSucceeded.byKey[TOOLS_STATE_STORAGE_KEY]), true);

  assert.equal(desktopLifecycleToolsBlock({
    toolsHydrated: true,
    toolsPersistence: readSucceeded.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: [],
  }), null);
  assert.equal(desktopLifecycleToolsBlock({
    toolsHydrated: true,
    toolsPersistence: readSucceeded.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 2,
    toolRunStatuses: ["running", "queued"],
  })?.pendingCount, 2);
});

test("desktop lifecycle blocks tool runs with an unrecognized persisted status", () => {
  const persistence = localPersistenceReducer(undefined, localPersistenceOperationStarted({
    key: TOOLS_STATE_STORAGE_KEY,
    operation: "read",
  }));
  const attemptId = persistence.byKey[TOOLS_STATE_STORAGE_KEY]!.attemptId;
  const readSucceeded = localPersistenceReducer(persistence, localPersistenceOperationSucceeded({
    key: TOOLS_STATE_STORAGE_KEY,
    attemptId,
  }));

  const block = desktopLifecycleToolsBlock({
    toolsHydrated: true,
    toolsPersistence: readSucceeded.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: ["completed", "waiting-for-recovery"],
  });

  assert.ok(block);
  assert.equal(block.pendingCount, 1);
  assert.match(block.notice, /état de 1 opération\(s\) outil n’est pas reconnu/i);
});
