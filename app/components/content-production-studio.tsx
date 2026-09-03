"use client";

import { useEffect, useMemo, useState } from "react";
import Image from "next/image";
import { useSearchParams } from "next/navigation";
import {
  makeBlankProductionProject,
  makeDefaultProductionProject,
  PRODUCTION_CONTENT_TYPES,
  PRODUCTION_FORMATS,
  PRODUCTION_NICHES,
  PRODUCTION_VOICE_CHECKS,
  type AssetStatus,
  type ContentProductionProject,
  type ProductionAsset,
  type ProductionRole,
  type ProductionScene,
  type ProductionStage,
  type ProductionStageId,
  type RightsChoice,
} from "../domain/content-production";
import { stageReadiness } from "../domain/production-workflow";
import {
  productionWorkspace,
  useProductionWorkspace,
} from "../features/production/workspace-store";
import ProductionSyncStatus from "./production-sync-status";
import { nicheCandidates } from "../features/niches/niche-analysis";
import { contentLibraryChannels } from "../features/ideas/content-library";
import { useV2ProjectContext } from "./v2-workspace-shell";
import { LUXURY_HOUSE_PROJECT_ID } from "../domain/luxury-house-maquette";
import type { StudioRoute } from "../features/studio/studio-session";

const CUSTOM_NICHES_KEY = "track-content-production-niches-v1";
const CUSTOM_TYPES_KEY = "track-content-production-types-v1";

const STATUS_LABELS: Record<ProductionStage["status"], string> = {
  idee: "Idée",
  brief: "Brief",
  "a-generer": "À générer",
  genere: "Généré",
  "a-verifier": "À vérifier",
  valide: "Validé",
  monte: "Monté",
  publie: "Publié",
};

const RIGHTS_LABELS: Record<RightsChoice, string> = {
  "creation-originale": "Création originale",
  owned: "Je possède les droits",
  licensed: "Licence vérifiée",
  "public-domain": "Domaine public",
  "permission-pending": "Autorisation en attente",
  unknown: "Droits inconnus",
};

const ASSET_STATUS_OPTIONS: AssetStatus[] = [
  "à documenter",
  "à vérifier",
  "validée",
  "rejetée",
];
type ProjectLibraryFilter = "active" | "archived";

const GRAPH_WIDTH = 2070;
const GRAPH_HEIGHT = 640;
const GRAPH_NODE_WIDTH = 176;
const GRAPH_NODE_HEIGHT = 126;
const GRAPH_POSITIONS: Record<ProductionStageId, { x: number; y: number }> = {
  idea: { x: 28, y: 258 },
  niche: { x: 246, y: 112 },
  rights: { x: 246, y: 410 },
  type: { x: 464, y: 112 },
  brief: { x: 464, y: 410 },
  script: { x: 682, y: 258 },
  prompts: { x: 900, y: 112 },
  images: { x: 1118, y: 112 },
  animation: { x: 1336, y: 112 },
  voice: { x: 900, y: 410 },
  capcut: { x: 1554, y: 258 },
  quality: { x: 1772, y: 258 },
  publication: { x: 1990, y: 258 },
};

export default function ContentProductionStudio({
  embedded = false,
  projectId: controlledProjectId = "",
  onNavigate,
  showSyncStatus = !embedded,
}: {
  embedded?: boolean;
  projectId?: string;
  onNavigate?: (next: Partial<StudioRoute>) => void;
  showSyncStatus?: boolean;
} = {}) {
  const workspace = useProductionWorkspace();
  const { projects, hydrated } = workspace;
  const setProjects = productionWorkspace.setProjects;
  const persistenceState = workspace.phase;
  const [placeholder] = useState(makeDefaultProductionProject);
  const search = useSearchParams();
  const [chosenProjectId, setActiveProjectId] = useState("");
  const activeProjectId =
    controlledProjectId || chosenProjectId || search.get("projectId") || LUXURY_HOUSE_PROJECT_ID;
  const [selectedStageId, setSelectedStageId] =
    useState<ProductionStageId>("idea");
  const [selectedAssetId, setSelectedAssetId] = useState("luxury-asset-01");
  const [customNiches, setCustomNiches] = useState<string[]>([]);
  const [customTypes, setCustomTypes] = useState<string[]>([]);
  const [newLibraryValue, setNewLibraryValue] = useState("");
  const [libraryMode, setLibraryMode] = useState<"niches" | "types">("niches");
  const [projectQuery, setProjectQuery] = useState("");
  const [projectLibraryFilter, setProjectLibraryFilter] =
    useState<ProjectLibraryFilter>("active");
  const [pendingConnectionSourceId, setPendingConnectionSourceId] =
    useState<ProductionStageId | null>(null);
  const [selectedConnectionId, setSelectedConnectionId] = useState<
    string | null
  >(null);
  const [graphZoom, setGraphZoom] = useState(0.78);
  const [isSaving, setIsSaving] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const { setProjectContext } = useV2ProjectContext();

  useEffect(() => {
    function cancelPendingConnection(event: KeyboardEvent) {
      if (event.key !== "Escape" || !pendingConnectionSourceId) return;
      setPendingConnectionSourceId(null);
      setNotice("Création de lien annulée.");
    }
    window.addEventListener("keydown", cancelPendingConnection);
    return () => window.removeEventListener("keydown", cancelPendingConnection);
  }, [pendingConnectionSourceId]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      try {
        setCustomNiches(
          readStoredStringArray(localStorage.getItem(CUSTOM_NICHES_KEY)),
        );
        setCustomTypes(
          readStoredStringArray(localStorage.getItem(CUSTOM_TYPES_KEY)),
        );
      } catch {
        /* Optional library preferences. */
      }
    }, 0);
    return () => window.clearTimeout(timer);
  }, []);
  useEffect(() => {
    if (hydrated) {
      try {
        localStorage.setItem(CUSTOM_NICHES_KEY, JSON.stringify(customNiches));
        localStorage.setItem(CUSTOM_TYPES_KEY, JSON.stringify(customTypes));
      } catch {
        /* Project values are saved in D1. */
      }
    }
  }, [hydrated, customNiches, customTypes]);

  const project =
    projects.find((item) => item.projectId === activeProjectId) ??
    projects[0] ??
    placeholder;
  const selectedStage =
    project.stages.find((stage) => stage.id === selectedStageId) ??
    project.stages[0];
  const selectedAsset =
    project.assets.find((asset) => asset.id === selectedAssetId) ??
    project.assets[0];
  const stageCompletion = useMemo(() => getStageCompletion(project), [project]);
  const completeCount = project.stages.filter((stage) => stage.done).length;
  const readyCount = project.stages.filter(
    (stage) => stageCompletion[stage.id],
  ).length;
  const promptCount = project.assets.filter((asset) =>
    isDocumentedPrompt(asset.prompt),
  ).length;
  const libraryNiches = [
    ...new Set([
      ...PRODUCTION_NICHES,
      ...nicheCandidates.map((niche) => niche.label),
      ...contentLibraryChannels.map((channel) => channel.label),
      ...customNiches,
    ]),
  ];
  const libraryTypes = [
    ...new Set([...PRODUCTION_CONTENT_TYPES, ...customTypes]),
  ];
  const projectSearch = projectQuery.trim().toLocaleLowerCase();
  const activeProjectCount = projects.filter((item) => !item.archivedAt).length;
  const archivedProjectCount = projects.length - activeProjectCount;
  const visibleProjects = projects.filter((item) => {
    const matchesFilter =
      projectLibraryFilter === "archived"
        ? Boolean(item.archivedAt)
        : !item.archivedAt;
    const matchesSearch =
      !projectSearch ||
      `${item.title} ${item.niche} ${item.contentType}`
        .toLocaleLowerCase()
        .includes(projectSearch);
    return matchesFilter && matchesSearch;
  });
  const projectContextName = project?.title || "";
  const projectContextSourceName =
    project?.projectId === "maison-renovee-verticale"
      ? "Projet modèle local"
      : project?.projectId === LUXURY_HOUSE_PROJECT_ID
        ? "Création originale · maquette architecturale"
        : "Projet personnel";

  useEffect(() => {
    if (!projectContextName) return;
    setProjectContext({
      projectName: projectContextName,
      sourceName: projectContextSourceName,
    });
  }, [projectContextName, projectContextSourceName, setProjectContext]);

  function updateProject(patch: Partial<ContentProductionProject>) {
    setProjects((current) =>
      current.map((item) =>
        item.projectId === project.projectId
          ? reconcileProject({
              ...item,
              ...patch,
              updatedAt: new Date().toISOString(),
            })
          : item,
      ),
    );
    setNotice(null);
  }

  function updateStage(
    stageId: ProductionStageId,
    patch: Partial<ProductionStage>,
  ) {
    updateProject({
      stages: project.stages.map((stage) =>
        stage.id === stageId ? { ...stage, ...patch } : stage,
      ),
    });
  }

  function updateAsset(assetId: string, patch: Partial<ProductionAsset>) {
    updateProject({
      assets: project.assets.map((asset) => {
        if (asset.id !== assetId) return asset;
        const traceabilityChanged = Object.keys(patch).some(
          (key) => key !== "status",
        );
        return {
          ...asset,
          ...patch,
          status:
            traceabilityChanged &&
            patch.status === undefined &&
            asset.status === "validée"
              ? "à vérifier"
              : (patch.status ?? asset.status),
        };
      }),
    });
  }

  function updateScene(sceneId: string, patch: Partial<ProductionScene>) {
    updateProject({
      scenes: project.scenes.map((scene) =>
        scene.id === sceneId ? { ...scene, ...patch } : scene,
      ),
    });
  }

  function addLibraryValue() {
    const value = newLibraryValue.trim();
    if (!value) return;
    if (libraryMode === "niches" && !libraryNiches.includes(value)) {
      setCustomNiches((current) => [...current, value]);
      updateProject({ niche: value });
    }
    if (libraryMode === "types" && !libraryTypes.includes(value)) {
      setCustomTypes((current) => [...current, value]);
      updateProject({ contentType: value });
    }
    setNewLibraryValue("");
  }

  function selectProject(nextProjectId: string) {
    const nextProject = projects.find(
      (item) => item.projectId === nextProjectId,
    );
    if (!nextProject) return;
    setActiveProjectId(nextProject.projectId);
    if (onNavigate) onNavigate({ environment: "production", projectId: nextProject.projectId });
    else window.history.replaceState(null, "", `/v2?projectId=${encodeURIComponent(nextProject.projectId)}`);
    setSelectedStageId("idea");
    setSelectedAssetId(nextProject.assets[0]?.id || "");
    setPendingConnectionSourceId(null);
    setSelectedConnectionId(null);
  }

  async function toggleProjectArchive(projectId: string) {
    const target = projects.find((item) => item.projectId === projectId);
    if (!target) return;
    const archivedAt = target.archivedAt ? null : new Date().toISOString();
    const next = { ...target, archivedAt, updatedAt: new Date().toISOString() };
    setProjects((current) =>
      current.map((item) => (item.projectId === projectId ? next : item)),
    );
    if (archivedAt) {
      const nextActiveProject = projects.find(
        (item) => item.projectId !== projectId && !item.archivedAt,
      );
      if (target.projectId === project.projectId && nextActiveProject)
        selectProject(nextActiveProject.projectId);
      if (target.projectId === project.projectId && !nextActiveProject)
        setProjectLibraryFilter("archived");
    } else {
      setProjectLibraryFilter("active");
    }
    try {
      await productionWorkspace.flushDocument("project", next.projectId);
      setNotice(
        archivedAt
          ? "Projet archivé. Tu peux le restaurer depuis les archives."
          : "Projet restauré dans les projets actifs.",
      );
    } catch {
      setNotice(
        "La synchronisation est indisponible : le changement reste conservé localement.",
      );
    }
  }

  function createProject() {
    const name = window.prompt("Nom du nouveau projet", "Nouveau projet vidéo");
    if (!name?.trim()) return;
    const next = makeBlankProductionProject(
      `${slugify(name)}-${Date.now()}`,
      name.trim(),
    );
    setProjects((current) => [next, ...current]);
    setActiveProjectId(next.projectId);
    setProjectLibraryFilter("active");
    setSelectedStageId("idea");
    setSelectedAssetId(next.assets[0]?.id || "");
    setPendingConnectionSourceId(null);
    setSelectedConnectionId(null);
    onNavigate?.({ environment: "production", projectId: next.projectId });
    setNotice("Nouveau projet créé. Il sera synchronisé automatiquement.");
  }

  function resetProject() {
    const reset = makeBlankProductionProject(
      crypto.randomUUID(),
      project.title + " · nouvelle version",
    );
    setProjects((current) => [reset, ...current]);
    setActiveProjectId(reset.projectId);
    onNavigate?.({ environment: "production", projectId: reset.projectId });
    setNotice(
      "Un nouveau dossier vide a été créé. Le projet précédent et tous ses fichiers sont conservés.",
    );
  }

  function selectConnectionSource(stageId: ProductionStageId) {
    if (pendingConnectionSourceId === stageId) {
      setPendingConnectionSourceId(null);
      setNotice("Création de lien annulée.");
      return;
    }
    setPendingConnectionSourceId(stageId);
    setSelectedConnectionId(null);
    setNotice(
      "Sortie sélectionnée. Clique maintenant sur l’entrée d’une autre carte.",
    );
  }

  function connectToStage(targetStageId: ProductionStageId) {
    if (!pendingConnectionSourceId) {
      setNotice(
        "Clique d’abord sur la sortie d’une carte pour commencer un lien.",
      );
      return;
    }
    if (pendingConnectionSourceId === targetStageId) {
      setNotice("Une carte ne peut pas être reliée à elle-même.");
      return;
    }
    const existing = project.connections.find(
      (connection) =>
        connection.sourceStageId === pendingConnectionSourceId &&
        connection.targetStageId === targetStageId,
    );
    if (existing) {
      setSelectedConnectionId(existing.id);
      setPendingConnectionSourceId(null);
      setSelectedStageId(targetStageId);
      setNotice(
        "Cette ligne existe déjà. Elle est sélectionnée pour pouvoir être supprimée.",
      );
      return;
    }
    const sourceLabel =
      project.stages.find((stage) => stage.id === pendingConnectionSourceId)
        ?.shortLabel || pendingConnectionSourceId;
    const targetLabel =
      project.stages.find((stage) => stage.id === targetStageId)?.shortLabel ||
      targetStageId;
    updateProject({
      connections: [
        ...project.connections,
        {
          id: `connection-${pendingConnectionSourceId}-${targetStageId}`,
          sourceStageId: pendingConnectionSourceId,
          targetStageId,
        },
      ],
    });
    setPendingConnectionSourceId(null);
    setSelectedStageId(targetStageId);
    setNotice(`Lien ajouté : ${sourceLabel} → ${targetLabel}.`);
  }

  function removeSelectedConnection() {
    if (!selectedConnectionId) return;
    updateProject({
      connections: project.connections.filter(
        (connection) => connection.id !== selectedConnectionId,
      ),
    });
    setSelectedConnectionId(null);
    setNotice("Ligne supprimée du graphe.");
  }

  function resetConnections() {
    if (!window.confirm("Revenir aux connexions du workflow modèle ?")) return;
    setPendingConnectionSourceId(null);
    setSelectedConnectionId(null);
    updateProject({ connections: makeDefaultProductionProject().connections });
    setNotice("Connexions du workflow modèle restaurées.");
  }

  function validateStage() {
    if (selectedStage.done) {
      updateStage(selectedStage.id, {
        done: false,
        humanValidated: false,
        status: statusForStage(selectedStage.id),
      });
      setNotice("Étape remise en contrôle.");
      return;
    }
    if (!stageCompletion[selectedStage.id]) {
      setNotice(
        "Complète les éléments obligatoires dans l’inspecteur avant de valider cette étape.",
      );
      return;
    }
    updateStage(selectedStage.id, {
      done: true,
      humanValidated: selectedStage.humanGate,
      status: statusAfterValidation(selectedStage.id),
    });
    setNotice(
      selectedStage.humanGate
        ? "Validation humaine enregistrée. Tu peux passer à l’étape suivante."
        : "Étape validée.",
    );
  }

  function downloadPack(extension: "json" | "md") {
    const content =
      extension === "json"
        ? JSON.stringify(project, null, 2)
        : projectToMarkdown(project);
    const blob = new Blob([content], {
      type:
        extension === "json"
          ? "application/json;charset=utf-8"
          : "text/markdown;charset=utf-8",
    });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `${project.projectId}.${extension}`;
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    setNotice(`Export ${extension.toUpperCase()} préparé localement.`);
  }

  async function copyCurrentPrompt() {
    if (!selectedAsset) return;
    try {
      await navigator.clipboard.writeText(selectedAsset.prompt);
      setCopied(true);
      setNotice(
        `Prompt de ${selectedAsset.fileName} copié pour un transfert manuel.`,
      );
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setNotice(
        "La copie automatique est indisponible. Sélectionne le prompt dans l’inspecteur.",
      );
    }
  }

  async function saveNow() {
    setIsSaving(true);
    try {
      await productionWorkspace.flushDocument("project", project.projectId);
      setNotice("Projet sauvegardé dans D1.");
    } catch {
      setNotice(
        "D1 est indisponible : le projet reste conservé localement dans ce navigateur.",
      );
    } finally {
      setIsSaving(false);
    }
  }

  if (
    hydrated &&
    (chosenProjectId || search.get("projectId")) &&
    !projects.some((p) => p.projectId === activeProjectId)
  )
    return (
      <section className={`production-studio ${embedded ? "production-studio-embedded" : ""}`}>
        {showSyncStatus ? <ProductionSyncStatus onNavigate={onNavigate} /> : null}
        <p>
          Ce projet est introuvable. {onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "production" })}>Retour à la bibliothèque</button> : <a href="/v2">Retour à la bibliothèque</a>}
        </p>
      </section>
    );
  if (!hydrated || !projects.length || !selectedStage)
    return (
      <section className={`production-studio ${embedded ? "production-studio-embedded" : ""}`}>
        {showSyncStatus ? <ProductionSyncStatus onNavigate={onNavigate} /> : null}
        <p>Chargement des projets enregistrés…</p>
      </section>
    );

  return (
    <section className={`production-studio ${embedded ? "production-studio-embedded" : ""}`}>
      {showSyncStatus ? <ProductionSyncStatus onNavigate={onNavigate} /> : null}
      <div className="production-cross-links">
        {project.origin ? (
          onNavigate ? (
            <button type="button" onClick={() => onNavigate({ environment: "idea", projectId: project.projectId, ideaId: project.origin?.ideaId || "" })}>
              ← Idée d’origine · {project.origin.title}
            </button>
          ) : <a href={`/v3?ideaId=${project.origin.ideaId}`}>← Idée d’origine · {project.origin.title}</a>
        ) : (
          onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "idea", projectId: project.projectId })}>Relier depuis l’arbre de pensée</button> : <a href="/v3">Relier depuis l’arbre de pensée</a>
        )}
        {onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "operations", projectId: project.projectId })}>Produire et valider les clips →</button> : <a href={`/v2/dola?projectId=${project.projectId}`}>Produire et valider les clips →</a>}
      </div>
      <header className="production-hero">
        <div className="production-hero-copy">
          <p className="production-eyebrow">CONTENT PRODUCTION STUDIO · V2</p>
          <div
            className="production-current-project"
            aria-label={`Vidéo en cours : ${project.title}`}
          >
            <span>VIDÉO EN COURS</span>
            <strong>{project.title}</strong>
            <small>
              {project.format || "Format à définir"} ·{" "}
              {project.contentType || "Type à définir"} ·{" "}
              {project.niche || "Niche à définir"}
            </small>
          </div>
          <h1>Du premier angle à la publication.</h1>
          <p className="production-lede">
            Un seul parcours pour décider, écrire, générer, vérifier puis
            monter. Chaque bloc reste manipulable, traçable et soumis à une
            validation humaine avant le passage important.
          </p>
        </div>
        <div className="production-hero-actions">
          <label className="production-project-picker">
            VIDÉO / PROJET ACTIF
            <select
              value={project.projectId}
              onChange={(event) => selectProject(event.target.value)}
              aria-label="Projet actif"
            >
              {projects.map((item) => (
                <option key={item.projectId} value={item.projectId}>
                  {item.title}
                </option>
              ))}
            </select>
          </label>
          <div className="production-hero-action-row">
            <button
              className="production-button production-button-outline"
              type="button"
              onClick={() => void saveNow()}
              disabled={isSaving}
            >
              {isSaving ? "Sauvegarde…" : "Sauvegarder"}
            </button>
            <button
              className="production-button production-button-dark"
              type="button"
              onClick={createProject}
            >
              + Nouveau projet
            </button>
            {onNavigate ? (
              <button
                className="production-button production-button-outline production-comparison-launch"
                type="button"
                onClick={() => onNavigate({ environment: "tools", tool: "comparison", projectId: project.projectId })}
              >
                Comparer 2 vidéos
              </button>
            ) : null}
          </div>
        </div>
      </header>

      <section
        className="production-project-library"
        aria-labelledby="production-project-library-title"
      >
        <div className="production-project-library-heading">
          <div>
            <span className="production-kicker">
              BIBLIOTHÈQUE DE PRODUCTION
            </span>
            <h2 id="production-project-library-title">Mes projets</h2>
            <p>
              Retrouve tous tes espaces de production et ouvre celui sur lequel
              tu veux travailler.
            </p>
          </div>
          <span className="production-project-count">
            {activeProjectCount} actif{activeProjectCount > 1 ? "s" : ""} ·{" "}
            {archivedProjectCount} archive{archivedProjectCount > 1 ? "s" : ""}
          </span>
        </div>
        <div className="production-project-library-tools">
          <div className="production-project-library-controls">
            <span>
              {persistenceState === "synced"
                ? "Projets synchronisés dans D1"
                : persistenceState === "loading"
                  ? "Chargement des projets…"
                  : "Projets conservés localement"}
            </span>
            <div
              className="production-project-library-filter"
              role="group"
              aria-label="Filtrer les projets"
            >
              <button
                type="button"
                className={projectLibraryFilter === "active" ? "active" : ""}
                onClick={() => setProjectLibraryFilter("active")}
              >
                Actifs · {activeProjectCount}
              </button>
              <button
                type="button"
                className={projectLibraryFilter === "archived" ? "active" : ""}
                onClick={() => setProjectLibraryFilter("archived")}
              >
                Archives · {archivedProjectCount}
              </button>
            </div>
          </div>
          <input
            value={projectQuery}
            onChange={(event) => setProjectQuery(event.target.value)}
            placeholder="Rechercher un projet…"
            aria-label="Rechercher un projet"
          />
        </div>
        {visibleProjects.length ? (
          <div className="production-project-list">
            {visibleProjects.map((item) => {
              const itemCompletion = getStageCompletion(item);
              const itemReadyCount = item.stages.filter(
                (stage) => itemCompletion[stage.id],
              ).length;
              const isActive = item.projectId === project.projectId;
              return (
                <article
                  key={item.projectId}
                  className={`production-project-card ${isActive ? "active" : ""}`}
                >
                  <div className="production-project-card-row">
                    <button
                      type="button"
                      className="production-project-card-open"
                      onClick={() => selectProject(item.projectId)}
                      aria-pressed={isActive}
                    >
                      <span
                        className="production-project-card-marker"
                        aria-hidden="true"
                      >
                        {isActive ? "●" : "○"}
                      </span>
                      <span className="production-project-card-copy">
                        <strong>{item.title}</strong>
                        <small>
                          {isActive ? "Projet actif" : "Ouvrir ce projet"}
                        </small>
                      </span>
                      <span className="production-project-card-meta">
                        <small>
                          {item.niche || "Niche à définir"} ·{" "}
                          {item.contentType || "Type à définir"}
                        </small>
                        <em>
                          {item.stages.filter((stage) => stage.done).length}/
                          {item.stages.length} validées · {itemReadyCount}{" "}
                          prêtes
                        </em>
                      </span>
                    </button>
                    <button
                      type="button"
                      className="production-project-card-action"
                      onClick={() => void toggleProjectArchive(item.projectId)}
                      aria-label={`${item.archivedAt ? "Restaurer" : "Archiver"} ${item.title}`}
                    >
                      {item.archivedAt ? "Restaurer" : "Archiver"}
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
        ) : (
          <p className="production-project-library-empty">
            Aucun projet{" "}
            {projectLibraryFilter === "archived" ? "archivé" : "actif"} ne
            correspond à « {projectQuery} ».
          </p>
        )}
      </section>

      <div className="production-rule">
        <span className="production-rule-mark">0 €</span>
        <p>
          <strong>Local d’abord, sauvegarde durable ensuite.</strong> Les images
          et les prompts restent dans le projet. L’outil vidéo choisi et CapCut
          sont des passages manuels : aucun abonnement, aucune automatisation de
          clics.
        </p>
        <span className="production-local-badge">
          {persistenceState === "synced"
            ? "● D1 SYNCHRONISÉ"
            : persistenceState === "loading"
              ? "● SYNCHRONISATION…"
              : "● MODE LOCAL"}
        </span>
      </div>

      <div className="production-metrics" aria-label="Résumé du projet">
        <Metric
          value={`${completeCount}/${project.stages.length}`}
          label="étapes validées"
          tone="lime"
        />
        <Metric
          value={`${readyCount}`}
          label="prêtes à valider"
          tone="violet"
        />
        <Metric
          value={`${project.assets.length}`}
          label="assets enregistrés"
          tone="blue"
        />
        <Metric
          value={`${promptCount}/${project.assets.length}`}
          label="prompts documentés"
          tone="peach"
        />
      </div>

      <WorkflowOverview
        project={project}
        stageCompletion={stageCompletion}
        selectedStageId={selectedStageId}
        onSelectStage={setSelectedStageId}
      />

      <div className="production-layout">
        <aside
          className="production-library"
          aria-label="Bibliothèque éditoriale"
        >
          <div className="production-panel-heading">
            <div>
              <span className="production-kicker">BIBLIOTHÈQUE</span>
              <h2>Référentiels</h2>
            </div>
            <span className="production-count">extensible</span>
          </div>
          <div className="production-library-tabs">
            <button
              type="button"
              className={libraryMode === "niches" ? "active" : ""}
              onClick={() => setLibraryMode("niches")}
            >
              Niches
            </button>
            <button
              type="button"
              className={libraryMode === "types" ? "active" : ""}
              onClick={() => setLibraryMode("types")}
            >
              Types
            </button>
          </div>
          <div className="production-library-list">
            {(libraryMode === "niches" ? libraryNiches : libraryTypes).map(
              (value) => (
                <button
                  key={value}
                  type="button"
                  className={
                    (libraryMode === "niches"
                      ? project.niche
                      : project.contentType) === value
                      ? "selected"
                      : ""
                  }
                  onClick={() =>
                    updateProject(
                      libraryMode === "niches"
                        ? { niche: value }
                        : { contentType: value },
                    )
                  }
                >
                  <span>{libraryMode === "niches" ? "◈" : "◇"}</span>
                  {value}
                </button>
              ),
            )}
          </div>
          <div className="production-library-add">
            <input
              value={newLibraryValue}
              onChange={(event) => setNewLibraryValue(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") addLibraryValue();
              }}
              placeholder={
                libraryMode === "niches"
                  ? "Ajouter une niche…"
                  : "Ajouter un type…"
              }
              aria-label={
                libraryMode === "niches"
                  ? "Ajouter une niche"
                  : "Ajouter un type"
              }
            />
            <button type="button" onClick={addLibraryValue}>
              +
            </button>
          </div>
          <div className="production-library-source">
            <span className="production-kicker">SOURCES EXISTANTES</span>
            <strong>5 niches · 60 idées</strong>
            <small>
              La bibliothèque actuelle alimente les choix du projet. La
              rénovation est maintenant une piste de production complète.
            </small>
          </div>
          <div className="production-library-footer">
            <span>▣</span>
            <p>
              <strong>
                {persistenceState === "synced"
                  ? "Registre D1"
                  : "Registre local"}
              </strong>
              <small>
                {persistenceState === "synced"
                  ? "Les projets sont synchronisés pour ce compte."
                  : "Les modifications restent conservées dans ce navigateur."}
              </small>
            </p>
          </div>
        </aside>

        <section
          className="production-canvas-column"
          aria-label="Canvas de production"
        >
          <div className="production-canvas-toolbar">
            <div>
              <span className="production-kicker">CANVAS DE PRODUCTION</span>
              <h2>{project.title} · graphe de production</h2>
            </div>
            <div className="production-toolbar-actions">
              <span>
                {project.connections.length} liens · {readyCount} blocs prêts
              </span>
              <button
                type="button"
                aria-label="Réduire le zoom"
                onClick={() =>
                  setGraphZoom((current) =>
                    Math.max(0.58, Number((current - 0.1).toFixed(2))),
                  )
                }
              >
                −
              </button>
              <span className="production-zoom-value">
                {Math.round(graphZoom * 100)}%
              </span>
              <button
                type="button"
                aria-label="Augmenter le zoom"
                onClick={() =>
                  setGraphZoom((current) =>
                    Math.min(1.1, Number((current + 0.1).toFixed(2))),
                  )
                }
              >
                +
              </button>
              <button type="button" onClick={() => setGraphZoom(0.78)}>
                Vue d’ensemble
              </button>
              <button type="button" onClick={resetConnections}>
                Réinitialiser les liens
              </button>
              <button type="button" onClick={resetProject}>
                Créer une version vide
              </button>
              <button
                type="button"
                className="production-button production-button-violet"
                onClick={() => downloadPack("json")}
              >
                Exporter .json
              </button>
            </div>
          </div>
          <div className="production-canvas-note">
            <span>⌘</span>
            <p>
              <strong>Graphe libre.</strong> Clique sur la sortie d’une carte
              puis sur l’entrée d’une autre pour créer une relation. Clique une
              ligne pour la sélectionner.
            </p>
            <span className="production-canvas-note-key">
              <i className="ready" /> prêt <i className="blocked" /> à compléter
            </span>
          </div>
          <div
            className="production-graph-viewport"
            aria-label="Graphe non linéaire du projet"
          >
            <div
              className="production-graph-space"
              style={{
                width: `${GRAPH_WIDTH * graphZoom}px`,
                height: `${GRAPH_HEIGHT * graphZoom}px`,
              }}
            >
              <div
                className="production-graph-layer"
                style={{
                  width: GRAPH_WIDTH,
                  height: GRAPH_HEIGHT,
                  transform: `scale(${graphZoom})`,
                }}
              >
                <svg
                  className="production-graph-connections"
                  viewBox={`0 0 ${GRAPH_WIDTH} ${GRAPH_HEIGHT}`}
                  aria-label="Connexions entre les étapes"
                >
                  <defs>
                    <marker
                      id="production-arrow"
                      markerWidth="8"
                      markerHeight="8"
                      refX="7"
                      refY="4"
                      orient="auto"
                      markerUnits="strokeWidth"
                    >
                      <path d="M 0 0 L 8 4 L 0 8 z" />
                    </marker>
                  </defs>
                  {project.connections.map((connection) => {
                    const source = project.stages.find(
                      (stage) => stage.id === connection.sourceStageId,
                    );
                    const target = project.stages.find(
                      (stage) => stage.id === connection.targetStageId,
                    );
                    if (!source || !target) return null;
                    const path = graphConnectionPath(
                      connection.sourceStageId,
                      connection.targetStageId,
                      project.connections,
                      connection.id,
                    );
                    const isSelected = selectedConnectionId === connection.id;
                    return (
                      <g
                        key={connection.id}
                        className={`production-connection ${isSelected ? "selected" : ""}`}
                        onClick={() => setSelectedConnectionId(connection.id)}
                        role="button"
                        tabIndex={0}
                        aria-label={`${source.shortLabel} → ${target.shortLabel} · cliquer pour sélectionner`}
                        onKeyDown={(event) => {
                          if (event.key === "Enter" || event.key === " ") {
                            event.preventDefault();
                            setSelectedConnectionId(connection.id);
                          }
                        }}
                      >
                        <path className="production-connection-hit" d={path} />
                        <path
                          className="production-connection-line"
                          d={path}
                          markerEnd="url(#production-arrow)"
                        />
                      </g>
                    );
                  })}
                </svg>
                {project.stages.map((stage, index) => {
                  const position = GRAPH_POSITIONS[stage.id];
                  const incomingCount = project.connections.filter(
                    (connection) => connection.targetStageId === stage.id,
                  ).length;
                  const outgoingCount = project.connections.filter(
                    (connection) => connection.sourceStageId === stage.id,
                  ).length;
                  const connectionTarget = Boolean(
                    pendingConnectionSourceId &&
                      pendingConnectionSourceId !== stage.id,
                  );
                  return (
                    <div
                      key={stage.id}
                      className={`production-stage-node ${selectedStage.id === stage.id ? "selected" : ""} ${stage.done ? "done" : ""} ${stageCompletion[stage.id] ? "ready" : "incomplete"} ${pendingConnectionSourceId === stage.id ? "connection-source" : ""} ${connectionTarget ? "connection-target" : ""}`}
                      style={{
                        left: position.x,
                        top: position.y,
                        width: GRAPH_NODE_WIDTH,
                        height: GRAPH_NODE_HEIGHT,
                      }}
                    >
                      <button
                        type="button"
                        className={`production-stage-handle production-stage-input ${connectionTarget ? "target-ready" : ""}`}
                        onClick={() => connectToStage(stage.id)}
                        aria-label={`Créer un lien vers ${stage.label}`}
                      >
                        <span>in</span>
                      </button>
                      <button
                        type="button"
                        onClick={() => setSelectedStageId(stage.id)}
                        className="production-stage-card"
                      >
                        <span className="production-stage-card-top">
                          <span className="production-stage-index">
                            {String(index + 1).padStart(2, "0")}
                          </span>
                          <span
                            className={`production-stage-status ${stage.done ? "done" : stageCompletion[stage.id] ? "ready" : "incomplete"}`}
                          >
                            {stage.done
                              ? "✓ validé"
                              : stageCompletion[stage.id]
                                ? "● prêt"
                                : `○ ${STATUS_LABELS[stage.status]}`}
                          </span>
                        </span>
                        <span className="production-stage-card-title">
                          {stage.label}
                        </span>
                        <span className="production-stage-card-description">
                          {stage.description}
                        </span>
                        <span className="production-stage-card-links">
                          <span>
                            {incomingCount} entrée{incomingCount > 1 ? "s" : ""}
                          </span>
                          <span>
                            {outgoingCount} sortie{outgoingCount > 1 ? "s" : ""}
                          </span>
                        </span>
                      </button>
                      <button
                        type="button"
                        className={`production-stage-handle production-stage-output ${pendingConnectionSourceId === stage.id ? "armed" : ""}`}
                        onClick={() => selectConnectionSource(stage.id)}
                        aria-label={`Créer un lien depuis ${stage.label}`}
                      >
                        <span>out</span>
                      </button>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
          <div className="production-canvas-footer">
            <span>
              <strong>
                {pendingConnectionSourceId
                  ? "Connexion en attente :"
                  : "Graphe libre :"}
              </strong>{" "}
              {pendingConnectionSourceId
                ? "choisis une entrée cible"
                : `${project.connections.length} lignes entre les étapes`}{" "}
              {selectedConnectionId ? " · ligne sélectionnée" : ""}
            </span>
            <div className="production-canvas-footer-actions">
              {selectedConnectionId ? (
                <button type="button" onClick={removeSelectedConnection}>
                  Supprimer la ligne ×
                </button>
              ) : null}
              <button type="button" onClick={() => downloadPack("md")}>
                Télécharger le pack .md →
              </button>
            </div>
          </div>
        </section>

        <aside
          className="production-inspector"
          aria-label="Inspecteur de production"
        >
          <Inspector
            project={project}
            stage={selectedStage}
            asset={selectedAsset}
            stageReady={stageCompletion[selectedStage.id]}
            nicheOptions={libraryNiches}
            contentTypeOptions={libraryTypes}
            copied={copied}
            onProjectUpdate={updateProject}
            onAssetUpdate={updateAsset}
            onSceneUpdate={updateScene}
            onNavigate={onNavigate}
            onAssetSelect={(assetId) => {
              setSelectedAssetId(assetId);
              setSelectedStageId("prompts");
            }}
            onCopyPrompt={copyCurrentPrompt}
            onValidate={validateStage}
            onOpenExternal={(destination) => {
              window.open(destination, "_blank", "noopener,noreferrer");
              setNotice(
                "Passage externe ouvert manuellement dans un nouvel onglet.",
              );
            }}
          />
        </aside>
      </div>

      {notice ? (
        <div className="production-notice" role="status">
          <span>i</span>
          <p>{notice}</p>
          <button
            type="button"
            onClick={() => setNotice(null)}
            aria-label="Fermer le message"
          >
            ×
          </button>
        </div>
      ) : null}
    </section>
  );
}

function Inspector({
  project,
  stage,
  asset,
  stageReady,
  nicheOptions,
  contentTypeOptions,
  copied,
  onProjectUpdate,
  onAssetUpdate,
  onSceneUpdate,
  onNavigate,
  onAssetSelect,
  onCopyPrompt,
  onValidate,
  onOpenExternal,
}: {
  project: ContentProductionProject;
  stage: ProductionStage;
  asset?: ProductionAsset;
  stageReady: boolean;
  nicheOptions: string[];
  contentTypeOptions: string[];
  copied: boolean;
  onProjectUpdate: (patch: Partial<ContentProductionProject>) => void;
  onAssetUpdate: (assetId: string, patch: Partial<ProductionAsset>) => void;
  onSceneUpdate: (sceneId: string, patch: Partial<ProductionScene>) => void;
  onNavigate?: (next: Partial<StudioRoute>) => void;
  onAssetSelect: (assetId: string) => void;
  onCopyPrompt: () => void;
  onValidate: () => void;
  onOpenExternal: (destination: string) => void;
}) {
  return (
    <div className="production-inspector-inner">
      <div className="production-inspector-heading">
        <div>
          <span className="production-kicker">
            INSPECTEUR · {String(stage.id).toUpperCase()}
          </span>
          <h2>{stage.label}</h2>
        </div>
        <span
          className={`production-inspector-state ${stage.done ? "done" : stageReady ? "ready" : "incomplete"}`}
        >
          {stage.done ? "VALIDÉ" : stageReady ? "PRÊT" : "À COMPLÉTER"}
        </span>
      </div>
      <p className="production-inspector-description">
        {stage.description}{" "}
        {stage.humanGate
          ? "Cette étape demande une validation humaine."
          : "Les champs obligatoires déterminent sa disponibilité."}
      </p>

      {stage.id === "idea" ? (
        <IdeaInspector project={project} onUpdate={onProjectUpdate} />
      ) : null}
      {stage.id === "niche" ? (
        <NicheInspector
          project={project}
          options={nicheOptions}
          onUpdate={onProjectUpdate}
        />
      ) : null}
      {stage.id === "type" ? (
        <TypeInspector
          project={project}
          options={contentTypeOptions}
          onUpdate={onProjectUpdate}
        />
      ) : null}
      {stage.id === "rights" ? (
        <RightsInspector project={project} onUpdate={onProjectUpdate} />
      ) : null}
      {stage.id === "brief" ? (
        <BriefInspector project={project} onUpdate={onProjectUpdate} />
      ) : null}
      {stage.id === "script" ? (
        <ScriptInspector
          project={project}
          onUpdate={onProjectUpdate}
          onSceneUpdate={onSceneUpdate}
          onNavigate={onNavigate}
        />
      ) : null}
      {stage.id === "prompts" ? (
        <PromptsInspector
          project={project}
          asset={asset}
          onAssetUpdate={onAssetUpdate}
          onAssetSelect={onAssetSelect}
          onCopyPrompt={onCopyPrompt}
          copied={copied}
        />
      ) : null}
      {stage.id === "images" ? (
        <ImagesInspector project={project} onAssetSelect={onAssetSelect} />
      ) : null}
      {stage.id === "animation" ? (
        <AnimationInspector project={project} onUpdate={onProjectUpdate} />
      ) : null}
      {stage.id === "voice" ? (
        <VoiceInspector project={project} onUpdate={onProjectUpdate} />
      ) : null}
      {stage.id === "capcut" ? (
        <CapcutInspector
          project={project}
          onUpdate={onProjectUpdate}
          onOpenExternal={onOpenExternal}
        />
      ) : null}
      {stage.id === "quality" ? (
        <QualityInspector project={project} onUpdate={onProjectUpdate} />
      ) : null}
      {stage.id === "publication" ? (
        <PublicationInspector project={project} onUpdate={onProjectUpdate} />
      ) : null}

      <div className="production-inspector-gate">
        <div>
          <strong>
            {stage.humanGate ? "Validation humaine" : "Passage d’étape"}
          </strong>
          <small>
            {stage.done
              ? "Cette étape est verrouillée comme validée. Tu peux la remettre en contrôle."
              : stageReady
                ? "Les éléments obligatoires sont remplis."
                : "Complète les éléments obligatoires pour activer la validation."}
          </small>
        </div>
        <button
          className="production-button production-button-dark"
          type="button"
          onClick={onValidate}
          disabled={!stageReady && !stage.done}
        >
          {stage.done
            ? "Remettre en contrôle"
            : stage.humanGate
              ? "Valider humainement"
              : "Valider l’étape"}
          <span>→</span>
        </button>
      </div>
    </div>
  );
}

function IdeaInspector({
  project,
  onUpdate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Titre de travail"
        value={project.title}
        onChange={(value) => onUpdate({ title: value })}
      />
      <Field
        label="Angle / idée"
        value={project.promise}
        onChange={(value) => onUpdate({ promise: value })}
        multiline
        note="Le titre peut évoluer ; l’angle doit rester compréhensible en une phrase."
      />
    </div>
  );
}

function NicheInspector({
  project,
  options,
  onUpdate,
}: {
  project: ContentProductionProject;
  options: string[];
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <SelectField
        label="Niche"
        value={project.niche}
        options={options}
        onChange={(value) => onUpdate({ niche: value })}
      />
      <Field
        label="Ligne éditoriale"
        value={project.editorialLine}
        onChange={(value) => onUpdate({ editorialLine: value })}
        note="Ex. bricolage et artisanat, IA pratique, projet numérique…"
      />
      <SelectField
        label="Rôle"
        value={project.role}
        options={["cœur", "adjacent", "expérimentation"]}
        onChange={(value) => onUpdate({ role: value as ProductionRole })}
      />
    </div>
  );
}

function TypeInspector({
  project,
  options,
  onUpdate,
}: {
  project: ContentProductionProject;
  options: string[];
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <SelectField
        label="Type de contenu"
        value={project.contentType}
        options={options}
        onChange={(value) => onUpdate({ contentType: value })}
      />
      <SelectField
        label="Format"
        value={project.format}
        options={PRODUCTION_FORMATS}
        onChange={(value) => onUpdate({ format: value })}
      />
      <Field
        label="Style de production"
        value={project.style}
        onChange={(value) => onUpdate({ style: value })}
      />
    </div>
  );
}

function RightsInspector({
  project,
  onUpdate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Référence / provenance"
        value={project.referenceUrl}
        onChange={(value) => onUpdate({ referenceUrl: value })}
        note="URL, note de recherche ou mention explicite d’une création originale."
      />
      <SelectField
        label="Statut des droits"
        value={project.rights}
        options={Object.keys(RIGHTS_LABELS) as RightsChoice[]}
        optionLabels={RIGHTS_LABELS}
        onChange={(value) => onUpdate({ rights: value as RightsChoice })}
      />
      <Field
        label="Preuve ou note de licence"
        value={project.rightsNote}
        onChange={(value) => onUpdate({ rightsNote: value })}
        multiline
      />
    </div>
  );
}

function BriefInspector({
  project,
  onUpdate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Public cible"
        value={project.audience}
        onChange={(value) => onUpdate({ audience: value })}
        multiline
      />
      <Field
        label="Promesse"
        value={project.promise}
        onChange={(value) => onUpdate({ promise: value })}
        multiline
        note="Ce que le spectateur doit comprendre ou ressentir après la vidéo."
      />
    </div>
  );
}

function ScriptInspector({
  project,
  onUpdate,
  onSceneUpdate,
  onNavigate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
  onSceneUpdate: (sceneId: string, patch: Partial<ProductionScene>) => void;
  onNavigate?: (next: Partial<StudioRoute>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Script de travail"
        value={project.script}
        onChange={(value) => onUpdate({ script: value })}
        multiline
      />
      <Field
        label="Storyboard / structure"
        value={project.storyboardNote}
        onChange={(value) => onUpdate({ storyboardNote: value })}
        multiline
        note="Les fonctions de scène servent à raccorder image, narration et montage."
      />
      <div className="production-mini-scenes">
        <span className="production-field-label">SCÈNES</span>
        {project.scenes.map((scene) => (
          <label key={scene.id}>
            <span>{String(scene.order).padStart(2, "0")}</span>
            <input
              value={scene.title}
              onChange={(event) =>
                onSceneUpdate(scene.id, { title: event.target.value })
              }
            />
            <em>{scene.function}</em>
          </label>
        ))}
      </div>
      {onNavigate ? (
        <button
          type="button"
          className="production-button"
          onClick={() => onNavigate({ environment: "operations", projectId: project.projectId })}
        >
          Gérer les scènes, images et essais →
        </button>
      ) : (
        <a
          className="production-button"
          href={`/v2/dola?projectId=${project.projectId}`}
        >
          Gérer les scènes, images et essais →
        </a>
      )}
    </div>
  );
}

function PromptsInspector({
  project,
  asset,
  onAssetUpdate,
  onAssetSelect,
  onCopyPrompt,
  copied,
}: {
  project: ContentProductionProject;
  asset?: ProductionAsset;
  onAssetUpdate: (assetId: string, patch: Partial<ProductionAsset>) => void;
  onAssetSelect: (assetId: string) => void;
  onCopyPrompt: () => void;
  copied: boolean;
}) {
  const scene = project.scenes.find((item) => item.id === asset?.sceneId);
  return (
    <div className="production-inspector-fields">
      <div
        className="production-asset-tabs"
        aria-label="Images et prompts vidéo"
      >
        {project.assets.map((item) => (
          <button
            key={item.id}
            type="button"
            className={item.id === asset?.id ? "active" : ""}
            onClick={() => onAssetSelect(item.id)}
          >
            <span>{item.fileName.replace(/\.(?:png|webp)$/i, "")}</span>
            <small>{item.status}</small>
          </button>
        ))}
      </div>
      {asset ? (
        <>
          <div className="production-asset-preview">
            <Image
              src={asset.src}
              alt={`Aperçu de ${asset.fileName}`}
              width={76}
              height={100}
            />
            <div>
              <strong>{asset.fileName}</strong>
              <small>
                {scene?.title || "Scène non liée"} · {asset.version}
              </small>
            </div>
          </div>
          <div className="production-prompt-continuity-note">
            <strong>CONTINUITÉ ACTIVE</strong>
            <span>
              Le prompt décrit l’action, la caméra et la transition vers l’image
              suivante.
            </span>
          </div>
          <Field
            label="Scène liée"
            value={scene?.title || ""}
            onChange={() => undefined}
            readOnly
          />
          <Field
            label="Prompt vidéo à copier"
            value={asset.prompt}
            onChange={(value) =>
              onAssetUpdate(asset.id, {
                prompt: value,
                status: isDocumentedPrompt(value)
                  ? "à vérifier"
                  : "à documenter",
              })
            }
            multiline
            rows={14}
            note="Prompt autonome à copier avec l’image affichée. Précise personnages, objets, actions minutées, caméra, continuité, physique et éléments interdits."
          />
          <div className="production-inline-fields">
            <Field
              label="Version"
              value={asset.version}
              onChange={(value) => onAssetUpdate(asset.id, { version: value })}
            />
            <SelectField
              label="Statut"
              value={asset.status}
              options={ASSET_STATUS_OPTIONS}
              onChange={(value) =>
                onAssetUpdate(asset.id, { status: value as AssetStatus })
              }
            />
          </div>
          <Field
            label="Générateur de l’image"
            value={asset.generator}
            onChange={(value) => onAssetUpdate(asset.id, { generator: value })}
          />
          <Field
            label="Image de référence"
            value={asset.referenceAssetId}
            onChange={(value) =>
              onAssetUpdate(asset.id, { referenceAssetId: value })
            }
          />
          <button
            className="production-button production-button-outline production-wide-button"
            type="button"
            onClick={onCopyPrompt}
          >
            {copied ? "Prompt copié ✓" : "Copier le prompt vidéo"}
          </button>
        </>
      ) : (
        <EmptyInspector label="Aucune image sélectionnée." />
      )}
    </div>
  );
}

function ImagesInspector({
  project,
  onAssetSelect,
}: {
  project: ContentProductionProject;
  onAssetSelect: (assetId: string) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <p className="production-inspector-callout">
        <strong>{project.assets.length} images dans le registre.</strong> La
        génération est terminée, mais la validation demande une vérification
        humaine de la cohérence et de la provenance.
      </p>
      <div className="production-image-list">
        {project.assets.map((asset) => (
          <button
            type="button"
            key={asset.id}
            onClick={() => onAssetSelect(asset.id)}
          >
            <Image
              src={asset.src}
              alt={`Aperçu de ${asset.fileName}`}
              width={70}
              height={90}
            />
            <span>
              <strong>{asset.fileName}</strong>
              <small>
                {asset.status} · {asset.version}
              </small>
            </span>
            <i>→</i>
          </button>
        ))}
      </div>
    </div>
  );
}

function AnimationInspector({
  project,
  onUpdate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Plan d’animation manuelle"
        value={project.animationNote}
        onChange={(value) => onUpdate({ animationNote: value })}
        multiline
        note="Les clips image-vers-vidéo seront générés quelques secondes à la fois dans le navigateur, puis contrôlés humainement."
      />
      <div className="production-external-card">
        <span>OUTIL VIDÉO · PASSAGE MANUEL</span>
        <strong>Choisir une image, copier son prompt</strong>
        <small>
          Retourne dans l’étape « Prompts » pour afficher clairement chaque
          image et copier le prompt vidéo associé.
        </small>
      </div>
    </div>
  );
}

function VoiceInspector({
  project,
  onUpdate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Voix et sous-titres"
        value={project.voiceNote}
        onChange={(value) => onUpdate({ voiceNote: value })}
        multiline
      />
      <div className="production-todo-list">
        <span className="production-field-label">À RELIRE AVANT MONTAGE</span>
        {PRODUCTION_VOICE_CHECKS.map((label) => (
          <label key={label}>
            <input
              type="checkbox"
              checked={Boolean(project.voiceChecks[label])}
              onChange={(event) =>
                onUpdate({
                  voiceChecks: {
                    ...project.voiceChecks,
                    [label]: event.target.checked,
                  },
                })
              }
            />{" "}
            <span>{label}</span>
          </label>
        ))}
      </div>
    </div>
  );
}

function CapcutInspector({
  project,
  onUpdate,
  onOpenExternal,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
  onOpenExternal: (destination: string) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Plan de montage CapCut"
        value={project.capcutNote}
        onChange={(value) => onUpdate({ capcutNote: value })}
        multiline
      />
      <div className="production-external-card capcut">
        <span>CAPCUT · MONTAGE FINAL</span>
        <strong>Assembler manuellement le 9:16</strong>
        <small>
          Le canvas fournit le pack ; le montage, les transitions et l’export
          restent dans CapCut.
        </small>
        <button
          type="button"
          onClick={() => onOpenExternal("https://www.capcut.com/")}
        >
          Ouvrir CapCut ↗
        </button>
      </div>
    </div>
  );
}

function QualityInspector({
  project,
  onUpdate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <p className="production-inspector-callout">
        <strong>Contrôle avant publication.</strong> Chaque case doit être
        confirmée par une relecture humaine du fichier final.
      </p>
      <div className="production-todo-list production-quality-list">
        {Object.entries(project.qualityChecks).map(([label, checked]) => (
          <label key={label}>
            <input
              type="checkbox"
              checked={checked}
              onChange={(event) =>
                onUpdate({
                  qualityChecks: {
                    ...project.qualityChecks,
                    [label]: event.target.checked,
                  },
                })
              }
            />{" "}
            <span>{label}</span>
          </label>
        ))}
      </div>
    </div>
  );
}

function PublicationInspector({
  project,
  onUpdate,
}: {
  project: ContentProductionProject;
  onUpdate: (patch: Partial<ContentProductionProject>) => void;
}) {
  return (
    <div className="production-inspector-fields">
      <Field
        label="Canal de publication"
        value={project.publicationChannel}
        onChange={(value) => onUpdate({ publicationChannel: value })}
      />
      <Field
        label="URL publiée"
        value={project.publicationUrl}
        onChange={(value) => onUpdate({ publicationUrl: value })}
      />
      <Field
        label="Note de publication"
        value={project.publicationNote}
        onChange={(value) => onUpdate({ publicationNote: value })}
        multiline
        note="Publication manuelle après contrôle qualité. Aucun envoi automatique."
      />
    </div>
  );
}

function Field({
  label,
  value,
  onChange,
  multiline = false,
  note,
  readOnly = false,
  rows = 4,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  multiline?: boolean;
  note?: string;
  readOnly?: boolean;
  rows?: number;
}) {
  return (
    <label className="production-field">
      <span>{label}</span>
      {multiline ? (
        <textarea
          value={value}
          onChange={(event) => onChange(event.target.value)}
          readOnly={readOnly}
          rows={rows}
        />
      ) : (
        <input
          value={value}
          onChange={(event) => onChange(event.target.value)}
          readOnly={readOnly}
        />
      )}
      {note ? <small>{note}</small> : null}
    </label>
  );
}

function SelectField<T extends string>({
  label,
  value,
  options,
  onChange,
  optionLabels,
}: {
  label: string;
  value: T;
  options: readonly T[];
  onChange: (value: T) => void;
  optionLabels?: Record<T, string>;
}) {
  return (
    <label className="production-field">
      <span>{label}</span>
      <select
        value={value}
        onChange={(event) => onChange(event.target.value as T)}
      >
        {options.map((option) => (
          <option key={option} value={option}>
            {optionLabels?.[option] || option}
          </option>
        ))}
      </select>
    </label>
  );
}

function EmptyInspector({ label }: { label: string }) {
  return (
    <div className="production-empty-inspector">
      <span>◇</span>
      <p>{label}</p>
    </div>
  );
}

function Metric({
  value,
  label,
  tone,
}: {
  value: string;
  label: string;
  tone: string;
}) {
  return (
    <div className={`production-metric ${tone}`}>
      <strong>{value}</strong>
      <span>{label}</span>
    </div>
  );
}

type WorkflowOverviewProps = {
  project: ContentProductionProject;
  stageCompletion: Record<ProductionStageId, boolean>;
  selectedStageId: ProductionStageId;
  onSelectStage: (stageId: ProductionStageId) => void;
};

type WorkflowMilestone = {
  id: string;
  number: string;
  title: string;
  description: string;
  stageId: ProductionStageId;
  stageIds: ProductionStageId[];
  tone: "warm" | "lavender" | "blue" | "green" | "peach" | "ink";
};

const WORKFLOW_MILESTONES: WorkflowMilestone[] = [
  {
    id: "reference",
    number: "01",
    title: "Vidéo de référence",
    description: "Lien, fichier et analyse du style",
    stageId: "rights",
    stageIds: ["rights"],
    tone: "warm",
  },
  {
    id: "niche",
    number: "02",
    title: "Choix de la niche",
    description: "Audience, idée et objectif",
    stageId: "niche",
    stageIds: ["niche", "type"],
    tone: "lavender",
  },
  {
    id: "prompts",
    number: "03",
    title: "Prompts + références",
    description: "Consignes éditables et continuité",
    stageId: "prompts",
    stageIds: ["brief", "script", "prompts"],
    tone: "blue",
  },
  {
    id: "images",
    number: "04",
    title: "Images générées",
    description: "Assets, versions et provenance",
    stageId: "images",
    stageIds: ["images"],
    tone: "green",
  },
  {
    id: "animation",
    number: "05",
    title: "Images animées",
    description: "Mouvement, durée et résultat",
    stageId: "animation",
    stageIds: ["animation"],
    tone: "peach",
  },
  {
    id: "montage",
    number: "06",
    title: "Montage final",
    description: "Clips, texte, musique et export",
    stageId: "capcut",
    stageIds: ["voice", "capcut", "quality", "publication"],
    tone: "ink",
  },
];

function WorkflowOverview({
  project,
  stageCompletion,
  selectedStageId,
  onSelectStage,
}: WorkflowOverviewProps) {
  return (
    <section
      className="production-workflow-overview"
      aria-labelledby="workflow-overview-title"
    >
      <div className="production-overview-heading">
        <div>
          <span className="production-kicker">VUE PROJET · TRAÇABILITÉ</span>
          <h2 id="workflow-overview-title">De la référence à l’export.</h2>
          <p>
            Une carte lisible pour suivre chaque passage important. Ouvre une
            étape pour retrouver ses notes, ses fichiers et les prompts qui
            l’ont produite.
          </p>
        </div>
        <div className="production-trace-chip">
          <span>CHAÎNE ACTIVE</span>
          <strong>6 repères · {project.assets.length} images liées</strong>
        </div>
      </div>

      <div className="production-overview-flow">
        {WORKFLOW_MILESTONES.map((milestone, index) => {
          const status = getOverviewStatus(milestone, project, stageCompletion);
          const previewAssets = overviewAssets(milestone.id, project.assets);
          return (
            <div className="production-overview-flow-item" key={milestone.id}>
              <button
                type="button"
                className={`production-overview-card ${milestone.tone} ${selectedStageId === milestone.stageId ? "selected" : ""}`}
                onClick={() => onSelectStage(milestone.stageId)}
                aria-label={`Ouvrir l’étape ${milestone.title}`}
              >
                <span className="production-overview-card-head">
                  <span className="production-overview-number">
                    {milestone.number}
                  </span>
                  <span className={`production-overview-status ${status.kind}`}>
                    {status.label}
                  </span>
                </span>
                <span className="production-overview-card-title">
                  {milestone.title}
                </span>
                <span className="production-overview-card-description">
                  {milestone.description}
                </span>
                <OverviewPreview
                  milestoneId={milestone.id}
                  assets={previewAssets}
                  project={project}
                />
                <span className="production-overview-card-foot">
                  <span>{overviewMeta(milestone.id, project)}</span>
                  <span className="production-overview-open">ouvrir →</span>
                </span>
              </button>
              {index < WORKFLOW_MILESTONES.length - 1 ? (
                <span
                  className="production-overview-connector"
                  aria-hidden="true"
                >
                  →
                </span>
              ) : null}
            </div>
          );
        })}
      </div>

      <div className="production-trace-footer">
        <span className="production-trace-path">
          <i /> référence <b>→</b> idée <b>→</b> prompt <b>→</b> image <b>→</b>{" "}
          animation <b>→</b> montage
        </span>
        <span>
          Les liens détaillés restent éditables dans le canvas ci-dessous.
        </span>
      </div>
    </section>
  );
}

function OverviewPreview({
  milestoneId,
  assets,
  project,
}: {
  milestoneId: string;
  assets: ProductionAsset[];
  project: ContentProductionProject;
}) {
  if (milestoneId === "prompts") {
    return (
      <span className="production-overview-prompt-preview">
        <i />
        <i />
        <i />
        <small>
          {truncate(project.assets[0]?.prompt || "Prompt à documenter…", 82)}
        </small>
      </span>
    );
  }
  if (milestoneId === "niche") {
    return (
      <span className="production-overview-niche-preview">
        <b>{project.niche.slice(0, 1).toUpperCase()}</b>
        <span>
          <strong>{project.niche}</strong>
          <small>{project.audience}</small>
        </span>
      </span>
    );
  }
  if (!assets.length)
    return (
      <span className="production-overview-empty-preview">
        Aucun asset lié pour l’instant
      </span>
    );
  return (
    <span className={`production-overview-image-preview ${milestoneId}`}>
      {assets.slice(0, milestoneId === "montage" ? 3 : 2).map((asset) => (
        <Image key={asset.id} src={asset.src} alt="" width={82} height={92} />
      ))}
      {milestoneId === "animation" ? (
        <span className="production-overview-play" aria-hidden="true">
          ▶
        </span>
      ) : null}
    </span>
  );
}

function getOverviewStatus(
  milestone: WorkflowMilestone,
  project: ContentProductionProject,
  stageCompletion: Record<ProductionStageId, boolean>,
) {
  const stages = project.stages.filter((stage) =>
    milestone.stageIds.includes(stage.id),
  );
  if (stages.length > 0 && stages.every((stage) => stage.done))
    return { kind: "done", label: "Validé" };
  if (stages.length > 0 && stages.every((stage) => stageCompletion[stage.id]))
    return { kind: "ready", label: "Prêt" };
  if (stages.some((stage) => stage.done || stageCompletion[stage.id]))
    return { kind: "progress", label: "En cours" };
  return { kind: "todo", label: "À faire" };
}

function overviewAssets(milestoneId: string, assets: ProductionAsset[]) {
  if (
    milestoneId === "reference" ||
    milestoneId === "images" ||
    milestoneId === "animation" ||
    milestoneId === "montage"
  )
    return assets;
  return [];
}

function overviewMeta(milestoneId: string, project: ContentProductionProject) {
  if (milestoneId === "reference")
    return project.rights === "creation-originale"
      ? "Création originale"
      : RIGHTS_LABELS[project.rights];
  if (milestoneId === "niche") return project.contentType;
  if (milestoneId === "prompts")
    return `${project.assets.length} prompts à suivre`;
  if (milestoneId === "images")
    return `${project.assets.filter((asset) => asset.status === "validée").length}/${project.assets.length} validées`;
  if (milestoneId === "animation")
    return project.animationNote ? "Plan image → vidéo" : "Plan à préparer";
  return project.format;
}

function truncate(value: string, length: number) {
  const normalized = value.replace(/\s+/g, " ").trim();
  return normalized.length > length
    ? `${normalized.slice(0, length - 1)}…`
    : normalized;
}

const getStageCompletion = stageReadiness;

function isDocumentedPrompt(prompt: string) {
  const normalized = prompt.trim().toLocaleLowerCase();
  return (
    Boolean(normalized) &&
    !normalized.includes("prompt exact non enregistré") &&
    !normalized.includes("à documenter avant")
  );
}

function readStoredStringArray(value: string | null): string[] {
  if (!value) return [];
  try {
    const parsed = JSON.parse(value) as unknown;
    return Array.isArray(parsed)
      ? parsed.filter(
          (item): item is string =>
            typeof item === "string" && item.trim().length > 0,
        )
      : [];
  } catch {
    return [];
  }
}

function graphConnectionPath(
  sourceStageId: ProductionStageId,
  targetStageId: ProductionStageId,
  connections: ContentProductionProject["connections"],
  connectionId: string,
): string {
  const source = GRAPH_POSITIONS[sourceStageId];
  const target = GRAPH_POSITIONS[targetStageId];
  const outgoing = connections.filter(
    (connection) => connection.sourceStageId === sourceStageId,
  );
  const incoming = connections.filter(
    (connection) => connection.targetStageId === targetStageId,
  );
  const outgoingIndex = Math.max(
    0,
    outgoing.findIndex((connection) => connection.id === connectionId),
  );
  const incomingIndex = Math.max(
    0,
    incoming.findIndex((connection) => connection.id === connectionId),
  );
  const startX = source.x + GRAPH_NODE_WIDTH;
  const startY =
    source.y +
    GRAPH_NODE_HEIGHT / 2 +
    graphFanOffset(outgoing.length, outgoingIndex);
  const endX = target.x;
  const endY =
    target.y +
    GRAPH_NODE_HEIGHT / 2 +
    graphFanOffset(incoming.length, incomingIndex);
  const direction = endX >= startX ? 1 : -1;
  const bend = Math.max(46, Math.min(126, Math.abs(endX - startX) * 0.42));
  return `M ${startX} ${startY} C ${startX + bend * direction} ${startY}, ${endX - bend * direction} ${endY}, ${endX} ${endY}`;
}

function graphFanOffset(count: number, index: number): number {
  if (count <= 1 || index < 0) return 0;
  const spacing = count >= 4 ? 16 : 20;
  return (index - (count - 1) / 2) * spacing;
}

function statusForStage(stageId: ProductionStageId): ProductionStage["status"] {
  if (stageId === "idea") return "idee";
  if (stageId === "brief") return "brief";
  if (stageId === "images") return "genere";
  return "a-verifier";
}

function statusAfterValidation(
  stageId: ProductionStageId,
): ProductionStage["status"] {
  if (stageId === "publication") return "publie";
  if (stageId === "capcut") return "monte";
  return "valide";
}

function reconcileProject(
  project: ContentProductionProject,
): ContentProductionProject {
  const completion = getStageCompletion(project);
  return {
    ...project,
    stages: project.stages.map((stage) =>
      stage.done && !completion[stage.id]
        ? {
            ...stage,
            done: false,
            humanValidated: false,
            status: statusForStage(stage.id),
          }
        : stage,
    ),
  };
}

function slugify(value: string) {
  return (
    value
      .toLocaleLowerCase()
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "")
      .slice(0, 42) || "projet-video"
  );
}

function projectToMarkdown(project: ContentProductionProject) {
  const stageLines = project.stages
    .map(
      (stage, index) =>
        `${index + 1}. [${stage.done ? "x" : " "}] ${stage.label} — ${stage.done ? "validé" : STATUS_LABELS[stage.status]}`,
    )
    .join("\n");
  const sceneLines = project.scenes
    .map(
      (scene) =>
        `| ${scene.order} | ${scene.title} | ${scene.function} | ${scene.duration} |`,
    )
    .join("\n");
  const assetLines = project.assets
    .map(
      (asset) =>
        `- [${asset.status === "validée" ? "x" : " "}] ${asset.fileName} · ${asset.sceneId} · ${asset.generator} · ${asset.version}\n  - Prompt : ${asset.prompt}\n  - Référence : ${asset.referenceAssetId || "aucune"}`,
    )
    .join("\n");
  const voiceCheckLines = PRODUCTION_VOICE_CHECKS.map(
    (label) => `- [${project.voiceChecks[label] ? "x" : " "}] ${label}`,
  ).join("\n");
  return `# Content Production Studio — ${project.title}\n\n> Projet : ${project.projectId}\n> Format : ${project.format}\n> Mise à jour : ${project.updatedAt}\n\n## Classification\n\n- Niche : ${project.niche}\n- Ligne éditoriale : ${project.editorialLine}\n- Rôle : ${project.role}\n- Type : ${project.contentType}\n- Style : ${project.style}\n- Public : ${project.audience}\n- Promesse : ${project.promise}\n\n## Référence et droits\n\n- Provenance : ${project.referenceUrl}\n- Statut : ${RIGHTS_LABELS[project.rights]}\n- Note : ${project.rightsNote}\n\n## Parcours\n\n${stageLines}\n\n## Script\n\n${project.script}\n\n## Storyboard\n\n${project.storyboardNote}\n\n| # | Scène | Fonction | Durée |\n| --- | --- | --- | --- |\n${sceneLines}\n\n## Registre assets / prompts\n\n${assetLines}\n\n## Passages manuels\n\n- Animation vidéo : ${project.animationNote}\n- Voix et sous-titres : ${project.voiceNote}\n${voiceCheckLines}\n- CapCut : ${project.capcutNote}\n- Publication : ${project.publicationChannel} — ${project.publicationNote}\n`;
}
