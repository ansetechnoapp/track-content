import assert from "node:assert/strict";
import test from "node:test";
import { configureStore } from "@reduxjs/toolkit";
import {
  atlasCanvasInitialized,
  atlasSnapshotLoaded,
  atlasUndo,
  atlasUndoRecorded,
  atlasReducer,
} from "../app/store/atlas-slice.ts";
import { motionReducer, motionSnapshotChanged } from "../app/store/motion-slice.ts";
import { capcutTemplatesChanged, preferencesReducer, productionLibrariesChanged } from "../app/store/preferences-slice.ts";

const store = configureStore({ reducer: { atlas: atlasReducer, motion: motionReducer, preferences: preferencesReducer } });

test("Redux client state remains serializable", () => {
  const state = store.getState();
  assert.doesNotThrow(() => JSON.stringify(state));
});

test("Atlas snapshots and undo are isolated per project", () => {
  const node = { id: "node-a", type: "idea" as const, title: "A", body: "", x: 0, y: 0, width: 100, height: 80 };
  store.dispatch(atlasCanvasInitialized({ projectId: "atlas-a", nodes: [node], connections: [] }));
  store.dispatch(atlasSnapshotLoaded({ projectId: "atlas-b", snapshot: { nodes: [{ ...node, id: "node-b" }], connections: [] } }));
  store.dispatch(atlasUndoRecorded({ projectId: "atlas-a", snapshot: { nodes: [node], connections: [] } }));
  store.dispatch(atlasUndo({ projectId: "atlas-a" }));
  assert.equal(store.getState().atlas.byProjectId["atlas-b"]?.nodes[0]?.id, "node-b");
  assert.equal(store.getState().atlas.byProjectId["atlas-a"]?.nodes[0]?.id, "node-a");
});

test("Motion snapshots are isolated by project and contain only serializable metadata", () => {
  const snapshot = { version: 1 as const, selectedKey: "hook", montage: ["hook"], format: "9:16" as const, drafts: {} };
  store.dispatch(motionSnapshotChanged({ projectId: "motion-a", snapshot }));
  store.dispatch(motionSnapshotChanged({ projectId: "motion-b", snapshot: { ...snapshot, selectedKey: "chapter" } }));
  assert.equal(store.getState().motion.byProjectId["motion-a"]?.selectedKey, "hook");
  assert.equal(store.getState().motion.byProjectId["motion-b"]?.selectedKey, "chapter");
  assert.doesNotThrow(() => JSON.stringify(store.getState().motion));
});

test("Local preferences remain serializable and preserve independent libraries", () => {
  store.dispatch(productionLibrariesChanged({ kind: "niches", values: ["Architecture"] }));
  store.dispatch(productionLibrariesChanged({ kind: "types", values: ["Avant / après"] }));
  store.dispatch(capcutTemplatesChanged([{ id: "template-1", name: "Propre", steps: ["fondu-panneau"] }]));
  assert.deepEqual(store.getState().preferences.customProductionNiches, ["Architecture"]);
  assert.deepEqual(store.getState().preferences.customProductionTypes, ["Avant / après"]);
  assert.equal(store.getState().preferences.capcutTemplates[0]?.id, "template-1");
  assert.doesNotThrow(() => JSON.stringify(store.getState().preferences));
});
