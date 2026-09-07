import { configureStore } from "@reduxjs/toolkit";
import { studioReducer, themeChanged, themeHydrateRequested, themeHydrated } from "./studio-slice";
import { workspaceReducer } from "./workspace-slice";
import { ideaDraftsReducer } from "./idea-drafts-slice";
import { appApi } from "./api";
import { motionReducer } from "./motion-slice";
import { atlasReducer, type AtlasState } from "./atlas-slice";
import { createListenerMiddleware } from "@reduxjs/toolkit";
import { atlasCanvasChanged, atlasCanvasInitialized, atlasHistoryChanged, atlasRedo, atlasReset, atlasSnapshotHydrateRequested, atlasSnapshotLoaded, atlasUndo, atlasUndoRecorded, atlasStorageKey } from "./atlas-slice";
import { motionReset, motionSnapshotChanged, motionSnapshotHydrateRequested, motionSnapshotLoaded, motionStorageKey } from "./motion-slice";
import { capcutTemplatesChanged, preferencesHydrateRequested, preferencesHydrated, preferencesReducer, productionLibrariesChanged } from "./preferences-slice";

const persistenceMiddleware = createListenerMiddleware();
const STUDIO_THEME_KEY = "track-content:studio-theme:v1";
const CUSTOM_NICHES_KEY = "track-content-production-niches-v1";
const CUSTOM_TYPES_KEY = "track-content-production-types-v1";
const CUSTOM_TEMPLATES_KEY = "track-content-capcut-transition-templates";

function safeRead<T>(key: string): T | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.localStorage.getItem(key);
    return raw ? JSON.parse(raw) as T : null;
  } catch {
    return null;
  }
}

persistenceMiddleware.startListening({
  actionCreator: themeHydrateRequested,
  effect: async (_action, listenerApi) => {
    const saved = safeRead<string>(STUDIO_THEME_KEY);
    if (saved === "dark" || saved === "light") listenerApi.dispatch(themeHydrated(saved));
  },
});
persistenceMiddleware.startListening({
  actionCreator: themeChanged,
  effect: async (action) => {
    if (typeof window !== "undefined") {
      try { window.localStorage.setItem(STUDIO_THEME_KEY, action.payload); } catch { /* storage unavailable */ }
    }
  },
});

function readStringArray(key: string): string[] {
  const value = safeRead<unknown>(key);
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === "string").slice(0, 200) : [];
}

function readTemplates(): ReturnType<typeof capcutTemplatesChanged>["payload"] {
  const value = safeRead<unknown>(CUSTOM_TEMPLATES_KEY);
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is ReturnType<typeof capcutTemplatesChanged>["payload"][number] => Boolean(item && typeof item === "object" && typeof (item as { id?: unknown }).id === "string" && typeof (item as { name?: unknown }).name === "string" && Array.isArray((item as { steps?: unknown }).steps) && (item as { steps: unknown[] }).steps.every((step) => typeof step === "string"))).slice(0, 100);
}

persistenceMiddleware.startListening({
  actionCreator: preferencesHydrateRequested,
  effect: async (_action, listenerApi) => {
    listenerApi.dispatch(preferencesHydrated({
      customProductionNiches: readStringArray(CUSTOM_NICHES_KEY),
      customProductionTypes: readStringArray(CUSTOM_TYPES_KEY),
      capcutTemplates: readTemplates(),
    }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: productionLibrariesChanged,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.setItem(action.payload.kind === "niches" ? CUSTOM_NICHES_KEY : CUSTOM_TYPES_KEY, JSON.stringify(action.payload.values)); } catch { /* storage unavailable */ }
  },
});
persistenceMiddleware.startListening({
  actionCreator: capcutTemplatesChanged,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.setItem(CUSTOM_TEMPLATES_KEY, JSON.stringify(action.payload)); } catch { /* storage unavailable */ }
  },
});

persistenceMiddleware.startListening({
  actionCreator: motionSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const snapshot = safeRead<ReturnType<typeof motionSnapshotLoaded>["payload"]["snapshot"]>(motionStorageKey(action.payload.projectId));
    if (snapshot) listenerApi.dispatch(motionSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: motionSnapshotChanged,
  effect: async (action) => {
    if (typeof window !== "undefined") {
      try { window.localStorage.setItem(motionStorageKey(action.payload.projectId), JSON.stringify(action.payload.snapshot)); } catch { /* storage unavailable */ }
    }
  },
});
persistenceMiddleware.startListening({
  actionCreator: motionReset,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.removeItem(motionStorageKey(action.payload.projectId)); } catch { /* storage unavailable */ }
  },
});
persistenceMiddleware.startListening({
  actionCreator: atlasSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const snapshot = safeRead<ReturnType<typeof atlasSnapshotLoaded>["payload"]["snapshot"]>(atlasStorageKey(action.payload.projectId));
    if (snapshot && Array.isArray(snapshot.nodes) && Array.isArray(snapshot.connections)) listenerApi.dispatch(atlasSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
  },
});

const persistAtlas = (action: { payload: { projectId: string } }, listenerApi: { getState: () => { atlas: AtlasState } }) => {
  if (typeof window === "undefined") return;
  const projectId = action.payload.projectId;
  const snapshot = listenerApi.getState();
  const project = snapshot.atlas.byProjectId[projectId];
  if (!project) return;
  try { window.localStorage.setItem(atlasStorageKey(projectId), JSON.stringify(project)); } catch { /* storage unavailable */ }
};
for (const actionCreator of [atlasCanvasChanged, atlasCanvasInitialized, atlasHistoryChanged, atlasUndo, atlasRedo, atlasUndoRecorded] as const) {
  persistenceMiddleware.startListening({ actionCreator, effect: async (action, listenerApi) => persistAtlas(action, { getState: () => listenerApi.getState() as { atlas: AtlasState } }) });
}
persistenceMiddleware.startListening({
  actionCreator: atlasReset,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.removeItem(atlasStorageKey(action.payload.projectId)); } catch { /* storage unavailable */ }
  },
});

export const store = configureStore({
  reducer: {
    studio: studioReducer,
    workspace: workspaceReducer,
    ideaDrafts: ideaDraftsReducer,
    motion: motionReducer,
    atlas: atlasReducer,
    preferences: preferencesReducer,
    [appApi.reducerPath]: appApi.reducer,
  },
  middleware: (getDefaultMiddleware) => getDefaultMiddleware().prepend(persistenceMiddleware.middleware).concat(appApi.middleware),
});

export type RootState = ReturnType<typeof store.getState>;
export type AppDispatch = typeof store.dispatch;
