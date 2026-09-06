"use client";

import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  makeBlankProductionProject,
  type ContentProductionProject,
} from "../domain/content-production";
import { productionWorkspace } from "../features/production/workspace-store";

type ProjectManagerProps = {
  projects: ContentProductionProject[];
  activeProjectId: string;
  open: boolean;
  onClose: () => void;
  onSelect: (projectId: string) => void;
};

type ProjectFilter = "active" | "archived";
type ProjectViewMode = "grid" | "list";

function formatProjectDate(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "date inconnue";
  return new Intl.DateTimeFormat("fr-FR", {
    day: "numeric",
    month: "short",
    year: "numeric",
  }).format(date);
}

function projectProgress(project: ContentProductionProject) {
  const total = project.stages.length;
  const completed = project.stages.filter((stage) => stage.done).length;
  return { completed, total, percent: total ? Math.round((completed / total) * 100) : 0 };
}

export default function StudioProjectManager({
  projects,
  activeProjectId,
  open,
  onClose,
  onSelect,
}: ProjectManagerProps) {
  const [filter, setFilter] = useState<ProjectFilter>("active");
  const [viewMode, setViewMode] = useState<ProjectViewMode>("grid");
  const [query, setQuery] = useState("");
  const [isCreating, setIsCreating] = useState(false);
  const [newProjectTitle, setNewProjectTitle] = useState("");
  const [notice, setNotice] = useState("");
  const [busyProjectId, setBusyProjectId] = useState("");
  const newProjectTitleRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!isCreating) return;
    const timer = window.setTimeout(() => newProjectTitleRef.current?.focus(), 0);
    return () => window.clearTimeout(timer);
  }, [isCreating]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    const documentRoot = document.documentElement;
    const previousRootOverflow = documentRoot.style.overflow;
    const previousBodyOverflow = document.body.style.overflow;
    documentRoot.style.overflow = "hidden";
    document.body.style.overflow = "hidden";
    window.addEventListener("keydown", onKeyDown);
    return () => {
      documentRoot.style.overflow = previousRootOverflow;
      document.body.style.overflow = previousBodyOverflow;
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [onClose, open]);

  const activeCount = projects.filter((project) => !project.archivedAt).length;
  const archivedCount = projects.length - activeCount;
  const visibleProjects = useMemo(() => {
    const normalizedQuery = query.trim().toLocaleLowerCase();
    return projects
      .filter((project) => (filter === "archived" ? Boolean(project.archivedAt) : !project.archivedAt))
      .filter((project) => {
        if (!normalizedQuery) return true;
        return `${project.title} ${project.niche} ${project.contentType} ${project.format}`
          .toLocaleLowerCase()
          .includes(normalizedQuery);
      })
      .sort((a, b) => new Date(b.updatedAt).getTime() - new Date(a.updatedAt).getTime());
  }, [filter, projects, query]);

  function startCreating() {
    setNotice("");
    setNewProjectTitle("");
    setIsCreating(true);
  }

  function createProject(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const title = newProjectTitle.trim();
    if (!title) return;
    const projectId = `projet-${crypto.randomUUID()}`;
    const project = makeBlankProductionProject(projectId, title);
    productionWorkspace.setProjects((current) => [project, ...current]);
    setFilter("active");
    setQuery("");
    setIsCreating(false);
    setNewProjectTitle("");
    setNotice("Projet créé. Il est prêt à être complété.");
    onSelect(project.projectId);
  }

  async function toggleArchive(project: ContentProductionProject) {
    const isArchiving = !project.archivedAt;
    const next = {
      ...project,
      archivedAt: isArchiving ? new Date().toISOString() : null,
      updatedAt: new Date().toISOString(),
    };
    setBusyProjectId(project.projectId);
    setNotice("");
    productionWorkspace.setProjects((current) =>
      current.map((item) => (item.projectId === project.projectId ? next : item)),
    );
    if (isArchiving && project.projectId === activeProjectId) {
      const replacement = projects.find(
        (item) => item.projectId !== project.projectId && !item.archivedAt,
      );
      if (replacement) onSelect(replacement.projectId);
    }
    try {
      await productionWorkspace.flushDocument("project", project.projectId);
      setNotice(isArchiving ? "Projet archivé dans les archives." : "Projet restauré dans les projets actifs.");
    } catch {
      setNotice("Le changement reste conservé localement et sera resynchronisé dès que possible.");
    } finally {
      setBusyProjectId("");
    }
  }

  if (!open) return null;

  return (
    <div
      className="studio-project-manager-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.currentTarget === event.target) onClose();
      }}
    >
      <section
        className="studio-project-manager"
        role="dialog"
        aria-modal="true"
        aria-labelledby="studio-project-manager-title"
      >
        <header className="studio-project-manager-header">
          <div>
            <span className="studio-project-manager-kicker">ESPACE DE TRAVAIL</span>
            <h2 id="studio-project-manager-title">Gérer tes projets vidéo</h2>
            <p>Retrouve un dossier, reprends une étape ou démarre un nouveau projet.</p>
          </div>
          <button type="button" className="studio-project-manager-close" onClick={onClose} aria-label="Fermer le gestionnaire de projets">
            ×
          </button>
        </header>

        <div className="studio-project-manager-body">
          <div className="studio-project-manager-toolbar">
            <label className="studio-project-search">
              <span>Rechercher un projet</span>
              <input
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Titre, niche ou format…"
              />
            </label>
            <button type="button" className="studio-project-create-button" onClick={startCreating}>
              <span aria-hidden="true">＋</span>
              Nouveau projet
            </button>
          </div>

          {isCreating ? (
            <form className="studio-project-create-form" onSubmit={createProject}>
              <label>
                <span>Nom du projet</span>
                <input
                  ref={newProjectTitleRef}
                  value={newProjectTitle}
                  onChange={(event) => setNewProjectTitle(event.target.value)}
                  placeholder="Ex. Assembler deux séquences"
                  required
                />
              </label>
              <div>
                <button type="button" className="studio-project-secondary-button" onClick={() => setIsCreating(false)}>
                  Annuler
                </button>
                <button type="submit" className="studio-project-primary-button">
                  Créer le projet
                </button>
              </div>
            </form>
          ) : null}

          <div className="studio-project-manager-section-toolbar">
            <div className="studio-project-manager-tabs" role="tablist" aria-label="Filtrer les projets">
              <button
                type="button"
                role="tab"
                aria-selected={filter === "active"}
                className={filter === "active" ? "active" : ""}
                onClick={() => setFilter("active")}
              >
                Projets actifs <span>{activeCount}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={filter === "archived"}
                className={filter === "archived" ? "active" : ""}
                onClick={() => setFilter("archived")}
              >
                Archives <span>{archivedCount}</span>
              </button>
            </div>
            <div className="studio-project-manager-view-toggle" role="group" aria-label="Affichage des projets">
              <button
                type="button"
                aria-pressed={viewMode === "grid"}
                className={viewMode === "grid" ? "active" : ""}
                onClick={() => setViewMode("grid")}
              >
                <span aria-hidden="true">▦</span>
                Grille
              </button>
              <button
                type="button"
                aria-pressed={viewMode === "list"}
                className={viewMode === "list" ? "active" : ""}
                onClick={() => setViewMode("list")}
              >
                <span aria-hidden="true">☷</span>
                Liste
              </button>
            </div>
          </div>

          {notice ? <p className="studio-project-manager-notice" role="status">{notice}</p> : null}

          <div className={`studio-project-manager-list is-${viewMode}`} aria-live="polite">
            {visibleProjects.length ? visibleProjects.map((project) => {
              const progress = projectProgress(project);
              const isActive = project.projectId === activeProjectId;
              return (
                <article className={`studio-project-manager-item ${isActive ? "is-active" : ""}`} key={project.projectId}>
                  <div className="studio-project-manager-item-main">
                    <span className="studio-project-item-heading">
                      <span className="studio-project-item-title">
                        <strong>{project.title}</strong>
                        <small>{isActive ? "Projet ouvert" : project.archivedAt ? "Projet archivé" : "Projet actif"}</small>
                      </span>
                      <span className={`studio-project-state ${project.archivedAt ? "archived" : "active"}`}>
                        {project.archivedAt ? "Archivé" : "Actif"}
                      </span>
                    </span>
                    <span className="studio-project-item-meta">
                      <span>{project.format || "Format à définir"}</span>
                      <span>{project.niche || "Niche à définir"}</span>
                      <span>{project.contentType || "Type à définir"}</span>
                    </span>
                    <span className="studio-project-item-progress-row">
                      <span className="studio-project-item-progress" aria-hidden="true"><span style={{ width: `${progress.percent}%` }} /></span>
                      <strong>{progress.percent}%</strong>
                      <small>{progress.completed}/{progress.total} étapes validées</small>
                    </span>
                    <span className="studio-project-item-updated">Mis à jour le {formatProjectDate(project.updatedAt)}</span>
                  </div>
                  <div className="studio-project-manager-item-actions">
                    <button type="button" className="studio-project-open-button" onClick={() => onSelect(project.projectId)}>
                      Ouvrir
                    </button>
                    <button
                      type="button"
                      className="studio-project-archive-button"
                      onClick={() => void toggleArchive(project)}
                      disabled={busyProjectId === project.projectId}
                    >
                      {busyProjectId === project.projectId ? "…" : project.archivedAt ? "Restaurer" : "Archiver"}
                    </button>
                  </div>
                </article>
              );
            }) : (
              <div className="studio-project-manager-empty">
                <strong>{query ? "Aucun projet trouvé" : filter === "archived" ? "Aucun projet archivé" : "Aucun projet actif"}</strong>
                <span>{query ? "Essaie un autre titre ou efface la recherche." : "Crée ton premier projet pour commencer à travailler."}</span>
              </div>
            )}
          </div>
        </div>

        <footer className="studio-project-manager-footer">
          <span className="studio-project-manager-footer-dot" aria-hidden="true" />
          <span>Les projets et leurs brouillons restent enregistrés dans ton espace de travail local.</span>
        </footer>
      </section>
    </div>
  );
}
