import { createSlice, type PayloadAction } from "@reduxjs/toolkit";
import {
  defaultStudioRoute,
  normalizeStudioRoute,
  type StudioRoute,
} from "../features/studio/studio-session";

export type StudioTheme = "light" | "dark";

export type StudioState = {
  route: StudioRoute;
  theme: StudioTheme;
};

const initialState: StudioState = {
  route: defaultStudioRoute,
  theme: "light",
};

const studioSlice = createSlice({
  name: "studio",
  initialState,
  reducers: {
    routeHydrated(state, action: PayloadAction<Partial<StudioRoute>>) {
      state.route = normalizeStudioRoute(action.payload);
    },
    routeChanged(state, action: PayloadAction<Partial<StudioRoute>>) {
      state.route = normalizeStudioRoute({ ...state.route, ...action.payload });
    },
    projectSelected(state, action: PayloadAction<string>) {
      state.route = normalizeStudioRoute({
        ...state.route,
        projectId: action.payload,
        capcutDraftId: "",
        capcutMediaId: "",
      });
    },
    environmentSelected(state, action: PayloadAction<StudioRoute["environment"]>) {
      state.route = normalizeStudioRoute({ ...state.route, environment: action.payload });
    },
    toolSelected(state, action: PayloadAction<StudioRoute["tool"]>) {
      state.route = normalizeStudioRoute({
        ...state.route,
        environment: "tools",
        tool: action.payload,
      });
    },
    themeHydrated(state, action: PayloadAction<StudioTheme>) {
      state.theme = action.payload;
    },
    themeChanged(state, action: PayloadAction<StudioTheme>) {
      state.theme = action.payload;
    },
    themeHydrateRequested() {},
  },
});

export const {
  routeHydrated,
  routeChanged,
  projectSelected,
  environmentSelected,
  toolSelected,
  themeHydrated,
  themeChanged,
  themeHydrateRequested,
} = studioSlice.actions;

export const studioReducer = studioSlice.reducer;
