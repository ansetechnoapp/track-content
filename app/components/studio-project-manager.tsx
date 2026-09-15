"use client";

import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  linkedCapCutDraftIds,
  makeBlankProductionProject,
  CONTENT_ORIGIN_OPTIONS,
  type ContentProductionProject,
  type ContentOrigin,
} from "../domain/content-production";
import { useAppDispatch } from "../store/hooks";
import { useCreateEmptyCapcutProjectMutation, type CapCutInventory } from "../store/api";
import { flushWorkspaceDocument, saveProject, upsertProject } from "../store/workspace-thunks";

type ProjectManagerProps = {
  projects: ContentProductionProject[];
  activeProjectId: string;
  open: boolean;
  startInCreateMode?: boolean;
  initialTitle?: string;
  capcutInventory?: CapCutInventory;
  onClose: () => void;
  onSelect: (projectId: string, capcutDraftId?: string) => void;
};

type ProjectFilter = "active" | "archived";
type ProjectViewMode = "grid" | "list";
type CreationMode = "existing" | "empty";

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
  startInCreateMode = false,
  initialTitle = "",
  capcutInventory,
  onClose,
  onSelect,
}: ProjectManagerProps) {
  const dispatch = useAppDispatch();
  const [filter, setFilter] = useState<ProjectFilter>("active");
  const [viewMode, setViewMode] = useState<ProjectViewMode>("grid");
  const [query, setQuery] = useState("");
  const [isCreating, setIsCreating] = useState(startInCreateMode);
  const [newProjectTitle, setNewProjectTitle] = useState(initialTitle);
  const [creationMode, setCreationMode] = useState<CreationMode>("existing");
  const [contentOrigin, setContentOrigin] = useState<Exclude<ContentOrigin, "unclassified">>("original");
  const [selectedCapcutDraftId, setSelectedCapcutDraftId] = useState("");
  const [replacementProjectId, setReplacementProjectId] = useState("");
  const [detailProjectId, setDetailProjectId] = useState("");
  const [notice, setNotice] = useState("");
  const [busyProjectId, setBusyProjectId] = useState("");
  const [creationBusy, setCreationBusy] = useState(false);
  const [createEmptyCapcutProject] = useCreateEmptyCapcutProjectMutation();
  const newProjectTitleRef = useRef<HTMLInputElement>(null);
  const detailCloseButtonRef = useRef<HTMLButtonElement>(null);
  const detailTriggerRef = useRef<HTMLButtonElement>(null);

  function closeProjectDetails() {
    const trigger = detailTriggerRef.current;
    detailTriggerRef.current = null;
    setDetailProjectId("");
    window.setTimeout(() => trigger?.focus(), 0);
  }

  useEffect(() => {
    if (!isCreating) return;
    const timer = window.setTimeout(() => newProjectTitleRef.current?.focus(), 0);
    return () => window.clearTimeout(timer);
  }, [isCreating]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (detailProjectId) {
        closeProjectDetails();
        return;
      }
      onClose();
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
  }, [detailProjectId, onClose, open]);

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

  const detailProject = detailProjectId
    ? projects.find((project) => project.projectId === detailProjectId) || null
    : null;

  useEffect(() => {
    if (!detailProjectId) return;
    const frame = window.requestAnimationFrame(() => detailCloseButtonRef.current?.focus());
    return () => window.cancelAnimationFrame(frame);
  }, [detailProjectId]);

  const claimedCapcutDraftIds = useMemo(
    () => new Set(projects.flatMap((project) => linkedCapCutDraftIds(project))),
    [projects],
  );
  const availableCapcutProjects = useMemo(
    () => (capcutInventory?.projects || [])
      .filter((project) => !claimedCapcutDraftIds.has(project.draftId))
      .sort((left, right) => left.name.localeCompare(right.name, "fr-FR")),
    [capcutInventory, claimedCapcutDraftIds],
  );

  const selectedAvailableCapcutDraftId = availableCapcutProjects.some((project) => project.draftId === selectedCapcutDraftId)
    ? selectedCapcutDraftId
    : availableCapcutProjects[0]?.draftId || "";

  async function createProject(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setNotice("");
    setCreationBusy(true);
    try {
      const replacement = replacementProjectId
        ? projects.find((item) => item.projectId === replacementProjectId)
        : undefined;
      const projectId = replacement?.projectId || `projet-${crypto.randomUUID()}`;
      let project: ContentProductionProject;
      if (creationMode === "existing") {
        if (!capcutInventory?.inventoryReady) throw new Error("L’inventaire CapCut local n’est pas disponible. Lance le serveur local puis actualise.");
        const selected = availableCapcutProjects.find((item) => item.draftId === selectedAvailableCapcutDraftId);
        if (!selected) throw new Error("Sélectionne un projet CapCut disponible avant de créer le Studio.");
        if (!selected.name || selected.name.length > 120) throw new Error("Le titre du projet CapCut sélectionné dépasse 120 caractères.");
        if (replacement && selected.name !== replacement.title) throw new Error("Le nouveau projet CapCut doit porter exactement le même titre que le dossier Studio remplacé.");
        project = replacement ? {
          ...replacement,
          archivedAt: null,
          updatedAt: new Date().toISOString(),
          capcutDrafts: [],
          comparison: replacement.comparison ? {
            ...replacement.comparison,
            planStatus: "brouillon" as const,
            capcutProjectPath: "",
            capcutDraftId: "",
            capcutCreatedAt: "",
            capcutTimelineProfile: undefined,
          } : null,
        } : makeBlankProductionProject(projectId, selected.name, contentOrigin);
        project.capcutDrafts = [{
          draftId: selected.draftId,
          label: selected.name,
          linkedAt: new Date().toISOString(),
          relation: "linked",
        }];
      } else {
        const title = newProjectTitle;
        if (!title.trim()) throw new Error("Le titre du nouveau projet est obligatoire.");
        if (title !== title.trim()) throw new Error("Le titre ne doit pas contenir d’espace au début ou à la fin.");
        if (title.length > 120) throw new Error("Le titre exact du projet CapCut ne peut pas dépasser 120 caractères.");
        if (replacement && title !== replacement.title) throw new Error("Le remplacement doit conserver exactement le titre du dossier Studio existant.");
        const capcut = await createEmptyCapcutProject({ title, requestId: `studio-create-${crypto.randomUUID()}` }).unwrap();
        project = replacement ? {
          ...replacement,
          archivedAt: null,
          updatedAt: new Date().toISOString(),
          capcutDrafts: [],
          comparison: replacement.comparison ? {
            ...replacement.comparison,
            planStatus: "brouillon" as const,
            capcutProjectPath: "",
            capcutDraftId: "",
            capcutCreatedAt: "",
            capcutTimelineProfile: undefined,
          } : null,
        } : makeBlankProductionProject(projectId, capcut.name, contentOrigin);
        project.capcutDrafts = [{
          draftId: capcut.draftId,
          label: capcut.name,
          linkedAt: new Date().toISOString(),
          relation: "created",
        }];
      }
      await dispatch(upsertProject(project)).unwrap();
      await dispatch(flushWorkspaceDocument({ kind: "project", id: project.projectId })).unwrap();
      setFilter("active");
      setQuery("");
      setIsCreating(false);
      setReplacementProjectId("");
      setNewProjectTitle("");
      setNotice(`${replacement ? "Projet Studio remplacé et réactivé" : "Projet Studio créé"} · lié à « ${project.capcutDrafts[0].label} ».`);
      onSelect(project.projectId, project.capcutDrafts[0]?.draftId || project.comparison?.capcutDraftId || "");
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "La création du projet Studio a échoué.");
    } finally {
      setCreationBusy(false);
    }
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
    try {
      await dispatch(saveProject(next)).unwrap();
      await dispatch(flushWorkspaceDocument({ kind: "project", id: project.projectId })).unwrap();
      if (isArchiving && project.projectId === activeProjectId) {
        const replacement = projects.find(
          (item) => item.projectId !== project.projectId && !item.archivedAt,
        );
        if (replacement) onSelect(replacement.projectId);
      }
      setNotice(isArchiving ? "Projet archivé dans les archives." : "Projet restauré dans les projets actifs.");
    } catch {
      setNotice("Le changement reste conservé localement et sera resynchronisé dès que possible.");
    } finally {
      setBusyProjectId("");
    }
  }

  function beginReplacement(project: ContentProductionProject) {
    setReplacementProjectId(project.projectId);
    setCreationMode("empty");
    setNewProjectTitle(project.title);
    setFilter("archived");
    setNotice("");
    setIsCreating(true);
  }

  function cancelCreation() {
    if (creationBusy) return;
    setIsCreating(false);
    setReplacementProjectId("");
    setNewProjectTitle("");
  }

  function openProjectDetails(projectId: string, trigger: HTMLButtonElement) {
    detailTriggerRef.current = trigger;
    setDetailProjectId(projectId);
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
        aria-hidden={detailProject ? true : undefined}
        inert={Boolean(detailProject)}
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
          </div>

          {isCreating ? (
            <form className="studio-project-create-form" onSubmit={createProject}>
              {replacementProjectId ? <p className="studio-project-create-replacement">Remplacement du lien CapCut pour conserver le dossier Studio et ses données. Le dossier redeviendra actif après la liaison.</p> : null}
              <fieldset className="studio-project-create-modes">
                <legend>Destination CapCut obligatoire</legend>
                <label htmlFor="studio-project-mode-existing" aria-label="Lier un projet CapCut existant">
                  <input id="studio-project-mode-existing" type="radio" name="studio-project-creation-mode" checked={creationMode === "existing"} onChange={() => setCreationMode("existing")} />
                  <span><strong>Lier un projet CapCut existant</strong><small>Le titre Studio reprend exactement le nom CapCut.</small></span>
                </label>
                <label htmlFor="studio-project-mode-empty" aria-label="Créer un projet CapCut vide">
                  <input id="studio-project-mode-empty" type="radio" name="studio-project-creation-mode" checked={creationMode === "empty"} onChange={() => setCreationMode("empty")} />
                  <span><strong>Créer un projet CapCut vide</strong><small>Un brouillon vertical vide sera créé puis lié automatiquement.</small></span>
                </label>
              </fieldset>
              {!replacementProjectId ? <fieldset className="studio-project-content-origin">
                <legend>Origine du contenu</legend>
                {CONTENT_ORIGIN_OPTIONS.map((option) => (
                  // eslint-disable-next-line jsx-a11y/label-has-associated-control
                  <label key={option.value} htmlFor={`studio-project-origin-${option.value}`}>
                    <input id={`studio-project-origin-${option.value}`} type="radio" name="studio-project-content-origin" value={option.value} checked={contentOrigin === option.value} onChange={() => setContentOrigin(option.value)} />
                    <span><strong>{option.label}</strong><small>{option.detail}</small></span>
                  </label>
                ))}
              </fieldset> : null}
              {creationMode === "existing" ? (
                <label>
                  <span>Projet CapCut disponible</span>
                  <select id="studio-project-creation-existing" value={selectedAvailableCapcutDraftId} onChange={(event) => setSelectedCapcutDraftId(event.target.value)} disabled={!capcutInventory?.inventoryReady || !availableCapcutProjects.length}>
                    {!availableCapcutProjects.length ? <option value="">Aucun CapCut disponible</option> : availableCapcutProjects.map((project) => <option key={project.draftId} value={project.draftId}>{project.name} · {project.draftId.slice(0, 8)}</option>)}
                  </select>
                  <small>{capcutInventory?.inventoryReady ? "Les brouillons déjà liés sont exclus automatiquement." : "Actualise l’inventaire CapCut pour afficher les brouillons."}</small>
                </label>
              ) : (
                <label>
                  <span>Nom exact du projet</span>
                  <input ref={newProjectTitleRef} value={newProjectTitle} onChange={(event) => setNewProjectTitle(event.target.value)} placeholder="Ex. Comparatif maisons" maxLength={120} required disabled={Boolean(replacementProjectId)} />
                  <small>Le même nom sera écrit dans CapCut et dans Studio.</small>
                </label>
              )}
              <div>
                <button type="button" className="studio-project-secondary-button" onClick={cancelCreation} disabled={creationBusy}>
                  Annuler
                </button>
                <button type="submit" className="studio-project-primary-button" disabled={creationBusy || (creationMode === "existing" && !selectedAvailableCapcutDraftId)}>
                  {creationBusy ? "Création…" : "Créer et lier le projet"}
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
              const isActive = project.projectId === activeProjectId;
              const capcutLink = project.capcutDrafts[0] || null;
              const capcutSummary = capcutLink
                ? `CapCut lié · ${capcutLink.label} · ${capcutLink.draftId.slice(0, 8)}`
                : "CapCut manquant";
              return (
                <article className={`studio-project-manager-item ${isActive ? "is-active" : ""}`} key={project.projectId}>
                  <div className="studio-project-manager-item-main">
                    <span className="studio-project-item-heading">
                      <span className="studio-project-item-title">
                        <strong>{project.title}</strong>
                        {project.archivedAt ? <small>Archivé</small> : null}
                        <small className={`studio-project-origin-badge is-${project.contentOrigin}`}>{project.contentOrigin === "reused" ? "Réutilisé" : project.contentOrigin === "mixed" ? "Mixte" : project.contentOrigin === "original" ? "Original" : "À classer"}</small>
                      </span>
                      <span
                        className={`studio-project-capcut-summary ${capcutLink ? "is-linked" : "is-missing"}`}
                        title={capcutSummary}
                      >
                        <i aria-hidden="true" />
                        {capcutSummary}
                      </span>
                    </span>
                    <span className="studio-project-item-format">{project.format || "Format à définir"}</span>
                  </div>
                  <div className="studio-project-manager-item-actions">
                    <button
                      type="button"
                      className="studio-project-info-button"
                      onClick={(event) => openProjectDetails(project.projectId, event.currentTarget)}
                      aria-haspopup="dialog"
                      aria-controls="studio-project-details-dialog"
                      aria-label={`Afficher les informations de ${project.title}`}
                      title="Afficher les informations"
                    >
                      ⓘ
                    </button>
                    <button type="button" className="studio-project-open-button" onClick={() => onSelect(project.projectId)}>
                      {project.archivedAt ? "Voir" : "Ouvrir"}
                    </button>
                    {project.archivedAt && !project.capcutDrafts.length ? <button type="button" className="studio-project-replace-button" onClick={() => beginReplacement(project)}>Remplacer CapCut</button> : null}
                    {!(project.archivedAt && !project.capcutDrafts.length) ? (
                      <button
                        type="button"
                        className="studio-project-archive-button"
                        onClick={() => void toggleArchive(project)}
                        disabled={busyProjectId === project.projectId}
                      >
                        {busyProjectId === project.projectId ? "…" : project.archivedAt ? "Restaurer" : "Archiver"}
                      </button>
                    ) : null}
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

      {detailProject ? (() => {
        const detailLink = detailProject.capcutDrafts[0] || null;
        const progress = projectProgress(detailProject);
        const detailStatus = detailProject.archivedAt
          ? "Archivé"
          : detailProject.projectId === activeProjectId
            ? "Projet ouvert"
            : "Actif";
        return (
          <div
            className="studio-project-details-backdrop"
            role="presentation"
            onMouseDown={(event) => {
              if (event.currentTarget === event.target) closeProjectDetails();
            }}
          >
            <section
              id="studio-project-details-dialog"
              className="studio-project-details-dialog"
              role="dialog"
              aria-modal="true"
              aria-labelledby="studio-project-details-title"
            >
              <header className="studio-project-details-header">
                <div>
                  <span className="studio-project-details-kicker">INFORMATIONS DU PROJET</span>
                  <h2 id="studio-project-details-title">{detailProject.title}</h2>
                </div>
                <button
                  ref={detailCloseButtonRef}
                  type="button"
                  className="studio-project-details-close"
                  onClick={closeProjectDetails}
                  aria-label="Fermer les informations du projet"
                >
                  ×
                </button>
              </header>
              <div className="studio-project-details-body">
                <dl className="studio-project-details-grid">
                  <div><dt>Statut</dt><dd><span className={`studio-project-details-status ${detailProject.archivedAt ? "is-archived" : "is-active"}`}>{detailStatus}</span></dd></div>
                  <div><dt>Liaison CapCut</dt><dd>{detailLink ? <><strong>{detailLink.label}</strong><small>{detailLink.relation === "created" ? "Projet créé depuis Studio" : "Projet CapCut existant lié"} · {formatProjectDate(detailLink.linkedAt)}</small></> : <strong className="is-missing">CapCut manquant · projet à remplacer</strong>}</dd></div>
                  <div><dt>Identifiant CapCut</dt><dd><code>{detailLink?.draftId || "—"}</code></dd></div>
                  <div><dt>Format</dt><dd>{detailProject.format || "Format à définir"}</dd></div>
                  <div><dt>Niche</dt><dd>{detailProject.niche || "Niche à définir"}</dd></div>
                  <div><dt>Type</dt><dd>{detailProject.contentType || "Type à définir"}</dd></div>
                  <div><dt>Origine</dt><dd><span className={`studio-project-origin-badge is-${detailProject.contentOrigin}`}>{detailProject.contentOrigin === "reused" ? "Contenu réutilisé" : detailProject.contentOrigin === "mixed" ? "Projet mixte" : detailProject.contentOrigin === "original" ? "Contenu original" : "À classer"}</span></dd></div>
                  <div><dt>Progression</dt><dd><strong>{progress.percent}%</strong><small>{progress.completed}/{progress.total} étapes validées</small></dd></div>
                  <div><dt>Dernière mise à jour</dt><dd>{formatProjectDate(detailProject.updatedAt)}</dd></div>
                </dl>
              </div>
              <footer className="studio-project-details-footer">
                <button type="button" className="studio-project-secondary-button" onClick={closeProjectDetails}>Fermer</button>
              </footer>
            </section>
          </div>
        );
      })() : null}
    </div>
  );
}
