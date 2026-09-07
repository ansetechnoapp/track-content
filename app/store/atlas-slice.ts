import { createSlice, type PayloadAction } from "@reduxjs/toolkit";

export type AtlasNodeType =
  | "frame" | "idea" | "thought" | "question" | "observation" | "hypothesis" | "decision"
  | "niche" | "subniche" | "audience" | "tag" | "source" | "image" | "video" | "prompt"
  | "scene" | "sound" | "publication" | "channel" | "similar" | "variants" | "rights"
  | "capcut" | "comment" | "task" | "result" | "metric";

export type AtlasVariantPreview = { label: string; body: string; image?: string };
export type AtlasNode = {
  id: string;
  type: AtlasNodeType;
  title: string;
  body: string;
  x: number;
  y: number;
  width: number;
  height: number;
  image?: string;
  previewImages?: string[];
  prompt?: string;
  meta?: string;
  status?: string;
  step?: string;
  variant?: string;
  relations?: string[];
  variants?: AtlasVariantPreview[];
};

export type AtlasLinkRelation = "Inspire" | "Produit" | "Référence";
export type AtlasConnection = {
  id: string;
  sourceId: string;
  targetId: string;
  tone: "purple" | "orange" | "blue" | "green" | "red" | "ink" | "dotted";
  relation?: AtlasLinkRelation;
};
export type AtlasHistoryEvent = {
  id: string;
  title: string;
  detail: string;
  time: string;
  tone: "purple" | "green" | "orange";
};
export type AtlasCanvasSnapshot = {
  nodes: AtlasNode[];
  connections: AtlasConnection[];
};
export type AtlasProjectState = AtlasCanvasSnapshot & {
  history: AtlasHistoryEvent[];
  undoStack: AtlasCanvasSnapshot[];
  redoStack: AtlasCanvasSnapshot[];
};
type AtlasState = { byProjectId: Record<string, AtlasProjectState> };

const initialState: AtlasState = { byProjectId: {} };
const emptyProject = (): AtlasProjectState => ({ nodes: [], connections: [], history: [], undoStack: [], redoStack: [] });

const atlasSlice = createSlice({
  name: "atlas",
  initialState,
  reducers: {
    // eslint-disable-next-line @typescript-eslint/no-unused-vars
    atlasSnapshotHydrateRequested: (_state, _action: PayloadAction<{ projectId: string }>) => {},
    atlasCanvasInitialized: (state, action: PayloadAction<{ projectId: string; nodes: AtlasNode[]; connections: AtlasConnection[] }>) => {
      if (!state.byProjectId[action.payload.projectId]) {
        state.byProjectId[action.payload.projectId] = {
          ...emptyProject(),
          nodes: action.payload.nodes,
          connections: action.payload.connections,
        };
      }
    },
    atlasSnapshotLoaded: (state, action: PayloadAction<{ projectId: string; snapshot: Partial<AtlasProjectState> & AtlasCanvasSnapshot }>) => {
      const snapshot = action.payload.snapshot;
      state.byProjectId[action.payload.projectId] = {
        nodes: snapshot.nodes || [],
        connections: snapshot.connections || [],
        history: snapshot.history || [],
        undoStack: snapshot.undoStack || [],
        redoStack: snapshot.redoStack || [],
      };
    },
    atlasCanvasChanged: (state, action: PayloadAction<{ projectId: string; nodes?: AtlasNode[]; connections?: AtlasConnection[] }>) => {
      const current = state.byProjectId[action.payload.projectId] || emptyProject();
      state.byProjectId[action.payload.projectId] = {
        ...current,
        nodes: action.payload.nodes || current.nodes,
        connections: action.payload.connections || current.connections,
      };
    },
    atlasHistoryChanged: (state, action: PayloadAction<{ projectId: string; history: AtlasHistoryEvent[] }>) => {
      const current = state.byProjectId[action.payload.projectId] || emptyProject();
      state.byProjectId[action.payload.projectId] = { ...current, history: action.payload.history };
    },
    atlasUndo: (state, action: PayloadAction<{ projectId: string }>) => {
      const current = state.byProjectId[action.payload.projectId];
      if (!current?.undoStack.length) return;
      const previous = current.undoStack[current.undoStack.length - 1];
      current.undoStack = current.undoStack.slice(0, -1);
      current.redoStack = [...current.redoStack, { nodes: current.nodes, connections: current.connections }].slice(-30);
      current.nodes = previous.nodes;
      current.connections = previous.connections;
    },
    atlasRedo: (state, action: PayloadAction<{ projectId: string }>) => {
      const current = state.byProjectId[action.payload.projectId];
      if (!current?.redoStack.length) return;
      const next = current.redoStack[current.redoStack.length - 1];
      current.redoStack = current.redoStack.slice(0, -1);
      current.undoStack = [...current.undoStack, { nodes: current.nodes, connections: current.connections }].slice(-30);
      current.nodes = next.nodes;
      current.connections = next.connections;
    },
    atlasUndoRecorded: (state, action: PayloadAction<{ projectId: string; snapshot: AtlasCanvasSnapshot }>) => {
      const current = state.byProjectId[action.payload.projectId] || emptyProject();
      state.byProjectId[action.payload.projectId] = {
        ...current,
        undoStack: [...current.undoStack, action.payload.snapshot].slice(-30),
        redoStack: [],
      };
    },
    atlasReset: (state, action: PayloadAction<{ projectId: string }>) => {
      delete state.byProjectId[action.payload.projectId];
    },
  },
});

export const {
  atlasSnapshotHydrateRequested,
  atlasCanvasInitialized,
  atlasSnapshotLoaded,
  atlasCanvasChanged,
  atlasHistoryChanged,
  atlasUndo,
  atlasRedo,
  atlasUndoRecorded,
  atlasReset,
} = atlasSlice.actions;
export const atlasReducer = atlasSlice.reducer;
export const selectAtlasProject = (state: { atlas: AtlasState }, projectId: string) => state.atlas.byProjectId[projectId];
export const atlasStorageKey = (projectId: string) => `content-atlas:v2:${projectId}`;
export type { AtlasState };
