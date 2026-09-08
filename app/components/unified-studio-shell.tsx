"use client";

import { useSearchParams } from "next/navigation";
import dynamic from "next/dynamic";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { archiveAfterCapCutDeletion, linkedCapCutDraftIds, makeBlankProductionProject, type CapCutDraftLink, type ContentProductionProject } from "../domain/content-production";
import {
  parseStudioSearch,
  readStudioSession,
  studioHref,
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
const loadCapCutSpeechStudio = () => import("./capcut-speech-studio");
const loadVideoComparisonBuilder = () => import("./video-comparison-builder");

const ContentThoughtTreeV3 = dynamic(loadContentThoughtTreeV3, { ssr: false, loading: StudioModuleLoading });
const IdeaDraftsInbox = dynamic(loadIdeaDraftsInbox, { ssr: false, loading: StudioModuleLoading });
const ContentProductionStudio = dynamic(loadContentProductionStudio, { ssr: false, loading: StudioModuleLoading });
const DolaOperationsDeck = dynamic(loadDolaOperationsDeck, { ssr: false, loading: StudioModuleLoading });
const MotionStudio = dynamic(loadMotionStudio, { ssr: false, loading: StudioModuleLoading });
const ContentAtlasV4 = dynamic(loadContentAtlasV4, { ssr: false, loading: StudioModuleLoading });
const VideoCapture = dynamic(loadVideoCapture, { ssr: false, loading: StudioModuleLoading });
const VoicePolishPanel = dynamic(loadVoicePolishPanel, { ssr: false, loading: StudioModuleLoading });
const CapCutControlRoom = dynamic(loadCapCutControlRoom, { ssr: false, loading: StudioModuleLoading });
const CapCutSpeechStudio = dynamic(loadCapCutSpeechStudio, { ssr: false, loading: StudioModuleLoading });
const VideoComparisonBuilder = dynamic(loadVideoComparisonBuilder, { ssr: false, loading: StudioModuleLoading });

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
    key: "motion",
    meta: {
      label: "Motion",
      eyebrow: "04 · ANIMER",
      title: "Donner du rythme aux plans.",
      description: "Séquences, titres et overlays locaux prêts à intégrer dans CapCut.",
      color: "pink",
    },
  },
  {
    key: "atlas",
    meta: {
      label: "Atlas",
      eyebrow: "05 · RELIER",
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
  { key: "comparison", label: "Assembler Vidéo A + Vidéo B", detail: "Préparer un montage à partir de deux vidéos" },
];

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

function projectInitials(title: string): string {
  const initials = title
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word[0])
    .join("")
    .toUpperCase();
  return initials || "P";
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

export default function UnifiedStudioShell() {
  const search = useSearchParams();
  const dispatch = useAppDispatch();
  const projects = useAppSelector(selectProjects);
  const trees = useAppSelector(selectThoughtTrees);
  const hydrated = useAppSelector(selectWorkspaceHydrated);
  const phase = useAppSelector(selectWorkspacePhase);
  const route = useAppSelector((state) => state.studio.route);
  const theme = useAppSelector((state) => state.studio.theme);
  const initialRoute = useMemo(() => parseStudioSearch(search.toString()), [search]);
  const sessionBootstrapReadyRef = useRef(Boolean(search.toString()));
  const [mountedEnvironments, setMountedEnvironments] = useState<Set<StudioEnvironment>>(
    () => new Set([initialRoute.environment]),
  );
  const [visitedTools, setVisitedTools] = useState<Set<StudioTool>>(
    () => initialRoute.environment === "tools" ? new Set([initialRoute.tool]) : new Set(),
  );
  const [toolsOpen, setToolsOpen] = useState(initialRoute.environment === "tools");
  const [mobileNavigationOpen, setMobileNavigationOpen] = useState(false);
  const [projectManagerOpen, setProjectManagerOpen] = useState(false);
  const [capcutDeletionNotice, setCapcutDeletionNotice] = useState("");
  const pendingStudioProjectsRef = useRef(new Map<string, ContentProductionProject>());
  const capcutDeletionInFlightRef = useRef(new Set<string>());
  const { data: capcutInventory } = useCapcutProjectsQuery(undefined, {
    skip: !hydrated,
    pollingInterval: hydrated ? 30000 : 0,
    refetchOnFocus: true,
  });

  const activeProject = useMemo(() => {
    const requested = projects.find((item) => item.projectId === route.projectId);
    if (route.projectId) return requested;
    return projects.find((item) => !item.archivedAt);
  }, [route.projectId, projects]);
  const requestedProjectMissing = hydrated && Boolean(route.projectId) && !activeProject;
  const activeProjectId = requestedProjectMissing ? "" : activeProject?.projectId || route.projectId;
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
  const activeSurface = route.environment === "tools" ? `tool:${route.tool}` : route.environment;
  const activeSurfaceClass = `studio-contextbar-active-${activeSurface.replace(":", "-")}`;

  useEffect(() => {
    if (!hydrated || !capcutInventory?.inventoryReady || !capcutInventory.projects.length && !projects.some((project) => linkedCapCutDraftIds(project).length)) return;
    const availableDraftIds = new Set(capcutInventory.projects.map((project) => project.draftId));
    const candidates = projects.filter((project) => {
      if (project.archivedAt) return false;
      const linkedIds = linkedCapCutDraftIds(project);
      return linkedIds.some((draftId) => !availableDraftIds.has(draftId));
    });
    if (!candidates.length) return;
    const candidateIds = new Set(candidates.map((project) => project.projectId));
    let cancelled = false;
    const reconcileDeletedCapCutProjects = async () => {
      const archivedTitles: string[] = [];
      for (const project of candidates) {
        if (cancelled || capcutDeletionInFlightRef.current.has(project.projectId)) continue;
        const missingDraftId = linkedCapCutDraftIds(project).find((draftId) => !availableDraftIds.has(draftId));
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
            window.history.replaceState(null, "", studioHref(nextRoute));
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
  }, [capcutInventory, dispatch, hydrated, projects, route]);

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
    if (search.get("tool") !== "analyse-cto") return;
    window.history.replaceState(null, "", studioHref({ ...initialRoute, tool: "speech" }));
  }, [initialRoute, search]);

  useEffect(() => {
    const saved = readStudioSession();
    if (!window.location.search && saved) {
      const timer = window.setTimeout(() => {
        sessionBootstrapReadyRef.current = true;
        dispatch(routeHydrated(saved));
        setMountedEnvironments(new Set([saved.environment]));
        if (saved.environment === "tools") setVisitedTools(new Set([saved.tool]));
        setToolsOpen(saved.environment === "tools");
        window.history.replaceState(null, "", studioHref(saved));
      }, 0);
      const onPopState = () => {
        const next = parseStudioSearch(window.location.search);
        dispatch(routeHydrated(next));
        setMountedEnvironments((current) => new Set(current).add(next.environment));
        if (next.environment === "tools") setVisitedTools((current) => new Set(current).add(next.tool));
        setToolsOpen(next.environment === "tools");
      };
      window.addEventListener("popstate", onPopState);
      return () => {
        window.clearTimeout(timer);
        window.removeEventListener("popstate", onPopState);
      };
    }
    sessionBootstrapReadyRef.current = true;
    const onPopState = () => {
      const next = parseStudioSearch(window.location.search);
      dispatch(routeHydrated(next));
      setMountedEnvironments((current) => new Set(current).add(next.environment));
      if (next.environment === "tools") setVisitedTools((current) => new Set(current).add(next.tool));
      setToolsOpen(next.environment === "tools");
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, [dispatch]);

  useEffect(() => {
    if (!hydrated || !sessionBootstrapReadyRef.current || requestedProjectMissing) return;
    const keepSpeechProjectExplicit = route.environment === "tools" && route.tool === "speech" && !route.projectId;
    const nextProjectId = keepSpeechProjectExplicit ? "" : activeProject?.projectId || "";
    const nextIdeaId = activeIdeaId;
    if (route.projectId === nextProjectId && route.ideaId === nextIdeaId) return;
    const next = { ...route, projectId: nextProjectId, ideaId: nextIdeaId };
    const timer = window.setTimeout(() => {
      dispatch(routeChanged(next));
      window.history.replaceState(null, "", studioHref(next));
    }, 0);
    return () => window.clearTimeout(timer);
  }, [activeIdeaId, activeProject?.projectId, dispatch, hydrated, requestedProjectMissing, route]);

  useEffect(() => {
    if (!hydrated || !sessionBootstrapReadyRef.current) return;
    const storedProjectId = route.environment === "tools" && route.tool === "speech" ? route.projectId : activeProjectId;
    writeStudioSession({ ...route, projectId: storedProjectId, ideaId: activeIdeaId });
  }, [activeIdeaId, activeProjectId, hydrated, route]);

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
    setMobileNavigationOpen(false);
    setToolsOpen(next.environment === "tools");
    dispatch(routeChanged(next));
    setMountedEnvironments((current) => new Set(current).add(next.environment));
    if (next.environment === "tools") setVisitedTools((current) => new Set(current).add(next.tool));
    window.history[replace ? "replaceState" : "pushState"](null, "", studioHref(next));
  }

  function selectProject(projectId: string) {
    const project = projects.find((item) => item.projectId === projectId);
    setProjectManagerOpen(false);
    const linkedCapcutDraftId = project?.capcutDrafts?.[0]?.draftId || "";
    navigate({
      projectId,
      ideaId: project?.origin?.ideaId || "",
      capcutDraftId: linkedCapcutDraftId,
      capcutMediaId: "",
    });
  }

  function selectEnvironment(environment: StudioEnvironment) {
    setMobileNavigationOpen(false);
    setToolsOpen(environment === "tools");
    navigate({ environment });
  }

  function toggleTools() {
    if (route.environment !== "tools") {
      selectEnvironment("tools");
      return;
    }
    setToolsOpen((current) => !current);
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
        return <VideoCapture key={`captures:${activeProjectId || "global"}`} embedded />;
      case "voice":
        return <VoicePolishPanel key={`voice:${activeProjectId || "global"}`} embedded />;
      case "capcut":
        return <CapCutControlRoom embedded />;
      case "comparison":
        return <VideoComparisonBuilder key={`comparison:${activeProjectId || "global"}`} embedded projectId={activeProjectId} onNavigate={navigate} />;
      default:
        return <CapCutSpeechStudio embedded />;
    }
  }

  function renderTools() {
    return <div className="studio-tool-environments">{[...visitedTools].map((tool) => <section key={tool} className={`studio-tool-environment ${route.tool === tool ? "is-active" : "is-hidden"}`} aria-hidden={route.tool !== tool}><StudioToolHeader>{renderTool(tool)}</StudioToolHeader></section>)}</div>;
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
        <button type="button" className="studio-contextbar-action" onClick={() => navigate({ environment: "operations" })}>Opérations</button>
        <button type="button" className="studio-contextbar-action" onClick={() => navigate({ environment: "production", projectId: activeProjectId })}>Production</button>
        <span className="studio-contextbar-note">{activeTool.detail}</span>
      </div>
    );
  }

  function renderEnvironment(environment: StudioEnvironment) {
    if (requestedProjectMissing) {
      return <section className="studio-empty" role="alert"><strong>Projet Studio introuvable</strong><span>Le contexte de cet onglet pointe vers un projet qui n’est plus disponible. Aucun autre projet ne sera ouvert automatiquement.</span><button type="button" onClick={() => navigate({ projectId: "", ideaId: "", capcutDraftId: "", capcutMediaId: "" })}>Retour à la bibliothèque</button></section>;
    }
    if (environment === "tools") return renderTools();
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
    if (environment === "motion") return <MotionStudio key={`motion:${activeProjectId || "global"}`} embedded projectId={activeProjectId} />;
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
              <span className="studio-mobile-nav-heading">PARCOURS DU CONTENU</span>
              {ENVIRONMENTS.map(({ key, meta: item }) => (
                <button
                  key={key}
                  type="button"
                  className={`studio-mobile-nav-item ${route.environment === key ? "active" : ""}`}
                  onClick={() => selectEnvironment(key)}
                  aria-current={route.environment === key ? "page" : undefined}
                >
                  <span className={`studio-nav-icon studio-tone-${item.color}`} aria-hidden="true">{key === "inbox" ? "✎" : key === "idea" ? "✦" : key === "production" ? "⌘" : key === "operations" ? "▣" : key === "motion" ? "✧" : "◈"}</span>
                  <span><strong>{item.label}</strong><small>{item.description}</small></span>
                  {route.environment === key ? <i aria-hidden="true">●</i> : null}
                </button>
              ))}
              <span className="studio-mobile-nav-heading studio-mobile-nav-tools-heading">OUTILS</span>
              {TOOL_OPTIONS.map((item) => (
                <button
                  key={item.key}
                  type="button"
                  className={`studio-mobile-nav-item ${route.environment === "tools" && route.tool === item.key ? "active" : ""}`}
                  onClick={() => navigate({ environment: "tools", tool: item.key })}
                  aria-current={route.environment === "tools" && route.tool === item.key ? "page" : undefined}
                >
                  <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span>
                  <span><strong>{item.label}</strong><small>{item.detail}</small></span>
                  {route.environment === "tools" && route.tool === item.key ? <i aria-hidden="true">●</i> : null}
                </button>
              ))}
            </nav>
          </div>
        ) : null}
      </>
    );
  }

  const capcutToolActive = route.environment === "tools" && route.tool === "capcut";

  return (
    <main className={`studio-shell ${capcutToolActive ? "studio-shell-capcut" : ""}`} data-studio-theme={theme}>
      {renderMobileNavigation()}
      <aside className="studio-sidebar" aria-label="Navigation du studio">
        <div className="studio-brand">
          <span className="studio-brand-mark" aria-hidden="true">◉</span>
          <span><strong>TRACK / CAPCUT</strong><small>STUDIO LOCAL</small></span>
        </div>
        <nav className="studio-environment-nav" aria-label="Parcours du studio">
          <span className="studio-nav-label">PARCOURS DU CONTENU</span>
          {ENVIRONMENTS.map(({ key, meta: item }) => (
            <button key={key} type="button" className={`studio-nav-item ${route.environment === key ? "active" : ""}`} onClick={() => selectEnvironment(key)} aria-current={route.environment === key ? "page" : undefined}>
              <span className={`studio-nav-icon studio-tone-${item.color}`} aria-hidden="true">{key === "inbox" ? "✎" : key === "idea" ? "✦" : key === "production" ? "⌘" : key === "operations" ? "▣" : key === "motion" ? "✧" : "◈"}</span>
              <span><strong>{item.label}</strong><small>{key === "inbox" ? "Capture libre · cartes" : key === "idea" ? "Arbre de pensée" : key === "production" ? "Brief · étapes · assets" : key === "operations" ? "Essais · validations" : key === "motion" ? "Séquences · overlays" : "Canvas multimédia"}</small></span>
              {route.environment === key ? <i aria-hidden="true">●</i> : null}
            </button>
          ))}
          <span className="studio-nav-label studio-tools-label">OUTILS</span>
          <button id="studio-tools-toggle" type="button" className={`studio-nav-item studio-tools-trigger ${toolsOpen ? "is-open" : ""} ${route.environment === "tools" ? "has-active-tool" : ""}`} onClick={toggleTools} aria-expanded={toolsOpen} aria-controls={toolsOpen ? "studio-tools-menu" : undefined}>
            <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span><span><strong>Outils</strong><small>Modules complémentaires</small></span><span aria-hidden="true">{toolsOpen ? "⌃" : "⌄"}</span>
          </button>
          {toolsOpen ? <div id="studio-tools-menu" className="studio-tools-menu" aria-label="Outils complémentaires">{TOOL_OPTIONS.map((item) => <button key={item.key} type="button" className={route.environment === "tools" && route.tool === item.key ? "active" : ""} onClick={() => navigate({ environment: "tools", tool: item.key })} aria-current={route.environment === "tools" && route.tool === item.key ? "page" : undefined}><strong>{item.label}</strong><small>{item.detail}</small></button>)}</div> : null}
        </nav>
        <div className="studio-sidebar-spacer" />
        <div className={`studio-sidebar-status studio-status-${localStatus.tone}`} role="status" aria-live="polite"><span aria-hidden="true" /><div><strong>{localStatus.title}</strong><small>{localStatus.detail}</small></div></div>
        <small className="studio-sidebar-footnote">0 € · médias conservés sur cette machine</small>
      </aside>

      <section className={`studio-main ${route.environment === "atlas" ? "studio-main-atlas" : ""}`}>
        <header className="studio-globalbar">
          <div className="studio-breadcrumb"><span>TRACK CONTENT</span><b>/</b><strong>{meta.label}</strong></div>
          <div className="studio-global-actions">
            <button type="button" className="studio-project-launcher" onClick={() => setProjectManagerOpen(true)} aria-haspopup="dialog" aria-expanded={projectManagerOpen} aria-label={activeProject ? `Projet actif : ${activeProject.title}. Ouvrir le gestionnaire de projets` : "Ouvrir le gestionnaire de projets"}>
              <span className="studio-project-launcher-mark" aria-hidden="true">{projectInitials(activeProject?.title || "Projet")}</span>
              <span className="studio-project-launcher-copy">
                <span className="studio-project-launcher-kicker"><i aria-hidden="true" />Projet actif</span>
                <strong title={activeProject?.title || "Chargement du projet…"}>{activeProject?.title || "Chargement du projet…"}</strong>
                <small>{activeProject ? `${activeProject.format || "Format à définir"} · ${activeProject.niche || "Niche à définir"}` : "Ouverture du registre…"}</small>
              </span>
              <span className="studio-project-launcher-chevron" aria-hidden="true">⌄</span>
            </button>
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
        {route.environment === "tools" ? renderToolContextNavigation() : route.environment === "inbox" ? <div className="studio-contextbar-surface studio-contextbar-inbox-fallback" data-context-source="fallback" data-surface="inbox"><span className="studio-contextbar-label"><small>CAPTURE LIBRE</small><strong>Boîte de brouillons</strong></span><span className="studio-contextbar-spacer" /><button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => navigate({ environment: "inbox", draftId: "" })}>+ Nouvelle carte</button><span className="studio-contextbar-note">Écris sans choisir l’angle</span></div> : null}
        </nav>
        {route.environment !== "tools" ? <StudioPageHeader meta={meta} completedStages={completedStages} totalStages={totalStages} assetCount={assetCount} inbox={route.environment === "inbox"} /> : null}
        <div className="studio-environments" aria-live="polite">
          {[...mountedEnvironments].map((environment) => <section key={environment} className={`studio-environment studio-environment-${environment} ${route.environment === environment ? "is-active" : "is-hidden"}`} aria-hidden={route.environment !== environment}>{renderEnvironment(environment)}</section>)}
        </div>
      </section>
      <StudioProjectManager
        projects={projects}
        activeProjectId={activeProjectId}
        open={projectManagerOpen}
        onClose={() => setProjectManagerOpen(false)}
        onSelect={selectProject}
      />
    </main>
  );
}
