import type { RefObject } from "react";
import type { StudioEnvironment, StudioRoute, StudioTool } from "../features/studio/studio-session";
import { environmentMeta, ENVIRONMENTS, TOOL_OPTIONS, CURRENT_TOOL_OPTIONS, HISTORICAL_TOOL_OPTIONS, isHistoricalTool, type SidebarStatus } from "./studio-shell-configuration";
import { toolsHref } from "../features/studio/studio-session";

type NavigationProps = {
  workspace: "content" | "tools";
  route: StudioRoute;
  toolsDashboard: boolean;
  projectActionsEnabled: boolean;
  onNavigate: (patch: Partial<StudioRoute>, replace?: boolean) => void;
  onOpenToolsDashboard: () => void;
  onOpenProjectManager: () => void;
  onSelectEnvironment: (environment: StudioEnvironment) => void;
};

function ToolNavigationItems({ route, toolsDashboard, onNavigate, mobile = false }: Pick<NavigationProps, "route" | "toolsDashboard" | "onNavigate"> & { mobile?: boolean }) {
  const itemClass = mobile ? "studio-mobile-nav-item" : "studio-nav-item";
  const renderItem = (item: typeof TOOL_OPTIONS[number]) => (
    <button key={item.key} type="button" className={`${itemClass} ${!toolsDashboard && route.tool === item.key ? "active" : ""}`} onClick={() => onNavigate({ environment: "tools", tool: item.key })} aria-current={!toolsDashboard && route.tool === item.key ? "page" : undefined}>
      <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">◌</span>
      <span><strong>{item.label}</strong><small>{item.detail}</small></span>
      {!toolsDashboard && route.tool === item.key ? <i aria-hidden="true">●</i> : null}
    </button>
  );
  return <>
    {CURRENT_TOOL_OPTIONS.map(renderItem)}
    <details className="studio-tools-history" open={!toolsDashboard && isHistoricalTool(route.tool)}>
      <summary>Historique · reprendre une réalisation</summary>
      {HISTORICAL_TOOL_OPTIONS.map(renderItem)}
    </details>
  </>;
}

type MobileNavigationProps = NavigationProps & {
  open: boolean;
  onToggle: () => void;
  menuToggleRef: RefObject<HTMLButtonElement | null>;
};

export function StudioMobileNavigation({
  workspace,
  route,
  toolsDashboard,
  projectActionsEnabled,
  onNavigate,
  onOpenToolsDashboard,
  onOpenProjectManager,
  onSelectEnvironment,
  open,
  onToggle,
  menuToggleRef,
}: MobileNavigationProps) {
  const currentLabel = route.environment === "tools" ? "Outils" : environmentMeta(route.environment).label;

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
          aria-expanded={open}
          aria-controls="studio-mobile-nav"
          onClick={onToggle}
        >
          <span>{currentLabel}</span><span aria-hidden="true">⌄</span>
        </button>
        <button
          type="button"
          className="studio-mobile-menu-toggle"
          ref={menuToggleRef}
          aria-label={open ? "Fermer le menu du studio" : "Ouvrir le menu du studio"}
          aria-expanded={open}
          aria-controls="studio-mobile-nav"
          onClick={onToggle}
        >
          <span aria-hidden="true">{open ? "×" : "☰"}</span>
        </button>
      </header>
      {open ? (
        <div id="studio-mobile-nav" className="studio-mobile-nav">
          <nav aria-label="Navigation mobile du studio">
            {workspace === "tools" ? <>
              <span className="studio-mobile-nav-heading">ESPACE OUTILS</span>
              <button type="button" className={`studio-mobile-nav-item ${toolsDashboard ? "active" : ""}`} onClick={onOpenToolsDashboard} aria-current={toolsDashboard ? "page" : undefined}>
                <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">⌂</span>
                <span><strong>Vue d’ensemble</strong><small>Les outils locaux</small></span>
                {toolsDashboard ? <i aria-hidden="true">●</i> : null}
              </button>
              <ToolNavigationItems route={route} toolsDashboard={toolsDashboard} onNavigate={onNavigate} mobile />
              {projectActionsEnabled ? <><span className="studio-mobile-nav-heading studio-mobile-nav-tools-heading">PARCOURS DU CONTENU</span>
              <button type="button" className="studio-mobile-nav-item" onClick={onOpenProjectManager}>
                <span className="studio-nav-icon studio-tone-violet" aria-hidden="true">←</span>
                <span><strong>Gérer les projets</strong><small>Créer ou lier un projet CapCut</small></span>
              </button></> : null}
            </> : <>
              <span className="studio-mobile-nav-heading">PARCOURS DU CONTENU</span>
              {ENVIRONMENTS.map(({ key, meta: item }) => (
                <button key={key} type="button" className={`studio-mobile-nav-item ${route.environment === key ? "active" : ""}`} onClick={() => onSelectEnvironment(key)} aria-current={route.environment === key ? "page" : undefined}>
                  <span className={`studio-nav-icon studio-tone-${item.color}`} aria-hidden="true">{key === "inbox" ? "✎" : key === "idea" ? "✦" : key === "production" ? "⌘" : key === "operations" ? "▣" : "◈"}</span>
                  <span><strong>{item.label}</strong><small>{item.description}</small></span>
                  {route.environment === key ? <i aria-hidden="true">●</i> : null}
                </button>
              ))}
              <span className="studio-mobile-nav-heading studio-mobile-nav-tools-heading">ESPACE OUTILS</span>
              <button type="button" className="studio-mobile-nav-item" onClick={onOpenToolsDashboard}>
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

type SidebarNavigationProps = NavigationProps & {
  status: SidebarStatus;
};

export function StudioSidebarNavigation({
  workspace,
  route,
  toolsDashboard,
  projectActionsEnabled,
  status,
  onNavigate,
  onOpenToolsDashboard,
  onOpenProjectManager,
  onSelectEnvironment,
}: SidebarNavigationProps) {
  return (
    <aside className="studio-sidebar" aria-label={workspace === "tools" ? "Navigation de l’espace outils" : "Navigation du studio"}>
      <div className="studio-brand">
        <span className="studio-brand-mark" aria-hidden="true">◉</span>
        <span><strong>TRACK / CAPCUT</strong><small>STUDIO LOCAL</small></span>
      </div>
      <nav className="studio-environment-nav" aria-label={workspace === "tools" ? "Navigation de l’espace outils" : "Parcours du studio"}>
        {workspace === "tools" ? <>
          <span className="studio-nav-label">ESPACE OUTILS</span>
          <button type="button" className={`studio-nav-item ${toolsDashboard ? "active" : ""}`} onClick={onOpenToolsDashboard} aria-current={toolsDashboard ? "page" : undefined}>
            <span className="studio-nav-icon studio-tone-slate" aria-hidden="true">⌂</span><span><strong>Vue d’ensemble</strong><small>Les outils locaux</small></span>
            {toolsDashboard ? <i aria-hidden="true">●</i> : null}
          </button>
          <ToolNavigationItems route={route} toolsDashboard={toolsDashboard} onNavigate={onNavigate} />
          {projectActionsEnabled ? <><span className="studio-nav-label studio-tools-label">PARCOURS DU CONTENU</span>
          <button type="button" className="studio-nav-item studio-workspace-link" onClick={onOpenProjectManager}>
            <span className="studio-nav-icon studio-tone-violet" aria-hidden="true">＋</span><span><strong>Gérer les projets</strong><small>Créer ou lier un projet CapCut</small></span>
          </button></> : null}
        </> : <>
          <span className="studio-nav-label">PARCOURS DU CONTENU</span>
          {ENVIRONMENTS.map(({ key, meta: item }) => (
            <button key={key} type="button" className={`studio-nav-item ${route.environment === key ? "active" : ""}`} onClick={() => onSelectEnvironment(key)} aria-current={route.environment === key ? "page" : undefined}>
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
      <div className={`studio-sidebar-status studio-status-${status.tone}`} role="status" aria-live="polite"><span aria-hidden="true" /><div><strong>{status.title}</strong><small>{status.detail}</small></div></div>
      <small className="studio-sidebar-footnote">0 € · médias conservés sur cette machine</small>
    </aside>
  );
}

type ToolContextNavigationProps = {
  route: StudioRoute;
  activeSurface: string;
  onNavigate: (patch: Partial<StudioRoute>, replace?: boolean) => void;
  onOpenToolsDashboard: () => void;
};

export function StudioToolContextNavigation({
  route,
  activeSurface,
  onNavigate,
  onOpenToolsDashboard,
}: ToolContextNavigationProps) {
  const activeTool = TOOL_OPTIONS.find((item) => item.key === route.tool) || TOOL_OPTIONS[0];
  return (
    <div className="studio-contextbar-surface studio-contextbar-tool-surface" data-context-source="fallback" data-surface={activeSurface}>
      <span className="studio-contextbar-label"><small>OUTIL ACTIF</small><strong>{activeTool.label}</strong></span>
      <select
        className="studio-contextbar-select"
        aria-label="Changer d’outil"
        value={route.tool}
        onChange={(event) => onNavigate({ environment: "tools", tool: event.target.value as StudioTool })}
      >
        <optgroup label="Outils de production">
          {CURRENT_TOOL_OPTIONS.map((item) => <option key={item.key} value={item.key}>{item.label}</option>)}
        </optgroup>
        <optgroup label="Historique · reprendre une réalisation">
          {HISTORICAL_TOOL_OPTIONS.map((item) => <option key={item.key} value={item.key}>{item.label}</option>)}
        </optgroup>
      </select>
      <button type="button" className="studio-contextbar-action" onClick={onOpenToolsDashboard}>Vue d’ensemble</button>
      <span className="studio-contextbar-note">{activeTool.detail}</span>
    </div>
  );
}
