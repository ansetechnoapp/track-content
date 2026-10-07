import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import type { MediaAsset, ToolRun } from "../domain/tools-workspace";
import type { LocalPersistenceRecord } from "./local-persistence-slice";

export type ToolsState = {
  assets: MediaAsset[];
  runs: ToolRun[];
  hydrated: boolean;
  ownerKey: string;
  ownerGeneration: number;
  pendingAssetChanges: Record<string, MediaAsset | null>;
  pendingRunChanges: Record<string, ToolRun | null>;
};

export const TOOLS_STATE_STORAGE_PREFIX = "track-content:tools-state:v2:";
export const TOOLS_STATE_LEGACY_STORAGE_KEY = "track-content:tools-state:v1";
const TERMINAL_TOOL_RUN_STATUSES = new Set<ToolRun["status"]>(["completed", "failed", "cancelled", "interrupted"]);

function retainToolRuns(runs: ToolRun[]): ToolRun[] {
  const blocking = runs.filter((run) => !TERMINAL_TOOL_RUN_STATUSES.has(run.status));
  const terminal = runs.filter((run) => TERMINAL_TOOL_RUN_STATUSES.has(run.status)).slice(0, 100);
  return [...blocking, ...terminal];
}

function isTerminalToolRun(run: ToolRun): boolean {
  return TERMINAL_TOOL_RUN_STATUSES.has(run.status);
}

export function toolsStorageKey(ownerKey: string): string | null {
  const normalizedOwner = ownerKey.trim();
  return normalizedOwner ? `${TOOLS_STATE_STORAGE_PREFIX}${encodeURIComponent(normalizedOwner)}` : null;
}

export function toolsStorageOwner(key: string): string | null {
  if (!key.startsWith(TOOLS_STATE_STORAGE_PREFIX)) return null;
  try {
    const owner = decodeURIComponent(key.slice(TOOLS_STATE_STORAGE_PREFIX.length));
    return owner.trim() ? owner : null;
  } catch {
    return null;
  }
}

export function parseToolsSnapshot(value: unknown, ownerKey: string, ownerGeneration = 0): Pick<ToolsState, "assets" | "runs"> {
  if (!value || typeof value !== "object" || Array.isArray(value)) return { assets: [], runs: [] };
  const snapshot = value as { schemaVersion?: unknown; ownerKey?: unknown; assets?: unknown; runs?: unknown };
  if (snapshot.schemaVersion !== 2 || snapshot.ownerKey !== ownerKey) return { assets: [], runs: [] };
  const assets = Array.isArray(snapshot.assets)
    ? snapshot.assets.filter((asset): asset is MediaAsset => Boolean(asset && typeof asset === "object" && typeof (asset as { assetId?: unknown }).assetId === "string" && typeof (asset as { name?: unknown }).name === "string" && typeof (asset as { fingerprint?: unknown }).fingerprint === "string" && ((asset as { ownerKey?: unknown }).ownerKey === undefined || (asset as { ownerKey?: unknown }).ownerKey === ownerKey)))
      .map((asset) => ({ ...asset, ownerKey, ownerGeneration }))
    : [];
  const runs = Array.isArray(snapshot.runs)
    ? snapshot.runs.filter((run): run is ToolRun => Boolean(run && typeof run === "object" && typeof (run as { operationId?: unknown }).operationId === "string" && typeof (run as { toolId?: unknown }).toolId === "string" && typeof (run as { status?: unknown }).status === "string" && ((run as { ownerKey?: unknown }).ownerKey === undefined || (run as { ownerKey?: unknown }).ownerKey === ownerKey)))
      .map((run) => ({ ...run, ownerKey, ownerGeneration }))
    : [];
  return { assets: assets.slice(0, 200), runs: retainToolRuns(runs) };
}

export function toolsStorageReadConfirmed(record: LocalPersistenceRecord | undefined): boolean {
  return record?.operation === "read" && record.status === "succeeded";
}

const initialState: ToolsState = {
  assets: [],
  runs: [],
  hydrated: false,
  ownerKey: "",
  ownerGeneration: 0,
  pendingAssetChanges: {},
  pendingRunChanges: {},
};

const toolsSlice = createSlice({
  name: "tools",
  initialState,
  reducers: {
    toolsHydrateRequested(state, action: PayloadAction<{ ownerKey: string }>) {
      const ownerKey = action.payload.ownerKey.trim();
      if (!ownerKey) return;
      if (state.ownerKey !== ownerKey) {
        if (state.ownerKey) state.ownerGeneration += 1;
        state.assets = [];
        state.runs = [];
        state.pendingAssetChanges = {};
        state.pendingRunChanges = {};
      }
      state.ownerKey = ownerKey;
      state.hydrated = false;
    },
    toolsSnapshotWriteRequested(state, action: PayloadAction<{ ownerKey: string; ownerGeneration: number }>) {
      if (state.ownerKey !== action.payload.ownerKey || state.ownerGeneration !== action.payload.ownerGeneration) return;
    },
    toolsSnapshotRemoveRequested(state, action: PayloadAction<{ ownerKey: string; ownerGeneration: number }>) {
      if (state.ownerKey !== action.payload.ownerKey || state.ownerGeneration !== action.payload.ownerGeneration) return;
    },
    toolsHydrated(state, action: PayloadAction<Pick<ToolsState, "assets" | "runs" | "ownerKey" | "ownerGeneration">>) {
      if (!action.payload.ownerKey || action.payload.ownerKey !== state.ownerKey || action.payload.ownerGeneration !== state.ownerGeneration) return;
      const changedAssetIds = new Set(Object.keys(state.pendingAssetChanges));
      const changedRunIds = new Set(Object.keys(state.pendingRunChanges));
      state.assets = [
        ...state.assets.filter((asset) => changedAssetIds.has(asset.assetId)),
        ...action.payload.assets.filter((asset) => !changedAssetIds.has(asset.assetId) && asset.ownerKey === state.ownerKey && asset.ownerGeneration === state.ownerGeneration),
      ].slice(0, 200);
      state.runs = retainToolRuns([
        ...state.runs.filter((run) => changedRunIds.has(run.operationId)),
        ...action.payload.runs.filter((run) => !changedRunIds.has(run.operationId) && run.ownerKey === state.ownerKey && run.ownerGeneration === state.ownerGeneration),
      ]);
      state.pendingAssetChanges = {};
      state.pendingRunChanges = {};
      state.hydrated = true;
    },
    toolRunUpserted(state, action: PayloadAction<ToolRun>) {
      if (action.payload.ownerKey !== state.ownerKey || action.payload.ownerGeneration !== state.ownerGeneration) return;
      if (!state.hydrated) state.pendingRunChanges[action.payload.operationId] = action.payload;
      const index = state.runs.findIndex((run) => run.operationId === action.payload.operationId);
      if (index >= 0) state.runs[index] = action.payload;
      else state.runs.unshift(action.payload);
      state.runs = retainToolRuns(state.runs);
    },
    toolRunRemoved(state, action: PayloadAction<{ operationId: string; ownerKey: string; ownerGeneration: number }>) {
      if (action.payload.ownerKey !== state.ownerKey || action.payload.ownerGeneration !== state.ownerGeneration) return;
      const run = state.runs.find((item) => item.operationId === action.payload.operationId);
      if (!run || !isTerminalToolRun(run)) return;
      if (!state.hydrated) state.pendingRunChanges[action.payload.operationId] = null;
      state.runs = state.runs.filter((run) => run.operationId !== action.payload.operationId);
    },
    toolRunInterruptionAcknowledged(state, action: PayloadAction<{
      operationId: string;
      ownerKey: string;
      ownerGeneration: number;
      acknowledgedAt: string;
      projectMissing: true;
    }>) {
      if (action.payload.ownerKey !== state.ownerKey || action.payload.ownerGeneration !== state.ownerGeneration || !action.payload.projectMissing) return;
      const index = state.runs.findIndex((run) => run.operationId === action.payload.operationId);
      const current = state.runs[index];
      if (!current || isTerminalToolRun(current)) return;
      const interrupted: ToolRun = {
        ...current,
        status: "interrupted",
        error: "Le suivi local a été interrompu par une décision manuelle. L’état du traitement externe reste inconnu.",
        nextAction: "Vérifie les processus et les résultats externes avant de relancer cette opération.",
        proof: { ...(current.proof || {}), recovery: "orphan-run-acknowledged", backendStatus: "unknown", acknowledgedAt: action.payload.acknowledgedAt },
        updatedAt: action.payload.acknowledgedAt,
      };
      if (!state.hydrated) state.pendingRunChanges[current.operationId] = interrupted;
      state.runs[index] = interrupted;
    },
    mediaAssetUpserted(state, action: PayloadAction<MediaAsset>) {
      if (action.payload.ownerKey !== state.ownerKey || action.payload.ownerGeneration !== state.ownerGeneration) return;
      if (!state.hydrated) state.pendingAssetChanges[action.payload.assetId] = action.payload;
      const index = state.assets.findIndex((asset) => asset.assetId === action.payload.assetId);
      if (index >= 0) state.assets[index] = action.payload;
      else state.assets.unshift(action.payload);
      state.assets = state.assets.slice(0, 200);
    },
    mediaAssetRemoved(state, action: PayloadAction<{ assetId: string; ownerKey: string; ownerGeneration: number }>) {
      if (action.payload.ownerKey !== state.ownerKey || action.payload.ownerGeneration !== state.ownerGeneration) return;
      if (!state.hydrated) state.pendingAssetChanges[action.payload.assetId] = null;
      state.assets = state.assets.filter((asset) => asset.assetId !== action.payload.assetId);
    },
    toolsReset(state) {
      return { ...initialState, ownerKey: state.ownerKey, ownerGeneration: state.ownerGeneration + 1 };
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
  toolRunInterruptionAcknowledged,
  mediaAssetUpserted,
  mediaAssetRemoved,
  toolsReset,
} = toolsSlice.actions;
export const toolsReducer = toolsSlice.reducer;

export const selectToolsAssets = (state: { tools: ToolsState }) => state.tools.assets;
export const selectToolsRuns = (state: { tools: ToolsState }) => state.tools.runs;
export const selectToolsHydrated = (state: { tools: ToolsState }) => state.tools.hydrated;
