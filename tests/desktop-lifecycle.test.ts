import assert from "node:assert/strict";
import test from "node:test";
import { configureStore } from "@reduxjs/toolkit";
import {
  localPersistenceOperationFailed,
  localPersistenceOperationStarted,
  localPersistenceReducer,
  localPersistenceOperationSucceeded,
} from "../app/store/local-persistence-slice.ts";
import { getLocalPersistenceRetryAction } from "../app/components/local-persistence-status-model.ts";
import { desktopLifecycleToolsBlock } from "../app/store/desktop-lifecycle.ts";
import type { ToolRun } from "../app/domain/tools-workspace.ts";
import { readLocalStorageValue } from "../app/store/local-persistence-storage.ts";
import { selectLocalPersistenceRecord } from "../app/store/local-persistence-slice.ts";
import { store } from "../app/store/store.ts";
import {
  parseToolsSnapshot,
  mediaAssetUpserted,
  toolsStorageKey,
  toolsStorageOwner,
  toolsHydrateRequested,
  toolsHydrated,
  toolsReducer,
  toolRunRemoved,
  toolRunInterruptionAcknowledged,
  toolsStorageReadConfirmed,
  toolRunUpserted,
} from "../app/store/tools-slice.ts";

const TEST_OWNER_KEY = "desktop-lifecycle-test-owner";
const TOOLS_STATE_STORAGE_KEY = toolsStorageKey(TEST_OWNER_KEY)!;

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

  let tools = toolsReducer(undefined, toolsHydrateRequested({ ownerKey: TEST_OWNER_KEY }));
  tools = toolsReducer(tools, toolsHydrated({ ownerKey: TEST_OWNER_KEY, ownerGeneration: 0, assets: [], runs: [] }));
  assert.equal(tools.hydrated, true);
  tools = toolsReducer(tools, toolsHydrateRequested({ ownerKey: TEST_OWNER_KEY }));
  assert.equal(tools.hydrated, false);
});

test("tools snapshots are versioned and isolated by the verified owner", () => {
  const ownerA = "owner/a";
  const ownerB = "owner b";
  const keyA = toolsStorageKey(ownerA)!;
  const keyB = toolsStorageKey(ownerB)!;
  assert.notEqual(keyA, keyB);
  assert.equal(toolsStorageOwner(keyA), ownerA);
  assert.equal(toolsStorageOwner("track-content:tools-state:v1"), null);

  const snapshotA = {
    schemaVersion: 2,
    ownerKey: ownerA,
    assets: [],
    runs: [{
      operationId: "run-a",
      toolId: "comparison",
      projectId: "project-a",
      draftId: "draft-a",
      inputAssetIds: [],
      inputFingerprints: [],
      settings: {},
      status: "running",
      outputIds: [],
      createdAt: "2026-10-07T00:00:00.000Z",
      updatedAt: "2026-10-07T00:00:00.000Z",
    }],
  };
  assert.equal(parseToolsSnapshot(snapshotA, ownerA).runs.length, 1);
  const parsedA = parseToolsSnapshot(snapshotA, ownerA, 7);
  assert.deepEqual([parsedA.runs[0]?.ownerKey, parsedA.runs[0]?.ownerGeneration], [ownerA, 7]);
  const withForeignRow = {
    ...snapshotA,
    runs: [...snapshotA.runs, { ...snapshotA.runs[0], operationId: "run-b", ownerKey: ownerB }],
  };
  assert.equal(parseToolsSnapshot(withForeignRow, ownerA, 7).runs.length, 1, "v2 rows are rebound from the envelope only when they lack conflicting provenance");
  assert.deepEqual(parseToolsSnapshot(snapshotA, ownerB), { assets: [], runs: [] });
  assert.deepEqual(parseToolsSnapshot({ assets: [], runs: [] }, ownerA), { assets: [], runs: [] });

  let tools = toolsReducer(undefined, toolsHydrateRequested({ ownerKey: ownerA }));
  tools = toolsReducer(tools, toolsHydrated({ ownerKey: ownerA, ownerGeneration: 0, ...parseToolsSnapshot(snapshotA, ownerA, 0) }));
  assert.equal(tools.runs[0]?.operationId, "run-a");
  tools = toolsReducer(tools, toolsHydrateRequested({ ownerKey: ownerB }));
  assert.equal(tools.hydrated, false);
  assert.deepEqual(tools.runs, []);
  tools = toolsReducer(tools, toolsHydrated({ ownerKey: ownerA, ownerGeneration: 0, ...parseToolsSnapshot(snapshotA, ownerA, 0) }));
  assert.equal(tools.hydrated, false, "a late response from the previous owner is ignored");
  assert.deepEqual(tools.runs, []);
});

test("tools snapshots retain every blocking run while bounding terminal history", () => {
  const ownerKey = "retention-owner";
  const makeRun = (index: number, status: string) => ({
    operationId: `run-${index}`,
    toolId: "comparison",
    status,
  });
  const snapshot = {
    schemaVersion: 2,
    ownerKey,
    assets: [],
    runs: [
      ...Array.from({ length: 105 }, (_, index) => makeRun(index, "running")),
      ...Array.from({ length: 105 }, (_, index) => makeRun(index + 105, "completed")),
    ],
  };

  const parsed = parseToolsSnapshot(snapshot, ownerKey);
  assert.equal(parsed.runs.filter((run) => run.status === "running").length, 105);
  assert.equal(parsed.runs.filter((run) => run.status === "completed").length, 100);
});

test("late tool mutations are rejected after owner changes, including after returning to the same owner", () => {
  const ownerA = "owner-a";
  const ownerB = "owner-b";
  const runA = {
    operationId: "run-a",
    ownerKey: ownerA,
    ownerGeneration: 0,
    toolId: "comparison" as const,
    projectId: "project-a",
    draftId: "draft-a",
    inputAssetIds: [],
    inputFingerprints: [],
    settings: { prompt: "private owner A data" },
    status: "running" as const,
    outputIds: [],
    createdAt: "2026-10-07T00:00:00.000Z",
    updatedAt: "2026-10-07T00:00:00.000Z",
  };
  let tools = toolsReducer(undefined, toolsHydrateRequested({ ownerKey: ownerA }));
  tools = toolsReducer(tools, toolsHydrated({ ownerKey: ownerA, ownerGeneration: 0, assets: [], runs: [runA] }));

  tools = toolsReducer(tools, toolsHydrateRequested({ ownerKey: ownerB }));
  const runB = { ...runA, operationId: "run-b", ownerKey: ownerB, ownerGeneration: 1, projectId: "project-b", settings: { prompt: "owner B" } };
  tools = toolsReducer(tools, toolsHydrated({ ownerKey: ownerB, ownerGeneration: 1, assets: [], runs: [runB] }));
  const ownerBState = tools;

  tools = toolsReducer(tools, toolRunUpserted({ ...runA, status: "completed", outputIds: ["private-output-a"] }));
  assert.deepEqual(tools, ownerBState, "a delayed owner A completion changes neither owner B state nor its snapshot input");
  tools = toolsReducer(tools, toolRunRemoved({ operationId: runB.operationId, ownerKey: ownerA, ownerGeneration: 0 }));
  tools = toolsReducer(tools, mediaAssetUpserted({
    assetId: "asset-a",
    ownerKey: ownerA,
    ownerGeneration: 0,
    projectId: "project-a",
    name: "asset from A",
    kind: "video",
    fingerprint: "fingerprint-a",
    metadata: {},
    storageRef: "browser-upload",
    derivedAssetIds: [],
    createdAt: "2026-10-07T00:00:00.000Z",
    updatedAt: "2026-10-07T00:00:00.000Z",
  }));
  assert.deepEqual(tools, ownerBState, "stale removals and asset completions also leave owner B untouched");

  tools = toolsReducer(tools, toolsHydrateRequested({ ownerKey: ownerA }));
  assert.equal(tools.ownerGeneration, 2);
  tools = toolsReducer(tools, toolsHydrated({ ownerKey: ownerA, ownerGeneration: 2, assets: [], runs: [{ ...runA, ownerGeneration: 2 }] }));
  const returnedOwnerAState = tools;
  tools = toolsReducer(tools, toolRunUpserted({ ...runA, status: "completed", outputIds: ["stale-output-a"] }));
  assert.deepEqual(tools, returnedOwnerAState, "a delayed completion from the earlier owner A session cannot mutate a later A session");
});

test("late owner mutations do not write into the active owner's tools snapshot", async () => {
  const values = new Map<string, string>();
  let writes = 0;
  const localStorage = {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => { writes += 1; values.set(key, value); },
    removeItem: (key: string) => { values.delete(key); },
  };
  const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
  Object.defineProperty(globalThis, "window", { configurable: true, value: { localStorage } as unknown as Window });
  const flushListeners = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

  try {
    const ownerA = "snapshot-owner-a";
    const ownerB = "snapshot-owner-b";
    store.dispatch(toolsHydrateRequested({ ownerKey: ownerA }));
    await flushListeners();
    const generationA = store.getState().tools.ownerGeneration;
    const runA: ToolRun = {
      operationId: "snapshot-run-a",
      ownerKey: ownerA,
      ownerGeneration: generationA,
      toolId: "comparison",
      projectId: "project-a",
      draftId: "draft-a",
      inputAssetIds: [],
      inputFingerprints: [],
      settings: { private: "owner-a-settings" },
      status: "running",
      outputIds: [],
      createdAt: "2026-10-07T00:00:00.000Z",
      updatedAt: "2026-10-07T00:00:00.000Z",
    };
    store.dispatch(toolRunUpserted(runA));
    await flushListeners();

    store.dispatch(toolsHydrateRequested({ ownerKey: ownerB }));
    await flushListeners();
    const generationB = store.getState().tools.ownerGeneration;
    const runB: ToolRun = {
      ...runA,
      operationId: "snapshot-run-b",
      ownerKey: ownerB,
      ownerGeneration: generationB,
      projectId: "project-b",
      draftId: "draft-b",
      settings: { private: "owner-b-settings" },
    };
    store.dispatch(toolRunUpserted(runB));
    await flushListeners();
    const keyB = toolsStorageKey(ownerB)!;
    const snapshotBeforeLateMutation = values.get(keyB);
    const writesBeforeLateMutation = writes;
    const runsBeforeLateMutation = store.getState().tools.runs;

    store.dispatch(toolRunUpserted({ ...runA, status: "completed", outputIds: ["private-output-a"] }));
    await flushListeners();

    assert.deepEqual(store.getState().tools.runs, runsBeforeLateMutation);
    assert.equal(values.get(keyB), snapshotBeforeLateMutation);
    assert.equal(writes, writesBeforeLateMutation, "the stale action's persistence listener must not write the active owner's cache");
    assert.equal(JSON.stringify(JSON.parse(values.get(keyB) || "{}")), JSON.stringify(JSON.parse(snapshotBeforeLateMutation || "{}")));
  } finally {
    if (previousWindow) Object.defineProperty(globalThis, "window", previousWindow);
    else Reflect.deleteProperty(globalThis, "window");
  }
});

test("a tools run created during a failed local read survives the owner's retry", () => {
  const ownerKey = "authenticated-owner-offline";
  const storageKey = toolsStorageKey(ownerKey)!;
  const makeRun = (operationId: string, status: ToolRun["status"]): ToolRun => ({
    operationId,
    ownerKey,
    ownerGeneration: 0,
    toolId: "comparison",
    projectId: "project-a",
    draftId: "draft-a",
    inputAssetIds: [],
    inputFingerprints: [],
    settings: {},
    status,
    outputIds: [],
    createdAt: "2026-10-07T00:00:00.000Z",
    updatedAt: "2026-10-07T00:00:00.000Z",
  });
  const savedRun = makeRun("saved-run", "completed");
  const localRun = makeRun("offline-run", "running");

  let tools = toolsReducer(undefined, toolsHydrateRequested({ ownerKey }));
  let persistence = localPersistenceReducer(undefined, localPersistenceOperationStarted({ key: storageKey, operation: "read" }));
  persistence = localPersistenceReducer(persistence, localPersistenceOperationFailed({
    key: storageKey,
    attemptId: persistence.byKey[storageKey]!.attemptId,
    error: "stockage temporairement indisponible",
  }));

  tools = toolsReducer(tools, toolRunUpserted(localRun));
  assert.equal(tools.hydrated, false);
  assert.equal(tools.pendingRunChanges[localRun.operationId]?.status, "running");
  assert.deepEqual(
    getLocalPersistenceRetryAction(storageKey, persistence.byKey[storageKey]!, {
      theme: "dark",
      customProductionNiches: [],
      customProductionTypes: [],
      capcutTemplates: [],
      frameAnimationTemplates: [],
      compilationTemplates: [],
      preferencesByKey: {},
      ownerKey,
      ownerGeneration: 0,
      assets: [],
      runs: [localRun],
      quizVideoByProjectId: {},
      motionByProjectId: {},
      dynamicTextByProjectId: {},
      atlasByProjectId: {},
    }),
    { kind: "tools-read", ownerKey },
  );

  tools = toolsReducer(tools, toolsHydrateRequested({ ownerKey }));
  persistence = localPersistenceReducer(persistence, localPersistenceOperationStarted({ key: storageKey, operation: "read" }));
  persistence = localPersistenceReducer(persistence, localPersistenceOperationSucceeded({
    key: storageKey,
    attemptId: persistence.byKey[storageKey]!.attemptId,
  }));
  const saved = {
    schemaVersion: 2,
    ownerKey,
    assets: [],
    runs: [savedRun],
  };
  assert.equal(toolsStorageReadConfirmed(persistence.byKey[storageKey]), true);
  tools = toolsReducer(tools, toolsHydrated({ ownerKey, ownerGeneration: 0, ...parseToolsSnapshot(saved, ownerKey, 0) }));

  assert.equal(tools.hydrated, true);
  assert.deepEqual(tools.runs.map((run) => run.operationId), [localRun.operationId, savedRun.operationId]);
  assert.deepEqual(tools.pendingRunChanges, {});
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

test("acknowledging an orphan preserves unknown backend state and releases only its local lifecycle block", () => {
  const ownerKey = "orphan-run-owner";
  const operationId = "orphan-run";
  const run: ToolRun = {
    operationId,
    ownerKey,
    ownerGeneration: 0,
    toolId: "comparison",
    projectId: "missing-project",
    draftId: "draft-a",
    inputAssetIds: [],
    inputFingerprints: [],
    settings: {},
    status: "running",
    outputIds: [],
    createdAt: "2026-10-07T00:00:00.000Z",
    updatedAt: "2026-10-07T00:00:00.000Z",
  };
  let tools = toolsReducer(undefined, toolsHydrateRequested({ ownerKey }));
  tools = toolsReducer(tools, toolsHydrated({ ownerKey, ownerGeneration: 0, assets: [], runs: [run] }));
  tools = toolsReducer(tools, toolRunRemoved({ operationId, ownerKey, ownerGeneration: 0 }));
  assert.equal(tools.runs[0]?.status, "running", "an active run cannot be deleted to bypass lifecycle protection");

  tools = toolsReducer(tools, toolRunInterruptionAcknowledged({
    operationId,
    ownerKey,
    ownerGeneration: 0,
    acknowledgedAt: "2026-10-07T00:01:00.000Z",
    projectMissing: true,
  }));
  const interrupted = tools.runs[0];
  assert.equal(interrupted?.status, "interrupted");
  assert.equal(interrupted?.proof?.backendStatus, "unknown");
  assert.match(interrupted?.error || "", /état du traitement externe reste inconnu/i);

  const persistence = localPersistenceReducer(undefined, localPersistenceOperationStarted({
    key: TOOLS_STATE_STORAGE_KEY,
    operation: "read",
  }));
  const attemptId = persistence.byKey[TOOLS_STATE_STORAGE_KEY]!.attemptId;
  const readSucceeded = localPersistenceReducer(persistence, localPersistenceOperationSucceeded({
    key: TOOLS_STATE_STORAGE_KEY,
    attemptId,
  }));
  assert.equal(desktopLifecycleToolsBlock({
    toolsHydrated: true,
    toolsPersistence: readSucceeded.byKey[TOOLS_STATE_STORAGE_KEY] ?? null,
    activeRunCount: 0,
    toolRunStatuses: [interrupted!.status],
  }), null, "the distinct, recognized acknowledgement releases local close/reload protection");
});
