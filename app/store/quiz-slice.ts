import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import { createQuizVideoDraft, normalizeQuizVideoDraft, type QuizVideoDraft } from "../domain/quiz-video.ts";

export type QuizVideoProjectSnapshot = {
  version: 1;
  draft: QuizVideoDraft;
};

type QuizVideoState = {
  byProjectId: Record<string, QuizVideoProjectSnapshot>;
  hydratedByProjectId: Record<string, boolean>;
};

const initialState: QuizVideoState = { byProjectId: {}, hydratedByProjectId: {} };
const storageId = (projectId: string) => projectId || "__global__";

const quizVideoSlice = createSlice({
  name: "quizVideo",
  initialState,
  reducers: {
    quizVideoSnapshotHydrateRequested: (state, action: PayloadAction<{ projectId: string }>) => {
      state.hydratedByProjectId[storageId(action.payload.projectId)] = false;
    },
    quizVideoSnapshotLoaded: (state, action: PayloadAction<{ projectId: string; snapshot: QuizVideoProjectSnapshot }>) => {
      const key = storageId(action.payload.projectId);
      state.byProjectId[key] = { version: 1, draft: normalizeQuizVideoDraft(action.payload.snapshot.draft) };
      state.hydratedByProjectId[key] = true;
    },
    quizVideoSnapshotHydrated: (state, action: PayloadAction<{ projectId: string }>) => {
      const key = storageId(action.payload.projectId);
      if (!state.byProjectId[key]) state.byProjectId[key] = { version: 1, draft: createQuizVideoDraft() };
      state.hydratedByProjectId[key] = true;
    },
    quizVideoSnapshotChanged: (state, action: PayloadAction<{ projectId: string; snapshot: QuizVideoProjectSnapshot }>) => {
      state.byProjectId[storageId(action.payload.projectId)] = { version: 1, draft: normalizeQuizVideoDraft(action.payload.snapshot.draft) };
    },
    quizVideoReset: (state, action: PayloadAction<{ projectId: string }>) => {
      const key = storageId(action.payload.projectId);
      delete state.byProjectId[key];
      delete state.hydratedByProjectId[key];
    },
  },
});

export const {
  quizVideoSnapshotHydrateRequested,
  quizVideoSnapshotLoaded,
  quizVideoSnapshotHydrated,
  quizVideoSnapshotChanged,
  quizVideoReset,
} = quizVideoSlice.actions;
export const quizVideoReducer = quizVideoSlice.reducer;
export const selectQuizVideoSnapshot = (state: { quizVideo: QuizVideoState }, projectId: string) => state.quizVideo.byProjectId[storageId(projectId)];
export const selectQuizVideoHydrated = (state: { quizVideo: QuizVideoState }, projectId: string) => state.quizVideo.hydratedByProjectId[storageId(projectId)] === true;
export const quizVideoStorageKey = (projectId: string) => projectId ? `track-content:quiz-video:v1:${projectId}` : "track-content:quiz-video:v1";

export type { QuizVideoState };
