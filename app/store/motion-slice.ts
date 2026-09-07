import { createSlice, type PayloadAction } from "@reduxjs/toolkit";

export type MotionCanvasFormat = "16:9" | "1:1" | "9:16";
export type MotionBackgroundMode = "solid" | "gradient" | "transparent";
export type MotionAnimationMode = "smooth" | "spring" | "snappy" | "glitch" | "reveal";

export type MotionDraftSnapshot = {
  values: Record<string, string>;
  duration: number;
  styleVariant: number;
  paletteIndex: number;
  font: string;
  backgroundMode: MotionBackgroundMode;
  backgroundColor: string;
  accentColor: string;
  secondaryColor: string;
  animationMode: MotionAnimationMode;
  intensity: number;
  transparent: boolean;
};

export type MotionProjectSnapshot = {
  version: 1;
  selectedKey: string;
  montage: string[];
  format: MotionCanvasFormat;
  drafts: Record<string, MotionDraftSnapshot>;
};

type MotionState = {
  byProjectId: Record<string, MotionProjectSnapshot>;
};

const initialState: MotionState = { byProjectId: {} };
const storageId = (projectId: string) => projectId || "__global__";

const motionSlice = createSlice({
  name: "motion",
  initialState,
  reducers: {
    // eslint-disable-next-line @typescript-eslint/no-unused-vars
    motionSnapshotHydrateRequested: (_state, _action: PayloadAction<{ projectId: string }>) => {},
    motionSnapshotLoaded: (state, action: PayloadAction<{ projectId: string; snapshot: MotionProjectSnapshot }>) => {
      state.byProjectId[storageId(action.payload.projectId)] = action.payload.snapshot;
    },
    motionSnapshotChanged: (state, action: PayloadAction<{ projectId: string; snapshot: MotionProjectSnapshot }>) => {
      state.byProjectId[storageId(action.payload.projectId)] = action.payload.snapshot;
    },
    motionReset: (state, action: PayloadAction<{ projectId: string }>) => {
      delete state.byProjectId[storageId(action.payload.projectId)];
    },
  },
});

export const {
  motionSnapshotHydrateRequested,
  motionSnapshotLoaded,
  motionSnapshotChanged,
  motionReset,
} = motionSlice.actions;
export const motionReducer = motionSlice.reducer;
export const selectMotionSnapshot = (state: { motion: MotionState }, projectId: string) =>
  state.motion.byProjectId[storageId(projectId)];

export const motionStorageKey = (projectId: string) =>
  projectId ? `track-content:motion-studio:v2:${projectId}` : "track-content:motion-studio:v1";

export type { MotionState };
