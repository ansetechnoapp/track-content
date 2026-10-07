"use client";

import { useSearchParams } from "next/navigation";
import dynamic from "next/dynamic";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { readableErrorMessage } from "../domain/errors";
import { activeCapCutLinkRequirementError, linkedCapCutDraftIds, type CapCutDraftLink, type ContentProductionProject } from "../domain/content-production";
import { capcutReportToMediaRecords, mediaOriginSummary } from "../domain/content-media";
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
import { useAppDispatch, useAppSelector, useAppStore } from "../store/hooks";
import {
  routeChanged,
  routeHydrated,
  themeChanged,
  themeHydrateRequested,
} from "../store/studio-slice";
import { selectProjects, selectThoughtTrees, selectWorkspaceHydrated, selectWorkspacePhase } from "../store/workspace-slice";
import { selectToolsAssets, selectToolsHydrated, selectToolsRuns, TOOLS_STATE_STORAGE_KEY } from "../store/tools-slice";
import { selectLocalPersistenceRecord } from "../store/local-persistence-slice";
import { desktopLifecycleToolsBlock } from "../store/desktop-lifecycle";
import {
  archiveCapcutDraftIfStillMissing,
  flushWorkspaceDocument,
  linkCapcutDraftAtomically,
  readWorkspaceSnapshot,
  patchProject,
  replaceCapcutDraftAtomically,
  saveProjectMediaEdits,
  syncToolMediaCatalog,
} from "../store/workspace-thunks";
import { flushIdeaDrafts } from "../store/idea-drafts-thunks";
import { useCapcutProjectsQuery, useLazyCapcutVisualVariationProjectQuery } from "../store/api";
import ToolsQueryError from "./tools-query-error";
import ProductionSyncStatus from "./production-sync-status";
import StudioProjectManager from "./studio-project-manager";
import StudioProjectSelector from "./studio-project-selector";
import ToolsHealthPanel from "./tools-health-panel";
import ToolsOperationsPanel from "./tools-operations-panel";
import ToolsResultCenter from "./tools-result-center";
import ToolsReviewCenter from "./tools-review-center";
import ToolsBrowserStorageExport from "./tools-browser-storage-export";
import LocalPersistenceStatus from "./local-persistence-status";

function StudioModuleLoading() {
  return <div className="studio-module-loading" role="status">Ouverture de cet environnement…</div>;
}

const loadContentThoughtTreeV3 = () => import("./content-thought-tree-v3");
const loadIdeaDraftsInbox = () => import("./idea-drafts-inbox");
const loadContentProductionStudio = () => import("./content-production-studio");
const loadDolaOperationsDeck = () => import("./dola-operations-deck");
const loadMotionStudio = () => import("./motion-studio");
const loadDynamicTextWorkspace = () => import("./dynamic-text-workspace");
const loadQuizVideoWorkspace = () => import("./quiz-video-workspace");
const loadContentAtlasV4 = () => import("../v4/content-atlas-v4");
const loadVideoCapture = () => import("./video-capture");
const loadVoicePolishPanel = () => import("./voice-polish-panel");
const loadAudioPipelineWorkspace = () => import("./audio-pipeline-workspace");
const loadCapCutControlRoom = () => import("./capcut-control-room");
const loadCapCutReuseStudio = () => import("./capcut-reuse-studio");
const loadCapCutSpeechStudio = () => import("./capcut-speech-studio");
const loadVideoComparisonBuilder = () => import("./video-comparison-builder");
const loadCapCutFrameAnimationStudio = () => import("./capcut-frame-animation-studio");
const loadVisualVariationStudio = () => import("./visual-variation-studio");
const loadCapCutCompilationBuilder = () => import("./capcut-compilation-builder");
const loadHyperFramesWorkspace = () => import("./hyperframes-workspace");
const loadVectorizeWorkspace = () => import("./vectorize-workspace");
const loadAgentScriptManager = () => import("./agent-script-manager");
const loadProjectDossierPanel = () => import("./project-dossier-panel");
const loadContentMediaClassifier = () => import("./content-media-classifier");
const loadLocalResetPanel = () => import("./local-reset-panel");

const ContentThoughtTreeV3 = dynamic(loadContentThoughtTreeV3, { ssr: false, loading: StudioModuleLoading });
const IdeaDraftsInbox = dynamic(loadIdeaDraftsInbox, { ssr: false, loading: StudioModuleLoading });
const ContentProductionStudio = dynamic(loadContentProductionStudio, { ssr: false, loading: StudioModuleLoading });
const DolaOperationsDeck = dynamic(loadDolaOperationsDeck, { ssr: false, loading: StudioModuleLoading });
const MotionStudio = dynamic(loadMotionStudio, { ssr: false, loading: StudioModuleLoading });
const DynamicTextWorkspace = dynamic(loadDynamicTextWorkspace, { ssr: false, loading: StudioModuleLoading });
const QuizVideoWorkspace = dynamic(loadQuizVideoWorkspace, { ssr: false, loading: StudioModuleLoading });
const ContentAtlasV4 = dynamic(loadContentAtlasV4, { ssr: false, loading: StudioModuleLoading });
const VideoCapture = dynamic(loadVideoCapture, { ssr: false, loading: StudioModuleLoading });
const VoicePolishPanel = dynamic(loadVoicePolishPanel, { ssr: false, loading: StudioModuleLoading });
const AudioPipelineWorkspace = dynamic(loadAudioPipelineWorkspace, { ssr: false, loading: StudioModuleLoading });
const CapCutControlRoom = dynamic(loadCapCutControlRoom, { ssr: false, loading: StudioModuleLoading });
const CapCutReuseStudio = dynamic(loadCapCutReuseStudio, { ssr: false, loading: StudioModuleLoading });
const CapCutSpeechStudio = dynamic(loadCapCutSpeechStudio, { ssr: false, loading: StudioModuleLoading });
const VideoComparisonBuilder = dynamic(loadVideoComparisonBuilder, { ssr: false, loading: StudioModuleLoading });
const CapCutFrameAnimationStudio = dynamic(loadCapCutFrameAnimationStudio, { ssr: false, loading: StudioModuleLoading });
const VisualVariationStudio = dynamic(loadVisualVariationStudio, { ssr: false, loading: StudioModuleLoading });
const CapCutCompilationBuilder = dynamic(loadCapCutCompilationBuilder, { ssr: false, loading: StudioModuleLoading });
const HyperFramesWorkspace = dynamic(loadHyperFramesWorkspace, { ssr: false, loading: StudioModuleLoading });
const VectorizeWorkspace = dynamic(loadVectorizeWorkspace, { ssr: false, loading: StudioModuleLoading });
const AgentScriptManager = dynamic(loadAgentScriptManager, { ssr: false, loading: StudioModuleLoading });
const ProjectDossierPanel = dynamic(loadProjectDossierPanel, { ssr: false, loading: StudioModuleLoading });
const ContentMediaClassifier = dynamic(loadContentMediaClassifier, { ssr: false, loading: StudioModuleLoading });
const LocalResetPanel = dynamic(loadLocalResetPanel, { ssr: false, loading: StudioModuleLoading });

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
  { key: "audio", label: "Pipeline audio Audacity", detail: "Prises Audacity → variantes → CapCut" },
  { key: "capcut", label: "Transitions CapCut", detail: "Auditer et appliquer les transitions" },
  { key: "reuse", label: "Convertir les légendes CapCut", detail: "Créer une copie avec des textes standards" },
  { key: "comparison", label: "Assembler Vidéo A + Vidéo B", detail: "Préparer un montage à partir de deux vidéos" },
  { key: "motion", label: "Motion", detail: "Créer des séquences et overlays animés" },
  { key: "dynamic-text", label: "Texte dynamique", detail: "Créer des textes synchronisés et animés" },
  { key: "quiz-video", label: "Quiz vidéo", detail: "Créer un quiz spécifique et animé" },
  { key: "frame-animation", label: "Animation des captures CapCut", detail: "Capturer les plans, créer un MP4 et l’insérer" },
  { key: "visual-variation", label: "Variations visuelles", detail: "Miroir horizontal surveillé et filtres MP4" },
  { key: "compilation", label: "Compilation rapide", detail: "Assembler plusieurs plans avec un template réutilisable" },
  { key: "hyperframes", label: "HyperFrames", detail: "Créer et contrôler une composition HTML vidéo locale" },
  { key: "vectorize", label: "Vectoriser une illustration", detail: "Image plate → SVG groupé → animation 5 s → MP4" },
  { key: "scripts", label: "Scripts agents", detail: "Tâches, workflows et templates exécutés localement" },
  { key: "dossiers", label: "Dossiers et prompts", detail: "Lire le plan, copier les prompts et noter tes retours" },
  { key: "media", label: "Classification des médias", detail: "Origine par média, traitements et résumé calculé" },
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
  const appStore = useAppStore();
  const projects = useAppSelector(selectProjects);
  const trees = useAppSelector(selectThoughtTrees);
  const hydrated = useAppSelector(selectWorkspaceHydrated);
  const phase = useAppSelector(selectWorkspacePhase);
  const toolAssets = useAppSelector(selectToolsAssets);
  const toolsHydrated = useAppSelector(selectToolsHydrated);
  const toolRuns = useAppSelector(selectToolsRuns);
  const toolsPersistence = useAppSelector((state) => selectLocalPersistenceRecord(state, TOOLS_STATE_STORAGE_KEY));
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
  const [projectManagerInitialTitle, setProjectManagerInitialTitle] = useState("");
  const [capcutDeletionNotice, setCapcutDeletionNotice] = useState("");
  const [capcutLinkNotice, setCapcutLinkNotice] = useState("");
  const [desktopLifecycleBusy, setDesktopLifecycleBusy] = useState(false);
  const [desktopLifecycleNotice, setDesktopLifecycleNotice] = useState("");
  const mobileMenuToggleRef = useRef<HTMLButtonElement | null>(null);
  const mobileMenuWasOpenRef = useRef(false);
  const capcutDeletionInFlightRef = useRef(new Set<string>());
  const capcutInventoryQuery = useCapcutProjectsQuery(undefined, {
    skip: !hydrated,
    pollingInterval: hydrated ? 30000 : 0,
    refetchOnFocus: true,
  });
  const capcutInventory = capcutInventoryQuery.currentData;
  const [loadCapcutVisualVariationProject] = useLazyCapcutVisualVariationProjectQuery();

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
    if (route.projectId) return requested && !requested.archivedAt ? requested : undefined;
    return workspace === "tools" ? undefined : projects.find((item) => !item.archivedAt);
  }, [route.projectId, projects, workspace]);
  const requestedProjectMissing = hydrated && workspace !== "tools" && Boolean(route.projectId) && !activeProject;
  const toolsProject = workspace === "tools" && activeProject && (route.tool === "hyperframes" || route.tool === "vectorize" || route.tool === "scripts" || route.tool === "dossiers" || !activeCapCutLinkRequirementError(activeProject)) ? activeProject : undefined;
  const staleToolsProject = workspace === "tools" && Boolean(route.projectId) && !toolsProject;
  const activeProjectForWorkspace = workspace === "tools" ? toolsProject : activeProject;
  const activeProjectId = requestedProjectMissing ? "" : activeProjectForWorkspace?.projectId || (workspace === "tools" ? "" : route.projectId);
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
  const [toolCatalogSyncFailure, setToolCatalogSyncFailure] = useState<{ projectId: string; error: string } | null>(null);
  const [toolCatalogSyncRetry, setToolCatalogSyncRetry] = useState(0);
  const activeSurface = route.environment === "tools" ? (toolsDashboard ? "tools-dashboard" : `tool:${route.tool}`) : route.environment;
  const activeSurfaceClass = `studio-contextbar-active-${activeSurface.replace(":", "-")}`;

  useEffect(() => {
    if (!hydrated || !toolsHydrated || !activeProject) return;
    let cancelled = false;
    void dispatch(syncToolMediaCatalog({ projectId: activeProject.projectId, assets: toolAssets, updatedAt: new Date().toISOString() })).unwrap().then(() => {
      if (!cancelled) setToolCatalogSyncFailure(null);
    }).catch((error: unknown) => {
      if (cancelled) return;
      setToolCatalogSyncFailure({
        projectId: activeProject.projectId,
        error: error instanceof Error ? error.message : "Le catalogue local des outils n’a pas pu être synchronisé.",
      });
    });
    return () => { cancelled = true; };
  }, [activeProject, dispatch, hydrated, toolAssets, toolsHydrated, toolCatalogSyncRetry]);

  useEffect(() => {
    if (!hydrated || capcutInventoryQuery.isError || !capcutInventory?.inventoryReady || !capcutInventory.projects.length && !projects.some((project) => linkedCapCutDraftIds(project).length)) return;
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
          const archived = await dispatch(archiveCapcutDraftIfStillMissing({
            projectId: project.projectId,
            draftId: missingDraftId,
            availableDraftIds: [...availableDraftIds],
            inventoryCheckedAt: capcutInventory.checkedAt,
            archivedAt: new Date().toISOString(),
          })).unwrap();
          if (!archived) continue;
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
  }, [capcutInventory, capcutInventoryQuery.isError, dispatch, hydrated, projects, route, toolsDashboard, workspace]);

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
    // `/tools` is always scoped to the persisted Studio ↔ CapCut link.  The
    // route may still contain an old/manual draft id from a previous version
    // of the UI, but that id must never override the canonical link.
    const canonicalToolsDraftId = workspace === "tools"
      ? toolsProject?.capcutDrafts?.[0]?.draftId || toolsProject?.comparison?.capcutDraftId || ""
      : "";
    const nextCapcutDraftId = staleToolsProject
      ? ""
      : workspace === "tools"
        ? canonicalToolsDraftId
        : route.capcutDraftId;
    const nextCapcutMediaId = staleToolsProject ? "" : route.capcutMediaId;
    if (route.projectId === nextProjectId && route.ideaId === nextIdeaId && route.capcutDraftId === nextCapcutDraftId && route.capcutMediaId === nextCapcutMediaId) return;
    const next = { ...route, projectId: nextProjectId, ideaId: nextIdeaId, capcutDraftId: nextCapcutDraftId, capcutMediaId: nextCapcutMediaId };
    const timer = window.setTimeout(() => {
      dispatch(routeChanged(next));
      window.history.replaceState(null, "", workspace === "tools" ? toolsHref(next, toolsDashboard) : studioHref(next));
    }, 0);
    return () => window.clearTimeout(timer);
  }, [activeIdeaId, activeProject?.projectId, dispatch, hydrated, requestedProjectMissing, route, staleToolsProject, toolsDashboard, toolsProject, workspace]);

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

  useEffect(() => {
    if (workspace !== "tools") return;
    function handleDesktopLifecycle(event: Event) {
      const detail = (event as CustomEvent<{
        schema_version?: number;
        session_id?: string;
        request_id?: string;
        operation?: string;
      }>).detail;
      if (detail?.schema_version !== 1
        || typeof detail.session_id !== "string"
        || typeof detail.request_id !== "string"
        || !["close", "reload", "surface-change"].includes(detail.operation || "")) return;

      const bridge = (window as Window & { ipc?: { postMessage: (message: string) => void } }).ipc;
      if (!bridge) return;
      const operation = detail.operation as "close" | "reload" | "surface-change";
      const postResult = (status: "saved" | "cached" | "failed", pendingCount: number) => {
        try {
          bridge.postMessage(JSON.stringify({
            schema_version: 1,
            session_id: detail.session_id,
            request_id: detail.request_id,
            operation,
            status,
            pending_count: Math.max(0, Math.min(1_000_000, Math.trunc(pendingCount))),
          }));
          return true;
        } catch (error) {
          setDesktopLifecycleBusy(false);
          setDesktopLifecycleNotice(`Le logiciel n’a pas reçu la confirmation de sauvegarde : ${error instanceof Error ? error.message : String(error)}`);
          return false;
        }
      };

      const activeRuns = toolRuns.filter((run) => run.status === "queued" || run.status === "running");
      const lifecycleBlock = desktopLifecycleToolsBlock({
        toolsHydrated,
        toolsPersistence,
        activeRunCount: activeRuns.length,
        toolRunStatuses: toolRuns.map((run) => run.status),
      });
      if (lifecycleBlock) {
        setDesktopLifecycleNotice(lifecycleBlock.notice);
        postResult("failed", lifecycleBlock.pendingCount);
        window.setTimeout(() => setDesktopLifecycleNotice(""), 10000);
        return;
      }

      setDesktopLifecycleBusy(true);
      setDesktopLifecycleNotice("Synchronisation du travail web avant l’action du logiciel de bureau…");
      let responseSent = false;
      const flushDeadline = window.setTimeout(() => {
        if (responseSent) return;
        responseSent = true;
        try {
          postResult("failed", 1);
        } finally {
          setDesktopLifecycleBusy(false);
          setDesktopLifecycleNotice("La vérification de sauvegarde dépasse le délai prévu. La page reste disponible; vérifie l’état de synchronisation puis réessaie.");
        }
      }, 22000);
      const respond = (status: "saved" | "cached" | "failed", pendingCount: number) => {
        if (responseSent) return false;
        responseSent = true;
        window.clearTimeout(flushDeadline);
        return postResult(status, pendingCount);
      };
      const describeError = (error: unknown) => error instanceof Error ? error.message : String(error);
      void (async () => {
        let flushFailed = false;
        const failures: string[] = [];
        for (const project of projects) {
          try {
            await dispatch(flushWorkspaceDocument({ kind: "project", id: project.projectId })).unwrap();
          } catch (error) {
            flushFailed = true;
            failures.push(`projet ${project.projectId}: ${describeError(error)}`);
          }
        }
        for (const tree of trees) {
          try {
            await dispatch(flushWorkspaceDocument({ kind: "idea", id: tree.ideaId })).unwrap();
          } catch (error) {
            flushFailed = true;
            failures.push(`arbre ${tree.ideaId}: ${describeError(error)}`);
          }
        }

        let ideaState;
        try {
          ideaState = await dispatch(flushIdeaDrafts()).unwrap();
        } catch (error) {
          flushFailed = true;
          failures.push(`brouillons d’idées: ${describeError(error)}`);
          ideaState = undefined;
        }

        let workspaceState;
        try {
          workspaceState = await dispatch(readWorkspaceSnapshot()).unwrap();
        } catch (error) {
          flushFailed = true;
          failures.push(`état des projets: ${describeError(error)}`);
          workspaceState = undefined;
        }
        if (responseSent) return;
        if (!workspaceState || !ideaState) {
          respond("failed", 1);
          setDesktopLifecycleBusy(false);
          setDesktopLifecycleNotice(`Impossible de confirmer l’état des sauvegardes. ${failures.slice(0, 2).join(" · ") || "La page reste ouverte."}`);
          return;
        }
        const workspacePending = workspaceState.pending + Object.keys(workspaceState.conflicts).length;
        const ideaPending = ideaState ? ideaState.pending + Object.keys(ideaState.conflicts).length : 0;
        const pendingCount = workspacePending + ideaPending;
        const cacheFailure = Boolean(workspaceState.cacheError || workspaceState.cacheRepairing
          || ideaState?.cacheError || ideaState?.cacheRepairing);
        if (cacheFailure) {
          respond("failed", Math.max(1, pendingCount));
          setDesktopLifecycleBusy(false);
          setDesktopLifecycleNotice("Une copie locale de récupération n’a pas pu être confirmée. Consulte l’état de sauvegarde et conserve les documents avant de réessayer.");
          return;
        }
        if (flushFailed) {
          respond("failed", Math.max(1, pendingCount));
          setDesktopLifecycleBusy(false);
          setDesktopLifecycleNotice(`La sauvegarde n’a pas été confirmée. ${failures.slice(0, 2).join(" · ") || "Réessaie depuis /tools."}`);
          return;
        }
        const d1Confirmed = pendingCount === 0
          && workspaceState.phase === "synced"
          && ideaState.phase === "synced";
        if (!d1Confirmed) {
          respond("cached", pendingCount);
          setDesktopLifecycleBusy(false);
          const offline = workspaceState.phase === "offline" || ideaState.phase === "offline";
          setDesktopLifecycleNotice(offline
            ? "Le stockage D1 est hors ligne. Le logiciel garde /tools ouverte; rétablis la connexion et synchronise avant de changer d’interface."
            : pendingCount > 0
              ? `${pendingCount} élément(s) restent en attente ou en conflit. D1 n’a pas confirmé toutes les sauvegardes; /tools reste ouverte.`
              : `La synchronisation est encore en état ${workspaceState.phase}/${ideaState.phase}. D1 n’a pas confirmé toutes les sauvegardes; /tools reste ouverte.`);
          return;
        }

        const latestState = appStore.getState();
        const latestActiveRuns = selectToolsRuns(latestState)
          .filter((run) => run.status === "queued" || run.status === "running");
        const latestToolsBlock = desktopLifecycleToolsBlock({
          toolsHydrated: selectToolsHydrated(latestState),
          toolsPersistence: selectLocalPersistenceRecord(latestState, TOOLS_STATE_STORAGE_KEY),
          activeRunCount: latestActiveRuns.length,
          toolRunStatuses: selectToolsRuns(latestState).map((run) => run.status),
        });
        if (latestToolsBlock) {
          respond("failed", latestToolsBlock.pendingCount);
          setDesktopLifecycleBusy(false);
          setDesktopLifecycleNotice(latestToolsBlock.notice);
          return;
        }

        setDesktopLifecycleNotice("Les documents sont synchronisés dans D1.");
        if (respond("saved", 0)) {
          window.setTimeout(() => {
            setDesktopLifecycleBusy(false);
            setDesktopLifecycleNotice("Le changement d’interface n’a pas été confirmé par le logiciel. La page reste accessible.");
          }, 8000);
        }
      })().catch((error: unknown) => {
        if (responseSent) return;
        respond("failed", 1);
        setDesktopLifecycleBusy(false);
        setDesktopLifecycleNotice(`Le contrôle de sauvegarde a échoué; la page reste disponible. ${describeError(error)}`);
      });
    }

    window.addEventListener("track-content:desktop-lifecycle", handleDesktopLifecycle);
    return () => window.removeEventListener("track-content:desktop-lifecycle", handleDesktopLifecycle);
  }, [appStore, dispatch, projects, toolRuns, toolsHydrated, toolsPersistence, trees, workspace]);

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

  function selectProject(projectId: string, explicitCapcutDraftId = "") {
    const project = projects.find((item) => item.projectId === projectId);
    setProjectManagerOpen(false);
    setProjectManagerCreateMode(false);
    setProjectManagerInitialTitle("");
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
    setProjectManagerInitialTitle(initialTitle);
    setProjectManagerCreateMode(true);
    setProjectManagerOpen(true);
  }

  useEffect(() => {
    if (workspace !== "tools" || !hydrated || search.get("createProject") !== "1") return;
    setToolsDashboard(false);
    setProjectManagerInitialTitle("");
    setProjectManagerCreateMode(true);
    setProjectManagerOpen(true);
    const next = new URL(window.location.href);
    next.searchParams.delete("createProject");
    window.history.replaceState(null, "", `${next.pathname}${next.search}${next.hash}`);
  }, [hydrated, search, workspace]);

  function closeProjectManager() {
    setProjectManagerCreateMode(false);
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

  function renderTool(tool: StudioTool) {
    const currentLinkedDraftId = activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || "";
    // Cibles du miroir : médias classés réutilisés ou hybrides (classification v4).
    const reusedMediaIds = (activeProject?.media || [])
      .filter((media) => mediaOriginSummary(media) === "reused" || mediaOriginSummary(media) === "hybrid")
      .map((media) => media.mediaId);
    switch (tool) {
      case "speech":
        return <CapCutSpeechStudio
          embedded
          studioProjectId={route.projectId}
          studioProjectTitle={projects.find((project) => project.projectId === route.projectId)?.title || ""}
          linkedDrafts={projects.find((project) => project.projectId === route.projectId)?.capcutDrafts || []}
          studioComparisonDraftId={projects.find((project) => project.projectId === route.projectId)?.comparison?.capcutDraftId || ""}
          initialCapcutDraftId={currentLinkedDraftId}
          lockToLinkedDraft
          initialCapcutMediaId={route.capcutMediaId}
          onNavigate={navigate}
          onLinkDraft={linkCapcutDraft}
          onReplaceCapcutDraft={replaceCapcutDraft}
        />;
      case "captures":
        return <VideoCapture key={`captures:${activeProjectId}`} projectId={activeProjectId} linkedDraftId={currentLinkedDraftId} initialCapcutMediaId={route.capcutMediaId} onNavigateCapcutMedia={navigateToCapcutMedia} embedded />;
      case "voice":
        return <VoicePolishPanel key={`voice:${activeProjectId}`} embedded studioProjectId={activeProjectId} studioProjectTitle={activeProject?.title || ""} linkedCapcutDraftId={currentLinkedDraftId} onReplaceCapcutDraft={replaceCapcutDraft} onOpenAudioCockpit={() => navigate({ environment: "tools", tool: "audio" })} />;
      case "audio":
        return <AudioPipelineWorkspace
          key={`audio:${activeProjectId}`}
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedCapcutDraftId={currentLinkedDraftId}
          audacityLink={activeProject?.audacityLink
            ? {
              projectPath: activeProject.audacityLink.projectPath,
              title: activeProject.audacityLink.title,
              fingerprint: activeProject.audacityLink.fingerprint,
              appVersion: activeProject.audacityLink.appVersion,
              selectedTrackId: activeProject.audacityLink.selectedTrackId,
              selectedTrackName: activeProject.audacityLink.selectedTrackName,
              watcherEnabled: activeProject.audacityLink.watcherEnabled,
            }
            : null}
          onAudacityLinkChanged={async (link) => {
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
          }}
        />;
      case "capcut":
        return <CapCutControlRoom embedded projectId={activeProjectId} linkedDraftId={currentLinkedDraftId} />;
      case "reuse":
        return <CapCutReuseStudio
          key={`reuse:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          projectId={activeProjectId}
          initialDraftId={currentLinkedDraftId}
          linkedDraftId={currentLinkedDraftId}
          lockedDraftId={currentLinkedDraftId}
        />;
      case "comparison":
        return <VideoComparisonBuilder key={`comparison:${activeProjectId}`} embedded projectId={activeProjectId} onCreateStudioProject={openNewProjectManager} />;
      case "dynamic-text":
        return <DynamicTextWorkspace key={"dynamic-text:" + activeProjectId} projectId={activeProjectId} linkedDraftId={currentLinkedDraftId} />;
      case "quiz-video":
        return <QuizVideoWorkspace key={"quiz-video:" + activeProjectId} projectId={activeProjectId} linkedDraftId={currentLinkedDraftId} />;
      case "motion":
        return <MotionStudio key={`motion:${activeProjectId}`} embedded projectId={activeProjectId} linkedDraftId={currentLinkedDraftId} />;
      case "frame-animation":
        return <CapCutFrameAnimationStudio
          key={`frame-animation:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedDrafts={activeProject?.capcutDrafts || []}
          studioComparisonDraftId={activeProject?.comparison?.capcutDraftId || ""}
          initialCapcutDraftId={currentLinkedDraftId}
          initialCapcutMediaId={route.capcutMediaId}
          lockedDraftId={currentLinkedDraftId}
          onNavigate={navigate}
          onLinkDraft={linkCapcutDraft}
          onReplaceCapcutDraft={replaceCapcutDraft}
        />;
      case "visual-variation":
        return <VisualVariationStudio
          key={`visual-variation:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedDrafts={activeProject?.capcutDrafts || []}
          studioComparisonDraftId={activeProject?.comparison?.capcutDraftId || ""}
          initialCapcutDraftId={currentLinkedDraftId}
          lockedDraftId={currentLinkedDraftId}
          classification={activeProject?.classificationSummary?.classification || "unclassified"}
          reusedMediaIds={reusedMediaIds}
          onReplaceCapcutDraft={replaceCapcutDraft}
        />;
      case "compilation":
        return <CapCutCompilationBuilder
          key={`compilation:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedDrafts={activeProject?.capcutDrafts || []}
          initialCapcutDraftId={currentLinkedDraftId}
          lockedDraftId={currentLinkedDraftId}
          onNavigate={navigate}
        />;
      case "hyperframes":
        return <HyperFramesWorkspace
          key={`hyperframes:${activeProjectId || "global"}`}
          projectId={activeProjectId}
          projectTitle={activeProject?.title || "Dossier vidéo actif"}
          linkedDraftId={currentLinkedDraftId}
        />;
      case "vectorize":
        return <VectorizeWorkspace
          key={`vectorize:${activeProjectId || "global"}`}
          projectId={activeProjectId}
          projectTitle={activeProject?.title || "Dossier vidéo actif"}
          linkedDraftId={currentLinkedDraftId}
        />;
      case "scripts":
        return <AgentScriptManager
          key={`scripts:${activeProjectId}`}
          projectId={activeProjectId}
          productionIntent={activeProject?.productionIntent}
          format={activeProject?.format || ""}
          channel={activeProject?.publicationChannel || ""}
          referenceUrl={activeProject?.referenceUrl || ""}
          media={activeProject?.media || []}
        />;
      case "dossiers":
        return <ProjectDossierPanel />;
      case "media":
        return <ContentMediaClassifier
          key={`media:${activeProjectId}:${currentLinkedDraftId}`}
          projectId={activeProjectId}
          projectTitle={activeProject?.title || ""}
          linkedDraftId={currentLinkedDraftId}
          media={activeProject?.media || []}
          onMediaChanged={async (nextMedia) => {
            if (!activeProject) throw new Error("Aucun projet actif pour enregistrer le catalogue média.");
            await dispatch(saveProjectMediaEdits({
              projectId: activeProject.projectId,
              baseMedia: activeProject.media,
              editedMedia: nextMedia,
              updatedAt: new Date().toISOString(),
            })).unwrap();
          }}
        />;
      default:
        return renderProjectRequired();
    }
  }

  function renderTools() {
    const linkedDraftId = activeProject?.capcutDrafts?.[0]?.draftId || activeProject?.comparison?.capcutDraftId || "";
    const hyperFramesTool = route.tool === "hyperframes";
    const vectorizeTool = route.tool === "vectorize";
    const scriptsTool = route.tool === "scripts";
    const dossiersTool = route.tool === "dossiers";
    const mediaTool = route.tool === "media";
    if (dossiersTool) return <div className="studio-tool-environments"><section key="dossiers" className="studio-tool-environment is-active"><ProjectDossierPanel /></section></div>;
    if (!activeProjectId || !activeProject || (!hyperFramesTool && !vectorizeTool && !scriptsTool && !mediaTool && !linkedDraftId)) return renderProjectRequired();
    const toolContext: ToolContext = {
      projectId: activeProjectId,
      draftId: linkedDraftId,
    };
    const contextLabel = activeProject.title || "Dossier vidéo";
    const draftLabel = `Cible CapCut : ${toolContext.draftId}`;
    return <div className="studio-tool-environments"><section key={route.tool} className="studio-tool-environment is-active">
      <div className="tools-scope-banner">
        <div><span>CONTEXTE EXPLICITE</span><strong>{contextLabel}</strong></div>
        <div><span>{hyperFramesTool || vectorizeTool || scriptsTool || mediaTool ? "OUTIL LOCAL" : "DOSSIER VIDÉO · CAPCUT"}</span><small>{hyperFramesTool ? "Rendu HyperFrames local · liaison CapCut facultative" : vectorizeTool ? "Vectorisation locale · liaison CapCut facultative" : scriptsTool ? "Registre déclaré · exécution terminal sans shell arbitraire" : mediaTool ? "Catalogue média · liaison CapCut facultative" : `${draftLabel} · liaison obligatoire`}</small></div>
      </div>
      <StudioToolHeader>{renderTool(route.tool)}</StudioToolHeader>
    </section></div>;
  }

  function renderToolsDashboard() {
    const hasProject = Boolean(activeProjectId && activeProject);
    const groups: Array<{ label: string; detail: string; keys: StudioTool[] }> = [
      { label: "Analyser", detail: "Comprendre un rush, classer les médias et préparer les éléments utiles.", keys: ["captures", "speech", "media"] },
      { label: "Préparer l’audio", detail: "Nettoyer la narration, gérer les prises Audacity et préparer des sous-titres exploitables.", keys: ["voice", "audio"] },
      { label: "Construire", detail: "Préparer une structure sans remplacer CapCut.", keys: ["comparison", "motion", "dynamic-text", "quiz-video", "frame-animation"] },
      { label: "Différencier", detail: "Identifier les médias réutilisés et produire des variantes locales.", keys: ["visual-variation"] },
      { label: "Assembler", detail: "Créer vite une première version réutilisable.", keys: ["compilation", "hyperframes", "vectorize"] },
      { label: "Dossiers et automatisation", detail: "Suivre les projets, copier les prompts et lancer des tâches locales déclarées.", keys: ["dossiers", "scripts"] },
      { label: "Contrôler CapCut", detail: "Auditer, sécuriser et documenter un brouillon.", keys: ["capcut", "reuse"] },
    ];
    return (
      <section className={`tools-dashboard ${hasProject ? "is-ready" : "is-setup"}`} aria-labelledby="tools-dashboard-title" data-dashboard-state={hasProject ? "ready" : "setup"}>
        <header className="tools-dashboard-header">
          <div>
            <span className="tools-dashboard-eyebrow">ESPACE OUTILS · LOCAL · 0 €</span>
            <h1 id="tools-dashboard-title">{hasProject ? "Préparer une vidéo, outil par outil." : "Ton poste de préparation vidéo."}</h1>
            <p>{hasProject ? "Chaque module a une mission distincte, mais s’ouvre dans le dossier Studio/CapCut actif. Le centre de résultats conserve les preuves et les livrables." : "Commence par rattacher un dossier CapCut. Ensuite, chaque outil sera accessible depuis ce même espace, avec ses résultats conservés localement."}</p>
          </div>
          <div className={`tools-dashboard-context ${hasProject ? "" : "is-empty"}`} data-context-mode={hasProject ? "project" : "setup"}>
            <span>{hasProject ? "DOSSIER VIDÉO ACTIF" : "PREMIÈRE ÉTAPE"}</span>
            <strong>{hasProject ? activeProject?.title || "Dossier vidéo actif" : "Créer ou lier un dossier"}</strong>
            <small>{hasProject ? "Projet CapCut lié · les résultats enregistrés restent dans ce dossier." : "Le titre Studio et le titre CapCut doivent être identiques."}</small>
          </div>
        </header>
        <ToolsBrowserStorageExport />
        {hasProject ? <>
          <div className="tools-dashboard-actions" aria-label="Actions rapides">
            <button type="button" className="tools-dashboard-primary-action" onClick={() => navigate({ environment: "tools", tool: "captures" })}><span aria-hidden="true">▣</span><span><strong>Analyser un nouveau rush</strong><small>Captures visuelles et brief éditorial</small></span><b aria-hidden="true">→</b></button>
            <button type="button" className="tools-dashboard-secondary-action" onClick={() => navigate({ environment: "tools", tool: "scripts" })}><span aria-hidden="true">⌘</span><span><strong>Orchestrer avec des scripts</strong><small>Tâches, workflows et templates agent</small></span><b aria-hidden="true">→</b></button>
          </div>
          <div className="tools-dashboard-panels">
            <ToolsReviewCenter projectId={activeProjectId} />
            <ToolsHealthPanel />
            <ToolsOperationsPanel projectId={activeProjectId} />
            <ToolsResultCenter projectId={activeProjectId} />
            <LocalResetPanel />
          </div>
        </> : <section className="tools-dashboard-setup" aria-labelledby="tools-dashboard-setup-title">
          <div className="tools-dashboard-setup-copy">
            <span className="tools-dashboard-setup-icon" aria-hidden="true">01</span>
            <span className="tools-dashboard-setup-kicker">À FAIRE POUR COMMENCER</span>
            <h2 id="tools-dashboard-setup-title">Rattache ton espace à CapCut.</h2>
            <p>Choisis un brouillon CapCut déjà présent sur cette machine ou crée un brouillon vertical vide. Rien n’est envoyé en ligne et aucun abonnement n’est requis.</p>
            <button type="button" className="tools-dashboard-setup-action" onClick={() => openNewProjectManager()}>Créer ou lier un dossier <span aria-hidden="true">→</span></button>
            <small>Tu pourras changer de dossier à tout moment depuis la barre supérieure.</small>
          </div>
          <ol className="tools-dashboard-setup-steps">
            <li className="is-current"><span>01</span><div><strong>Choisir une destination</strong><small>Un projet CapCut existant ou un brouillon vide.</small></div></li>
            <li><span>02</span><div><strong>Vérifier le titre exact</strong><small>Le nom Studio reprend exactement le nom CapCut.</small></div></li>
            <li><span>03</span><div><strong>Ouvrir le bon outil</strong><small>Analyse, audio, construction ou contrôle CapCut.</small></div></li>
          </ol>
        </section>}
        <div className="tools-dashboard-groups">
          {groups.map((group) => (
            <section className="tools-dashboard-group" key={group.label} aria-labelledby={"tools-group-" + group.label.toLowerCase().replaceAll(" ", "-")}>
              <div className="tools-dashboard-group-heading"><div><span className="tools-dashboard-group-kicker">MISSION</span><h2 id={"tools-group-" + group.label.toLowerCase().replaceAll(" ", "-")}>{group.label}</h2></div><p>{group.detail}</p></div>
              <div className="tools-dashboard-grid">
                {group.keys.map((toolKey) => {
                  const item = TOOL_OPTIONS.find((candidate) => candidate.key === toolKey);
                  if (!item) return null;
                  const index = TOOL_OPTIONS.indexOf(item);
                  const standalone = item.key === "dossiers";
                  const usable = hasProject || standalone;
                  return <article className={`tools-dashboard-card tools-dashboard-card-${index + 1} ${usable ? "" : "is-locked"}`} key={item.key}>
                    <div className="tools-dashboard-card-icon" aria-hidden="true">{item.key === "speech" ? "◌" : item.key === "captures" ? "▣" : item.key === "voice" ? "⌁" : item.key === "capcut" ? "◇" : item.key === "reuse" ? "↻" : item.key === "motion" ? "✧" : item.key === "quiz-video" ? "?" : item.key === "frame-animation" ? "▤" : item.key === "visual-variation" ? "↔" : item.key === "compilation" ? "▥" : item.key === "hyperframes" ? "◆" : item.key === "vectorize" ? "⬡" : standalone ? "▤" : "⇄"}</div>
                    <span className="tools-dashboard-card-kicker">OUTIL {String(index + 1).padStart(2, "0")} · PROJET LIÉ</span>
                    <h3>{item.label}</h3>
                    <p>{item.detail}</p>
                    <div className="tools-dashboard-card-footer">
                      <span className={usable ? "is-ready" : "is-pending"}><i aria-hidden="true" />{standalone ? "Index local" : hasProject ? "Dossier CapCut lié" : "Après la liaison"}</span>
                      <button type="button" aria-label={(usable ? "Ouvrir " : "Configurer ") + item.label} onClick={() => usable ? navigate({ environment: "tools", tool: item.key }) : openNewProjectManager()}>{usable ? "Ouvrir" : "Configurer"} <span aria-hidden="true">→</span></button>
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

  function renderProjectRequired() {
    return <section className="studio-empty tools-project-required" role="status" aria-live="polite">
      <span className="tools-project-required-icon" aria-hidden="true">!</span>
      <div className="tools-project-required-copy">
        <span className="tools-project-required-kicker">ACCÈS À L’OUTIL</span>
        <strong>Un projet Studio lié à CapCut est obligatoire</strong>
        <span>Choisis un brouillon CapCut existant disponible, ou crée un brouillon CapCut vide. Aucun outil ne fonctionne en dehors d’un projet rattaché.</span>
        {projects.some((project) => !project.archivedAt && !project.capcutDrafts.length) ? <small>Un ancien dossier sans liaison a été détecté : il doit être remplacé par un projet correctement lié.</small> : null}
      </div>
      <button type="button" onClick={() => openNewProjectManager()}>Créer ou lier un dossier <span aria-hidden="true">→</span></button>
    </section>;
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
      return <section className="studio-empty" role="alert"><strong>Projet Studio introuvable</strong><span>Le contexte de cet onglet pointe vers un dossier qui n’est plus disponible. Aucun autre projet ne sera ouvert automatiquement.</span><button type="button" onClick={() => navigate({ projectId: "", ideaId: "", capcutDraftId: "", capcutMediaId: "" })}>Retour à la bibliothèque</button></section>;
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
                  <span><strong>Vue d’ensemble</strong><small>Les outils locaux</small></span>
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
                <button type="button" className="studio-mobile-nav-item" onClick={() => openNewProjectManager()}>
                  <span className="studio-nav-icon studio-tone-violet" aria-hidden="true">←</span>
                  <span><strong>Gérer les projets</strong><small>Créer ou lier un projet CapCut</small></span>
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
      {desktopLifecycleNotice ? <div className="desktop-lifecycle-notice" role="status" aria-live="polite">{desktopLifecycleNotice}</div> : null}
      {desktopLifecycleBusy ? <div className="desktop-lifecycle-shield" role="status" aria-live="assertive"><span className="studio-inline-spinner" aria-hidden="true" />{desktopLifecycleNotice || "Synchronisation des documents…"}</div> : null}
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
              <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">⌂</span><span><strong>Vue d’ensemble</strong><small>Les outils locaux</small></span>
              {toolsDashboard ? <i aria-hidden="true">●</i> : null}
            </button>
            {TOOL_OPTIONS.map((item) => <button key={item.key} type="button" className={`studio-nav-item ${!toolsDashboard && route.tool === item.key ? "active" : ""}`} onClick={() => navigate({ environment: "tools", tool: item.key })} aria-current={!toolsDashboard && route.tool === item.key ? "page" : undefined}>
              <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span><span><strong>{item.label}</strong><small>{item.detail}</small></span>
              {!toolsDashboard && route.tool === item.key ? <i aria-hidden="true">●</i> : null}
            </button>)}
            <span className="studio-nav-label studio-tools-label">PARCOURS DU CONTENU</span>
            <button type="button" className="studio-nav-item studio-workspace-link" onClick={() => openNewProjectManager()}>
              <span className="studio-nav-icon studio-tone-violet" aria-hidden="true">＋</span><span><strong>Gérer les projets</strong><small>Créer ou lier un projet CapCut</small></span>
            </button>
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
              onClick={() => openNewProjectManager()}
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
        <LocalPersistenceStatus />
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
            <button type="button" onClick={() => setToolCatalogSyncRetry((attempt) => attempt + 1)}>
              Réessayer la synchronisation
            </button>
          </div>
        ) : null}
        <nav id="studio-context-nav" className={`studio-contextbar ${activeSurfaceClass}`} aria-label={`Actions de ${meta.label}`}>
        {route.environment === "tools" && !toolsDashboard ? renderToolContextNavigation() : route.environment === "inbox" ? <div className="studio-contextbar-surface studio-contextbar-inbox-fallback" data-context-source="fallback" data-surface="inbox"><span className="studio-contextbar-label"><small>CAPTURE LIBRE</small><strong>Boîte de brouillons</strong></span><span className="studio-contextbar-spacer" /><button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => navigate({ environment: "inbox", draftId: "" })}>+ Nouvelle carte</button><span className="studio-contextbar-note">Écris sans choisir l’angle</span></div> : toolsDashboard ? <div className="studio-contextbar-surface studio-contextbar-tools-dashboard" data-context-source="fallback" data-surface="tools-dashboard"><span className="studio-contextbar-label"><small>ESPACE OUTILS</small><strong>Vue d’ensemble</strong></span><span className="studio-contextbar-spacer" /><span className="studio-contextbar-note">Modules locaux · aucun abonnement</span></div> : null}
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
        initialTitle={projectManagerInitialTitle}
        capcutInventory={capcutInventory}
        onClose={closeProjectManager}
        onSelect={selectProject}
      />
    </main>
  );
}
