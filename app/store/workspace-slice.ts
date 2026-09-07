import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import type { WorkspaceState } from "../features/production/workspace-store";

const initialState: WorkspaceState = {
  projects: [],
  trees: [],
  owner: "",
  hydrated: false,
  phase: "loading",
  error: "",
  cacheError: "",
  cacheRepairing: false,
  pending: 0,
  conflicts: {},
  migrationNote: "",
};

const workspaceSlice = createSlice({
  name: "workspace",
  initialState,
  reducers: {
    workspaceSnapshotReceived(_state, action: PayloadAction<WorkspaceState>) {
      return action.payload;
    },
    workspaceReset() {
      return initialState;
    },
  },
});

export const { workspaceSnapshotReceived, workspaceReset } = workspaceSlice.actions;
export const workspaceReducer = workspaceSlice.reducer;

export const selectProjects = (state: { workspace: WorkspaceState }) => state.workspace.projects;
export const selectProjectById = (state: { workspace: WorkspaceState }, projectId: string) =>
  state.workspace.projects.find((project) => project.projectId === projectId);
export const selectThoughtTrees = (state: { workspace: WorkspaceState }) => state.workspace.trees;
export const selectWorkspacePhase = (state: { workspace: WorkspaceState }) => state.workspace.phase;
export const selectWorkspaceConflicts = (state: { workspace: WorkspaceState }) => state.workspace.conflicts;
export const selectWorkspacePendingCount = (state: { workspace: WorkspaceState }) => state.workspace.pending;
export const selectWorkspaceHydrated = (state: { workspace: WorkspaceState }) => state.workspace.hydrated;

