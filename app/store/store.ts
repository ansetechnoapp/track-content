import { configureStore, createListenerMiddleware } from "@reduxjs/toolkit";
import { studioReducer, themeChanged, themeHydrateRequested, themeHydrated } from "./studio-slice";
import { workspaceReducer } from "./workspace-slice";
import { ideaDraftsReducer } from "./idea-drafts-slice";
import { appApi } from "./api";
import { motionReducer } from "./motion-slice";
import { atlasReducer, type AtlasState } from "./atlas-slice";
import { atlasCanvasChanged, atlasCanvasInitialized, atlasHistoryChanged, atlasRedo, atlasReset, atlasSnapshotHydrateRequested, atlasSnapshotLoaded, atlasUndo, atlasUndoRecorded, atlasStorageKey } from "./atlas-slice";
import { motionReset, motionSnapshotChanged, motionSnapshotHydrateRequested, motionSnapshotLoaded, motionStorageKey } from "./motion-slice";
import { dynamicTextReducer, dynamicTextReset, dynamicTextSnapshotChanged, dynamicTextSnapshotHydrateRequested, dynamicTextSnapshotHydrated, dynamicTextSnapshotLoaded, dynamicTextStorageKey } from "./dynamic-text-slice";
import { quizVideoReducer, quizVideoReset, quizVideoSnapshotChanged, quizVideoSnapshotHydrateRequested, quizVideoSnapshotHydrated, quizVideoSnapshotLoaded, quizVideoStorageKey } from "./quiz-slice";
import type { QuizVideoProjectSnapshot } from "./quiz-slice";
import { capcutTemplatesChanged, compilationTemplatesChanged, frameAnimationTemplatesChanged, preferencesHydrateRequested, preferencesHydrated, preferencesReducer, productionLibrariesChanged } from "./preferences-slice";
import type { FrameAnimationTemplate } from "../domain/frame-animation";
import type { CompilationTemplate } from "../domain/compilation";
import { mediaAssetRemoved, mediaAssetUpserted, parseToolsSnapshot, toolRunInterruptionAcknowledged, toolRunRemoved, toolRunUpserted, toolsHydrateRequested, toolsHydrated, toolsReducer, toolsReset, toolsSnapshotRemoveRequested, toolsSnapshotWriteRequested, toolsStorageKey, toolsStorageReadConfirmed } from "./tools-slice";
import type { MediaAsset, ToolRun } from "../domain/tools-workspace";
import { localPersistenceReducer, type LocalPersistenceRecord } from "./local-persistence-slice";
import {
  readLocalStorageValue,
  removeLocalStorageValue,
  writeLocalStorageValue,
  type PersistenceListenerApi,
} from "./local-persistence-storage";

const persistenceMiddleware = createListenerMiddleware();
const STUDIO_THEME_KEY = "track-content:studio-theme:v1";
const CUSTOM_NICHES_KEY = "track-content-production-niches-v1";
const CUSTOM_TYPES_KEY = "track-content-production-types-v1";
const CUSTOM_TEMPLATES_KEY = "track-content-capcut-transition-templates";
const FRAME_ANIMATION_TEMPLATES_KEY = "track-content-frame-animation-templates-v1";
const COMPILATION_TEMPLATES_KEY = "track-content-compilation-templates-v1";

persistenceMiddleware.startListening({
  actionCreator: themeHydrateRequested,
  effect: async (_action, listenerApi) => {
    const saved = readLocalStorageValue<string>(STUDIO_THEME_KEY, listenerApi);
    if (saved === "dark" || saved === "light") listenerApi.dispatch(themeHydrated(saved));
  },
});

persistenceMiddleware.startListening({
  actionCreator: quizVideoSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const snapshot = readLocalStorageValue<QuizVideoProjectSnapshot>(quizVideoStorageKey(action.payload.projectId), listenerApi);
    if (snapshot) listenerApi.dispatch(quizVideoSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
    else listenerApi.dispatch(quizVideoSnapshotHydrated({ projectId: action.payload.projectId }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: quizVideoSnapshotChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(quizVideoStorageKey(action.payload.projectId), action.payload.snapshot, listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: quizVideoReset,
  effect: async (action, listenerApi) => {
    removeLocalStorageValue(quizVideoStorageKey(action.payload.projectId), listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: themeChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(STUDIO_THEME_KEY, action.payload, listenerApi);
  },
});

function readStringArray(key: string, listenerApi: PersistenceListenerApi): string[] {
  const value = readLocalStorageValue<unknown>(key, listenerApi);
  return Array.isArray(value) ? value.filter((item): item is string => typeof item === "string").slice(0, 200) : [];
}

function readTemplates(listenerApi: PersistenceListenerApi): ReturnType<typeof capcutTemplatesChanged>["payload"] {
  const value = readLocalStorageValue<unknown>(CUSTOM_TEMPLATES_KEY, listenerApi);
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is ReturnType<typeof capcutTemplatesChanged>["payload"][number] => Boolean(item && typeof item === "object" && typeof (item as { id?: unknown }).id === "string" && typeof (item as { name?: unknown }).name === "string" && Array.isArray((item as { steps?: unknown }).steps) && (item as { steps: unknown[] }).steps.every((step) => typeof step === "string"))).slice(0, 100);
}

function readFrameAnimationTemplates(listenerApi: PersistenceListenerApi): FrameAnimationTemplate[] {
  const value = readLocalStorageValue<unknown>(FRAME_ANIMATION_TEMPLATES_KEY, listenerApi);
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is FrameAnimationTemplate => Boolean(item && typeof item === "object" && (item as { version?: unknown }).version === 1 && typeof (item as { id?: unknown }).id === "string" && typeof (item as { name?: unknown }).name === "string" && typeof (item as { layout?: unknown }).layout === "string" && typeof (item as { order?: unknown }).order === "string" && typeof (item as { motion?: unknown }).motion === "string" && typeof (item as { transition?: unknown }).transition === "string")).slice(0, 100);
}

function readCompilationTemplates(listenerApi: PersistenceListenerApi): CompilationTemplate[] {
  const value = readLocalStorageValue<unknown>(COMPILATION_TEMPLATES_KEY, listenerApi);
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
      customProductionNiches: readStringArray(CUSTOM_NICHES_KEY, listenerApi),
      customProductionTypes: readStringArray(CUSTOM_TYPES_KEY, listenerApi),
      capcutTemplates: readTemplates(listenerApi),
      frameAnimationTemplates: readFrameAnimationTemplates(listenerApi),
      compilationTemplates: readCompilationTemplates(listenerApi),
    }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: productionLibrariesChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(action.payload.kind === "niches" ? CUSTOM_NICHES_KEY : CUSTOM_TYPES_KEY, action.payload.values, listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: frameAnimationTemplatesChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(FRAME_ANIMATION_TEMPLATES_KEY, action.payload, listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: compilationTemplatesChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(COMPILATION_TEMPLATES_KEY, action.payload, listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: capcutTemplatesChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(CUSTOM_TEMPLATES_KEY, action.payload, listenerApi);
  },
});

persistenceMiddleware.startListening({
  actionCreator: motionSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const snapshot = readLocalStorageValue<ReturnType<typeof motionSnapshotLoaded>["payload"]["snapshot"]>(motionStorageKey(action.payload.projectId), listenerApi);
    if (snapshot) listenerApi.dispatch(motionSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: motionSnapshotChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(motionStorageKey(action.payload.projectId), action.payload.snapshot, listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: motionReset,
  effect: async (action, listenerApi) => {
    removeLocalStorageValue(motionStorageKey(action.payload.projectId), listenerApi);
  },
});

persistenceMiddleware.startListening({
  actionCreator: dynamicTextSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const raw = readLocalStorageValue<unknown>(dynamicTextStorageKey(action.payload.projectId), listenerApi);
    const snapshot = raw && typeof raw === "object" && !Array.isArray(raw) && "draft" in raw
      ? raw as ReturnType<typeof dynamicTextSnapshotLoaded>["payload"]["snapshot"]
      : null;
    if (snapshot) listenerApi.dispatch(dynamicTextSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
    else listenerApi.dispatch(dynamicTextSnapshotHydrated({ projectId: action.payload.projectId }));
  },
});
persistenceMiddleware.startListening({
  actionCreator: dynamicTextSnapshotChanged,
  effect: async (action, listenerApi) => {
    writeLocalStorageValue(dynamicTextStorageKey(action.payload.projectId), action.payload.snapshot, listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: dynamicTextReset,
  effect: async (action, listenerApi) => {
    removeLocalStorageValue(dynamicTextStorageKey(action.payload.projectId), listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: atlasSnapshotHydrateRequested,
  effect: async (action, listenerApi) => {
    const snapshot = readLocalStorageValue<ReturnType<typeof atlasSnapshotLoaded>["payload"]["snapshot"]>(atlasStorageKey(action.payload.projectId), listenerApi);
    if (snapshot && Array.isArray(snapshot.nodes) && Array.isArray(snapshot.connections)) listenerApi.dispatch(atlasSnapshotLoaded({ projectId: action.payload.projectId, snapshot }));
  },
});

const persistAtlas = (projectId: string, listenerApi: PersistenceListenerApi) => {
  if (typeof window === "undefined") return;
  const snapshot = listenerApi.getState() as { atlas: AtlasState };
  const project = snapshot.atlas.byProjectId[projectId];
  if (!project) return;
  writeLocalStorageValue(atlasStorageKey(projectId), project, listenerApi);
};
for (const actionCreator of [atlasCanvasChanged, atlasCanvasInitialized, atlasHistoryChanged, atlasUndo, atlasRedo, atlasUndoRecorded] as const) {
  persistenceMiddleware.startListening({ actionCreator, effect: async (action, listenerApi) => persistAtlas(action.payload.projectId, listenerApi) });
}
persistenceMiddleware.startListening({
  actionCreator: atlasReset,
  effect: async (action, listenerApi) => {
    removeLocalStorageValue(atlasStorageKey(action.payload.projectId), listenerApi);
  },
});

persistenceMiddleware.startListening({
  actionCreator: toolsHydrateRequested,
  effect: async (action, listenerApi) => {
    const ownerKey = action.payload.ownerKey.trim();
    const storageKey = toolsStorageKey(ownerKey);
    if (!storageKey) return;
    const ownerGeneration = (listenerApi.getState() as { tools: { ownerGeneration: number } }).tools.ownerGeneration;
    const saved = readLocalStorageValue<unknown>(storageKey, listenerApi);
    const persistence = listenerApi.getState() as { localPersistence: { byKey: Record<string, LocalPersistenceRecord> } };
    const read = persistence.localPersistence.byKey[storageKey];
    if (!toolsStorageReadConfirmed(read)) return;
    const toolsState = (listenerApi.getState() as { tools: { pendingAssetChanges: Record<string, unknown>; pendingRunChanges: Record<string, unknown> } }).tools;
    const hasQueuedChanges = Object.keys(toolsState.pendingAssetChanges).length > 0
      || Object.keys(toolsState.pendingRunChanges).length > 0;
    listenerApi.dispatch(toolsHydrated({ ownerKey, ownerGeneration, ...parseToolsSnapshot(saved, ownerKey, ownerGeneration) }));
    if (hasQueuedChanges) writeToolsSnapshot(listenerApi, ownerKey, ownerGeneration);
  },
});

function writeToolsSnapshot(listenerApi: PersistenceListenerApi, expectedOwnerKey?: string, expectedOwnerGeneration?: number) {
  const state = listenerApi.getState() as { tools: { assets: MediaAsset[]; runs: ToolRun[]; hydrated: boolean; ownerKey: string; ownerGeneration: number } };
  if (!state.tools.hydrated || !state.tools.ownerKey || (expectedOwnerKey && expectedOwnerKey !== state.tools.ownerKey) || (expectedOwnerGeneration !== undefined && expectedOwnerGeneration !== state.tools.ownerGeneration)) return;
  const storageKey = toolsStorageKey(state.tools.ownerKey);
  if (!storageKey) return;
  writeLocalStorageValue(storageKey, {
    schemaVersion: 2,
    ownerKey: state.tools.ownerKey,
    assets: state.tools.assets.slice(0, 200),
    runs: state.tools.runs.slice(0, 100),
  }, listenerApi);
}

for (const actionCreator of [toolRunUpserted, toolRunRemoved, toolRunInterruptionAcknowledged, mediaAssetUpserted, mediaAssetRemoved] as const) {
  persistenceMiddleware.startListening({
    actionCreator,
    effect: async (action, listenerApi) => writeToolsSnapshot(listenerApi, action.payload.ownerKey, action.payload.ownerGeneration),
  });
}
persistenceMiddleware.startListening({
  actionCreator: toolsSnapshotWriteRequested,
  effect: async (action, listenerApi) => writeToolsSnapshot(listenerApi, action.payload.ownerKey, action.payload.ownerGeneration),
});
persistenceMiddleware.startListening({
  actionCreator: toolsReset,
  effect: async (_action, listenerApi) => {
    const state = listenerApi.getState() as { tools: { ownerKey: string } };
    const storageKey = toolsStorageKey(state.tools.ownerKey);
    if (storageKey) removeLocalStorageValue(storageKey, listenerApi);
  },
});
persistenceMiddleware.startListening({
  actionCreator: toolsSnapshotRemoveRequested,
  effect: async (action, listenerApi) => {
    const state = listenerApi.getState() as { tools: { ownerKey: string; ownerGeneration: number } };
    if (state.tools.ownerKey !== action.payload.ownerKey || state.tools.ownerGeneration !== action.payload.ownerGeneration) return;
    const storageKey = toolsStorageKey(action.payload.ownerKey);
    if (storageKey) removeLocalStorageValue(storageKey, listenerApi);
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
    localPersistence: localPersistenceReducer,
    [appApi.reducerPath]: appApi.reducer,
  },
  middleware: (getDefaultMiddleware) => getDefaultMiddleware().prepend(persistenceMiddleware.middleware).concat(appApi.middleware),
});

export type RootState = ReturnType<typeof store.getState>;
export type AppDispatch = typeof store.dispatch;
export type AppStore = typeof store;
