"use client";

import type { ContentProductionProject } from "../domain/content-production";
import type { StudioRoute, StudioTool } from "../features/studio/studio-session";
import ToolsHealthPanel from "./tools-health-panel";
import ToolsOperationsPanel from "./tools-operations-panel";
import ToolsResultCenter from "./tools-result-center";
import ToolsReviewCenter from "./tools-review-center";
import ToolsBrowserStorageExport from "./tools-browser-storage-export";
import { LocalResetPanel } from "./studio-shell-modules";
import { TOOL_OPTIONS } from "./studio-shell-configuration";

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
    const hasProject = Boolean(activeProjectId && activeProject);
    const groups: Array<{ label: string; detail: string; keys: StudioTool[] }> = [
      { label: "Analyser", detail: "Comprendre un rush, classer les médias et préparer les éléments utiles.", keys: ["captures", "speech", "media"] },
      { label: "Préparer l’audio", detail: "Nettoyer la narration, gérer les prises Audacity et préparer des sous-titres exploitables.", keys: ["voice", "audio"] },
      { label: "Construire", detail: "Préparer une structure sans remplacer CapCut.", keys: ["comparison", "motion", "motion-hyperframes", "dynamic-text", "quiz-video", "frame-animation"] },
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
            <strong>{hasProject ? activeProject?.title || "Dossier vidéo actif" : projectSelectionControlled ? "Aucun projet global sélectionné" : "Créer ou lier un dossier"}</strong>
            <small>{hasProject ? "Projet CapCut lié · les résultats enregistrés restent dans ce dossier." : projectSelectionControlled ? "Choisis le projet dans le sélecteur global du logiciel Track Content Desktop." : "Le titre Studio et le titre CapCut doivent être identiques."}</small>
          </div>
        </header>
        <ToolsBrowserStorageExport />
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
            <button type="button" className="tools-dashboard-primary-action" onClick={() => onNavigate({ environment: "tools", tool: "captures" })}><span aria-hidden="true">▣</span><span><strong>Analyser un nouveau rush</strong><small>Captures visuelles et brief éditorial</small></span><b aria-hidden="true">→</b></button>
            <button type="button" className="tools-dashboard-secondary-action" onClick={() => onNavigate({ environment: "tools", tool: "scripts" })}><span aria-hidden="true">⌘</span><span><strong>Orchestrer avec des scripts</strong><small>Tâches, workflows et templates agent</small></span><b aria-hidden="true">→</b></button>
          </div>
          <div className="tools-dashboard-panels">
            <ToolsReviewCenter projectId={activeProjectId} />
            <ToolsHealthPanel />
            <ToolsResultCenter projectId={activeProjectId} />
            <LocalResetPanel />
          </div>
        </> : <section className="tools-dashboard-setup" aria-labelledby="tools-dashboard-setup-title">
          <div className="tools-dashboard-setup-copy">
            <span className="tools-dashboard-setup-icon" aria-hidden="true">01</span>
            <span className="tools-dashboard-setup-kicker">À FAIRE POUR COMMENCER</span>
            <h2 id="tools-dashboard-setup-title">Rattache ton espace à CapCut.</h2>
            <p>{projectSelectionControlled ? "Le projet actif est fourni par le sélecteur global de Track Content Desktop. Ce contexte reste identique dans les outils intégrés." : "Choisis un brouillon CapCut déjà présent sur cette machine ou crée un brouillon vertical vide. Rien n’est envoyé en ligne et aucun abonnement n’est requis."}</p>
            {projectSelectionControlled ? <small>Le sélecteur local est désactivé pendant l’intégration Desktop.</small> : <button type="button" className="tools-dashboard-setup-action" onClick={onCreateProject}>Créer ou lier un dossier <span aria-hidden="true">→</span></button>}
            {!projectSelectionControlled ? <small>Tu pourras changer de dossier à tout moment depuis la barre supérieure.</small> : null}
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
                    <div className="tools-dashboard-card-icon" aria-hidden="true">{item.key === "speech" ? "◌" : item.key === "captures" ? "▣" : item.key === "voice" ? "⌁" : item.key === "capcut" ? "◇" : item.key === "reuse" ? "↻" : item.key === "motion" || item.key === "motion-hyperframes" ? "✧" : item.key === "quiz-video" ? "?" : item.key === "frame-animation" ? "▤" : item.key === "visual-variation" ? "↔" : item.key === "compilation" ? "▥" : item.key === "hyperframes" ? "◆" : item.key === "vectorize" ? "⬡" : standalone ? "▤" : "⇄"}</div>
                    <span className="tools-dashboard-card-kicker">OUTIL {String(index + 1).padStart(2, "0")} · PROJET LIÉ</span>
                    <h3>{item.label}</h3>
                    <p>{item.detail}</p>
                    <div className="tools-dashboard-card-footer">
                      <span className={usable ? "is-ready" : "is-pending"}><i aria-hidden="true" />{standalone ? "Index local" : hasProject ? "Dossier CapCut lié" : "Après la liaison"}</span>
                      <button type="button" aria-label={(usable ? "Ouvrir " : "Configurer ") + item.label} onClick={() => usable ? onNavigate({ environment: "tools", tool: item.key }) : projectSelectionControlled ? undefined : onCreateProject()} disabled={projectSelectionControlled && !usable && !standalone}>{usable ? "Ouvrir" : projectSelectionControlled ? "Projet global requis" : "Configurer"} {!projectSelectionControlled || usable || standalone ? <span aria-hidden="true">→</span> : null}</button>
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

