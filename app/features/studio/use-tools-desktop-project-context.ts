"use client";

import { useEffect, useRef, useState } from "react";
import type { ContentProductionProject } from "../../domain/content-production";
import { routeChanged } from "../../store/studio-slice";
import { useAppDispatch, useAppStore } from "../../store/hooks";
import {
  desktopProjectContextKey,
  desktopProjectContextResultMessage,
  parseDesktopProjectContext,
  TOOLS_DESKTOP_PROJECT_CONTEXT_EVENT,
  type DesktopProjectContextResult,
  type DesktopProjectContextSnapshot,
} from "./tools-desktop-project-context";
import { isToolsDashboardSearch } from "../../components/studio-shell-configuration";
import { toolsHref, writeStudioSession } from "./studio-session";

type DesktopProjectContextBridge = {
  postMessage: (message: string) => void;
};

type UseToolsDesktopProjectContextOptions = {
  enabled: boolean;
  projects: readonly ContentProductionProject[];
  workspaceHydrated: boolean;
  workspaceOwnerMatches: boolean;
  routeReady: boolean;
};

type DesktopProjectContextState = {
  controlled: boolean;
  ready: boolean;
  snapshot: DesktopProjectContextSnapshot | null;
  result: DesktopProjectContextResult | null;
  failure: string;
};

type Evaluation = {
  key: string;
  project: ContentProductionProject | undefined;
  workspaceOwnerMatches: boolean;
  workspaceHydrated: boolean;
};

function nativeBridge(): DesktopProjectContextBridge | undefined {
  if (typeof window === "undefined") return undefined;
  return (window as Window & { ipc?: DesktopProjectContextBridge }).ipc;
}

function initialContextState(): DesktopProjectContextState {
  if (typeof window === "undefined") {
    return { controlled: false, ready: true, snapshot: null, result: null, failure: "" };
  }
  const desktopWindow = window as Window & {
    ipc?: DesktopProjectContextBridge;
    __TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__?: unknown;
  };
  const snapshot = parseDesktopProjectContext(desktopWindow.__TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__);
  const controlled = Boolean(desktopWindow.ipc || snapshot);
  return {
    controlled,
    ready: !controlled,
    snapshot,
    result: null,
    failure: "",
  };
}

function postContextResult(
  snapshot: DesktopProjectContextSnapshot,
  status: DesktopProjectContextResult,
): void {
  try {
    nativeBridge()?.postMessage(JSON.stringify(desktopProjectContextResultMessage(snapshot, status)));
  } catch {
    // The native surface reports a missing acknowledgement as a context sync failure.
  }
  window.dispatchEvent(new Event("track-content:desktop-project-context-settled"));
}

function linkedDraftId(project: ContentProductionProject): string {
  return project.capcutDrafts?.[0]?.draftId || project.comparison?.capcutDraftId || "";
}

export function useToolsDesktopProjectContext({
  enabled,
  projects,
  workspaceHydrated,
  workspaceOwnerMatches,
  routeReady,
}: UseToolsDesktopProjectContextOptions) {
  const dispatch = useAppDispatch();
  const appStore = useAppStore();
  const [context, setContext] = useState<DesktopProjectContextState>(initialContextState);
  const latestSnapshot = useRef<DesktopProjectContextSnapshot | null>(context.snapshot);
  const lastResult = useRef<{ key: string; status: DesktopProjectContextResult } | null>(null);
  const lastEvaluation = useRef<Evaluation | null>(null);

  useEffect(() => {
    if (!enabled) return;

    const receive = (value: unknown) => {
      const snapshot = parseDesktopProjectContext(value);
      if (!snapshot) return;
      const previous = latestSnapshot.current;
      if (previous?.session_id === snapshot.session_id) {
        if (snapshot.revision < previous.revision
          || (snapshot.revision === previous.revision && snapshot.request_id !== previous.request_id)) {
          postContextResult(snapshot, "rejected");
          return;
        }
        if (snapshot.revision === previous.revision && snapshot.request_id === previous.request_id) {
          const key = desktopProjectContextKey(snapshot);
          const previousResult = lastResult.current;
          if (previousResult?.key === key) postContextResult(snapshot, previousResult.status);
          return;
        }
      }

      latestSnapshot.current = snapshot;
      lastEvaluation.current = null;
      lastResult.current = null;
      setContext({ controlled: true, ready: false, snapshot, result: null, failure: "" });
    };

    const listener: EventListener = (event) => {
      receive((event as CustomEvent<unknown>).detail);
    };
    window.addEventListener(TOOLS_DESKTOP_PROJECT_CONTEXT_EVENT, listener);

    const desktopWindow = window as Window & {
      ipc?: DesktopProjectContextBridge;
      __TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__?: unknown;
    };
    if (desktopWindow.__TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__ !== undefined) {
      receive(desktopWindow.__TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__);
    }
    try {
      desktopWindow.ipc?.postMessage(JSON.stringify({ type: "desktop-project-context-ready" }));
    } catch {
      // The initial script and page-load publication remain the authoritative delivery paths.
    }

    return () => window.removeEventListener(TOOLS_DESKTOP_PROJECT_CONTEXT_EVENT, listener);
  }, [enabled]);

  useEffect(() => {
    if (!enabled || !context.controlled || !context.snapshot || !routeReady || !workspaceHydrated) return;
    const snapshot = context.snapshot;
    const key = desktopProjectContextKey(snapshot);
    if (latestSnapshot.current && desktopProjectContextKey(latestSnapshot.current) !== key) return;

    const projectId = snapshot.project?.project_id || "";
    const project = projectId && workspaceOwnerMatches
      ? projects.find((item) => item.projectId === projectId)
      : undefined;
    const previousEvaluation = lastEvaluation.current;
    if (previousEvaluation?.key === key
      && previousEvaluation.project === project
      && previousEvaluation.workspaceOwnerMatches === workspaceOwnerMatches
      && previousEvaluation.workspaceHydrated === workspaceHydrated) return;

    let result: DesktopProjectContextResult = "applied";
    let failure = "";
    let verifiedDraftId = "";
    if (snapshot.project) {
      if (!workspaceOwnerMatches) {
        result = "rejected";
        failure = "Le propriétaire du workspace /tools ne correspond pas à la session Desktop. Le projet global reste sélectionné, mais ses données restent bloquées.";
      } else if (!project) {
        result = "rejected";
        failure = `Le projet global « ${snapshot.project.title} » (${snapshot.project.project_id}) n’est pas disponible dans le workspace /tools. Aucun autre projet n’a été chargé.`;
      } else if (project.archivedAt) {
        result = "rejected";
        failure = `Le projet global « ${snapshot.project.title} » est archivé dans /tools. Aucun autre projet n’a été chargé.`;
      } else if (project.title !== snapshot.project.title) {
        result = "rejected";
        failure = `Le titre du projet global (${snapshot.project.title}) ne correspond pas au titre chargé dans /tools (${project.title}). Aucune donnée du projet n’a été ouverte.`;
      } else {
        verifiedDraftId = linkedDraftId(project);
        if (verifiedDraftId !== snapshot.project.draft_id) {
          result = "rejected";
          failure = `La liaison CapCut du projet global (${snapshot.project.draft_id || "aucun draftId"}) ne correspond pas à celle chargée dans /tools (${verifiedDraftId || "aucun draftId"}). Aucune donnée du projet n’a été ouverte.`;
        }
      }
    }

    const state = appStore.getState();
    const route = state.studio.route;
    const nextRoute = {
      ...route,
      environment: "tools" as const,
      projectId,
      ideaId: result === "applied" ? project?.origin?.ideaId || "" : "",
      capcutDraftId: result === "applied" ? verifiedDraftId : "",
      capcutMediaId: "",
    };
    const dashboard = isToolsDashboardSearch(new URLSearchParams(window.location.search));
    dispatch(routeChanged(nextRoute));
    window.history.replaceState(window.history.state, "", toolsHref(nextRoute, dashboard));
    writeStudioSession({ ...nextRoute, toolsDashboard: dashboard }, "tools");

    lastEvaluation.current = { key, project, workspaceOwnerMatches, workspaceHydrated };
    lastResult.current = { key, status: result };
    postContextResult(snapshot, result);
    setContext({ controlled: true, ready: true, snapshot, result, failure });
  }, [appStore, context, dispatch, enabled, projects, routeReady, workspaceHydrated, workspaceOwnerMatches]);

  const projectId = context.snapshot?.project?.project_id || "";
  return {
    ...context,
    projectId,
  };
}

