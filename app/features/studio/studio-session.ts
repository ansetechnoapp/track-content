export type StudioEnvironment =
  | "inbox"
  | "idea"
  | "production"
  | "operations"
  | "atlas"
  | "tools";

export type StudioTool =
  | "speech"
  | "captures"
  | "voice"
  | "audio"
  | "capcut"
  | "reuse"
  | "comparison"
  | "motion"
  | "dynamic-text"
  | "quiz-video"
  | "frame-animation"
  | "visual-variation"
  | "compilation"
  | "hyperframes"
  | "vectorize"
  | "scripts"
  | "dossiers"
  | "media";

export type StudioWorkspace = "content" | "tools";

export type StudioView = "cockpit" | "matrix" | "validation";

export type StudioRoute = {
  environment: StudioEnvironment;
  projectId: string;
  ideaId: string;
  draftId: string;
  capcutDraftId: string;
  capcutMediaId: string;
  view: StudioView;
  tool: StudioTool;
};

export type StudioSession = StudioRoute & {
  toolsDashboard?: boolean;
};

// Navigation context is a per-tab concern. Keeping it in localStorage would
// let the last tab opened overwrite the fallback session of every other tab.
// The URL remains authoritative; sessionStorage only restores a tab after a
// refresh or when that tab is opened without an explicit query string.
export const STUDIO_SESSION_KEYS: Record<StudioWorkspace, string> = {
  content: "track-content:studio-session:v3",
  tools: "track-content:tools-session:v1",
};

const environments = new Set<StudioEnvironment>([
  "inbox",
  "idea",
  "production",
  "operations",
  "atlas",
  "tools",
]);
const tools = new Set<StudioTool>([
  "speech",
  "captures",
  "voice",
  "audio",
  "capcut",
  "reuse",
  "comparison",
  "motion",
  "dynamic-text",
  "quiz-video",
  "frame-animation",
  "visual-variation",
  "compilation",
  "hyperframes",
  "vectorize",
  "scripts",
  "dossiers",
  "media",
]);
const views = new Set<StudioView>(["cockpit", "matrix", "validation"]);

export const defaultStudioRoute: StudioRoute = {
  environment: "inbox",
  projectId: "",
  ideaId: "",
  draftId: "",
  capcutDraftId: "",
  capcutMediaId: "",
  view: "cockpit",
  tool: "speech",
};

function valueFrom(value: string | null, allowed: Set<string>, fallback: string): string {
  return value && allowed.has(value) ? value : fallback;
}

export function normalizeStudioRoute(value: Partial<StudioRoute>): StudioRoute {
  const requestedEnvironment = typeof value.environment === "string" ? (value.environment as string) : null;
  const legacyMotionEnvironment = requestedEnvironment === "motion";
  const requestedTool = typeof value.tool === "string" ? String(value.tool) : null;
  const normalizedTool = requestedTool === "export" ? "reuse" : requestedTool;
  return {
    environment: valueFrom(
      legacyMotionEnvironment ? "tools" : requestedEnvironment,
      environments,
      defaultStudioRoute.environment,
    ) as StudioEnvironment,
    projectId: typeof value.projectId === "string" ? value.projectId : "",
    ideaId: typeof value.ideaId === "string" ? value.ideaId : "",
    draftId: typeof value.draftId === "string" ? value.draftId : "",
    capcutDraftId: typeof value.capcutDraftId === "string" ? value.capcutDraftId : "",
    capcutMediaId: typeof value.capcutMediaId === "string" ? value.capcutMediaId : "",
    view: valueFrom(
      typeof value.view === "string" ? value.view : null,
      views,
      defaultStudioRoute.view,
    ) as StudioView,
    tool: valueFrom(
      legacyMotionEnvironment ? "motion" : normalizedTool,
      tools,
      defaultStudioRoute.tool,
    ) as StudioTool,
  };
}

export function parseStudioSearch(search: string): StudioRoute {
  const params = new URLSearchParams(search.startsWith("?") ? search.slice(1) : search);
  return normalizeStudioRoute({
    environment: (params.get("environment") || undefined) as StudioEnvironment | undefined,
    projectId: params.get("projectId") || "",
    ideaId: params.get("ideaId") || "",
    draftId: params.get("draftId") || "",
    capcutDraftId: params.get("capcutDraftId") || "",
    capcutMediaId: params.get("capcutMediaId") || "",
    view: (params.get("view") || undefined) as StudioView | undefined,
    tool: (params.get("tool") || undefined) as StudioTool | undefined,
  });
}

export function readStudioSession(workspace: StudioWorkspace = "content"): StudioSession | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.sessionStorage.getItem(STUDIO_SESSION_KEYS[workspace]);
    if (!raw) return null;
    const value = JSON.parse(raw) as Partial<StudioSession>;
    const sessionSearch = new URLSearchParams({
      environment: typeof value.environment === "string" ? value.environment : "",
      projectId: typeof value.projectId === "string" ? value.projectId : "",
      ideaId: typeof value.ideaId === "string" ? value.ideaId : "",
      draftId: typeof value.draftId === "string" ? value.draftId : "",
      capcutDraftId: typeof value.capcutDraftId === "string" ? value.capcutDraftId : "",
      capcutMediaId: typeof value.capcutMediaId === "string" ? value.capcutMediaId : "",
      view: typeof value.view === "string" ? value.view : "",
      tool: typeof value.tool === "string" ? value.tool : "",
    });
    const parsedRoute = parseStudioSearch(sessionSearch.toString());
    const route = workspace === "tools"
      ? normalizeStudioRoute({ ...parsedRoute, environment: "tools" })
      : parsedRoute.environment === "tools"
        ? normalizeStudioRoute({ ...parsedRoute, environment: "inbox" })
        : parsedRoute;
    return {
      ...route,
      toolsDashboard: value.toolsDashboard === true,
    };
  } catch {
    return null;
  }
}

export function writeStudioSession(session: StudioSession, workspace: StudioWorkspace = "content"): void {
  if (typeof window === "undefined") return;
  try {
    window.sessionStorage.setItem(STUDIO_SESSION_KEYS[workspace], JSON.stringify(session));
  } catch {
    // The studio remains usable when sessionStorage is disabled or full.
  }
}

export function studioSearch(route: StudioRoute): string {
  const safeRoute = normalizeStudioRoute(route);
  const params = new URLSearchParams();
  if (safeRoute.environment !== defaultStudioRoute.environment) params.set("environment", safeRoute.environment);
  if (safeRoute.projectId) params.set("projectId", safeRoute.projectId);
  if (safeRoute.ideaId) params.set("ideaId", safeRoute.ideaId);
  if (safeRoute.environment === "inbox" && safeRoute.draftId) params.set("draftId", safeRoute.draftId);
  if (safeRoute.environment === "tools" && ["speech", "frame-animation"].includes(safeRoute.tool) && safeRoute.capcutDraftId) params.set("capcutDraftId", safeRoute.capcutDraftId);
  if (safeRoute.environment === "tools" && ["speech", "frame-animation"].includes(safeRoute.tool) && safeRoute.capcutMediaId) params.set("capcutMediaId", safeRoute.capcutMediaId);
  if (safeRoute.environment === "operations" && safeRoute.view !== "cockpit") params.set("view", safeRoute.view);
  if (safeRoute.environment === "tools" && safeRoute.tool !== defaultStudioRoute.tool) params.set("tool", safeRoute.tool);
  const query = params.toString();
  return query ? `?${query}` : "";
}

export function studioHref(route: StudioRoute): string {
  return `/studio${studioSearch(route)}`;
}

export function toolsSearch(route: StudioRoute, dashboard = false): string {
  const safeRoute = normalizeStudioRoute({ ...route, environment: "tools" });
  const params = new URLSearchParams();
  if (safeRoute.projectId) params.set("projectId", safeRoute.projectId);
  if (!dashboard) {
    params.set("tool", safeRoute.tool);
  }
  if (safeRoute.capcutDraftId) params.set("capcutDraftId", safeRoute.capcutDraftId);
  if (safeRoute.capcutMediaId) params.set("capcutMediaId", safeRoute.capcutMediaId);
  const query = params.toString();
  return query ? `?${query}` : "";
}

export function toolsHref(route: StudioRoute, dashboard = false): string {
  return `/tools${toolsSearch(route, dashboard)}`;
}
