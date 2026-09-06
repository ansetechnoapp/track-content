"use client";

import { useSearchParams } from "next/navigation";
import dynamic from "next/dynamic";
import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import type { ContentProductionProject } from "../domain/content-production";
import {
  parseStudioSearch,
  readStudioSession,
  studioHref,
  type StudioEnvironment,
  type StudioRoute,
  type StudioTool,
  writeStudioSession,
} from "../features/studio/studio-session";
import { useProductionWorkspace } from "../features/production/workspace-store";
import ProductionSyncStatus from "./production-sync-status";
import StudioProjectManager from "./studio-project-manager";

function StudioModuleLoading() {
  return <div className="studio-module-loading" role="status">Ouverture de cet environnement…</div>;
}

const loadContentThoughtTreeV3 = () => import("./content-thought-tree-v3");
const loadIdeaDraftsInbox = () => import("./idea-drafts-inbox");
const loadContentProductionStudio = () => import("./content-production-studio");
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

type StudioTheme = "light" | "dark";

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
  { key: "comparison", label: "Assembler deux vidéos", detail: "Créer une séquence A/B paramétrable" },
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
  const workspace = useProductionWorkspace();
  const initialRoute = useMemo(() => parseStudioSearch(search.toString()), [search]);
  const [route, setRoute] = useState<StudioRoute>(initialRoute);
  const [mountedEnvironments, setMountedEnvironments] = useState<Set<StudioEnvironment>>(
    () => new Set([initialRoute.environment]),
  );
  const [visitedTools, setVisitedTools] = useState<Set<StudioTool>>(
    () => initialRoute.environment === "tools" ? new Set([initialRoute.tool]) : new Set(),
  );
  const [toolsOpen, setToolsOpen] = useState(initialRoute.environment === "tools");
  const [projectManagerOpen, setProjectManagerOpen] = useState(false);
  const [theme, setTheme] = useState<StudioTheme>(() => {
    if (typeof window === "undefined") return "light";
    try {
      const saved = window.localStorage.getItem("track-content:studio-theme:v1");
      return saved === "dark" || saved === "light" ? saved : "light";
    } catch {
      return "light";
    }
  });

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
  const localStatus = sidebarStatus(activeProject, workspace.phase);
  const completedStages = activeProject?.stages.filter((stage) => stage.done).length || 0;
  const totalStages = activeProject?.stages.length || 0;
  const assetCount = activeProject?.assets.length || 0;
  const activeSurface = route.environment === "tools" ? `tool:${route.tool}` : route.environment;
  const activeSurfaceClass = `studio-contextbar-active-${activeSurface.replace(":", "-")}`;

  useEffect(() => {
    try {
      window.localStorage.setItem("track-content:studio-theme:v1", theme);
    } catch {
      // The theme toggle remains usable without local persistence.
    }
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
        setRoute(saved);
        setMountedEnvironments(new Set([saved.environment]));
        if (saved.environment === "tools") setVisitedTools(new Set([saved.tool]));
        setToolsOpen(saved.environment === "tools");
        window.history.replaceState(null, "", studioHref(saved));
      }, 0);
      const onPopState = () => {
        const next = parseStudioSearch(window.location.search);
        setRoute(next);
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
    const onPopState = () => {
      const next = parseStudioSearch(window.location.search);
      setRoute(next);
      setMountedEnvironments((current) => new Set(current).add(next.environment));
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
    setMountedEnvironments((current) => new Set(current).add(next.environment));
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
        return <VideoCapture embedded />;
      case "voice":
        return <VoicePolishPanel embedded />;
      case "capcut":
        return <CapCutControlRoom embedded />;
      case "comparison":
        return <VideoComparisonBuilder embedded projectId={activeProjectId} onNavigate={navigate} />;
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
    if (environment === "motion") return <MotionStudio embedded projectId={activeProjectId} />;
    return <ContentAtlasV4 embedded projectId={activeProjectId} onNavigate={navigate} />;
  }

  const capcutToolActive = route.environment === "tools" && route.tool === "capcut";

  return (
    <main className={`studio-shell ${capcutToolActive ? "studio-shell-capcut" : ""}`} data-studio-theme={theme}>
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
            <ProductionSyncStatus compact inline />
            <button
              type="button"
              className="studio-theme-toggle"
              onClick={() => setTheme((current) => current === "light" ? "dark" : "light")}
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
        projects={workspace.projects}
        activeProjectId={activeProjectId}
        open={projectManagerOpen}
        onClose={() => setProjectManagerOpen(false)}
        onSelect={selectProject}
      />
    </main>
  );
}
