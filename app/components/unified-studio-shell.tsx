"use client";

import { useSearchParams } from "next/navigation";
import dynamic from "next/dynamic";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { archiveAfterCapCutDeletion, linkedCapCutDraftIds, makeBlankProductionProject, type CapCutDraftLink, type ContentProductionProject } from "../domain/content-production";
import type { ToolContext } from "../domain/tools-workspace";
import {
  normalizeStudioRoute,
  parseStudioSearch,
  readStudioSession,
  studioHref,
  toolsHref,
  type StudioEnvironment,
  type StudioRoute,
  type StudioTool,
  writeStudioSession,
} from "../features/studio/studio-session";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import {
  routeChanged,
  routeHydrated,
  themeChanged,
  themeHydrateRequested,
} from "../store/studio-slice";
import { selectProjects, selectThoughtTrees, selectWorkspaceHydrated, selectWorkspacePhase } from "../store/workspace-slice";
import { flushWorkspaceDocument, saveProject, upsertProject } from "../store/workspace-thunks";
import { useCapcutProjectsQuery } from "../store/api";
import ProductionSyncStatus from "./production-sync-status";
import StudioProjectManager from "./studio-project-manager";
import StudioProjectSelector from "./studio-project-selector";
import ToolsHealthPanel from "./tools-health-panel";
import ToolsOperationsPanel from "./tools-operations-panel";
import ToolsResultCenter from "./tools-result-center";

function StudioModuleLoading() {
  return <div className="studio-module-loading" role="status">Ouverture de cet environnement…</div>;
}

const loadContentThoughtTreeV3 = () => import("./content-thought-tree-v3");
const loadIdeaDraftsInbox = () => import("./idea-drafts-inbox");
const loadContentProductionStudio = () => import("./content-production-studio");
const CAPCUT_CONTROL_SERVER = "http://127.0.0.1:8789";
const loadDolaOperationsDeck = () => import("./dola-operations-deck");
const loadMotionStudio = () => import("./motion-studio");
const loadContentAtlasV4 = () => import("../v4/content-atlas-v4");
const loadVideoCapture = () => import("./video-capture");
const loadVoicePolishPanel = () => import("./voice-polish-panel");
const loadCapCutControlRoom = () => import("./capcut-control-room");
const loadCapCutReuseStudio = () => import("./capcut-reuse-studio");
const loadCapCutSpeechStudio = () => import("./capcut-speech-studio");
const loadVideoComparisonBuilder = () => import("./video-comparison-builder");
const loadCapCutFrameAnimationStudio = () => import("./capcut-frame-animation-studio");

const ContentThoughtTreeV3 = dynamic(loadContentThoughtTreeV3, { ssr: false, loading: StudioModuleLoading });
const IdeaDraftsInbox = dynamic(loadIdeaDraftsInbox, { ssr: false, loading: StudioModuleLoading });
const ContentProductionStudio = dynamic(loadContentProductionStudio, { ssr: false, loading: StudioModuleLoading });
const DolaOperationsDeck = dynamic(loadDolaOperationsDeck, { ssr: false, loading: StudioModuleLoading });
const MotionStudio = dynamic(loadMotionStudio, { ssr: false, loading: StudioModuleLoading });
const ContentAtlasV4 = dynamic(loadContentAtlasV4, { ssr: false, loading: StudioModuleLoading });
const VideoCapture = dynamic(loadVideoCapture, { ssr: false, loading: StudioModuleLoading });
const VoicePolishPanel = dynamic(loadVoicePolishPanel, { ssr: false, loading: StudioModuleLoading });
const CapCutControlRoom = dynamic(loadCapCutControlRoom, { ssr: false, loading: StudioModuleLoading });
const CapCutReuseStudio = dynamic(loadCapCutReuseStudio, { ssr: false, loading: StudioModuleLoading });
const CapCutSpeechStudio = dynamic(loadCapCutSpeechStudio, { ssr: false, loading: StudioModuleLoading });
const VideoComparisonBuilder = dynamic(loadVideoComparisonBuilder, { ssr: false, loading: StudioModuleLoading });
const CapCutFrameAnimationStudio = dynamic(loadCapCutFrameAnimationStudio, { ssr: false, loading: StudioModuleLoading });

type EnvironmentMeta = {
  label: string;
  eyebrow: string;
  title: string;
  description: string;
  color: string;
};

const ENVIRONMENTS: Array<{ key: StudioEnvironment; meta: EnvironmentMeta }> = [
  {
    key: "inbox",
    meta: {
      label: "Brouillons",
      eyebrow: "00 · CAPTURER",
      title: "Écrire avant de choisir le bon angle.",
      description: "Pensées libres, sources et textes longs avant la structuration de l’idée.",
      color: "violet",
    },
  },
  {
    key: "idea",
    meta: {
      label: "Idée",
      eyebrow: "01 · COMPRENDRE",
      title: "Faire émerger le bon angle.",
      description: "Sources, observations, variantes et origine éditoriale du projet.",
      color: "violet",
    },
  },
  {
    key: "production",
    meta: {
      label: "Production",
      eyebrow: "02 · CONSTRUIRE",
      title: "Du premier angle à la publication.",
      description: "Brief, scènes, prompts, assets, validations et préparation CapCut.",
      color: "lime",
    },
  },
  {
    key: "operations",
    meta: {
      label: "Opérations",
      eyebrow: "03 · VÉRIFIER",
      title: "Transformer les essais en décisions.",
      description: "Générations manuelles, imports, comparaisons, apprentissages et sauvegardes.",
      color: "blue",
    },
  },
  {
    key: "atlas",
    meta: {
      label: "Atlas",
      eyebrow: "04 · RELIER",
      title: "Voir toute la chaîne sur le canvas.",
      description: "Relations entre idée, sources, images, prompts, clips et publication.",
      color: "purple",
    },
  },
];

const TOOL_OPTIONS: Array<{ key: StudioTool; label: string; detail: string }> = [
  { key: "speech", label: "Paroles et transcription", detail: "Nettoyer et relire une transcription" },
  { key: "captures", label: "Capture vidéo source", detail: "Importer et documenter une source" },
  { key: "voice", label: "Nettoyage voix off", detail: "Préparer une narration claire" },
  { key: "capcut", label: "Transitions CapCut", detail: "Auditer et appliquer les transitions" },
  { key: "reuse", label: "Convertir les légendes CapCut", detail: "Créer une copie avec des textes standards" },
  { key: "comparison", label: "Assembler Vidéo A + Vidéo B", detail: "Préparer un montage à partir de deux vidéos" },
  { key: "motion", label: "Motion", detail: "Créer des séquences et overlays animés" },
  { key: "frame-animation", label: "Animation des captures CapCut", detail: "Capturer les plans, créer un MP4 et l’insérer" },
];

function isToolsDashboardSearch(search: URLSearchParams): boolean {
  const requestedTool = search.get("tool");
  const normalizedTool = requestedTool === "export" ? "reuse" : requestedTool;
  return !normalizedTool || (normalizedTool !== "analyse-cto" && !TOOL_OPTIONS.some((item) => item.key === normalizedTool));
}

type SidebarStatusTone = "local" | "saving" | "offline" | "conflict" | "remote";

type SidebarStatus = {
  title: string;
  detail: string;
  tone: SidebarStatusTone;
};

function hasUnresolvedRemoteComparisonSource(project: ContentProductionProject | undefined): boolean {
  const comparison = project?.comparison;
  if (!comparison?.enabled) return false;
  return [comparison.sourceA, comparison.sourceB].some((source) =>
    /^https?:\/\//i.test(source.canonicalUrl.trim()) && !source.localPath.trim(),
  );
}

function sidebarStatus(project: ContentProductionProject | undefined, phase: string): SidebarStatus {
  if (!project) {
    return {
      title: "Local · sans projet",
      detail: "Sélectionnez un projet pour commencer",
      tone: "local",
    };
  }
  if (hasUnresolvedRemoteComparisonSource(project)) {
    return {
      title: "Source distante détectée",
      detail: "Vérification requise avant utilisation",
      tone: "remote",
    };
  }
  if (phase === "saving") {
    return {
      title: "Sauvegarde en cours",
      detail: "Les modifications restent locales",
      tone: "saving",
    };
  }
  if (phase === "offline") {
    return {
      title: "Traitement local",
      detail: "Hors ligne · brouillon conservé",
      tone: "offline",
    };
  }
  if (phase === "conflict") {
    return {
      title: "Synchronisation à vérifier",
      detail: "Le brouillon local est conservé",
      tone: "conflict",
    };
  }
  return {
    title: "Médias locaux · projet actif",
    detail: "Médias traités localement",
    tone: "local",
  };
}

function environmentMeta(environment: StudioEnvironment): EnvironmentMeta {
  return ENVIRONMENTS.find((item) => item.key === environment)?.meta || {
    label: "Outils",
    eyebrow: "OUTILS",
    title: "Outils",
    description: "Modules complémentaires du même espace de travail.",
    color: "slate",
  };
}

type StudioPageHeaderProps = {
  meta: EnvironmentMeta;
  completedStages: number;
  totalStages: number;
  assetCount: number;
  inbox?: boolean;
};

function StudioPageHeader({
  meta,
  completedStages,
  totalStages,
  assetCount,
  inbox = false,
}: StudioPageHeaderProps) {
  const progressClass = completedStages === 0
    ? "is-empty"
    : completedStages === totalStages && totalStages > 0
      ? "is-complete"
      : "is-progress";

  return (
    <header className={`studio-environment-header studio-header-${meta.color}`}>
      <div>
        <span>{meta.eyebrow}</span>
        <h1>{meta.title}</h1>
        <p>{meta.description}</p>
      </div>
      {inbox ? <div className="studio-context-summary is-progress studio-context-summary-inbox">
        <span>ESPACE DE CAPTURE</span>
        <strong>Cartes globales · projets facultatifs</strong>
        <small>Texte et fichiers gardés localement</small>
      </div> : <div className={`studio-context-summary ${progressClass}`}>
        <span>PROGRESSION DU PROJET</span>
        <strong>{completedStages}/{totalStages} étapes validées</strong>
        <small>{assetCount} assets · étapes métier réelles</small>
      </div>}
    </header>
  );
}

function StudioToolHeader({ children }: { children: ReactNode }) {
  return <div className="studio-tool-header">{children}</div>;
}

type UnifiedStudioShellProps = {
  workspace?: "content" | "tools";
};

export default function UnifiedStudioShell({ workspace = "content" }: UnifiedStudioShellProps) {
  const search = useSearchParams();
  const dispatch = useAppDispatch();
  const projects = useAppSelector(selectProjects);
  const trees = useAppSelector(selectThoughtTrees);
  const hydrated = useAppSelector(selectWorkspaceHydrated);
  const phase = useAppSelector(selectWorkspacePhase);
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
  const [capcutDeletionNotice, setCapcutDeletionNotice] = useState("");
  const mobileMenuToggleRef = useRef<HTMLButtonElement | null>(null);
  const mobileMenuWasOpenRef = useRef(false);
  const pendingStudioProjectsRef = useRef(new Map<string, ContentProductionProject>());
  const capcutDeletionInFlightRef = useRef(new Set<string>());
  const { data: capcutInventory } = useCapcutProjectsQuery(undefined, {
    skip: !hydrated,
    pollingInterval: hydrated ? 30000 : 0,
    refetchOnFocus: true,
  });

  function capcutLinkIsNewerThanInventory(project: ContentProductionProject, draftId: string, checkedAt: string): boolean {
    const inventoryTime = Date.parse(checkedAt);
    if (!Number.isFinite(inventoryTime)) return false;
    const linkTime = project.capcutDrafts.find((draft) => draft.draftId === draftId)?.linkedAt
      || (project.comparison?.capcutDraftId === draftId ? project.comparison.capcutCreatedAt : "");
    const createdTime = Date.parse(linkTime || "");
    return Number.isFinite(createdTime) && createdTime > inventoryTime;
  }

  const activeProject = useMemo(() => {
    const requested = projects.find((item) => item.projectId === route.projectId);
    if (route.projectId) return requested;
    return workspace === "tools" ? undefined : projects.find((item) => !item.archivedAt);
  }, [route.projectId, projects, workspace]);
  const requestedProjectMissing = hydrated && Boolean(route.projectId) && !activeProject;
  const activeProjectId = requestedProjectMissing ? "" : activeProject?.projectId || (workspace === "tools" ? "" : route.projectId);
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
    if (!hydrated || !capcutInventory?.inventoryReady || !capcutInventory.projects.length && !projects.some((project) => linkedCapCutDraftIds(project).length)) return;
    const availableDraftIds = new Set(capcutInventory.projects.map((project) => project.draftId));
    const candidates = projects.filter((project) => {
      if (project.archivedAt) return false;
      const linkedIds = linkedCapCutDraftIds(project);
      return linkedIds.some((draftId) => !availableDraftIds.has(draftId)
        && !capcutLinkIsNewerThanInventory(project, draftId, capcutInventory.checkedAt));
    });
    if (!candidates.length) return;
    const candidateIds = new Set(candidates.map((project) => project.projectId));
    let cancelled = false;
    const reconcileDeletedCapCutProjects = async () => {
      const archivedTitles: string[] = [];
      for (const project of candidates) {
        if (cancelled || capcutDeletionInFlightRef.current.has(project.projectId)) continue;
        const missingDraftId = linkedCapCutDraftIds(project).find((draftId) => !availableDraftIds.has(draftId)
          && !capcutLinkIsNewerThanInventory(project, draftId, capcutInventory.checkedAt));
        if (!missingDraftId) continue;
        capcutDeletionInFlightRef.current.add(project.projectId);
        try {
          const archived = archiveAfterCapCutDeletion(project, missingDraftId, new Date().toISOString());
          if (!archived) continue;
          await dispatch(saveProject(archived)).unwrap();
          await dispatch(flushWorkspaceDocument({ kind: "project", id: project.projectId })).unwrap();
          archivedTitles.push(project.title);
          if (route.projectId === project.projectId) {
            const replacement = projects.find((item) => !item.archivedAt && !candidateIds.has(item.projectId));
            const nextRoute = {
              ...route,
              projectId: replacement?.projectId || "",
              ideaId: replacement?.origin?.ideaId || "",
              capcutDraftId: "",
              capcutMediaId: "",
            };
            dispatch(routeChanged(nextRoute));
            window.history.replaceState(null, "", workspace === "tools" ? toolsHref(nextRoute, toolsDashboard) : studioHref(nextRoute));
          }
        } catch {
          // Keep the project visible locally if the authoritative Studio save
          // failed; the next inventory refresh will retry the reconciliation.
        } finally {
          capcutDeletionInFlightRef.current.delete(project.projectId);
        }
      }
      if (!cancelled && archivedTitles.length) {
        setCapcutDeletionNotice(
          archivedTitles.length === 1
            ? `« ${archivedTitles[0]} » a été archivé après sa suppression dans CapCut.`
            : `${archivedTitles.length} projets ont été archivés après leur suppression dans CapCut.`,
        );
        window.setTimeout(() => setCapcutDeletionNotice(""), 7000);
      }
    };
    void reconcileDeletedCapCutProjects();
    return () => {
      cancelled = true;
    };
  }, [capcutInventory, dispatch, hydrated, projects, route, toolsDashboard, workspace]);

  useEffect(() => {
    dispatch(routeHydrated(initialRoute));
  }, [dispatch, initialRoute]);

  useEffect(() => {
    dispatch(themeHydrateRequested());
  }, [dispatch]);

  useEffect(() => {
    document.documentElement.style.colorScheme = theme;
  }, [theme]);

  useEffect(() => {
    if (workspace !== "content" || initialRoute.environment !== "tools") return;
    window.location.replace(toolsHref(initialRoute));
  }, [initialRoute, workspace]);

  useEffect(() => {
    if (search.get("tool") !== "analyse-cto") return;
    const next = { ...initialRoute, tool: "speech" as StudioTool };
    window.history.replaceState(null, "", workspace === "tools" ? toolsHref(next) : studioHref(next));
  }, [initialRoute, search, workspace]);

  useEffect(() => {
    const rawTool = search.get("tool");
    const requestedTool = rawTool === "export" ? "reuse" : rawTool;
    if (workspace !== "tools" || !requestedTool || requestedTool === "analyse-cto" || TOOL_OPTIONS.some((item) => item.key === requestedTool)) {
      if (workspace === "tools" && rawTool === "export") window.history.replaceState(null, "", toolsHref({ ...initialRoute, tool: "reuse" }, false));
      return;
    }
    window.history.replaceState(null, "", toolsHref(initialRoute, true));
  }, [initialRoute, search, workspace]);

  useEffect(() => {
    const saved = readStudioSession(workspace);
    if (!window.location.search && saved) {
      const timer = window.setTimeout(() => {
        sessionBootstrapReadyRef.current = true;
        dispatch(routeHydrated(saved));
        setMountedEnvironments(new Set([saved.environment]));
        setToolsDashboard(workspace === "tools" && saved.toolsDashboard === true);
        window.history.replaceState(null, "", workspace === "tools" ? toolsHref(saved, saved.toolsDashboard === true) : studioHref(saved));
        setRouteReady(true);
      }, 0);
      const onPopState = () => {
        const parsed = parseStudioSearch(window.location.search);
        const next = workspace === "tools" ? normalizeStudioRoute({ ...parsed, environment: "tools" }) : parsed;
        dispatch(routeHydrated(next));
        setMountedEnvironments((current) => new Set(current).add(next.environment));
        setToolsDashboard(workspace === "tools" && isToolsDashboardSearch(new URLSearchParams(window.location.search)));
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
      const next = workspace === "tools" ? normalizeStudioRoute({ ...parsed, environment: "tools" }) : parsed;
      dispatch(routeHydrated(next));
      setMountedEnvironments((current) => new Set(current).add(next.environment));
      setToolsDashboard(workspace === "tools" && isToolsDashboardSearch(new URLSearchParams(window.location.search)));
      setRouteReady(true);
    };
    window.addEventListener("popstate", onPopState);
    return () => {
      window.clearTimeout(readyTimer);
      window.removeEventListener("popstate", onPopState);
    };
  }, [dispatch, workspace]);

  useEffect(() => {
    if (!hydrated || !sessionBootstrapReadyRef.current || requestedProjectMissing) return;
    const keepSpeechProjectExplicit = route.environment === "tools" && route.tool === "speech" && !route.projectId;
    const nextProjectId = keepSpeechProjectExplicit ? "" : activeProject?.projectId || "";
    const nextIdeaId = activeIdeaId;
    if (route.projectId === nextProjectId && route.ideaId === nextIdeaId) return;
    const next = { ...route, projectId: nextProjectId, ideaId: nextIdeaId };
    const timer = window.setTimeout(() => {
      dispatch(routeChanged(next));
      window.history.replaceState(null, "", workspace === "tools" ? toolsHref(next, toolsDashboard) : studioHref(next));
    }, 0);
    return () => window.clearTimeout(timer);
  }, [activeIdeaId, activeProject?.projectId, dispatch, hydrated, requestedProjectMissing, route, toolsDashboard, workspace]);

  useEffect(() => {
    if (!hydrated || !sessionBootstrapReadyRef.current) return;
    const storedProjectId = route.environment === "tools" && route.tool === "speech" ? route.projectId : activeProjectId;
    writeStudioSession({ ...route, projectId: storedProjectId, ideaId: activeIdeaId, toolsDashboard }, workspace);
  }, [activeIdeaId, activeProjectId, hydrated, route, toolsDashboard, workspace]);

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

  function selectProject(projectId: string) {
    const project = projects.find((item) => item.projectId === projectId);
    setProjectManagerOpen(false);
    setProjectManagerCreateMode(false);
    const linkedCapcutDraftId = project?.capcutDrafts?.[0]?.draftId || "";
    navigate({
      projectId,
      ideaId: project?.origin?.ideaId || "",
      capcutDraftId: linkedCapcutDraftId,
      capcutMediaId: "",
    });
  }

  function openNewProjectManager() {
    setProjectManagerCreateMode(true);
    setProjectManagerOpen(true);
  }

  function closeProjectManager() {
    setProjectManagerCreateMode(false);
    setProjectManagerOpen(false);
  }

  function selectEnvironment(environment: StudioEnvironment) {
    setMobileNavigationOpen(false);
    navigate({ environment });
  }

  async function linkCapcutDraft(draftId: string, label: string, relation: CapCutDraftLink["relation"], explicitProjectId = "", explicitStudioTitle = "") {
    const targetProjectId = explicitProjectId || route.projectId;
    if (!targetProjectId) throw new Error("Sélectionnez ou créez un projet studio avant de lier ce brouillon CapCut.");
    const knownProjects = [...projects];
    for (const pending of pendingStudioProjectsRef.current.values()) {
      if (!knownProjects.some((project) => project.projectId === pending.projectId)) knownProjects.push(pending);
    }
    const target = knownProjects.find((project) => project.projectId === targetProjectId);
    if (!target) throw new Error("Le projet studio cible est introuvable.");
    const targetTitle = explicitStudioTitle || target.title;
    const targetComparisonDraftId = target.comparison?.capcutDraftId || "";
    const targetHasCapcutLink = target.capcutDrafts.length > 0 || Boolean(targetComparisonDraftId);
    if (targetHasCapcutLink && targetTitle !== target.title) {
      throw new Error("Le projet Studio est déjà lié à CapCut. Détachez explicitement le lien avant de modifier son titre.");
    }
    const owners = knownProjects.filter((project) => project.capcutDrafts.some((draft) => draft.draftId === draftId) || project.comparison?.capcutDraftId === draftId);
    if (owners.length > 1) throw new Error("Ce projet CapCut est déjà associé à plusieurs projets Studio. Corrigez les liaisons existantes avant de continuer.");
    const owner = owners[0];
    if (owner && owner.projectId !== targetProjectId) {
      throw new Error(`Ce projet CapCut est déjà lié au projet Studio « ${owner.title} ». Détachez-le explicitement avant de le déplacer.`);
    }
    if (!target.capcutDrafts.length && target.comparison?.capcutDraftId && target.comparison.capcutDraftId !== draftId) {
      throw new Error(`Le projet Studio « ${target.title} » est déjà lié au projet CapCut « ${target.comparison.capcutDraftId} ». Détache-le avant d’en choisir un autre.`);
    }
    if ((target.capcutDrafts.length && target.capcutDrafts[0].draftId !== draftId) || (target.comparison?.capcutDraftId && target.comparison.capcutDraftId !== draftId)) {
      throw new Error(`Le projet Studio « ${target.title} » est déjà lié au projet CapCut « ${target.capcutDrafts[0].label} ». Détachez-le avant d’en choisir un autre.`);
    }
    const capcutResponse = await fetch(`${CAPCUT_CONTROL_SERVER}/api/capcut/control/projects`, { cache: "no-store" });
    const capcutPayload = await capcutResponse.json().catch(() => null) as { projects?: Array<{ draftId?: string; name?: string }> } | null;
    const capcutProject = capcutPayload?.projects?.find((project) => project.draftId === draftId);
    if (!capcutResponse.ok || !capcutProject?.draftId || typeof capcutProject.name !== "string") {
      throw new Error("Le projet CapCut sélectionné n’est plus disponible dans la bibliothèque locale.");
    }
    if (label && capcutProject.name !== label) {
      throw new Error("Le titre CapCut observé ne correspond pas au titre utilisé pour la liaison.");
    }
    if (capcutProject.name !== targetTitle) {
      throw new Error(`Liaison refusée : le titre CapCut « ${capcutProject.name} » doit être exactement identique au titre Studio « ${targetTitle} ».`);
    }
    const existing = target.capcutDrafts.find((draft) => draft.draftId === draftId);
    const nextLink: CapCutDraftLink = existing
      ? { ...existing, label: capcutProject.name, relation: existing.relation || relation }
      : { draftId, label: capcutProject.name, linkedAt: new Date().toISOString(), relation };
    const nextProject = {
      ...target,
      title: targetTitle,
      capcutDrafts: [nextLink],
      updatedAt: new Date().toISOString(),
    };
    await dispatch(saveProject(nextProject)).unwrap();
    await dispatch(flushWorkspaceDocument({ kind: "project", id: targetProjectId })).unwrap();
    pendingStudioProjectsRef.current.delete(targetProjectId);
  }

  async function unlinkCapcutDraft(draftId: string) {
    const targetProjectId = route.projectId;
    if (!targetProjectId) throw new Error("Aucun projet studio actif à mettre à jour.");
    const target = projects.find((project) => project.projectId === targetProjectId);
    if (!target) throw new Error("Le projet studio cible est introuvable.");
    const comparison = target.comparison?.capcutDraftId === draftId
      ? {
          ...target.comparison,
          planStatus: "brouillon" as const,
          capcutProjectPath: "",
          capcutDraftId: "",
          capcutCreatedAt: "",
          capcutTimelineProfile: undefined,
        }
      : target.comparison;
    await dispatch(saveProject({
      ...target,
      capcutDrafts: target.capcutDrafts.filter((draft) => draft.draftId !== draftId),
      comparison,
      updatedAt: new Date().toISOString(),
    })).unwrap();
    await dispatch(flushWorkspaceDocument({ kind: "project", id: targetProjectId })).unwrap();
  }

  async function replaceCapcutDraft(previousDraftId: string, nextDraftId: string, label: string, projectPath = "") {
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
    const response = await fetch(`${CAPCUT_CONTROL_SERVER}/api/capcut/control/projects`, { cache: "no-store" });
    const payload = await response.json().catch(() => null) as { projects?: Array<{ draftId?: string; name?: string }> } | null;
    const next = payload?.projects?.find((item) => item.draftId === nextDraftId);
    if (!response.ok || !next?.draftId || next.name !== target.title || next.name !== label) throw new Error("La nouvelle copie CapCut ne respecte pas le titre exact du projet Studio.");
    const otherOwner = projects.find((project) => project.projectId !== targetProjectId && (project.capcutDrafts.some((draft) => draft.draftId === nextDraftId) || project.comparison?.capcutDraftId === nextDraftId));
    if (otherOwner) throw new Error(`La copie CapCut est déjà liée au projet Studio « ${otherOwner.title} ».`);
    const comparison = target.comparison?.capcutDraftId === previousDraftId
      ? { ...target.comparison, capcutDraftId: nextDraftId, capcutProjectPath: projectPath || target.comparison.capcutProjectPath, capcutCreatedAt: new Date().toISOString(), planStatus: "monté dans CapCut" as const }
      : target.comparison;
    await dispatch(saveProject({ ...target, capcutDrafts: [{ ...current, draftId: nextDraftId, label: next.name, linkedAt: new Date().toISOString(), relation: "created" }, ...target.capcutDrafts.filter((draft) => draft.draftId !== previousDraftId)], comparison, updatedAt: new Date().toISOString() })).unwrap();
    await dispatch(flushWorkspaceDocument({ kind: "project", id: targetProjectId })).unwrap();
    navigate({ capcutDraftId: nextDraftId, capcutMediaId: "" });
  }

  async function createStudioProjectFromVideo(title: string) {
    const baseId = `studio-${crypto.randomUUID()}`;
    const project = makeBlankProductionProject(baseId, title);
    await dispatch(upsertProject(project)).unwrap();
    pendingStudioProjectsRef.current.set(baseId, project);
    await dispatch(flushWorkspaceDocument({ kind: "project", id: baseId })).unwrap();
    navigate({ projectId: baseId, ideaId: "", capcutDraftId: "", capcutMediaId: "" }, true);
    return baseId;
  }

  function renderTool(tool: StudioTool) {
    switch (tool) {
      case "speech":
        return <CapCutSpeechStudio
          embedded
          studioProjectId={route.projectId}
          studioProjectTitle={projects.find((project) => project.projectId === route.projectId)?.title || ""}
          linkedDrafts={projects.find((project) => project.projectId === route.projectId)?.capcutDrafts || []}
          studioComparisonDraftId={projects.find((project) => project.projectId === route.projectId)?.comparison?.capcutDraftId || ""}
          initialCapcutDraftId={route.capcutDraftId}
          initialCapcutMediaId={route.capcutMediaId}
          onNavigate={navigate}
          onLinkDraft={linkCapcutDraft}
          onUnlinkDraft={unlinkCapcutDraft}
          onCreateStudioProject={createStudioProjectFromVideo}
        />;
      case "captures":
        return <VideoCapture key={"captures:" + (activeProjectId || "quick")} projectId={activeProjectId} embedded />;
      case "voice":
        return <VoicePolishPanel key={"voice:" + (activeProjectId || "quick")} embedded studioProjectId={activeProjectId} studioProjectTitle={activeProject?.title || ""} linkedCapcutDraftId={activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || ""} onReplaceCapcutDraft={replaceCapcutDraft} />;
      case "capcut":
        return <CapCutControlRoom embedded projectId={activeProjectId} linkedDraftId={route.capcutDraftId || activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || ""} />;
      case "reuse":
        return <CapCutReuseStudio
          key={`reuse:${activeProjectId || "global"}:${route.capcutDraftId || activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || ""}`}
          embedded
          projectId={activeProjectId}
          initialDraftId={route.capcutDraftId}
          linkedDraftId={activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || ""}
          onDraftChange={(capcutDraftId) => navigate({ capcutDraftId, capcutMediaId: "" }, true)}
        />;
      case "comparison":
        return <VideoComparisonBuilder key={`comparison:${activeProjectId || "global"}`} embedded projectId={activeProjectId} onNavigate={navigate} />;
      case "motion":
        return <MotionStudio key={`motion:${activeProjectId || "global"}`} embedded projectId={activeProjectId} />;
      case "frame-animation":
        return <CapCutFrameAnimationStudio
          key={`frame-animation:${activeProjectId || "global"}:${route.capcutDraftId || ""}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedDrafts={activeProject?.capcutDrafts || []}
          studioComparisonDraftId={activeProject?.comparison?.capcutDraftId || ""}
          initialCapcutDraftId={route.capcutDraftId}
          initialCapcutMediaId={route.capcutMediaId}
          onNavigate={navigate}
          onLinkDraft={linkCapcutDraft}
          onReplaceCapcutDraft={replaceCapcutDraft}
        />;
      default:
        return <CapCutSpeechStudio embedded />;
    }
  }

  function renderTools() {
    const toolContext: ToolContext = {
      projectId: activeProjectId || undefined,
      draftId: route.capcutDraftId || activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || undefined,
      mode: activeProjectId ? "project" : "quick",
    };
    const contextLabel = toolContext.mode === "project" ? activeProject?.title || "Dossier vidéo" : "Mode rapide";
    const draftLabel = toolContext.draftId ? `Cible CapCut : ${toolContext.draftId}` : "Aucun brouillon CapCut imposé";
    return <div className="studio-tool-environments"><section key={route.tool} className="studio-tool-environment is-active">
      <div className="tools-scope-banner" data-mode={toolContext.mode}>
        <div><span>CONTEXTE EXPLICITE</span><strong>{contextLabel}</strong></div>
        <div><span>{toolContext.mode === "project" ? "DOSSIER VIDÉO" : "IMPORT DIRECT"}</span><small>{draftLabel} · cet outil reste autonome</small></div>
      </div>
      <StudioToolHeader>{renderTool(route.tool)}</StudioToolHeader>
    </section></div>;
  }

  function renderToolsDashboard() {
    const quickMode = !activeProjectId;
    const groups: Array<{ label: string; detail: string; keys: StudioTool[] }> = [
      { label: "Analyser", detail: "Comprendre un rush et ses éléments utiles.", keys: ["captures", "speech"] },
      { label: "Préparer l’audio", detail: "Produire une voix et des sous-titres exploitables.", keys: ["voice"] },
      { label: "Construire", detail: "Préparer une structure sans remplacer CapCut.", keys: ["comparison", "motion", "frame-animation"] },
      { label: "Contrôler CapCut", detail: "Auditer, sécuriser et documenter un brouillon.", keys: ["capcut", "reuse"] },
    ];
    return (
      <section className="tools-dashboard" aria-labelledby="tools-dashboard-title">
        <header className="tools-dashboard-header">
          <div>
            <span className="tools-dashboard-eyebrow">ESPACE OUTILS · LOCAL · 0 €</span>
            <h1 id="tools-dashboard-title">Préparer une vidéo, outil par outil.</h1>
            <p>Chaque module peut être ouvert seul. Le dossier et le centre de résultats évitent seulement les réimports et les pertes de travail.</p>
          </div>
          <div className="tools-dashboard-context" data-context-mode={quickMode ? "quick" : "project"}>
            <span>{quickMode ? "MODE RAPIDE" : "DOSSIER VIDÉO ACTIF"}</span>
            <strong>{activeProject?.title || "Aucun dossier sélectionné"}</strong>
            <small>{quickMode ? "Aucun outil ne dépend d’un autre ; les résultats rapides sont conservés localement." : "Les résultats enregistrés restent dans ce dossier."}</small>
          </div>
        </header>
        <div className="tools-dashboard-actions" aria-label="Actions rapides">
          <button type="button" className="tools-dashboard-primary-action" onClick={() => navigate({ environment: "tools", tool: "captures" })}><span aria-hidden="true">▣</span><span><strong>Analyser un nouveau rush</strong><small>Captures visuelles et brief éditorial</small></span><b aria-hidden="true">→</b></button>
          <button type="button" className="tools-dashboard-secondary-action" onClick={() => navigate({ environment: "tools", tool: "capcut" })}><span aria-hidden="true">◇</span><span><strong>Ouvrir un brouillon CapCut</strong><small>Audit local et garde-fous d’écriture</small></span><b aria-hidden="true">→</b></button>
        </div>
        <div className="tools-dashboard-panels">
          <ToolsHealthPanel />
          <ToolsOperationsPanel projectId={activeProjectId} />
          <ToolsResultCenter projectId={activeProjectId} />
        </div>
        <div className="tools-dashboard-groups">
          {groups.map((group) => (
            <section className="tools-dashboard-group" key={group.label} aria-labelledby={"tools-group-" + group.label.toLowerCase().replaceAll(" ", "-")}>
              <div className="tools-dashboard-group-heading"><div><span className="tools-dashboard-group-kicker">MISSION</span><h2 id={"tools-group-" + group.label.toLowerCase().replaceAll(" ", "-")}>{group.label}</h2></div><p>{group.detail}</p></div>
              <div className="tools-dashboard-grid">
                {group.keys.map((toolKey) => {
                  const item = TOOL_OPTIONS.find((candidate) => candidate.key === toolKey);
                  if (!item) return null;
                  const index = TOOL_OPTIONS.indexOf(item);
                  return <article className="tools-dashboard-card" key={item.key}>
                    <div className="tools-dashboard-card-icon" aria-hidden="true">{item.key === "speech" ? "◌" : item.key === "captures" ? "▣" : item.key === "voice" ? "⌁" : item.key === "capcut" ? "◇" : item.key === "reuse" ? "↻" : item.key === "motion" ? "✧" : item.key === "frame-animation" ? "▤" : "⇄"}</div>
                    <span className="tools-dashboard-card-kicker">OUTIL {String(index + 1).padStart(2, "0")} · AUTONOME</span>
                    <h3>{item.label}</h3>
                    <p>{item.detail}</p>
                    <div className="tools-dashboard-card-footer">
                      <span><i aria-hidden="true" />{quickMode ? "Mode rapide · résultat local" : "Dossier vidéo · résultat partagé"}</span>
                      <button type="button" aria-label={"Ouvrir " + item.label} onClick={() => navigate({ environment: "tools", tool: item.key })}>Ouvrir <span aria-hidden="true">→</span></button>
                    </div>
                  </article>;
                })}
              </div>
            </section>
          ))}
        </div>
      </section>
    );
  }


  function renderToolContextNavigation() {
    const activeTool = TOOL_OPTIONS.find((item) => item.key === route.tool) || TOOL_OPTIONS[0];
    return (
      <div className="studio-contextbar-surface studio-contextbar-tool-surface" data-context-source="fallback" data-surface={activeSurface}>
        <span className="studio-contextbar-label"><small>OUTIL ACTIF</small><strong>{activeTool.label}</strong></span>
        <select
          className="studio-contextbar-select"
          aria-label="Changer d’outil"
          value={route.tool}
          onChange={(event) => navigate({ environment: "tools", tool: event.target.value as StudioTool })}
        >
          {TOOL_OPTIONS.map((item) => <option key={item.key} value={item.key}>{item.label}</option>)}
        </select>
        <button type="button" className="studio-contextbar-action" onClick={() => openToolsDashboard()}>Vue d’ensemble</button>
        <span className="studio-contextbar-note">{activeTool.detail}</span>
      </div>
    );
  }

  function renderEnvironment(environment: StudioEnvironment) {
    if (requestedProjectMissing) {
      return <section className="studio-empty" role="alert"><strong>{workspace === "tools" ? "Dossier vidéo introuvable" : "Projet Studio introuvable"}</strong><span>Le contexte de cet onglet pointe vers un dossier qui n’est plus disponible. Aucun autre projet ne sera ouvert automatiquement.</span><button type="button" onClick={() => navigate({ projectId: "", ideaId: "", capcutDraftId: "", capcutMediaId: "" })}>Retour à la bibliothèque</button></section>;
    }
    if (environment === "tools") return toolsDashboard ? renderToolsDashboard() : renderTools();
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

  function renderMobileNavigation() {
    const currentLabel = route.environment === "tools" ? "Outils" : meta.label;
    return (
      <>
        <header className="studio-mobilebar">
          <div className="studio-mobile-brand">
            <span className="studio-brand-mark" aria-hidden="true">◉</span>
            <span><strong>TRACK / CAPCUT</strong><small>STUDIO LOCAL</small></span>
          </div>
          <button
            type="button"
            className="studio-mobile-context-button"
            aria-expanded={mobileNavigationOpen}
            aria-controls="studio-mobile-nav"
            onClick={() => setMobileNavigationOpen((current) => !current)}
          >
            <span>{currentLabel}</span><span aria-hidden="true">⌄</span>
          </button>
          <button
            type="button"
            className="studio-mobile-menu-toggle"
            ref={mobileMenuToggleRef}
            aria-label={mobileNavigationOpen ? "Fermer le menu du studio" : "Ouvrir le menu du studio"}
            aria-expanded={mobileNavigationOpen}
            aria-controls="studio-mobile-nav"
            onClick={() => setMobileNavigationOpen((current) => !current)}
          >
            <span aria-hidden="true">{mobileNavigationOpen ? "×" : "☰"}</span>
          </button>
        </header>
        {mobileNavigationOpen ? (
          <div id="studio-mobile-nav" className="studio-mobile-nav">
            <nav aria-label="Navigation mobile du studio">
              {workspace === "tools" ? <>
                <span className="studio-mobile-nav-heading">ESPACE OUTILS</span>
                <button type="button" className={`studio-mobile-nav-item ${toolsDashboard ? "active" : ""}`} onClick={() => openToolsDashboard()} aria-current={toolsDashboard ? "page" : undefined}>
                  <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">⌂</span>
                  <span><strong>Vue d’ensemble</strong><small>Les huit outils locaux</small></span>
                  {toolsDashboard ? <i aria-hidden="true">●</i> : null}
                </button>
                {TOOL_OPTIONS.map((item) => (
                  <button key={item.key} type="button" className={`studio-mobile-nav-item ${!toolsDashboard && route.tool === item.key ? "active" : ""}`} onClick={() => navigate({ environment: "tools", tool: item.key })} aria-current={!toolsDashboard && route.tool === item.key ? "page" : undefined}>
                    <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span>
                    <span><strong>{item.label}</strong><small>{item.detail}</small></span>
                    {!toolsDashboard && route.tool === item.key ? <i aria-hidden="true">●</i> : null}
                  </button>
                ))}
                <span className="studio-mobile-nav-heading studio-mobile-nav-tools-heading">PARCOURS DU CONTENU</span>
                <button type="button" className="studio-mobile-nav-item" onClick={() => window.location.assign(studioHref({ ...route, environment: "inbox" }))}>
                  <span className="studio-nav-icon studio-tone-violet" aria-hidden="true">←</span>
                  <span><strong>Retour au studio</strong><small>Brouillons, idées et production</small></span>
                </button>
              </> : <>
                <span className="studio-mobile-nav-heading">PARCOURS DU CONTENU</span>
                {ENVIRONMENTS.map(({ key, meta: item }) => (
                  <button key={key} type="button" className={`studio-mobile-nav-item ${route.environment === key ? "active" : ""}`} onClick={() => selectEnvironment(key)} aria-current={route.environment === key ? "page" : undefined}>
                    <span className={`studio-nav-icon studio-tone-${item.color}`} aria-hidden="true">{key === "inbox" ? "✎" : key === "idea" ? "✦" : key === "production" ? "⌘" : key === "operations" ? "▣" : "◈"}</span>
                    <span><strong>{item.label}</strong><small>{item.description}</small></span>
                    {route.environment === key ? <i aria-hidden="true">●</i> : null}
                  </button>
                ))}
                <span className="studio-mobile-nav-heading studio-mobile-nav-tools-heading">ESPACE OUTILS</span>
                <button type="button" className="studio-mobile-nav-item" onClick={() => openToolsDashboard()}>
                  <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span>
                  <span><strong>Outils</strong><small>Importer, nettoyer et préparer</small></span>
                  <i aria-hidden="true">→</i>
                </button>
              </>}
            </nav>
          </div>
        ) : null}
      </>
    );
  }

  const capcutToolActive = route.environment === "tools" && !toolsDashboard && route.tool === "capcut";

  if (!routeReady || (workspace === "content" && initialRoute.environment === "tools")) {
    return (
      <main className="studio-loading" aria-busy="true">
        <p>Ouverture de l’espace de travail…</p>
      </main>
    );
  }

  return (
    <main className={`studio-shell ${workspace === "tools" ? "studio-shell-tools" : ""} ${capcutToolActive ? "studio-shell-capcut" : ""}`} data-studio-theme={theme}>
      {renderMobileNavigation()}
      <aside className="studio-sidebar" aria-label={workspace === "tools" ? "Navigation de l’espace outils" : "Navigation du studio"}>
        <div className="studio-brand">
          <span className="studio-brand-mark" aria-hidden="true">◉</span>
          <span><strong>TRACK / CAPCUT</strong><small>STUDIO LOCAL</small></span>
        </div>
        <nav className="studio-environment-nav" aria-label={workspace === "tools" ? "Navigation de l’espace outils" : "Parcours du studio"}>
          {workspace === "tools" ? <>
            <span className="studio-nav-label">ESPACE OUTILS</span>
            <button type="button" className={`studio-nav-item ${toolsDashboard ? "active" : ""}`} onClick={() => openToolsDashboard()} aria-current={toolsDashboard ? "page" : undefined}>
              <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">⌂</span><span><strong>Vue d’ensemble</strong><small>Les huit outils locaux</small></span>
              {toolsDashboard ? <i aria-hidden="true">●</i> : null}
            </button>
            {TOOL_OPTIONS.map((item) => <button key={item.key} type="button" className={`studio-nav-item ${!toolsDashboard && route.tool === item.key ? "active" : ""}`} onClick={() => navigate({ environment: "tools", tool: item.key })} aria-current={!toolsDashboard && route.tool === item.key ? "page" : undefined}>
              <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span><span><strong>{item.label}</strong><small>{item.detail}</small></span>
              {!toolsDashboard && route.tool === item.key ? <i aria-hidden="true">●</i> : null}
            </button>)}
            <span className="studio-nav-label studio-tools-label">PARCOURS DU CONTENU</span>
            <a className="studio-nav-item studio-workspace-link" href="/studio">
              <span className="studio-nav-icon studio-tone-violet" aria-hidden="true">←</span><span><strong>Retour au studio</strong><small>Brouillons, idées et production</small></span>
            </a>
          </> : <>
            <span className="studio-nav-label">PARCOURS DU CONTENU</span>
            {ENVIRONMENTS.map(({ key, meta: item }) => (
              <button key={key} type="button" className={`studio-nav-item ${route.environment === key ? "active" : ""}`} onClick={() => selectEnvironment(key)} aria-current={route.environment === key ? "page" : undefined}>
                <span className={`studio-nav-icon studio-tone-${item.color}`} aria-hidden="true">{key === "inbox" ? "✎" : key === "idea" ? "✦" : key === "production" ? "⌘" : key === "operations" ? "▣" : "◈"}</span>
                <span><strong>{item.label}</strong><small>{key === "inbox" ? "Capture libre · cartes" : key === "idea" ? "Arbre de pensée" : key === "production" ? "Brief · étapes · assets" : key === "operations" ? "Essais · validations" : "Canvas multimédia"}</small></span>
                {route.environment === key ? <i aria-hidden="true">●</i> : null}
              </button>
            ))}
            <span className="studio-nav-label studio-tools-label">ESPACE OUTILS</span>
            <a className="studio-nav-item studio-workspace-link" href={toolsHref({ ...route, environment: "tools" }, true)}>
              <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span><span><strong>Outils</strong><small>Importer, nettoyer et préparer</small></span><span aria-hidden="true">→</span>
            </a>
          </>}
        </nav>
        <div className="studio-sidebar-spacer" />
        <div className={`studio-sidebar-status studio-status-${localStatus.tone}`} role="status" aria-live="polite"><span aria-hidden="true" /><div><strong>{localStatus.title}</strong><small>{localStatus.detail}</small></div></div>
        <small className="studio-sidebar-footnote">0 € · médias conservés sur cette machine</small>
      </aside>

      <section className={`studio-main ${route.environment === "atlas" ? "studio-main-atlas" : ""}`}>
        <header className="studio-globalbar">
          <div className="studio-breadcrumb"><span>TRACK CONTENT</span><b>/</b><strong>{meta.label}</strong></div>
          <div className="studio-global-actions">
            {workspace === "tools" ? <button
              type="button"
              className="studio-new-project-button"
              onClick={openNewProjectManager}
              title="Créer un nouveau projet Studio"
            >
              <span aria-hidden="true">＋</span>
              Nouveau projet
            </button> : null}
            <StudioProjectSelector
              projects={projects}
              activeProjectId={activeProjectId}
              capcutInventory={capcutInventory}
              onSelect={selectProject}
              onManage={() => setProjectManagerOpen(true)}
            />
            {localStatus.tone === "remote" ? <span className="studio-sync-status studio-sync-remote"><i />Source distante à vérifier</span> : null}
            {capcutDeletionNotice ? <span className="studio-sync-status studio-sync-capcut-deletion" role="status"><i />{capcutDeletionNotice}</span> : null}
            <ProductionSyncStatus compact inline />
            <button
              type="button"
              className="studio-theme-toggle"
              onClick={() => dispatch(themeChanged(theme === "light" ? "dark" : "light"))}
              aria-label={theme === "light" ? "Activer le mode sombre" : "Activer le mode clair"}
              aria-pressed={theme === "dark"}
              title={theme === "light" ? "Mode sombre" : "Mode clair"}
            >
              <span aria-hidden="true">{theme === "light" ? "☾" : "☀"}</span>
              <small>{theme === "light" ? "Sombre" : "Clair"}</small>
            </button>
            <span className="studio-avatar">K</span>
          </div>
        </header>
        <nav id="studio-context-nav" className={`studio-contextbar ${activeSurfaceClass}`} aria-label={`Actions de ${meta.label}`}>
        {route.environment === "tools" && !toolsDashboard ? renderToolContextNavigation() : route.environment === "inbox" ? <div className="studio-contextbar-surface studio-contextbar-inbox-fallback" data-context-source="fallback" data-surface="inbox"><span className="studio-contextbar-label"><small>CAPTURE LIBRE</small><strong>Boîte de brouillons</strong></span><span className="studio-contextbar-spacer" /><button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => navigate({ environment: "inbox", draftId: "" })}>+ Nouvelle carte</button><span className="studio-contextbar-note">Écris sans choisir l’angle</span></div> : toolsDashboard ? <div className="studio-contextbar-surface studio-contextbar-tools-dashboard" data-context-source="fallback" data-surface="tools-dashboard"><span className="studio-contextbar-label"><small>ESPACE OUTILS</small><strong>Vue d’ensemble</strong></span><span className="studio-contextbar-spacer" /><span className="studio-contextbar-note">Huit modules locaux · aucun abonnement</span></div> : null}
        </nav>
        {route.environment !== "tools" ? <StudioPageHeader meta={meta} completedStages={completedStages} totalStages={totalStages} assetCount={assetCount} inbox={route.environment === "inbox"} /> : null}
        <div className="studio-environments" aria-live="polite">
          {[...mountedEnvironments].map((environment) => <section key={environment} className={`studio-environment studio-environment-${environment} ${route.environment === environment ? "is-active" : "is-hidden"}`} aria-hidden={route.environment !== environment}>{renderEnvironment(environment)}</section>)}
        </div>
      </section>
      <StudioProjectManager
        key={projectManagerOpen ? (projectManagerCreateMode ? "create" : "browse") : "closed"}
        projects={projects}
        activeProjectId={activeProjectId}
        open={projectManagerOpen}
        startInCreateMode={projectManagerCreateMode}
        onClose={closeProjectManager}
        onSelect={selectProject}
      />
    </main>
  );
}
