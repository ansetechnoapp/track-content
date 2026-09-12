"use client";

import { useEffect, useId, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import type { ContentProductionProject } from "../domain/content-production";
import type { CapCutInventory } from "../store/api";

type StudioProjectSelectorProps = {
  projects: ContentProductionProject[];
  activeProjectId: string;
  capcutInventory?: CapCutInventory;
  onSelect: (projectId: string) => void;
  onManage: () => void;
};

function projectInitials(title: string): string {
  const initials = title
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word[0])
    .join("")
    .toLocaleUpperCase("fr-FR");
  return initials || "P";
}

function projectProgress(project: ContentProductionProject) {
  const total = project.stages.length;
  const completed = project.stages.filter((stage) => stage.done).length;
  return {
    completed,
    total,
    percent: total ? Math.round((completed / total) * 100) : 0,
  };
}

function projectSort(a: ContentProductionProject, b: ContentProductionProject): number {
  const updatedDifference = new Date(b.updatedAt).getTime() - new Date(a.updatedAt).getTime();
  if (Number.isFinite(updatedDifference) && updatedDifference !== 0) return updatedDifference;
  const titleDifference = a.title.localeCompare(b.title, "fr-FR", { sensitivity: "base" });
  return titleDifference || a.projectId.localeCompare(b.projectId);
}

export default function StudioProjectSelector({
  projects,
  activeProjectId,
  capcutInventory,
  onSelect,
  onManage,
}: StudioProjectSelectorProps) {
  const selectorId = useId();
  const listboxId = `${selectorId}-listbox`;
  const capcutStatusId = `${selectorId}-capcut-status`;
  const rootRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const [open, setOpen] = useState(false);
  const [highlightedProjectId, setHighlightedProjectId] = useState("");

  const activeProject = projects.find((project) => project.projectId === activeProjectId);
  const selectableProjects = useMemo(
    () => projects.filter((project) => !project.archivedAt).slice().sort(projectSort),
    [projects],
  );
  const currentProjectIsSelectable = Boolean(activeProject && !activeProject.archivedAt);
  const fallbackHighlightedProjectId = currentProjectIsSelectable
    ? activeProjectId
    : selectableProjects[0]?.projectId || "";
  const resolvedHighlightedProjectId = selectableProjects.some(
    (project) => project.projectId === highlightedProjectId,
  )
    ? highlightedProjectId
    : fallbackHighlightedProjectId;
  const linkedCapCut = activeProject?.capcutDrafts[0] || null;
  const observedCapCut = linkedCapCut && capcutInventory?.inventoryReady
    ? capcutInventory.projects.find((project) => project.draftId === linkedCapCut.draftId) || null
    : null;
  const storedCapCutName = linkedCapCut?.label.trim() || activeProject?.title || "";
  const linkedCapCutName = observedCapCut?.name.trim() || storedCapCutName;
  const capcutNameMismatch = Boolean(observedCapCut?.name.trim() && activeProject && observedCapCut.name.trim() !== activeProject.title);
  const capcutNameSource = observedCapCut
    ? "Nom lu dans l’inventaire local CapCut"
    : "Nom enregistré dans la liaison du dossier vidéo";
  const capcutStatus = linkedCapCut
    ? {
        tone: capcutNameMismatch ? "warning" as const : "linked" as const,
        compact: capcutNameMismatch ? "NOM À VÉRIFIER" : "CAPCUT LIÉ",
        detail: capcutNameMismatch ? `Nom CapCut à vérifier · ${linkedCapCutName}` : `CapCut lié · ${linkedCapCutName}`,
        accessible: capcutNameMismatch
          ? `une liaison existe, mais le nom réel lu dans CapCut est ${linkedCapCutName} et doit être vérifié`
          : `lié au projet CapCut ${linkedCapCutName}`,
        source: capcutNameSource,
      }
    : activeProject
      ? {
          tone: "unlinked" as const,
          compact: "SANS CAPCUT",
          detail: "Aucun projet CapCut lié",
          accessible: "aucun projet CapCut lié",
          source: "Aucune liaison CapCut enregistrée",
        }
      : {
          tone: "empty" as const,
          compact: "SANS PROJET CAPCUT",
          detail: "Aucun dossier vidéo actif",
          accessible: "aucun dossier vidéo actif",
          source: "Aucun dossier vidéo actif",
        };

  const optionId = (projectId: string) => `${listboxId}-option-${encodeURIComponent(projectId)}`;

  useEffect(() => {
    if (!open) return;
    function closeOnPointerDown(event: PointerEvent) {
      if (!(event.target instanceof Node) || !rootRef.current?.contains(event.target)) setOpen(false);
    }
    function closeOnEscape(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      setOpen(false);
      triggerRef.current?.focus();
    }
    document.addEventListener("pointerdown", closeOnPointerDown);
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("pointerdown", closeOnPointerDown);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [open]);

  function openSelector() {
    setHighlightedProjectId(fallbackHighlightedProjectId);
    setOpen(true);
  }

  function moveHighlight(direction: 1 | -1) {
    if (!selectableProjects.length) return;
    const currentIndex = selectableProjects.findIndex((project) => project.projectId === resolvedHighlightedProjectId);
    const startIndex = currentIndex < 0 ? (direction === 1 ? -1 : 0) : currentIndex;
    const nextIndex = (startIndex + direction + selectableProjects.length) % selectableProjects.length;
    setHighlightedProjectId(selectableProjects[nextIndex].projectId);
  }

  function chooseProject(projectId: string) {
    setOpen(false);
    triggerRef.current?.focus();
    onSelect(projectId);
  }

  function handleTriggerKeyDown(event: ReactKeyboardEvent<HTMLButtonElement>) {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (!open) {
        openSelector();
      } else if (resolvedHighlightedProjectId) {
        chooseProject(resolvedHighlightedProjectId);
      }
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (!open) openSelector();
      else moveHighlight(1);
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) openSelector();
      else moveHighlight(-1);
      return;
    }
    if (event.key === "Home" && open && selectableProjects.length) {
      event.preventDefault();
      setHighlightedProjectId(selectableProjects[0].projectId);
      return;
    }
    if (event.key === "End" && open && selectableProjects.length) {
      event.preventDefault();
      setHighlightedProjectId(selectableProjects[selectableProjects.length - 1].projectId);
    }
  }

  const triggerTitle = activeProject?.title || "Aucun dossier actif";
  const triggerMeta = activeProject
    ? `${activeProject.format || "Format à définir"} · ${activeProject.niche || "Niche à définir"}`
    : "Crée un dossier pour commencer";

  return (
    <>
      <div ref={rootRef} className={`studio-project-selector ${open ? "is-open" : ""}`}>
        <button
          ref={triggerRef}
          type="button"
          className="studio-project-selector-trigger"
          role="combobox"
          aria-haspopup="listbox"
          aria-expanded={open}
          aria-controls={listboxId}
          aria-describedby={capcutStatusId}
          aria-label={activeProject ? `Dossier actif : ${activeProject.title}. ${capcutStatus.accessible}. Changer de dossier` : `Choisir un dossier vidéo. ${capcutStatus.accessible}`}
          aria-activedescendant={open && resolvedHighlightedProjectId ? optionId(resolvedHighlightedProjectId) : undefined}
          onClick={() => (open ? setOpen(false) : openSelector())}
          onKeyDown={handleTriggerKeyDown}
        >
          <span className="studio-project-selector-mark" aria-hidden="true">{projectInitials(triggerTitle)}</span>
          <span className="studio-project-selector-copy">
            <span className="studio-project-selector-kicker">
              <i aria-hidden="true" />
              <span>{activeProject?.archivedAt ? "Dossier archivé" : "Dossier actif"}</span>
              <b className={`studio-project-selector-link-chip is-${capcutStatus.tone}`}>{capcutStatus.compact}</b>
            </span>
            <strong title={triggerTitle}>{triggerTitle}</strong>
            <small>{triggerMeta}</small>
          </span>
          <span className="studio-project-selector-chevron" aria-hidden="true">⌄</span>
        </button>

        {open ? (
          <div className="studio-project-selector-menu">
            <div className="studio-project-selector-menu-heading">
              <div>
                <span>ESPACE DE TRAVAIL</span>
                <strong>Changer de dossier</strong>
              </div>
              <small>{selectableProjects.length} actif{selectableProjects.length > 1 ? "s" : ""}</small>
            </div>
            <div id={listboxId} className="studio-project-selector-options" role="listbox" aria-label="Dossiers vidéo disponibles">
              {selectableProjects.length ? selectableProjects.map((project) => {
                const progress = projectProgress(project);
                const selected = project.projectId === activeProjectId;
                const highlighted = project.projectId === resolvedHighlightedProjectId;
                return (
                  <div
                    id={optionId(project.projectId)}
                    className={`studio-project-selector-option ${selected ? "is-selected" : ""} ${highlighted ? "is-highlighted" : ""}`}
                    key={project.projectId}
                    role="option"
                    aria-selected={selected}
                    tabIndex={-1}
                    onMouseEnter={() => setHighlightedProjectId(project.projectId)}
                    onKeyDown={(event) => {
                      if (event.key !== "Enter" && event.key !== " ") return;
                      event.preventDefault();
                      chooseProject(project.projectId);
                    }}
                    onClick={() => chooseProject(project.projectId)}
                  >
                    <span className="studio-project-selector-option-mark" aria-hidden="true">{projectInitials(project.title)}</span>
                    <span className="studio-project-selector-option-copy">
                      <strong title={project.title}>{project.title}</strong>
                      <small>{project.format || "Format à définir"} · {project.niche || "Niche à définir"}</small>
                      <span className="studio-project-selector-option-progress">
                        <span aria-hidden="true"><i style={{ width: `${progress.percent}%` }} /></span>
                        <em>{progress.percent}% · {progress.completed}/{progress.total}</em>
                      </span>
                    </span>
                    <span className="studio-project-selector-option-state">{selected ? "Actif" : "Ouvrir"}</span>
                  </div>
                );
              }) : (
                <p className="studio-project-selector-empty">Aucun projet actif pour le moment.</p>
              )}
              {activeProject?.archivedAt ? (
                <div className="studio-project-selector-archived" role="note">
                  <span className="studio-project-selector-option-mark" aria-hidden="true">{projectInitials(activeProject.title)}</span>
                  <span><strong>{activeProject.title}</strong><small>Dossier actuel archivé · gère-le pour le restaurer</small></span>
                </div>
              ) : null}
            </div>
            <div className="studio-project-selector-menu-footer">
              <span>Création et archivage restent dans le gestionnaire.</span>
              <button type="button" onClick={() => { setOpen(false); onManage(); }}>Gérer les dossiers <span aria-hidden="true">↗</span></button>
            </div>
          </div>
        ) : null}
      </div>
      <span
        id={capcutStatusId}
        className={`studio-project-capcut-status is-${capcutStatus.tone}`}
        role="status"
        aria-live="polite"
        title={`${capcutStatus.detail} · ${capcutStatus.source}`}
        data-capcut-name-source={observedCapCut ? "inventory" : "studio-link"}
      >
        <i aria-hidden="true" />
        <span>{capcutStatus.detail}</span>
      </span>
    </>
  );
}
