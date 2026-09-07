import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import type { DraftStoreState } from "../features/ideas/idea-draft-store";

const initialState: DraftStoreState = {
  drafts: [],
  owner: "",
  hydrated: false,
  phase: "loading",
  error: "",
  cacheError: "",
  cacheRepairing: false,
  pending: 0,
  conflicts: {},
};

const ideaDraftsSlice = createSlice({
  name: "ideaDrafts",
  initialState,
  reducers: {
    ideaDraftsSnapshotReceived(_state, action: PayloadAction<DraftStoreState>) {
      return action.payload;
    },
    ideaDraftsReset() {
      return initialState;
    },
  },
});

export const { ideaDraftsSnapshotReceived, ideaDraftsReset } = ideaDraftsSlice.actions;
export const ideaDraftsReducer = ideaDraftsSlice.reducer;

export const selectIdeaDrafts = (state: { ideaDrafts: DraftStoreState }) => state.ideaDrafts.drafts;
export const selectIdeaDraftById = (state: { ideaDrafts: DraftStoreState }, draftId: string) =>
  state.ideaDrafts.drafts.find((draft) => draft.draftId === draftId);
export const selectIdeaDraftPhase = (state: { ideaDrafts: DraftStoreState }) => state.ideaDrafts.phase;
export const selectIdeaDraftConflicts = (state: { ideaDrafts: DraftStoreState }) => state.ideaDrafts.conflicts;
export const selectIdeaDraftPendingCount = (state: { ideaDrafts: DraftStoreState }) => state.ideaDrafts.pending;

