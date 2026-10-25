"use client";

import { useState } from "react";
import { toolContextRequirement } from "../domain/tool-catalog";
import { activeCapCutLinkRequirementError } from "../domain/content-production";
import type { ContentProductionProject } from "../domain/content-production";
import type { StudioRoute, StudioTool } from "../features/studio/studio-session";
import ToolsHealthPanel from "./tools-health-panel";
import ToolsOperationsPanel from "./tools-operations-panel";
import ToolsResultCenter from "./tools-result-center";
import ToolsReviewCenter from "./tools-review-center";
import ToolsBrowserStorageExport from "./tools-browser-storage-export";
import { LocalResetPanel } from "./studio-shell-modules";
import { TOOL_OPTIONS, HISTORICAL_TOOL_OPTIONS } from "./studio-shell-configuration";

type Props = {
  activeProjectId: string;
  activeProject: ContentProductionProject | undefined;
  projects: readonly ContentProductionProject[];
  projectsReady: boolean;
  onNavigate: (patch: Partial<StudioRoute>, replace?: boolean) => void;
  onCreateProject: () => void;
  onOpenProjectManager: () => void;
  projectSelectionControlled?: boolean;
};

export default function StudioToolsDashboard({ activeProjectId, activeProject, projects, projectsReady, onNavigate, onCreateProject, onOpenProjectManager, projectSelectionControlled = false }: Props) {
    const [maintenanceOpen, setMaintenanceOpen] = useState(false);
    const hasProject = Boolean(activeProjectId && activeProject);
    const hasCapCut = Boolean(hasProject && activeProject && !activeCapCutLinkRequirementError(activeProject));
    const groups: Array<{ label: string; detail: string; keys: StudioTool[] }> = [
      { label: "Analyser", detail: "Comprendre un rush, classer les médias et préparer les éléments utiles.", keys: ["captures", "speech", "media"] },
      { label: "Préparer l’audio", detail: "Nettoyer la narration, gérer les prises Audacity et préparer des sous-titres exploitables.", keys: ["voice", "audio"] },
      { label: "Construire", detail: "Préparer une structure sans remplacer CapCut.", keys: ["comparison", "motion", "dynamic-text", "quiz-video", "frame-animation"] },
      { label: "Différencier", detail: "Identifier les médias réutilisés et produire des variantes locales.", keys: ["visual-variation"] },
      { label: "Assembler", detail: "Créer vite une première version réutilisable.", keys: ["compilation", "vectorize"] },
      { label: "Dossiers et automatisation", detail: "Suivre les projets, copier les prompts et lancer des tâches locales déclarées.", keys: ["dossiers", "scripts"] },
      { label: "Contrôler CapCut", detail: "Auditer, sécuriser et documenter un brouillon.", keys: ["capcut", "reuse"] },
    ];
    return (
      <section className={`tools-dashboard ${hasProject ? "is-ready" : "is-setup"}`} aria-labelledby="tools-dashboard-title" data-dashboard-state={hasProject ? "ready" : "setup"}>
        <header className="tools-dashboard-header">
          <div>
            <span className="tools-dashboard-eyebrow">ESPACE OUTILS · LOCAL · 0 €</span>
            <h1 id="tools-dashboard-title">{hasProject ? "Préparer une vidéo, outil par outil." : "Ton poste de préparation vidéo."}</h1>
            <p>{hasProject ? "Chaque module s’ouvre dans le projet actif. Seules les actions qui utilisent CapCut demandent une liaison. Le centre de résultats conserve les preuves et les livrables." : "Sélectionne un projet pour retrouver ses outils et ses résultats. La liaison CapCut dépend de l’outil utilisé."}</p>
          </div>
          <div className={`tools-dashboard-context ${hasProject ? "" : "is-empty"}`} data-context-mode={hasProject ? "project" : "setup"}>
            <span>{hasProject ? "DOSSIER VIDÉO ACTIF" : "PREMIÈRE ÉTAPE"}</span>
            <strong>{hasProject ? activeProject?.title || "Dossier vidéo actif" : projectSelectionControlled ? "Aucun projet global sélectionné" : "Créer ou lier un dossier"}</strong>
            <small>{hasProject ? (hasCapCut ? "Projet actif · CapCut lié." : "Projet actif · sans liaison CapCut valide.") : projectSelectionControlled ? "Choisis le projet dans le sélecteur global du logiciel Track Content Desktop." : "La liaison CapCut est vérifiée uniquement pour les outils qui en ont besoin."}</small>
          </div>
        </header>
        <div className="tools-dashboard-panels tools-dashboard-operations-global">
          <ToolsOperationsPanel
            projectId={activeProjectId}
            projects={projects}
            projectsReady={projectsReady}
            onNavigate={onNavigate}
            onOpenProjectManager={onOpenProjectManager}
            projectSelectionControlled={projectSelectionControlled}
          />
        </div>
        {hasProject ? <>
          <div className="tools-dashboard-actions" aria-label="Actions rapides">
            <button type="button" className="tools-dashboard-primary-action" onClick={() => onNavigate({ environment: "tools", tool: hasCapCut ? "captures" : "media" })}><span aria-hidden="true">▣</span><span><strong>{hasCapCut ? "Analyser un nouveau rush" : "Ouvrir les médias du projet"}</strong><small>{hasCapCut ? "Captures visuelles et brief éditorial" : "Sources et classification"}</small></span><b aria-hidden="true">→</b></button>
            <button type="button" className="tools-dashboard-secondary-action" onClick={() => onNavigate({ environment: "tools", tool: "scripts" })}><span aria-hidden="true">⌘</span><span><strong>Orchestrer avec des scripts</strong><small>Tâches, workflows et templates agent</small></span><b aria-hidden="true">→</b></button>
          </div>
          <div className="tools-dashboard-panels">
            <ToolsReviewCenter projectId={activeProjectId} />
            <ToolsResultCenter projectId={activeProjectId} />
          </div>
        </> : <section className="tools-dashboard-setup" aria-labelledby="tools-dashboard-setup-title">
          <div className="tools-dashboard-setup-copy">
            <span className="tools-dashboard-setup-icon" aria-hidden="true">01</span>
            <span className="tools-dashboard-setup-kicker">À FAIRE POUR COMMENCER</span>
            <h2 id="tools-dashboard-setup-title">Choisis ton projet de création.</h2>
            <p>{projectSelectionControlled
              ? "Le projet actif vient du sélecteur global de Track Content Desktop. Les outils indiquent si un projet ou une liaison CapCut est nécessaire."
              : "Dans la version web, le gestionnaire guide la création ou la liaison avec une destination CapCut exacte. La création dépend du service CapCut local et de la vérification du registre."}</p>
            {!projectSelectionControlled ? <button type="button" className="tools-dashboard-setup-action" onClick={onCreateProject}>Créer ou lier un dossier <span aria-hidden="true">→</span></button> : null}
            {projectSelectionControlled
              ? <small>Choisis le projet dans le sélecteur global du logiciel Track Content Desktop.</small>
              : <small>Tu peux changer de projet depuis la barre supérieure; le gestionnaire vérifie le titre exact lors de la liaison CapCut.</small>}
          </div>
          <ol className="tools-dashboard-setup-steps">
            {projectSelectionControlled ? <>
              <li className="is-current"><span>01</span><div><strong>Sélectionner le projet global</strong><small>Le sélecteur Desktop définit le contexte des outils intégrés.</small></div></li>
              <li><span>02</span><div><strong>Choisir un outil adapté</strong><small>Les cartes distinguent outils autonomes, outils liés au projet et outils CapCut.</small></div></li>
              <li><span>03</span><div><strong>Lier CapCut si nécessaire</strong><small>Seules les opérations qui utilisent un brouillon CapCut demandent une liaison valide.</small></div></li>
            </> : <>
              <li className="is-current"><span>01</span><div><strong>Définir le projet</strong><small>Saisis le titre, l’objectif, les sources et les opérations prévues.</small></div></li>
              <li><span>02</span><div><strong>Choisir la destination CapCut</strong><small>Le gestionnaire vérifie un brouillon existant au titre exact ou crée un brouillon vide avec le service local.</small></div></li>
              <li><span>03</span><div><strong>Vérifier et confirmer</strong><small>Le registre et le titre de la destination sont contrôlés avant la création ou la liaison.</small></div></li>
            </>}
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
                  const requirement = toolContextRequirement(item.key);
                  const standalone = requirement === "none";
                  const usable = standalone || (requirement === "project" ? hasProject : hasCapCut);
                  return <article className={`tools-dashboard-card tools-dashboard-card-${index + 1} ${usable ? "" : "is-locked"}`} key={item.key}>
                    <div className="tools-dashboard-card-icon" aria-hidden="true">{item.key === "speech" ? "◌" : item.key === "captures" ? "▣" : item.key === "voice" ? "⌁" : item.key === "capcut" ? "◇" : item.key === "reuse" ? "↻" : item.key === "motion" || item.key === "motion-hyperframes" ? "✧" : item.key === "quiz-video" ? "?" : item.key === "frame-animation" ? "▤" : item.key === "visual-variation" ? "↔" : item.key === "compilation" ? "▥" : item.key === "hyperframes" ? "◆" : item.key === "vectorize" ? "⬡" : standalone ? "▤" : "⇄"}</div>
                    <span className="tools-dashboard-card-kicker">OUTIL {String(index + 1).padStart(2, "0")} · {requirement === "capcut" ? "CAPCUT" : standalone ? "INDEX LOCAL" : "PROJET"}</span>
                    <h3>{item.label}</h3>
                    <p>{item.detail}</p>
                    <div className="tools-dashboard-card-footer">
                      <span className={usable ? "is-ready" : "is-pending"}><i aria-hidden="true" />{standalone ? "Index local" : usable ? (requirement === "capcut" ? "CapCut lié" : "Projet actif") : requirement === "capcut" ? "Liaison CapCut requise" : "Projet requis"}</span>
                      <button type="button" aria-label={(usable ? "Ouvrir " : "Configurer ") + item.label} onClick={() => usable ? onNavigate({ environment: "tools", tool: item.key }) : projectSelectionControlled ? undefined : onCreateProject()} disabled={projectSelectionControlled && !usable && !standalone}>{usable ? "Ouvrir" : projectSelectionControlled ? (hasProject ? "Liaison CapCut requise" : "Projet global requis") : "Configurer"} {!projectSelectionControlled || usable || standalone ? <span aria-hidden="true">→</span> : null}</button>
                    </div>
                  </article>;
                })}
              </div>
            </section>
          ))}
        </div>
        <details className="tools-dashboard-history">
          <summary>Historique · reprendre une réalisation existante</summary>
          <p>Ces outils conservent les parcours des compositions existantes. Pour une nouvelle vidéo, utilise les outils de production ci-dessus.</p>
          <div className="tools-dashboard-grid">
            {HISTORICAL_TOOL_OPTIONS.map((item) => (
              <article className="tools-dashboard-card" key={item.key}>
                <h3>{item.label}</h3>
                <p>{item.detail}</p>
                <button type="button" onClick={() => {
                  if (hasProject) onNavigate({ environment: "tools", tool: item.key });
                  else if (!projectSelectionControlled) onCreateProject();
                }} disabled={projectSelectionControlled && !hasProject}>
                  {hasProject ? "Reprendre" : projectSelectionControlled ? "Projet global requis" : "Configurer"}
                </button>
              </article>
            ))}
          </div>
        </details>
        <details className="tools-dashboard-maintenance" onToggle={(event) => setMaintenanceOpen(event.currentTarget.open)}>
          <summary>Maintenance · diagnostic et stockage local</summary>
          <div className="tools-dashboard-panels">
            {maintenanceOpen ? <ToolsHealthPanel /> : null}
            <ToolsBrowserStorageExport />
            {hasProject ? <LocalResetPanel /> : null}
          </div>
        </details>
      </section>
    );
  }

