"use client";

import { useSearchParams } from "next/navigation";
import dynamic from "next/dynamic";
import { useEffect, useMemo, useState } from "react";
import type { ContentProductionProject } from "../domain/content-production";
import {
  parseStudioSearch,
  readStudioSession,
  studioHref,
  type StudioEnvironment,
  type StudioRoute,
  type StudioTool,
  type StudioView,
  writeStudioSession,
} from "../features/studio/studio-session";
import { useProductionWorkspace } from "../features/production/workspace-store";
import ProductionGuideContent from "./production-guide-content";
import ProductionSyncStatus from "./production-sync-status";
import StudioProjectManager from "./studio-project-manager";

function StudioModuleLoading() {
  return <div className="studio-module-loading" role="status">Ouverture de cet environnement…</div>;
}

const loadContentThoughtTreeV3 = () => import("./content-thought-tree-v3");
const loadContentProductionStudio = () => import("./content-production-studio");
const loadDolaOperationsDeck = () => import("./dola-operations-deck");
const loadMotionStudio = () => import("./motion-studio");
const loadContentAtlasV4 = () => import("../v4/content-atlas-v4");
const loadVideoCapture = () => import("./video-capture");
const loadVoicePolishPanel = () => import("./voice-polish-panel");
const loadCapCutControlRoom = () => import("./capcut-control-room");
const loadCapCutSpeechStudio = () => import("./capcut-speech-studio");
const loadCtoAuditReport = () => import("./cto-audit-report");
const loadVideoComparisonBuilder = () => import("./video-comparison-builder");

const ContentThoughtTreeV3 = dynamic(loadContentThoughtTreeV3, { ssr: false, loading: StudioModuleLoading });
const ContentProductionStudio = dynamic(loadContentProductionStudio, { ssr: false, loading: StudioModuleLoading });
const DolaOperationsDeck = dynamic(loadDolaOperationsDeck, { ssr: false, loading: StudioModuleLoading });
const MotionStudio = dynamic(loadMotionStudio, { ssr: false, loading: StudioModuleLoading });
const ContentAtlasV4 = dynamic(loadContentAtlasV4, { ssr: false, loading: StudioModuleLoading });
const VideoCapture = dynamic(loadVideoCapture, { ssr: false, loading: StudioModuleLoading });
const VoicePolishPanel = dynamic(loadVoicePolishPanel, { ssr: false, loading: StudioModuleLoading });
const CapCutControlRoom = dynamic(loadCapCutControlRoom, { ssr: false, loading: StudioModuleLoading });
const CapCutSpeechStudio = dynamic(loadCapCutSpeechStudio, { ssr: false, loading: StudioModuleLoading });
const CtoAuditReport = dynamic(loadCtoAuditReport, { ssr: false, loading: StudioModuleLoading });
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
  { key: "speech", label: "Paroles + humains", detail: "Nettoyer une transcription" },
  { key: "captures", label: "Brief vidéo IA", detail: "Capturer une vidéo source" },
  { key: "voice", label: "Nettoyage voix off", detail: "Préparer la narration" },
  { key: "capcut", label: "Control Room CapCut", detail: "Piloter le montage manuel" },
  { key: "guide", label: "Guide du parcours", detail: "Comprendre les règles" },
  { key: "analyse-cto", label: "Analyse CTO", detail: "Audit local du système" },
  { key: "comparison", label: "Comparateur 2 vidéos", detail: "Préparer A/B et planifier CapCut" },
];

const TOOL_LABELS = new Map(TOOL_OPTIONS.map((item) => [item.key, item.label]));

function projectSource(project: ContentProductionProject | undefined): string {
  if (!project) return "Projet local";
  if (project.origin?.title) return project.origin.title;
  return "Création originale · registre local";
}

function environmentMeta(environment: StudioEnvironment): EnvironmentMeta {
  return ENVIRONMENTS.find((item) => item.key === environment)?.meta || {
    label: "Outils",
    eyebrow: "OUTILS",
    title: "Les outils du studio.",
    description: "Modules complémentaires du même espace de travail.",
    color: "slate",
  };
}

export default function UnifiedStudioShell() {
  const search = useSearchParams();
  const workspace = useProductionWorkspace();
  const initialRoute = useMemo(() => parseStudioSearch(search.toString()), [search]);
  const [route, setRoute] = useState<StudioRoute>(initialRoute);
  const [visited, setVisited] = useState<Set<StudioEnvironment>>(
    () => new Set([initialRoute.environment]),
  );
  const [visitedTools, setVisitedTools] = useState<Set<StudioTool>>(
    () => initialRoute.environment === "tools" ? new Set([initialRoute.tool]) : new Set(),
  );
  const [toolsOpen, setToolsOpen] = useState(initialRoute.environment === "tools");
  const [projectManagerOpen, setProjectManagerOpen] = useState(false);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void Promise.all([
        loadContentThoughtTreeV3(),
        loadContentProductionStudio(),
        loadDolaOperationsDeck(),
        loadMotionStudio(),
        loadContentAtlasV4(),
        loadVideoCapture(),
        loadVoicePolishPanel(),
        loadCapCutControlRoom(),
        loadCapCutSpeechStudio(),
        loadCtoAuditReport(),
        loadVideoComparisonBuilder(),
      ]);
    }, 900);
    return () => window.clearTimeout(timer);
  }, []);

  const activeProject = useMemo(() => {
    const requested = workspace.projects.find((item) => item.projectId === route.projectId);
    return requested || workspace.projects.find((item) => !item.archivedAt) || workspace.projects[0];
  }, [route.projectId, workspace.projects]);
  const activeProjectId = activeProject?.projectId || route.projectId;
  const activeIdeaId = useMemo(() => {
    if (route.ideaId && workspace.trees.some((tree) => tree.ideaId === route.ideaId)) return route.ideaId;
    if (activeProject?.origin?.ideaId && workspace.trees.some((tree) => tree.ideaId === activeProject.origin?.ideaId)) return activeProject.origin.ideaId;
    return "";
  }, [activeProject, route.ideaId, workspace.trees]);
  const meta = environmentMeta(route.environment);
  const localOnlyEnvironment = route.environment === "motion" || route.environment === "atlas" || route.environment === "tools";
  const statusLabel = localOnlyEnvironment
    ? "Local · projet actif"
    : workspace.phase === "saving"
      ? "Sauvegarde en cours"
      : workspace.phase === "offline"
        ? "Hors ligne · brouillon local"
        : workspace.phase === "conflict"
          ? "Conflit à arbitrer"
          : workspace.hydrated
            ? "Enregistré dans D1"
            : "Ouverture du registre…";
  const statusClass = localOnlyEnvironment ? "studio-sync-local" : `studio-sync-${workspace.phase}`;

  useEffect(() => {
    const saved = readStudioSession();
    if (!window.location.search && saved) {
      const timer = window.setTimeout(() => {
        setRoute(saved);
        setVisited(new Set([saved.environment]));
        if (saved.environment === "tools") setVisitedTools(new Set([saved.tool]));
        setToolsOpen(saved.environment === "tools");
        window.history.replaceState(null, "", studioHref(saved));
      }, 0);
      const onPopState = () => {
        const next = parseStudioSearch(window.location.search);
        setRoute(next);
        setVisited((current) => new Set(current).add(next.environment));
        if (next.environment === "tools") setVisitedTools((current) => new Set(current).add(next.tool));
        setToolsOpen(next.environment === "tools");
      };
      window.addEventListener("popstate", onPopState);
      return () => {
        window.clearTimeout(timer);
        window.removeEventListener("popstate", onPopState);
      };
    }
    const onPopState = () => {
      const next = parseStudioSearch(window.location.search);
      setRoute(next);
      setVisited((current) => new Set(current).add(next.environment));
      if (next.environment === "tools") setVisitedTools((current) => new Set(current).add(next.tool));
      setToolsOpen(next.environment === "tools");
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  useEffect(() => {
    if (!workspace.hydrated) return;
    const nextProjectId = activeProject?.projectId || "";
    const nextIdeaId = activeIdeaId;
    if (route.projectId === nextProjectId && route.ideaId === nextIdeaId) return;
    const next = { ...route, projectId: nextProjectId, ideaId: nextIdeaId };
    const timer = window.setTimeout(() => {
      setRoute(next);
      window.history.replaceState(null, "", studioHref(next));
    }, 0);
    return () => window.clearTimeout(timer);
  }, [activeIdeaId, activeProject?.projectId, route, workspace.hydrated]);

  useEffect(() => {
    if (!workspace.hydrated) return;
    writeStudioSession({ ...route, projectId: activeProjectId, ideaId: activeIdeaId });
  }, [activeIdeaId, activeProjectId, route, workspace.hydrated]);

  function navigate(patch: Partial<StudioRoute>, replace = false) {
    const next = { ...route, ...patch };
    setToolsOpen(next.environment === "tools");
    setRoute(next);
    setVisited((current) => new Set(current).add(next.environment));
    if (next.environment === "tools") setVisitedTools((current) => new Set(current).add(next.tool));
    window.history[replace ? "replaceState" : "pushState"](null, "", studioHref(next));
  }

  function selectProject(projectId: string) {
    const project = workspace.projects.find((item) => item.projectId === projectId);
    setProjectManagerOpen(false);
    navigate({
      projectId,
      ideaId: project?.origin?.ideaId || "",
    });
  }

  function selectEnvironment(environment: StudioEnvironment) {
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

  function renderTool(tool: StudioTool) {
    switch (tool) {
      case "speech":
        return <CapCutSpeechStudio embedded />;
      case "captures":
        return <VideoCapture />;
      case "voice":
        return <VoicePolishPanel />;
      case "capcut":
        return <CapCutControlRoom />;
      case "analyse-cto":
        return <CtoAuditReport embedded onNavigate={navigate} />;
      case "comparison":
        return <VideoComparisonBuilder projectId={activeProjectId} onNavigate={navigate} />;
      case "guide":
      default:
        return <ProductionGuideContent />;
    }
  }

  function renderTools() {
    return <div className="studio-tool-environments">{[...visitedTools].map((tool) => <section key={tool} className={`studio-tool-environment ${route.tool === tool ? "is-active" : "is-hidden"}`} aria-hidden={route.tool !== tool}>{renderTool(tool)}</section>)}</div>;
  }

  function renderEnvironment(environment: StudioEnvironment) {
    if (environment === "tools") return renderTools();
    if (environment === "idea") {
      return <ContentThoughtTreeV3 key={`${activeProjectId}:${activeIdeaId}`} embedded projectId={activeProjectId} ideaId={activeIdeaId} onNavigate={navigate} />;
    }
    if (environment === "production") {
      return <ContentProductionStudio key={activeProjectId} embedded projectId={activeProjectId} onNavigate={navigate} />;
    }
    if (environment === "operations") {
      return <DolaOperationsDeck key={activeProjectId} embedded projectId={activeProjectId} view={route.view} onNavigate={navigate} />;
    }
    if (environment === "motion") return <MotionStudio embedded projectId={activeProjectId} />;
    return <ContentAtlasV4 embedded projectId={activeProjectId} onNavigate={navigate} />;
  }

  return (
    <main className="studio-shell">
      <aside className="studio-sidebar" aria-label="Environnements du studio">
        <div className="studio-brand">
          <span className="studio-brand-mark" aria-hidden="true">◉</span>
          <span><strong>TRACK / CAPCUT</strong><small>STUDIO LOCAL</small></span>
        </div>
        <button type="button" className="studio-project-card" onClick={() => setProjectManagerOpen(true)} aria-haspopup="dialog" aria-expanded={projectManagerOpen}>
          <span>PROJET VIDÉO ACTIF</span>
          <strong>{activeProject?.title || "Chargement du projet…"}</strong>
          <small>{activeProject ? `${activeProject.format || "9:16"} · ${projectSource(activeProject)}` : "Données communes D1"}</small>
          <span className="studio-project-card-action">Gérer les projets <b aria-hidden="true">↗</b></span>
        </button>
        <nav className="studio-environment-nav" aria-label="Parcours vidéo">
          <span className="studio-nav-label">PARCOURS DU CONTENU</span>
          {ENVIRONMENTS.map(({ key, meta: item }) => (
            <button key={key} type="button" className={`studio-nav-item ${route.environment === key ? "active" : ""}`} onClick={() => selectEnvironment(key)}>
              <span className={`studio-nav-icon studio-tone-${item.color}`} aria-hidden="true">{key === "idea" ? "✦" : key === "production" ? "⌘" : key === "operations" ? "▣" : key === "motion" ? "✧" : "◈"}</span>
              <span><strong>{item.label}</strong><small>{key === "idea" ? "Arbre de pensée" : key === "production" ? "Brief · étapes · assets" : key === "operations" ? "Essais · validations" : key === "motion" ? "Séquences · overlays" : "Canvas multimédia"}</small></span>
              {route.environment === key ? <i aria-hidden="true">●</i> : null}
            </button>
          ))}
          <span className="studio-nav-label studio-tools-label">OUTILS</span>
          <button type="button" className={`studio-nav-item studio-tools-trigger ${route.environment === "tools" ? "active" : ""}`} onClick={toggleTools} aria-expanded={toolsOpen}>
            <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span><span><strong>Outils</strong><small>Modules complémentaires</small></span><span aria-hidden="true">{toolsOpen ? "⌃" : "⌄"}</span>
          </button>
          {toolsOpen ? <div className="studio-tools-menu">{TOOL_OPTIONS.map((item) => <button key={item.key} type="button" className={route.environment === "tools" && route.tool === item.key ? "active" : ""} onClick={() => navigate({ environment: "tools", tool: item.key })}><strong>{item.label}</strong><small>{item.detail}</small></button>)}</div> : null}
        </nav>
        <div className="studio-sidebar-spacer" />
        <div className="studio-sidebar-status"><span className={workspace.phase === "offline" ? "offline" : ""} /><div><strong>Traitement local</strong><small>Aucun envoi externe</small></div></div>
        <small className="studio-sidebar-footnote">0 € · médias conservés sur cette machine</small>
      </aside>

      <section className="studio-main">
        <header className="studio-globalbar">
          <div className="studio-breadcrumb"><span>TRACK CONTENT</span><b>/</b><strong>{meta.label}</strong><small>{meta.description}</small></div>
          <div className="studio-global-actions">
            <button type="button" className="studio-project-launcher" onClick={() => setProjectManagerOpen(true)} aria-haspopup="dialog" aria-expanded={projectManagerOpen}>
              <span className="studio-project-launcher-copy">
                <span>PROJET ACTIF</span>
                <strong>{activeProject?.title || "Chargement du projet…"}</strong>
                <small>{activeProject ? `${activeProject.format || "Format à définir"} · ${activeProject.niche || "Niche à définir"}` : "Ouverture du registre…"}</small>
              </span>
              <span className="studio-project-launcher-chevron" aria-hidden="true">⌄</span>
            </button>
            <span className={`studio-sync-status ${statusClass}`}><i />{statusLabel}</span>
            <span className="studio-avatar">K</span>
          </div>
        </header>
        <ProductionSyncStatus compact onNavigate={navigate} />
        <nav className="studio-journey" aria-label="Étapes du studio">
          {ENVIRONMENTS.map(({ key, meta: item }, index) => <button key={key} type="button" className={route.environment === key ? "active" : visited.has(key) ? "visited" : ""} onClick={() => selectEnvironment(key)}><span>{String(index + 1).padStart(2, "0")}</span><strong>{item.label}</strong>{index < ENVIRONMENTS.length - 1 ? <i aria-hidden="true">→</i> : null}</button>)}
          <button type="button" className={route.environment === "tools" ? "active" : ""} onClick={() => selectEnvironment("tools")}><span>＋</span><strong>Outils</strong></button>
        </nav>
        <div className={`studio-environment-header studio-header-${meta.color}`}>
          <div><span>{meta.eyebrow}</span><h1>{meta.title}</h1><p>{meta.description}</p></div>
          <div className="studio-context-summary"><span>PROJET EN COURS</span><strong>{activeProject?.title || "Chargement…"}</strong><small>{activeProject?.stages.filter((stage) => stage.done).length || 0}/{activeProject?.stages.length || 0} étapes validées · {activeProject?.assets.length || 0} assets</small></div>
          {route.environment === "operations" ? <div className="studio-view-switch" aria-label="Vue des opérations">{(["cockpit", "matrix", "validation"] as StudioView[]).map((view) => <button key={view} type="button" className={route.view === view ? "active" : ""} onClick={() => navigate({ environment: "operations", view })}>{view === "cockpit" ? "Cockpit" : view === "matrix" ? "Matrice" : "Validation"}</button>)}</div> : null}
          {route.environment === "tools" ? <span className="studio-tool-label">{TOOL_LABELS.get(route.tool)}</span> : null}
        </div>
        <div className="studio-environments" aria-live="polite">
          {[...visited].map((environment) => <section key={environment} className={`studio-environment studio-environment-${environment} ${route.environment === environment ? "is-active" : "is-hidden"}`} aria-hidden={route.environment !== environment}>{renderEnvironment(environment)}</section>)}
        </div>
      </section>
      <StudioProjectManager
        projects={workspace.projects}
        activeProjectId={activeProjectId}
        open={projectManagerOpen}
        onClose={() => setProjectManagerOpen(false)}
        onSelect={selectProject}
      />
    </main>
  );
}
