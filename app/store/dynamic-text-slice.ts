import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import { createDynamicTextDraft, normalizeDynamicTextDraft, type DynamicTextDraft } from "../domain/dynamic-text.ts";

export type DynamicTextProjectSnapshot = {
  version: 1;
  draft: DynamicTextDraft;
};

type DynamicTextState = {
  byProjectId: Record<string, DynamicTextProjectSnapshot>;
  hydratedByProjectId: Record<string, boolean>;
};

const initialState: DynamicTextState = { byProjectId: {}, hydratedByProjectId: {} };
const storageId = (projectId: string) => projectId || "__global__";

const dynamicTextSlice = createSlice({
  name: "dynamicText",
  initialState,
  reducers: {
    dynamicTextSnapshotHydrateRequested: (state, action: PayloadAction<{ projectId: string }>) => {
      state.hydratedByProjectId[storageId(action.payload.projectId)] = false;
    },
    dynamicTextSnapshotLoaded: (state, action: PayloadAction<{ projectId: string; snapshot: DynamicTextProjectSnapshot }>) => {
      const key = storageId(action.payload.projectId);
      state.byProjectId[key] = {
        version: 1,
        draft: normalizeDynamicTextDraft(action.payload.snapshot.draft),
      };
      state.hydratedByProjectId[key] = true;
    },
    dynamicTextSnapshotHydrated: (state, action: PayloadAction<{ projectId: string }>) => {
      const key = storageId(action.payload.projectId);
      if (!state.byProjectId[key]) state.byProjectId[key] = { version: 1, draft: createDynamicTextDraft() };
      state.hydratedByProjectId[key] = true;
    },
    dynamicTextSnapshotChanged: (state, action: PayloadAction<{ projectId: string; snapshot: DynamicTextProjectSnapshot }>) => {
      state.byProjectId[storageId(action.payload.projectId)] = {
        version: 1,
        draft: normalizeDynamicTextDraft(action.payload.snapshot.draft),
      };
    },
    dynamicTextReset: (state, action: PayloadAction<{ projectId: string }>) => {
      const key = storageId(action.payload.projectId);
      delete state.byProjectId[key];
      delete state.hydratedByProjectId[key];
    },
  },
});

export const {
  dynamicTextSnapshotHydrateRequested,
  dynamicTextSnapshotLoaded,
  dynamicTextSnapshotHydrated,
  dynamicTextSnapshotChanged,
  dynamicTextReset,
} = dynamicTextSlice.actions;
export const dynamicTextReducer = dynamicTextSlice.reducer;
export const selectDynamicTextSnapshot = (state: { dynamicText: DynamicTextState }, projectId: string) =>
  state.dynamicText.byProjectId[storageId(projectId)];
export const selectDynamicTextHydrated = (state: { dynamicText: DynamicTextState }, projectId: string) =>
  state.dynamicText.hydratedByProjectId[storageId(projectId)] === true;
export const dynamicTextStorageKey = (projectId: string) =>
  projectId ? "track-content:dynamic-text:v1:" + projectId : "track-content:dynamic-text:v1";

export type { DynamicTextState };
