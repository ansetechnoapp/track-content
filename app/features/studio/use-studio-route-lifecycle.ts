import {
  useEffect,
  type Dispatch,
  type MutableRefObject,
  type SetStateAction,
} from "react";
import type { ContentProductionProject } from "../../domain/content-production";
import {
  normalizeStudioRoute,
  parseStudioSearch,
  readStudioSession,
  studioHref,
  toolsHref,
  writeStudioSession,
  type StudioEnvironment,
  type StudioRoute,
  type StudioTool,
  type StudioWorkspace,
} from "./studio-session";
import { routeChanged, routeHydrated } from "../../store/studio-slice";
import type { AppDispatch } from "../../store/store";

type SearchParams = Pick<URLSearchParams, "get">;

type Options = {
  dispatch: AppDispatch;
  workspace: StudioWorkspace;
  search: SearchParams;
  toolOptions: readonly { key: StudioTool }[];
  isDashboardSearch: (search: URLSearchParams) => boolean;
  initialRoute: StudioRoute;
  route: StudioRoute;
  activeProject: ContentProductionProject | undefined;
  activeProjectId: string;
  activeIdeaId: string;
  workspaceHydrated: boolean;
  toolsProject: ContentProductionProject | undefined;
  requestedProjectMissing: boolean;
  staleToolsProject: boolean;
  toolsDashboard: boolean;
  desktopProjectContext?: {
    controlled: boolean;
    ready: boolean;
    projectId: string;
    result: "applied" | "rejected" | null;
  };
  sessionBootstrapReadyRef: MutableRefObject<boolean>;
  setMountedEnvironments: Dispatch<SetStateAction<Set<StudioEnvironment>>>;
  setRouteReady: Dispatch<SetStateAction<boolean>>;
  setToolsDashboard: Dispatch<SetStateAction<boolean>>;
};

export function useStudioRouteLifecycle({
  dispatch,
  workspace,
  search,
  toolOptions,
  isDashboardSearch,
  initialRoute,
  route,
  activeProject,
  activeProjectId,
  activeIdeaId,
  workspaceHydrated,
  toolsProject,
  requestedProjectMissing,
  staleToolsProject,
  toolsDashboard,
  desktopProjectContext,
  sessionBootstrapReadyRef,
  setMountedEnvironments,
  setRouteReady,
  setToolsDashboard,
}: Options): void {
  const desktopContextControlled = workspace === "tools" && desktopProjectContext?.controlled === true;
  const desktopContextReady = !desktopContextControlled || desktopProjectContext?.ready === true;
  const desktopContextApplied = desktopContextControlled && desktopProjectContext?.result === "applied";
  const desktopProjectId = desktopProjectContext?.projectId || "";

  useEffect(() => {
    if (workspace !== "content" || initialRoute.environment !== "tools") return;
    window.location.replace(toolsHref(initialRoute));
  }, [initialRoute, workspace]);

  useEffect(() => {
    if (search.get("tool") !== "analyse-cto") return;
    const next = { ...initialRoute, tool: "speech" as StudioTool };
    window.history.replaceState(
      null,
      "",
      workspace === "tools" ? toolsHref(next) : studioHref(next),
    );
  }, [initialRoute, search, workspace]);

  useEffect(() => {
    const rawTool = search.get("tool");
    const requestedTool = rawTool === "export" ? "reuse" : rawTool;
    if (
      workspace !== "tools" ||
      !requestedTool ||
      requestedTool === "analyse-cto" ||
      toolOptions.some((item) => item.key === requestedTool)
    ) {
      if (workspace === "tools" && rawTool === "export") {
        window.history.replaceState(
          null,
          "",
          toolsHref({ ...initialRoute, tool: "reuse" }, false),
        );
      }
      return;
    }
    window.history.replaceState(null, "", toolsHref(initialRoute, true));
  }, [initialRoute, search, toolOptions, workspace]);

  useEffect(() => {
    const saved = readStudioSession(workspace);
    if (desktopContextControlled) {
      const hasUrlRoute = Boolean(window.location.search);
      const dashboard = hasUrlRoute
        ? isDashboardSearch(new URLSearchParams(window.location.search))
        : saved?.toolsDashboard === true;
      const source = hasUrlRoute ? initialRoute : saved || initialRoute;
      const next = normalizeStudioRoute({
        ...source,
        environment: "tools",
        projectId: desktopProjectId,
        ideaId: "",
        capcutDraftId: "",
        capcutMediaId: "",
      });
      sessionBootstrapReadyRef.current = true;
      dispatch(routeHydrated(next));
      setMountedEnvironments((current) => new Set(current).add("tools"));
      setToolsDashboard(dashboard);
      window.history.replaceState(null, "", toolsHref(next, dashboard));
      const readyTimer = window.setTimeout(() => setRouteReady(true), 0);
      const onPopState = () => {
        const parsed = normalizeStudioRoute({
          ...parseStudioSearch(window.location.search),
          environment: "tools",
          projectId: desktopProjectId,
          ideaId: "",
          capcutDraftId: "",
          capcutMediaId: "",
        });
        dispatch(routeHydrated(parsed));
        setMountedEnvironments((current) => new Set(current).add("tools"));
        setToolsDashboard(isDashboardSearch(new URLSearchParams(window.location.search)));
        setRouteReady(true);
      };
      window.addEventListener("popstate", onPopState);
      return () => {
        window.clearTimeout(readyTimer);
        window.removeEventListener("popstate", onPopState);
      };
    }
    if (!window.location.search && saved) {
      const timer = window.setTimeout(() => {
        sessionBootstrapReadyRef.current = true;
        dispatch(routeHydrated(saved));
        setMountedEnvironments(new Set([saved.environment]));
        setToolsDashboard(
          workspace === "tools" && saved.toolsDashboard === true,
        );
        window.history.replaceState(
          null,
          "",
          workspace === "tools"
            ? toolsHref(saved, saved.toolsDashboard === true)
            : studioHref(saved),
        );
        setRouteReady(true);
      }, 0);
      const onPopState = () => {
        const parsed = parseStudioSearch(window.location.search);
        const next =
          workspace === "tools"
            ? normalizeStudioRoute({ ...parsed, environment: "tools" })
            : parsed;
        dispatch(routeHydrated(next));
        setMountedEnvironments((current) =>
          new Set(current).add(next.environment),
        );
        setToolsDashboard(
          workspace === "tools" &&
            isDashboardSearch(new URLSearchParams(window.location.search)),
        );
        setRouteReady(true);
      };
      window.addEventListener("popstate", onPopState);
      return () => {
        window.clearTimeout(timer);
        window.removeEventListener("popstate", onPopState);
      };
    }
    sessionBootstrapReadyRef.current = true;
    const readyTimer = window.setTimeout(() => setRouteReady(true), 0);
    const onPopState = () => {
      const parsed = parseStudioSearch(window.location.search);
      const next =
        workspace === "tools"
          ? normalizeStudioRoute({ ...parsed, environment: "tools" })
          : parsed;
      dispatch(routeHydrated(next));
      setMountedEnvironments((current) =>
        new Set(current).add(next.environment),
      );
      setToolsDashboard(
        workspace === "tools" &&
          isDashboardSearch(new URLSearchParams(window.location.search)),
      );
      setRouteReady(true);
    };
    window.addEventListener("popstate", onPopState);
    return () => {
      window.clearTimeout(readyTimer);
      window.removeEventListener("popstate", onPopState);
    };
  }, [
    dispatch,
    isDashboardSearch,
    sessionBootstrapReadyRef,
    setMountedEnvironments,
    setRouteReady,
    setToolsDashboard,
    workspace,
    desktopContextControlled,
    desktopProjectId,
    initialRoute,
  ]);

  useEffect(() => {
    if (
      !workspaceHydrated ||
      !sessionBootstrapReadyRef.current ||
      requestedProjectMissing ||
      !desktopContextReady
    )
      return;
    const keepSpeechProjectExplicit =
      route.environment === "tools" &&
      route.tool === "speech" &&
      !route.projectId;
    const nextProjectId = desktopContextControlled
      ? desktopProjectId
      : keepSpeechProjectExplicit
        ? ""
        : activeProject?.projectId || "";
    const nextIdeaId = desktopContextControlled
      ? desktopContextApplied ? activeIdeaId : ""
      : activeIdeaId;
    // The persisted Studio ↔ CapCut link remains authoritative over older URL draft IDs.
    const canonicalToolsDraftId =
      workspace === "tools"
        ? toolsProject?.capcutDrafts?.[0]?.draftId ||
          toolsProject?.comparison?.capcutDraftId ||
          ""
        : "";
    const nextCapcutDraftId = desktopContextControlled
      ? desktopContextApplied ? canonicalToolsDraftId : ""
      : staleToolsProject
        ? ""
        : workspace === "tools"
          ? canonicalToolsDraftId
          : route.capcutDraftId;
    const nextCapcutMediaId = desktopContextControlled
      ? desktopContextApplied ? route.capcutMediaId : ""
      : staleToolsProject ? "" : route.capcutMediaId;
    if (
      route.projectId === nextProjectId &&
      route.ideaId === nextIdeaId &&
      route.capcutDraftId === nextCapcutDraftId &&
      route.capcutMediaId === nextCapcutMediaId
    ) {
      return;
    }
    const next = {
      ...route,
      projectId: nextProjectId,
      ideaId: nextIdeaId,
      capcutDraftId: nextCapcutDraftId,
      capcutMediaId: nextCapcutMediaId,
    };
    const timer = window.setTimeout(() => {
      dispatch(routeChanged(next));
      window.history.replaceState(
        null,
        "",
        workspace === "tools"
          ? toolsHref(next, toolsDashboard)
          : studioHref(next),
      );
    }, 0);
    return () => window.clearTimeout(timer);
  }, [
    activeIdeaId,
    activeProject?.projectId,
    dispatch,
    requestedProjectMissing,
    route,
    sessionBootstrapReadyRef,
    staleToolsProject,
    toolsDashboard,
    toolsProject,
    workspace,
    workspaceHydrated,
    desktopContextControlled,
    desktopContextReady,
    desktopContextApplied,
    desktopProjectId,
  ]);

  useEffect(() => {
    if (!workspaceHydrated || !sessionBootstrapReadyRef.current || !desktopContextReady) return;
    const storedProjectId = desktopContextControlled
      ? desktopProjectId
      : route.environment === "tools" && route.tool === "speech"
        ? route.projectId
        : activeProjectId;
    writeStudioSession(
      {
        ...route,
        projectId: storedProjectId,
        ideaId: activeIdeaId,
        toolsDashboard,
      },
      workspace,
    );
  }, [
    activeIdeaId,
    activeProjectId,
    route,
    sessionBootstrapReadyRef,
    toolsDashboard,
    workspace,
    workspaceHydrated,
    desktopContextReady,
    desktopContextControlled,
    desktopProjectId,
  ]);
}
