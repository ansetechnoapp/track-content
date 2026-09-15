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
import { dynamicTextReducer, dynamicTextReset, dynamicTextSnapshotChanged, dynamicTextSnapshotHydrateRequested, dynamicTextSnapshotHydrated, dynamicTextSnapshotLoaded, dynamicTextStorageKey } from "./dynamic-text-slice";
import { quizVideoReducer, quizVideoReset, quizVideoSnapshotChanged, quizVideoSnapshotHydrateRequested, quizVideoSnapshotHydrated, quizVideoSnapshotLoaded, quizVideoStorageKey } from "./quiz-slice";
import type { QuizVideoProjectSnapshot } from "./quiz-slice";
import { capcutTemplatesChanged, compilationTemplatesChanged, frameAnimationTemplatesChanged, preferencesHydrateRequested, preferencesHydrated, preferencesReducer, productionLibrariesChanged } from "./preferences-slice";
import type { FrameAnimationTemplate } from "../domain/frame-animation";
import type { CompilationTemplate } from "../domain/compilation";
import { mediaAssetUpserted, toolRunRemoved, toolRunUpserted, toolsHydrateRequested, toolsHydrated, toolsReducer, toolsReset } from "./tools-slice";
import type { MediaAsset, ToolRun } from "../domain/tools-workspace";

const persistenceMiddleware = createListenerMiddleware();
const STUDIO_THEME_KEY = "track-content:studio-theme:v1";
const CUSTOM_NICHES_KEY = "track-content-production-niches-v1";
const CUSTOM_TYPES_KEY = "track-content-production-types-v1";
const CUSTOM_TEMPLATES_KEY = "track-content-capcut-transition-templates";
const FRAME_ANIMATION_TEMPLATES_KEY = "track-content-frame-animation-templates-v1";
const COMPILATION_TEMPLATES_KEY = "track-content-compilation-templates-v1";
const TOOLS_STATE_KEY = "track-content:tools-state:v1";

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
  actionCreator: quizVideoSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const snapshot = safeRead<QuizVideoProjectSnapshot>(quizVideoStorageKey(action.payload.projectId));
    if (snapshot) listenerApi.dispatch(quizVideoSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
    else listenerApi.dispatch(quizVideoSnapshotHydrated({ projectId: action.payload.projectId }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: quizVideoSnapshotChanged,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.setItem(quizVideoStorageKey(action.payload.projectId), JSON.stringify(action.payload.snapshot)); } catch { /* storage unavailable */ }
  },
});
persistenceMiddleware.startListening({
  actionCreator: quizVideoReset,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.removeItem(quizVideoStorageKey(action.payload.projectId)); } catch { /* storage unavailable */ }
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

function readFrameAnimationTemplates(): FrameAnimationTemplate[] {
  const value = safeRead<unknown>(FRAME_ANIMATION_TEMPLATES_KEY);
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is FrameAnimationTemplate => Boolean(item && typeof item === "object" && (item as { version?: unknown }).version === 1 && typeof (item as { id?: unknown }).id === "string" && typeof (item as { name?: unknown }).name === "string" && typeof (item as { layout?: unknown }).layout === "string" && typeof (item as { order?: unknown }).order === "string" && typeof (item as { motion?: unknown }).motion === "string" && typeof (item as { transition?: unknown }).transition === "string")).slice(0, 100);
}

function readCompilationTemplates(): CompilationTemplate[] {
  const value = safeRead<unknown>(COMPILATION_TEMPLATES_KEY);
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is CompilationTemplate => Boolean(
    item && typeof item === "object"
      && (item as { version?: unknown }).version === 1
      && typeof (item as { id?: unknown }).id === "string"
      && typeof (item as { name?: unknown }).name === "string"
      && typeof (item as { clipSeconds?: unknown }).clipSeconds === "number"
      && typeof (item as { rhythm?: unknown }).rhythm === "string"
      && typeof (item as { transition?: unknown }).transition === "string",
  )).slice(0, 20);
}

persistenceMiddleware.startListening({
  actionCreator: preferencesHydrateRequested,
  effect: async (_action, listenerApi) => {
    listenerApi.dispatch(preferencesHydrated({
      customProductionNiches: readStringArray(CUSTOM_NICHES_KEY),
      customProductionTypes: readStringArray(CUSTOM_TYPES_KEY),
      capcutTemplates: readTemplates(),
      frameAnimationTemplates: readFrameAnimationTemplates(),
      compilationTemplates: readCompilationTemplates(),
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
  actionCreator: frameAnimationTemplatesChanged,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.setItem(FRAME_ANIMATION_TEMPLATES_KEY, JSON.stringify(action.payload)); } catch { /* storage unavailable */ }
  },
});
persistenceMiddleware.startListening({
  actionCreator: compilationTemplatesChanged,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.setItem(COMPILATION_TEMPLATES_KEY, JSON.stringify(action.payload)); } catch { /* storage unavailable */ }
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
  actionCreator: dynamicTextSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const raw = safeRead<unknown>(dynamicTextStorageKey(action.payload.projectId));
    const snapshot = raw && typeof raw === "object" && !Array.isArray(raw) && "draft" in raw
      ? raw as ReturnType<typeof dynamicTextSnapshotLoaded>["payload"]["snapshot"]
      : null;
    if (snapshot) listenerApi.dispatch(dynamicTextSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
    else listenerApi.dispatch(dynamicTextSnapshotHydrated({ projectId: action.payload.projectId }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: dynamicTextSnapshotChanged,
  effect: async (action) => {
    if (typeof window !== "undefined") {
      try { window.localStorage.setItem(dynamicTextStorageKey(action.payload.projectId), JSON.stringify(action.payload.snapshot)); } catch { /* storage unavailable */ }
    }
  },
});
persistenceMiddleware.startListening({
  actionCreator: dynamicTextReset,
  effect: async (action) => {
    if (typeof window === "undefined") return;
    try { window.localStorage.removeItem(dynamicTextStorageKey(action.payload.projectId)); } catch { /* storage unavailable */ }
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

persistenceMiddleware.startListening({
  actionCreator: toolsHydrateRequested,
  effect: async (_action, listenerApi) => {
    const saved = safeRead<unknown>(TOOLS_STATE_KEY);
    if (!saved || typeof saved !== "object" || Array.isArray(saved)) {
      listenerApi.dispatch(toolsHydrated({ assets: [], runs: [] }));
      return;
    }
    const value = saved as { assets?: unknown; runs?: unknown };
    const assets = Array.isArray(value.assets)
      ? value.assets.filter((asset): asset is MediaAsset => Boolean(asset && typeof asset === "object" && typeof (asset as { assetId?: unknown }).assetId === "string" && typeof (asset as { name?: unknown }).name === "string" && typeof (asset as { fingerprint?: unknown }).fingerprint === "string"))
      : [];
    const runs = Array.isArray(value.runs)
      ? value.runs.filter((run): run is ToolRun => Boolean(run && typeof run === "object" && typeof (run as { operationId?: unknown }).operationId === "string" && typeof (run as { toolId?: unknown }).toolId === "string" && typeof (run as { status?: unknown }).status === "string"))
      : [];
    listenerApi.dispatch(toolsHydrated({ assets, runs }));
  },
});

for (const actionCreator of [toolRunUpserted, toolRunRemoved, mediaAssetUpserted] as const) {
  persistenceMiddleware.startListening({
    actionCreator,
    effect: async (_action, listenerApi) => {
      if (typeof window === "undefined") return;
      const state = listenerApi.getState() as { tools: { assets: MediaAsset[]; runs: ToolRun[] } };
      try {
        window.localStorage.setItem(TOOLS_STATE_KEY, JSON.stringify({ assets: state.tools.assets.slice(0, 200), runs: state.tools.runs.slice(0, 100) }));
      } catch {
        // Tool history remains usable in memory if localStorage is unavailable.
      }
    },
  });
}
persistenceMiddleware.startListening({
  actionCreator: toolsReset,
  effect: async () => {
    if (typeof window === "undefined") return;
    try { window.localStorage.removeItem(TOOLS_STATE_KEY); } catch { /* storage unavailable */ }
  },
});

export const store = configureStore({
  reducer: {
    studio: studioReducer,
    workspace: workspaceReducer,
    ideaDrafts: ideaDraftsReducer,
    motion: motionReducer,
    dynamicText: dynamicTextReducer,
    quizVideo: quizVideoReducer,
    atlas: atlasReducer,
    preferences: preferencesReducer,
    tools: toolsReducer,
    [appApi.reducerPath]: appApi.reducer,
  },
  middleware: (getDefaultMiddleware) => getDefaultMiddleware().prepend(persistenceMiddleware.middleware).concat(appApi.middleware),
});

export type RootState = ReturnType<typeof store.getState>;
export type AppDispatch = typeof store.dispatch;
