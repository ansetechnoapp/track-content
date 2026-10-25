"use client";

import { useSearchParams } from "next/navigation";
import { useEffect, useMemo, useRef, useState } from "react";
import { toolContextRequirement } from "../domain/tool-catalog";
import { readableErrorMessage } from "../domain/errors";
import { activeCapCutLinkRequirementError, type CapCutDraftLink, type ContentProductionProject } from "../domain/content-production";
import { capcutReportToMediaRecords, type ContentMediaRecord } from "../domain/content-media";
import type { ToolRun } from "../domain/tools-workspace";
import type { ThoughtTree } from "../domain/thought-tree";
import {
  normalizeStudioRoute,
  parseStudioSearch,
  studioHref,
  toolsHref,
  type StudioEnvironment,
  type StudioRoute,
} from "../features/studio/studio-session";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import {
  routeChanged,
  routeHydrated,
  themeChanged,
  themeHydrateRequested,
} from "../store/studio-slice";
import { selectProjects, selectThoughtTrees, selectWorkspaceHydrated, selectWorkspacePhase } from "../store/workspace-slice";
import { selectToolsAssets, selectToolsHydrated, selectToolsRuns, toolsHydrateRequested, toolsStorageKey } from "../store/tools-slice";
import { selectLocalPersistenceRecord } from "../store/local-persistence-slice";
import {
  flushWorkspaceDocument,
  linkCapcutDraftAtomically,
  patchProject,
  replaceCapcutDraftAtomically,
  retryWorkspace,
  saveProjectMediaEdits,
} from "../store/workspace-thunks";
import { useCapcutProjectsQuery, useLazyCapcutVisualVariationProjectQuery } from "../store/api";
import ToolsQueryError from "./tools-query-error";
import StudioProjectManager from "./studio-project-manager";
import LocalPersistenceStatus from "./local-persistence-status";
import { useToolsDesktopLifecycle } from "../features/studio/use-tools-desktop-lifecycle";
import { useToolsDesktopProjectContext } from "../features/studio/use-tools-desktop-project-context";
import { useToolMediaCatalogSync } from "../features/studio/use-tool-media-catalog-sync";
import { useStudioRouteLifecycle } from "../features/studio/use-studio-route-lifecycle";
import { useCapcutProjectReconciliation } from "../features/studio/use-capcut-project-reconciliation";
import {
  ContentThoughtTreeV3,
  IdeaDraftsInbox,
  ContentProductionStudio,
  DolaOperationsDeck,
  ContentAtlasV4,
} from "./studio-shell-modules";
import {
  TOOL_OPTIONS,
  environmentMeta,
  isToolsDashboardSearch,
  sidebarStatus,
  StudioPageHeader,
  StudioToolHeader,
} from "./studio-shell-configuration";
import { StudioMobileNavigation, StudioSidebarNavigation, StudioToolContextNavigation } from "./studio-shell-navigation";
import StudioToolsDashboard from "./studio-tools-dashboard";
import StudioShellHeader from "./studio-shell-header";
import StudioToolWorkspace, { StudioProjectRequired } from "./studio-tool-workspace";
import type { AudioPipelineWorkspaceProps } from "./audio-pipeline-workspace";

type UnifiedStudioShellProps = {
  workspace?: "content" | "tools";
  authenticatedOwnerKey?: string;
};

const NO_TOOL_RUNS: ToolRun[] = [];
const NO_PROJECTS: ContentProductionProject[] = [];
const NO_TREES: ThoughtTree[] = [];

export default function UnifiedStudioShell({ workspace = "content", authenticatedOwnerKey }: UnifiedStudioShellProps) {
  const search = useSearchParams();
  const dispatch = useAppDispatch();
  const storedProjects = useAppSelector(selectProjects);
  const storedTrees = useAppSelector(selectThoughtTrees);
  const hydrated = useAppSelector(selectWorkspaceHydrated);
  const phase = useAppSelector(selectWorkspacePhase);
  const toolAssets = useAppSelector(selectToolsAssets);
  const workspaceOwnerKey = useAppSelector((state) => state.workspace.owner);
  const workspaceOwnerMatches = workspace !== "tools" || !authenticatedOwnerKey || workspaceOwnerKey === authenticatedOwnerKey;
  const projects = workspaceOwnerMatches ? storedProjects : NO_PROJECTS;
  const trees = workspaceOwnerMatches ? storedTrees : NO_TREES;
  const ownerKey = authenticatedOwnerKey || workspaceOwnerKey;
  const toolsOwnerKey = useAppSelector((state) => state.tools.ownerKey);
  const toolsOwnerMatches = Boolean(ownerKey && ownerKey === toolsOwnerKey);
  const toolsHydrated = useAppSelector(selectToolsHydrated) && toolsOwnerMatches;
  const toolRuns = useAppSelector(selectToolsRuns);
  const toolsPersistence = useAppSelector((state) => {
    const storageKey = toolsStorageKey(ownerKey);
    return storageKey && state.tools.ownerKey === ownerKey
      ? selectLocalPersistenceRecord(state, storageKey)
      : undefined;
  });
  const route = useAppSelector((state) => state.studio.route);
  const theme = useAppSelector((state) => state.studio.theme);
  const initialRoute = useMemo(() => {
    const parsed = parseStudioSearch(search.toString());
    return workspace === "tools" ? normalizeStudioRoute({ ...parsed, environment: "tools" }) : parsed;
  }, [search, workspace]);
  const initialToolsDashboard = workspace === "tools" && isToolsDashboardSearch(new URLSearchParams(search.toString()));
  const sessionBootstrapReadyRef = useRef(Boolean(search.toString()));
  const [mountedEnvironments, setMountedEnvironments] = useState<Set<StudioEnvironment>>(
    () => new Set([initialRoute.environment]),
  );
  const [routeReady, setRouteReady] = useState(false);
  const [toolsDashboard, setToolsDashboard] = useState(initialToolsDashboard);
  const [mobileNavigationOpen, setMobileNavigationOpen] = useState(false);
  const [projectManagerOpen, setProjectManagerOpen] = useState(false);
  const [projectManagerCreateMode, setProjectManagerCreateMode] = useState(false);
  const [projectManagerInitialFilter, setProjectManagerInitialFilter] = useState<"active" | "archived">("active");
  const [projectManagerInitialTitle, setProjectManagerInitialTitle] = useState("");
  const [projectManagerOwnerKey, setProjectManagerOwnerKey] = useState("");
  const [capcutLinkNotice, setCapcutLinkNotice] = useState("");
  const desktopProjectContext = useToolsDesktopProjectContext({
    enabled: workspace === "tools",
    projects,
    workspaceHydrated: hydrated,
    workspaceOwnerMatches,
    routeReady,
  });
  const desktopProjectControlled = workspace === "tools" && desktopProjectContext.controlled;
  const desktopContextUsable = !desktopProjectControlled
    || (desktopProjectContext.ready && desktopProjectContext.result === "applied");
  const mobileMenuToggleRef = useRef<HTMLButtonElement | null>(null);
  const mobileMenuWasOpenRef = useRef(false);
  const capcutInventoryQuery = useCapcutProjectsQuery(undefined, {
    skip: !hydrated,
    pollingInterval: hydrated ? 30000 : 0,
    refetchOnFocus: true,
  });
  const capcutInventory = capcutInventoryQuery.currentData;
  const [loadCapcutVisualVariationProject] = useLazyCapcutVisualVariationProjectQuery();

  const activeProject = useMemo(() => {
    const requested = projects.find((item) => item.projectId === route.projectId);
    if (route.projectId) return requested && !requested.archivedAt ? requested : undefined;
    return workspace === "tools" ? undefined : projects.find((item) => !item.archivedAt);
  }, [route.projectId, projects, workspace]);
  const requestedProjectMissing = hydrated && workspace !== "tools" && Boolean(route.projectId) && !activeProject;
  const toolRequirement = toolContextRequirement(route.tool);
  const toolsProject = workspace === "tools" && activeProject
    && (toolsDashboard || toolRequirement === "none" || toolRequirement === "project" || !activeCapCutLinkRequirementError(activeProject))
    ? activeProject : undefined;
  const staleToolsProject = workspace === "tools" && Boolean(route.projectId) && !toolsProject;
  const activeProjectForWorkspace = workspace === "tools" ? toolsProject : activeProject;
  const activeProjectId = desktopProjectControlled
    ? route.projectId
    : requestedProjectMissing ? "" : activeProjectForWorkspace?.projectId || (workspace === "tools" ? "" : route.projectId);
  const activeIdeaId = useMemo(() => {
    if (route.ideaId && trees.some((tree) => tree.ideaId === route.ideaId)) return route.ideaId;
    if (activeProject?.origin?.ideaId && trees.some((tree) => tree.ideaId === activeProject.origin?.ideaId)) return activeProject.origin.ideaId;
    return "";
  }, [activeProject, route.ideaId, trees]);
  const meta = environmentMeta(route.environment);
  const localStatus = sidebarStatus(activeProject, phase);
  const completedStages = activeProject?.stages.filter((stage) => stage.done).length || 0;
  const totalStages = activeProject?.stages.length || 0;
  const assetCount = activeProject?.assets.length || 0;
  const activeSurface = route.environment === "tools" ? (toolsDashboard ? "tools-dashboard" : `tool:${route.tool}`) : route.environment;
  const activeSurfaceClass = `studio-contextbar-active-${activeSurface.replace(":", "-")}`;

  useEffect(() => {
    if (!authenticatedOwnerKey || toolsOwnerKey === authenticatedOwnerKey) return;
    dispatch(toolsHydrateRequested({ ownerKey: authenticatedOwnerKey }));
  }, [authenticatedOwnerKey, dispatch, toolsOwnerKey]);

  const { busy: desktopLifecycleBusy, notice: desktopLifecycleNotice } = useToolsDesktopLifecycle({
    enabled: workspace === "tools",
    projects,
    trees,
    ownerKey,
    toolRuns: toolsOwnerMatches ? toolRuns : NO_TOOL_RUNS,
    toolsHydrated,
    toolsPersistence,
  });

  const { failure: toolCatalogSyncFailure, retry: retryToolCatalogSync } = useToolMediaCatalogSync({
    activeProject: desktopProjectControlled && !desktopContextUsable ? undefined : activeProject,
    assets: toolAssets,
    workspaceHydrated: hydrated && (!desktopProjectControlled || desktopContextUsable),
    toolsHydrated,
  });

  const { notice: capcutDeletionNotice } = useCapcutProjectReconciliation({
    inventory: capcutInventory,
    inventoryError: capcutInventoryQuery.isError,
    workspaceHydrated: hydrated && (!desktopProjectControlled || desktopContextUsable),
    projects,
    route,
    toolsDashboard,
    workspace,
    projectSelectionControlled: desktopProjectControlled,
  });
  useEffect(() => {
    const routeToHydrate = desktopProjectControlled
      ? {
          ...initialRoute,
          projectId: desktopProjectContext.projectId,
          ideaId: "",
          capcutDraftId: "",
          capcutMediaId: "",
        }
      : initialRoute;
    dispatch(routeHydrated(routeToHydrate));
  }, [desktopProjectContext.projectId, desktopProjectControlled, dispatch, initialRoute]);

  useEffect(() => {
    dispatch(themeHydrateRequested());
  }, [dispatch]);

  useEffect(() => {
    document.documentElement.style.colorScheme = theme;
  }, [theme]);

  useStudioRouteLifecycle({
    dispatch,
    workspace,
    search,
    toolOptions: TOOL_OPTIONS,
    isDashboardSearch: isToolsDashboardSearch,
    initialRoute,
    route,
    activeProject,
    activeProjectId,
    activeIdeaId,
    workspaceHydrated: hydrated,
    toolsProject,
    requestedProjectMissing,
    staleToolsProject,
    toolsDashboard,
    desktopProjectContext: {
      controlled: desktopProjectControlled,
      ready: desktopProjectContext.ready,
      projectId: desktopProjectContext.projectId,
      result: desktopProjectContext.result,
    },
    sessionBootstrapReadyRef,
    setMountedEnvironments,
    setRouteReady,
    setToolsDashboard,
  });
  useEffect(() => {
    if (desktopProjectControlled) setProjectManagerOpen(false);
  }, [desktopProjectContext.snapshot?.request_id, desktopProjectControlled]);
  useEffect(() => {
    if (mobileMenuWasOpenRef.current && !mobileNavigationOpen) {
      const focusTimer = window.setTimeout(() => mobileMenuToggleRef.current?.focus(), 0);
      mobileMenuWasOpenRef.current = mobileNavigationOpen;
      return () => window.clearTimeout(focusTimer);
    }
    mobileMenuWasOpenRef.current = mobileNavigationOpen;
  }, [mobileNavigationOpen]);

  useEffect(() => {
    if (!mobileNavigationOpen) return;
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") setMobileNavigationOpen(false);
    }
    function handlePointerDown(event: PointerEvent) {
      const target = event.target;
      if (!(target instanceof Element) || target.closest(".studio-mobilebar, .studio-mobile-nav")) return;
      setMobileNavigationOpen(false);
    }
    document.addEventListener("keydown", handleKeyDown);
    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      document.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, [mobileNavigationOpen]);


  function navigate(patch: Partial<StudioRoute>, replace = false) {
    if (workspace === "tools" && desktopProjectControlled) {
      if (!desktopContextUsable) return;
      if (Object.prototype.hasOwnProperty.call(patch, "projectId")
        && patch.projectId !== desktopProjectContext.projectId) return;
      const contextProject = projects.find((item) => item.projectId === desktopProjectContext.projectId);
      const contextDraftId = contextProject
        ? contextProject.capcutDrafts?.[0]?.draftId || contextProject.comparison?.capcutDraftId || ""
        : "";
      if (Object.prototype.hasOwnProperty.call(patch, "capcutDraftId")
        && patch.capcutDraftId !== contextDraftId) return;
      patch = { ...patch, projectId: desktopProjectContext.projectId, capcutDraftId: contextDraftId };
    }
    const next = { ...route, ...patch };
    if (workspace === "content" && next.environment === "tools") {
      window.location.assign(toolsHref(next));
      return;
    }
    if (workspace === "tools" && next.environment !== "tools") {
      window.location.assign(studioHref(next));
      return;
    }
    setMobileNavigationOpen(false);
    const nextToolsDashboard = workspace === "tools"
      ? (Object.prototype.hasOwnProperty.call(patch, "tool") ? false : toolsDashboard)
      : false;
    setToolsDashboard(nextToolsDashboard);
    dispatch(routeChanged(next));
    setMountedEnvironments((current) => new Set(current).add(next.environment));
    window.history[replace ? "replaceState" : "pushState"](null, "", workspace === "tools" ? toolsHref(next, nextToolsDashboard) : studioHref(next));
  }

  function openToolsDashboard(replace = false) {
    if (workspace !== "tools") {
      window.location.assign(toolsHref({ ...route, environment: "tools" }, true));
      return;
    }
    setMobileNavigationOpen(false);
    setToolsDashboard(true);
    window.history[replace ? "replaceState" : "pushState"](null, "", toolsHref(route, true));
  }

  function selectProject(projectId: string, explicitCapcutDraftId = "") {
    if (!workspaceOwnerMatches) return;
    setProjectManagerOpen(false);
    setProjectManagerCreateMode(false);
    setProjectManagerInitialTitle("");
    if (desktopProjectControlled) return;
    const project = projects.find((item) => item.projectId === projectId);
    const linkedCapcutDraftId = explicitCapcutDraftId
      || project?.capcutDrafts?.[0]?.draftId
      || project?.comparison?.capcutDraftId
      || "";
    navigate({
      projectId,
      ideaId: project?.origin?.ideaId || "",
      capcutDraftId: linkedCapcutDraftId,
      capcutMediaId: "",
    });
  }

  function openNewProjectManager(initialTitle = "") {
    if (!workspaceOwnerMatches || desktopProjectControlled) return;
    setProjectManagerOwnerKey(ownerKey);
    setProjectManagerInitialFilter("active");
    setProjectManagerInitialTitle(initialTitle);
    setProjectManagerCreateMode(true);
    setProjectManagerOpen(true);
  }

  function openProjectManager() {
    if (!workspaceOwnerMatches || desktopProjectControlled) return;
    setProjectManagerOwnerKey(ownerKey);
    setProjectManagerInitialFilter("archived");
    setProjectManagerInitialTitle("");
    setProjectManagerCreateMode(false);
    setProjectManagerOpen(true);
  }

  useEffect(() => {
    if (workspace !== "tools" || search.get("createProject") !== "1") return;
    if (desktopProjectControlled) {
      const next = new URL(window.location.href);
      next.searchParams.delete("createProject");
      window.history.replaceState(null, "", `${next.pathname}${next.search}${next.hash}`);
      return;
    }
    if (!workspaceOwnerMatches || !hydrated) return;
    // This one-shot URL command must open the project manager, then remove its own query flag.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setToolsDashboard(false);
    setProjectManagerInitialTitle("");
    setProjectManagerCreateMode(true);
    setProjectManagerOwnerKey(ownerKey);
    setProjectManagerOpen(true);
    const next = new URL(window.location.href);
    next.searchParams.delete("createProject");
    window.history.replaceState(null, "", `${next.pathname}${next.search}${next.hash}`);
  }, [desktopProjectControlled, hydrated, ownerKey, search, workspace, workspaceOwnerMatches]);

  function closeProjectManager() {
    setProjectManagerCreateMode(false);
    setProjectManagerInitialFilter("active");
    setProjectManagerOpen(false);
    setProjectManagerInitialTitle("");
  }

  function selectEnvironment(environment: StudioEnvironment) {
    setMobileNavigationOpen(false);
    navigate({ environment });
  }

  async function linkCapcutDraft(draftId: string, label: string, relation: CapCutDraftLink["relation"], explicitProjectId = "", explicitStudioTitle = "") {
    setCapcutLinkNotice("");
    if (!hydrated) throw new Error("Le workspace doit être chargé avant de vérifier la bibliothèque CapCut.");
    const targetProjectId = explicitProjectId || route.projectId;
    if (!targetProjectId) throw new Error("Sélectionnez ou créez un projet studio avant de lier ce brouillon CapCut.");
    const target = projects.find((project) => project.projectId === targetProjectId);
    if (!target) throw new Error("Le projet studio cible est introuvable.");
    const targetTitle = explicitStudioTitle || target.title;
    if (targetTitle !== target.title) throw new Error("Le titre Studio fourni ne correspond plus au projet sélectionné. Aucun renommage automatique n’est appliqué.");
    const inventory = await capcutInventoryQuery.refetch().unwrap();
    if (!inventory.inventoryReady) {
      throw new Error("La bibliothèque CapCut locale n’est pas disponible ; la liaison a été annulée.");
    }
    const capcutProject = inventory.projects.find((project) => project.draftId === draftId);
    if (!capcutProject || typeof capcutProject.name !== "string") {
      throw new Error("Le projet CapCut sélectionné n’est plus disponible dans la bibliothèque locale.");
    }
    if (label && capcutProject.name !== label) {
      throw new Error("Le titre CapCut observé ne correspond pas au titre utilisé pour la liaison.");
    }
    if (capcutProject.name !== targetTitle) {
      throw new Error(`Liaison refusée : le titre CapCut « ${capcutProject.name} » doit être exactement identique au titre Studio « ${targetTitle} ».`);
    }
    // Sélection du draft : enregistrer les médias CapCut visibles dans le
    // catalogue du projet (les classifications déjà éditées sont conservées).
    let visibleMedia: ReturnType<typeof capcutReportToMediaRecords> | undefined;
    let mediaImportFailed = false;
    try {
      const report = await loadCapcutVisualVariationProject({ projectId: targetProjectId, draftId }).unwrap();
      visibleMedia = capcutReportToMediaRecords(report, new Date().toISOString());
    } catch {
      // La liaison reste possible; l'outil de classification peut relancer
      // l'import et le shell signale que ce catalogue média reste à récupérer.
      mediaImportFailed = true;
    }
    await dispatch(linkCapcutDraftAtomically({
      projectId: targetProjectId,
      expectedStudioTitle: targetTitle,
      draft: { draftId, label: capcutProject.name, linkedAt: new Date().toISOString(), relation },
      visibleMedia,
    })).unwrap();
    await dispatch(flushWorkspaceDocument({ kind: "project", id: targetProjectId })).unwrap();
    if (mediaImportFailed) {
      setCapcutLinkNotice("Projet CapCut lié. L’inventaire de ses médias n’a pas pu être importé ; relance l’import depuis l’outil de classification.");
    }
  }

  async function replaceCapcutDraft(previousDraftId: string, nextDraftId: string, label: string, projectPath = "") {
    setCapcutLinkNotice("");
    if (!hydrated) throw new Error("Le workspace doit être chargé avant de vérifier la bibliothèque CapCut.");
    const targetProjectId = route.projectId;
    if (!targetProjectId) throw new Error("Aucun projet Studio actif à mettre à jour.");
    const target = projects.find((project) => project.projectId === targetProjectId);
    if (!target) throw new Error("Le projet Studio cible est introuvable.");
    const current = target.capcutDrafts.find((draft) => draft.draftId === previousDraftId)
      || (target.comparison?.capcutDraftId === previousDraftId
        ? {
            draftId: previousDraftId,
            label: target.title,
            linkedAt: target.comparison.capcutCreatedAt || target.updatedAt || new Date(0).toISOString(),
            relation: "created" as const,
          }
        : null);
    if (!current) throw new Error("Le brouillon CapCut source n’est plus lié à ce projet Studio.");
    if (target.capcutDrafts.some((draft) => draft.draftId !== previousDraftId) || (target.comparison?.capcutDraftId && target.comparison.capcutDraftId !== previousDraftId)) {
      throw new Error("Le projet Studio contient déjà une liaison CapCut contradictoire ; corrige-la explicitement avant de remplacer la copie.");
    }
    const inventory = await capcutInventoryQuery.refetch().unwrap();
    if (!inventory.inventoryReady) {
      throw new Error("La bibliothèque CapCut locale n’est pas disponible ; le remplacement de liaison a été annulé.");
    }
    const next = inventory.projects.find((item) => item.draftId === nextDraftId);
    if (!next || next.name !== target.title || next.name !== label) throw new Error("La nouvelle copie CapCut ne respecte pas le titre exact du projet Studio.");
    const otherOwner = projects.find((project) => project.projectId !== targetProjectId && (project.capcutDrafts.some((draft) => draft.draftId === nextDraftId) || project.comparison?.capcutDraftId === nextDraftId));
    if (otherOwner) throw new Error(`La copie CapCut est déjà liée au projet Studio « ${otherOwner.title} ».`);
    await dispatch(replaceCapcutDraftAtomically({
      projectId: targetProjectId,
      previousDraftId,
      expectedPreviousLinkedAt: current.linkedAt,
      nextDraftId,
      expectedStudioTitle: target.title,
      nextLabel: next.name,
      projectPath,
      changedAt: new Date().toISOString(),
    })).unwrap();
    await dispatch(flushWorkspaceDocument({ kind: "project", id: targetProjectId })).unwrap();
    navigate({ capcutDraftId: nextDraftId, capcutMediaId: "" });
  }

  function navigateToCapcutMedia(draftId: string, capcutMediaId: string) {
    if (route.capcutDraftId === draftId && route.capcutMediaId === capcutMediaId) return;
    navigate({ capcutDraftId: draftId, capcutMediaId }, true);
  }

  async function handleAudacityLinkChanged(link: AudioPipelineWorkspaceProps["audacityLink"]): Promise<string | null> {
    if (!activeProject) throw new Error("Aucun projet Studio actif pour enregistrer la liaison Audacity.");
    const targetProject = activeProject;
    const linkedAt = targetProject.audacityLink?.linkedAt || new Date().toISOString();
    await dispatch(patchProject({
      projectId: targetProject.projectId,
      patch: {
        audacityLink: link
          ? {
            projectPath: link.projectPath,
            title: link.title,
            fingerprint: link.fingerprint,
            appVersion: link.appVersion,
            linkedAt,
            lastSeenAt: new Date().toISOString(),
            selectedTrackId: link.selectedTrackId,
            selectedTrackName: link.selectedTrackName,
            watcherEnabled: link.watcherEnabled,
          }
          : null,
        updatedAt: new Date().toISOString(),
      },
    })).unwrap();
    try {
      await dispatch(flushWorkspaceDocument({ kind: "project", id: targetProject.projectId })).unwrap();
      return null;
    } catch (error) {
      const detail = error instanceof Error ? error.message : "la synchronisation D1 a échoué";
      return `Liaison enregistrée localement; synchronisation D1 en attente : ${detail}`;
    }
  }

  async function handleProjectMediaChanged(nextMedia: ContentMediaRecord[]): Promise<void> {
    if (!activeProject) throw new Error("Aucun projet actif pour enregistrer le catalogue média.");
    await dispatch(saveProjectMediaEdits({
      projectId: activeProject.projectId,
      baseMedia: activeProject.media,
      editedMedia: nextMedia,
      updatedAt: new Date().toISOString(),
    })).unwrap();
  }


  function renderTools() {
    const linkedDraftId = activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || "";
    const hyperFramesTool = route.tool === "hyperframes" || route.tool === "motion-hyperframes";
    const vectorizeTool = route.tool === "vectorize";
    const scriptsTool = route.tool === "scripts";
    const mediaTool = route.tool === "media";
    const projectlessTool = toolRequirement === "none";
    if (desktopProjectControlled && desktopProjectContext.result === "rejected") {
      return <section className="studio-empty" role="alert" aria-live="assertive"><strong>Le projet global n’est pas synchronisé avec /tools</strong><span>{desktopProjectContext.failure || "Le logiciel Desktop n’a pas confirmé l’identité du projet. Aucune donnée d’un autre projet n’a été ouverte."}</span></section>;
    }
    if (desktopProjectControlled && !desktopProjectContext.projectId && !projectlessTool) {
      return <section className="studio-empty" role="status"><strong>Aucun projet global sélectionné</strong><span>Choisis le projet dans le sélecteur global du logiciel Track Content Desktop pour ouvrir cet outil.</span></section>;
    }
    if (!projectlessTool && (!activeProjectId || !activeProject || (toolRequirement === "capcut" && (!linkedDraftId || activeCapCutLinkRequirementError(activeProject))))) return <StudioProjectRequired projects={projects} onCreateProject={() => openNewProjectManager()} />;
    const toolContext = {
      projectId: projectlessTool ? "" : activeProjectId,
      draftId: projectlessTool ? "" : linkedDraftId,
    };
    const contextLabel = projectlessTool
      ? desktopProjectControlled
        ? activeProject?.title
          ? `${activeProject.title} · Dossiers et prompts`
          : "Aucun projet global sélectionné · Dossiers et prompts"
        : "Dossiers et prompts"
      : activeProject?.title || "Dossier vidéo";
    const draftLabel = `Cible CapCut : ${toolContext.draftId}`;
    return <div className="studio-tool-environments"><section key={route.tool} className="studio-tool-environment is-active">
      <div className="tools-scope-banner">
        <div><span>CONTEXTE EXPLICITE</span><strong>{contextLabel}</strong></div>
        <div><span>{hyperFramesTool || vectorizeTool || scriptsTool || mediaTool ? "OUTIL LOCAL" : "DOSSIER VIDÉO · CAPCUT"}</span><small>{route.tool === "motion-hyperframes" ? "123 recettes Motion · aperçu et rendu HyperFrames locaux · liaison CapCut facultative" : hyperFramesTool ? "Rendu HyperFrames local · liaison CapCut facultative" : vectorizeTool ? "Vectorisation locale · liaison CapCut facultative" : scriptsTool ? "Registre déclaré · exécution terminal sans shell arbitraire" : mediaTool ? "Catalogue média · liaison CapCut facultative" : `${draftLabel} · liaison obligatoire`}</small></div>
      </div>
      <StudioToolHeader>
        <StudioToolWorkspace
          tool={route.tool}
          route={route}
          projects={projectlessTool ? NO_PROJECTS : projects}
          activeProjectId={projectlessTool
            ? desktopProjectControlled ? desktopProjectContext.projectId : ""
            : activeProjectId}
          activeProject={projectlessTool ? undefined : activeProject}
          onNavigate={navigate}
          onNavigateCapcutMedia={navigateToCapcutMedia}
          onLinkDraft={linkCapcutDraft}
          onReplaceCapcutDraft={replaceCapcutDraft}
          onCreateStudioProject={desktopProjectControlled ? undefined : openNewProjectManager}
          projectSelectionControlled={desktopProjectControlled}
          onAudacityLinkChanged={handleAudacityLinkChanged}
          onMediaChanged={handleProjectMediaChanged}
        />
      </StudioToolHeader>
    </section></div>;
  }

  function renderToolsDashboard() {
    return (
      <StudioToolsDashboard
        activeProjectId={activeProjectId}
        activeProject={activeProject}
        projects={projects}
        projectsReady={hydrated && workspaceOwnerMatches}
        onNavigate={navigate}
        onCreateProject={() => openNewProjectManager()}
        onOpenProjectManager={openProjectManager}
        projectSelectionControlled={desktopProjectControlled}
      />
    );
  }


  function renderEnvironment(environment: StudioEnvironment) {
    if (requestedProjectMissing) {
      return <section className="studio-empty" role="alert"><strong>Projet Studio introuvable</strong><span>Le contexte de cet onglet pointe vers un dossier qui n’est plus disponible. Aucun autre projet ne sera ouvert automatiquement.</span><button type="button" onClick={() => navigate({ projectId: "", ideaId: "", capcutDraftId: "", capcutMediaId: "" })}>Retour à la bibliothèque</button></section>;
    }
    if (environment === "tools") {
      if (!workspaceOwnerMatches && (toolsDashboard || route.tool !== "dossiers")) {
        const ownerState = workspaceOwnerKey ? "ne correspond pas à la session authentifiée" : "n’a pas encore été chargé";
        return <section className="studio-empty tools-owner-mismatch" role="alert" aria-live="assertive"><strong>Le propriétaire du workspace n’est pas vérifié</strong><span>L’identité du workspace {ownerState}. Les projets et outils liés restent masqués jusqu’à ce que le bon espace de travail soit chargé.</span><button type="button" onClick={() => void dispatch(retryWorkspace())}>Vérifier l’espace de travail</button></section>;
      }
      if (desktopProjectControlled
        && desktopProjectContext.result === "rejected"
        && (toolsDashboard || route.tool !== "dossiers")) {
        return <section className="studio-empty" role="alert" aria-live="assertive"><strong>Le projet global n’est pas synchronisé avec /tools</strong><span>{desktopProjectContext.failure || "Le logiciel Desktop n’a pas confirmé l’identité du projet. Aucune donnée d’un autre projet n’a été ouverte."}</span></section>;
      }
      return toolsDashboard ? renderToolsDashboard() : renderTools();
    }
    if (environment === "inbox") {
      return <IdeaDraftsInbox key={activeProjectId || "global"} embedded draftId={route.draftId} onNavigate={navigate} />;
    }
    if (environment === "idea") {
      return <ContentThoughtTreeV3 key={`${activeProjectId}:${activeIdeaId}`} embedded projectId={activeProjectId} ideaId={activeIdeaId} onNavigate={navigate} />;
    }
    if (environment === "production") {
      return <ContentProductionStudio key={activeProjectId} embedded projectId={activeProjectId} onNavigate={navigate} />;
    }
    if (environment === "operations") {
      return <DolaOperationsDeck key={activeProjectId} embedded projectId={activeProjectId} view={route.view} onNavigate={navigate} />;
    }
    return <ContentAtlasV4 key={`atlas:${activeProjectId || "global"}`} embedded projectId={activeProjectId} onNavigate={navigate} />;
  }

  const capcutToolActive = route.environment === "tools" && !toolsDashboard && route.tool === "capcut";

  if (!routeReady
    || (workspace === "content" && initialRoute.environment === "tools")
    || (workspace === "tools" && desktopProjectControlled && !desktopProjectContext.ready)) {
    return (
      <main className="studio-loading" aria-busy="true">
        <p>Ouverture de l’espace de travail…</p>
      </main>
    );
  }

  return (
    <main className={`studio-shell ${workspace === "tools" ? "studio-shell-tools" : ""} ${capcutToolActive ? "studio-shell-capcut" : ""}`} data-studio-theme={theme}>
      {desktopLifecycleNotice ? <div className="desktop-lifecycle-notice" role="status" aria-live="polite">{desktopLifecycleNotice}</div> : null}
      {desktopLifecycleBusy ? <div className="desktop-lifecycle-shield" role="status" aria-live="assertive"><span className="studio-inline-spinner" aria-hidden="true" />{desktopLifecycleNotice || "Synchronisation des documents…"}</div> : null}
      <StudioMobileNavigation
        workspace={workspace}
        route={route}
        toolsDashboard={toolsDashboard}
        onNavigate={navigate}
        onOpenToolsDashboard={() => openToolsDashboard()}
        onOpenProjectManager={() => openNewProjectManager()}
        projectActionsEnabled={workspaceOwnerMatches && !desktopProjectControlled}
        onSelectEnvironment={selectEnvironment}
        open={mobileNavigationOpen}
        onToggle={() => setMobileNavigationOpen((current) => !current)}
        menuToggleRef={mobileMenuToggleRef}
      />
      <StudioSidebarNavigation
        workspace={workspace}
        route={route}
        toolsDashboard={toolsDashboard}
        status={localStatus}
        onNavigate={navigate}
        onOpenToolsDashboard={() => openToolsDashboard()}
        onOpenProjectManager={() => openNewProjectManager()}
        projectActionsEnabled={workspaceOwnerMatches && !desktopProjectControlled}
        onSelectEnvironment={selectEnvironment}
      />

      <section className={`studio-main ${route.environment === "atlas" ? "studio-main-atlas" : ""}`}>
        <StudioShellHeader
          workspace={workspace}
          label={meta.label}
          projects={projects}
          projectActionsEnabled={workspaceOwnerMatches && !desktopProjectControlled}
          activeProjectId={activeProjectId}
          capcutInventory={capcutInventory}
          status={localStatus}
          capcutDeletionNotice={capcutDeletionNotice}
          theme={theme}
          onSelectProject={selectProject}
          onManageProjects={() => {
            if (!workspaceOwnerMatches) return;
            setProjectManagerOwnerKey(ownerKey);
            setProjectManagerCreateMode(false);
            setProjectManagerOpen(true);
          }}
          onCreateProject={() => openNewProjectManager()}
          onToggleTheme={() => dispatch(themeChanged(theme === "light" ? "dark" : "light"))}
        />
        <LocalPersistenceStatus ownerKey={ownerKey} />
        {workspace === "tools" && capcutInventoryQuery.isError ? <ToolsQueryError
          title="Lecture de la bibliothèque CapCut impossible"
          message={`${readableErrorMessage(capcutInventoryQuery.error, "Les projets CapCut locaux n’ont pas pu être chargés.")} ${capcutInventory ? "La dernière liste connue peut être périmée; les opérations de liaison vérifient la bibliothèque avant d’écrire." : "Les opérations de liaison resteront indisponibles jusqu’à une lecture réussie."}`}
          isRetrying={capcutInventoryQuery.isFetching}
          onRetry={() => void capcutInventoryQuery.refetch()}
        /> : null}
        {capcutLinkNotice ? <div className="workspace-hint" role="status">{capcutLinkNotice}</div> : null}
        {toolCatalogSyncFailure && toolCatalogSyncFailure.projectId === activeProject?.projectId ? (
          <div className="workspace-error" role="alert" aria-live="assertive">
            <strong>Le catalogue média du projet « {activeProject.title} » n’a pas pu être synchronisé.</strong>
            <p>{toolCatalogSyncFailure.error}</p>
            <button type="button" onClick={retryToolCatalogSync}>
              Réessayer la synchronisation
            </button>
          </div>
        ) : null}
        <nav id="studio-context-nav" className={`studio-contextbar ${activeSurfaceClass}`} aria-label={`Actions de ${meta.label}`}>
        {route.environment === "tools" && !toolsDashboard ? <StudioToolContextNavigation
          route={route}
          activeSurface={activeSurface}
          onNavigate={navigate}
          onOpenToolsDashboard={() => openToolsDashboard()}
        /> : route.environment === "inbox" ? <div className="studio-contextbar-surface studio-contextbar-inbox-fallback" data-context-source="fallback" data-surface="inbox"><span className="studio-contextbar-label"><small>CAPTURE LIBRE</small><strong>Boîte de brouillons</strong></span><span className="studio-contextbar-spacer" /><button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => navigate({ environment: "inbox", draftId: "" })}>+ Nouvelle carte</button><span className="studio-contextbar-note">Écris sans choisir l’angle</span></div> : toolsDashboard ? <div className="studio-contextbar-surface studio-contextbar-tools-dashboard" data-context-source="fallback" data-surface="tools-dashboard"><span className="studio-contextbar-label"><small>ESPACE OUTILS</small><strong>Vue d’ensemble</strong></span><span className="studio-contextbar-spacer" /><span className="studio-contextbar-note">Modules locaux · aucun abonnement</span></div> : null}
        </nav>
        {route.environment !== "tools" ? <StudioPageHeader meta={meta} completedStages={completedStages} totalStages={totalStages} assetCount={assetCount} inbox={route.environment === "inbox"} /> : null}
        <div className="studio-environments" aria-live="polite">
          {[...mountedEnvironments].map((environment) => <section key={environment} className={`studio-environment studio-environment-${environment} ${route.environment === environment ? "is-active" : "is-hidden"}`} aria-hidden={route.environment !== environment}>{renderEnvironment(environment)}</section>)}
        </div>
      </section>
      {projectManagerOpen && (workspace !== "tools" || (workspaceOwnerMatches && projectManagerOwnerKey === ownerKey)) ? <StudioProjectManager
        key={projectManagerOpen ? (projectManagerCreateMode ? "create" : "browse") : "closed"}
        projects={projects}
        activeProjectId={activeProjectId}
        open={projectManagerOpen}
        startInCreateMode={projectManagerCreateMode}
        initialTitle={projectManagerInitialTitle}
        initialFilter={projectManagerInitialFilter}
        capcutInventory={capcutInventory}
        onClose={closeProjectManager}
        onSelect={selectProject}
      /> : null}
    </main>
  );
}
