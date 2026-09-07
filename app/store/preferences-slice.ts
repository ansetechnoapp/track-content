import { createSlice, type PayloadAction } from "@reduxjs/toolkit";

export type CapCutTransitionTemplate = {
  id: string;
  name: string;
  steps: string[];
};

export type PreferencesState = {
  customProductionNiches: string[];
  customProductionTypes: string[];
  capcutTemplates: CapCutTransitionTemplate[];
};

const initialState: PreferencesState = {
  customProductionNiches: [],
  customProductionTypes: [],
  capcutTemplates: [],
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
    },
    productionLibrariesChanged(state, action: PayloadAction<{ kind: "niches" | "types"; values: string[] }>) {
      if (action.payload.kind === "niches") state.customProductionNiches = action.payload.values;
      else state.customProductionTypes = action.payload.values;
    },
    capcutTemplatesChanged(state, action: PayloadAction<CapCutTransitionTemplate[]>) {
      state.capcutTemplates = action.payload;
    },
  },
});

export const {
  preferencesHydrateRequested,
  preferencesHydrated,
  productionLibrariesChanged,
  capcutTemplatesChanged,
} = preferencesSlice.actions;
export const preferencesReducer = preferencesSlice.reducer;

