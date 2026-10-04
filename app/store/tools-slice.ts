import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import type { MediaAsset, ToolRun } from "../domain/tools-workspace";
import type { LocalPersistenceRecord } from "./local-persistence-slice";

export type ToolsState = {
  assets: MediaAsset[];
  runs: ToolRun[];
  hydrated: boolean;
};

export const TOOLS_STATE_STORAGE_KEY = "track-content:tools-state:v1";

export function toolsStorageReadConfirmed(record: LocalPersistenceRecord | undefined): boolean {
  return record?.operation === "read" && record.status === "succeeded";
}

const initialState: ToolsState = {
  assets: [],
  runs: [],
  hydrated: false,
};

const toolsSlice = createSlice({
  name: "tools",
  initialState,
  reducers: {
    toolsHydrateRequested(state) {
      state.hydrated = false;
    },
    toolsSnapshotWriteRequested() {},
    toolsSnapshotRemoveRequested() {},
    toolsHydrated(state, action: PayloadAction<Pick<ToolsState, "assets" | "runs">>) {
      state.assets = action.payload.assets.slice(0, 200);
      state.runs = action.payload.runs.slice(0, 100);
      state.hydrated = true;
    },
    toolRunUpserted(state, action: PayloadAction<ToolRun>) {
      const index = state.runs.findIndex((run) => run.operationId === action.payload.operationId);
      if (index >= 0) state.runs[index] = action.payload;
      else state.runs.unshift(action.payload);
      state.runs = state.runs.slice(0, 100);
    },
    toolRunRemoved(state, action: PayloadAction<string>) {
      state.runs = state.runs.filter((run) => run.operationId !== action.payload);
    },
    mediaAssetUpserted(state, action: PayloadAction<MediaAsset>) {
      const index = state.assets.findIndex((asset) => asset.assetId === action.payload.assetId);
      if (index >= 0) state.assets[index] = action.payload;
      else state.assets.unshift(action.payload);
      state.assets = state.assets.slice(0, 200);
    },
    mediaAssetRemoved(state, action: PayloadAction<string>) {
      state.assets = state.assets.filter((asset) => asset.assetId !== action.payload);
    },
    toolsReset() {
      return initialState;
    },
  },
});

export const {
  toolsHydrateRequested,
  toolsSnapshotWriteRequested,
  toolsSnapshotRemoveRequested,
  toolsHydrated,
  toolRunUpserted,
  toolRunRemoved,
  mediaAssetUpserted,
  mediaAssetRemoved,
  toolsReset,
} = toolsSlice.actions;
export const toolsReducer = toolsSlice.reducer;

export const selectToolsAssets = (state: { tools: ToolsState }) => state.tools.assets;
export const selectToolsRuns = (state: { tools: ToolsState }) => state.tools.runs;
export const selectToolsHydrated = (state: { tools: ToolsState }) => state.tools.hydrated;
