import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import type { FrameAnimationTemplate } from "../domain/frame-animation";
import type { CompilationTemplate } from "../domain/compilation";

export type CapCutTransitionTemplate = {
  id: string;
  name: string;
  steps: string[];
};

export type PreferencesState = {
  customProductionNiches: string[];
  customProductionTypes: string[];
  capcutTemplates: CapCutTransitionTemplate[];
  frameAnimationTemplates: FrameAnimationTemplate[];
  compilationTemplates: CompilationTemplate[];
};

const initialState: PreferencesState = {
  customProductionNiches: [],
  customProductionTypes: [],
  capcutTemplates: [],
  frameAnimationTemplates: [],
  compilationTemplates: [],
};

const preferencesSlice = createSlice({
  name: "preferences",
  initialState,
  reducers: {
    preferencesHydrateRequested() {},
    preferencesHydrated(state, action: PayloadAction<Partial<PreferencesState>>) {
      if (Array.isArray(action.payload.customProductionNiches)) state.customProductionNiches = action.payload.customProductionNiches;
      if (Array.isArray(action.payload.customProductionTypes)) state.customProductionTypes = action.payload.customProductionTypes;
      if (Array.isArray(action.payload.capcutTemplates)) state.capcutTemplates = action.payload.capcutTemplates;
      if (Array.isArray(action.payload.frameAnimationTemplates)) state.frameAnimationTemplates = action.payload.frameAnimationTemplates;
      if (Array.isArray(action.payload.compilationTemplates)) state.compilationTemplates = action.payload.compilationTemplates;
    },
    productionLibrariesChanged(state, action: PayloadAction<{ kind: "niches" | "types"; values: string[] }>) {
      if (action.payload.kind === "niches") state.customProductionNiches = action.payload.values;
      else state.customProductionTypes = action.payload.values;
    },
    capcutTemplatesChanged(state, action: PayloadAction<CapCutTransitionTemplate[]>) {
      state.capcutTemplates = action.payload;
    },
    frameAnimationTemplatesChanged(state, action: PayloadAction<FrameAnimationTemplate[]>) {
      state.frameAnimationTemplates = action.payload;
    },
    compilationTemplatesChanged(state, action: PayloadAction<CompilationTemplate[]>) {
      state.compilationTemplates = action.payload;
    },
  },
});

export const {
  preferencesHydrateRequested,
  preferencesHydrated,
  productionLibrariesChanged,
  capcutTemplatesChanged,
  frameAnimationTemplatesChanged,
  compilationTemplatesChanged,
} = preferencesSlice.actions;
export const preferencesReducer = preferencesSlice.reducer;
