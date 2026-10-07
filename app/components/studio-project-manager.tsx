"use client";

import { useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  linkedCapCutDraftIds,
  makeBlankProductionProject,
  PRODUCTION_FORMATS,
  type ContentProductionProject,
} from "../domain/content-production";
import { AI_SOURCE_LABELS, createProductionIntent, createProductionPlan, EXISTING_SOURCE_LABELS, PRODUCTION_OBJECTIVE_LABELS, PRODUCTION_OBJECTIVES, requiredOperationsForObjective, type ProductionIntent } from "../domain/production-intent";
import { AI_SOURCE_DETAILS, EXISTING_SOURCE_DETAILS, MEDIA_TREATMENTS, MEDIA_TREATMENT_LABELS } from "../domain/content-media";
import { useAppDispatch } from "../store/hooks";
import { useCreateEmptyCapcutProjectMutation, useCreateCanonicalProjectMutation, useProjectRegistryAuditQuery, type CapCutInventory, type EmptyCapcutProject, type ProjectRegistryAudit } from "../store/api";
import { flushWorkspaceDocument, saveProject, upsertProject } from "../store/workspace-thunks";
import ProductionPlanPreview from "./production-plan-preview";

type ProjectManagerProps = {
  projects: ContentProductionProject[];
  activeProjectId: string;
  open: boolean;
  startInCreateMode?: boolean;
  initialFilter?: ProjectFilter;
  initialTitle?: string;
  capcutInventory?: CapCutInventory;
  onClose: () => void;
  onSelect: (projectId: string, capcutDraftId?: string) => void;
};

type ProjectFilter = "active" | "archived";
type ProjectViewMode = "grid" | "list";
type CreationMode = "existing" | "empty";
const CREATE_STEPS = ["Titre", "Objectif", "Sources", "Opérations", "Sortie & plan", "CapCut"] as const;

function initialProductionIntent(): ProductionIntent {
  const objective = "custom" as const;
  return {
    version: 1,
    objective,
    customObjective: "",
    sources: { status: "unknown", existingDetails: [], aiDetails: [] },
    operations: [],
    targetDurationSeconds: null,
  };
}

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

function originBadge(classification: ContentProductionProject["classificationSummary"]["classification"]) {
  return classification === "unclassified" ? "unclassified" : classification;
}

function originLabel(classification: ContentProductionProject["classificationSummary"]["classification"], unclassifiedCount: number) {
  const label = classification === "reused" ? "Réutilisé" : classification === "hybrid" ? "Hybride" : classification === "original" ? "Original" : "À classer";
  return classification !== "unclassified" && unclassifiedCount > 0 ? `${label} · ${unclassifiedCount} à classer` : label;
}

function projectRegistryBlockMessage(audit: ProjectRegistryAudit | undefined, unavailable: boolean) {
  if (unavailable) {
    return "Le contrôle du registre est indisponible. Le dernier état connu est conservé à titre indicatif; les changements d’identité restent suspendus.";
  }
  if (!audit) return unavailable
    ? "Le registre partagé n’a pas pu être vérifié. Les changements d’identité restent suspendus."
    : "Vérification de la parité du registre en cours…";
  if (audit.status === "divergent") {
    return audit.unavailable.length
      ? "Un écart est confirmé, mais le contrôle est incomplet car certaines sources sont indisponibles. Consulte les détails; les changements d’identité restent suspendus."
      : "Une divergence réelle existe entre les dossiers, Studio, CapCut ou Desktop. Corrige-la avant de créer, lier ou archiver un projet.";
  }
  if (audit.status === "unverified") {
    return "Une source du registre est indisponible. La parité ne peut pas être confirmée; les changements d’identité restent suspendus.";
  }
  return audit.mutationGate.message;
}

function projectRegistryStatusLabel(audit: ProjectRegistryAudit | undefined, unavailable: boolean, fetching: boolean) {
  if (unavailable) return "Non vérifié";
  if (!audit) return fetching ? "Vérification en cours" : "En attente du contrôle";
  if (audit.status === "in_sync") return "Registres cohérents";
  if (audit.status === "divergent") return audit.unavailable.length
    ? "Écarts détectés · contrôle incomplet"
    : "Écarts détectés";
  return "Non vérifié";
}

function requestErrorMessage(error: unknown, fallback: string) {
  if (error instanceof Error && error.message.trim()) return error.message;
  if (!error || typeof error !== "object") return fallback;
  const data = (error as { data?: unknown }).data;
  if (!data || typeof data !== "object") return fallback;
  const payload = data as { error?: unknown };
  if (typeof payload.error === "string" && payload.error.trim()) return payload.error;
  if (!payload.error || typeof payload.error !== "object") return fallback;
  const message = (payload.error as { message?: unknown }).message;
  return typeof message === "string" && message.trim() ? message : fallback;
}

export default function StudioProjectManager({
  projects,
  activeProjectId,
  open,
  startInCreateMode = false,
  initialFilter = "active",
  initialTitle = "",
  capcutInventory,
  onClose,
  onSelect,
}: ProjectManagerProps) {
  const dispatch = useAppDispatch();
  const {
    data: registryAudit,
    error: registryAuditError,
    isFetching: registryAuditFetching,
    refetch: refreshRegistryAudit,
  } = useProjectRegistryAuditQuery(undefined, {
    skip: !open,
    pollingInterval: 30_000,
    refetchOnFocus: true,
    refetchOnReconnect: true,
  });
  const projectIdentityMutationsReady = !registryAuditError && !registryAuditFetching
    && registryAudit?.status === "in_sync" && registryAudit.mutationGate.ready;
  const projectCreationReady = !registryAuditError && !registryAuditFetching
    && registryAudit?.status === "in_sync" && registryAudit.mutationGate.creationReady === true;
  const projectIdentityBlockMessage = projectRegistryBlockMessage(registryAudit, Boolean(registryAuditError));
  const [filter, setFilter] = useState<ProjectFilter>(initialFilter);
  const [viewMode, setViewMode] = useState<ProjectViewMode>("grid");
  const [query, setQuery] = useState("");
  const [isCreating, setIsCreating] = useState(startInCreateMode);
  const [newProjectTitle, setNewProjectTitle] = useState(initialTitle);
  const [creationMode, setCreationMode] = useState<CreationMode>("existing");
  const [creationStep, setCreationStep] = useState(0);
  const [productionIntentDraft, setProductionIntentDraft] = useState<ProductionIntent>(initialProductionIntent);
  const [productionObjectiveChosen, setProductionObjectiveChosen] = useState(false);
  const [newFormat, setNewFormat] = useState(PRODUCTION_FORMATS[0]);
  const [newChannel, setNewChannel] = useState("");
  const [newReferenceUrl, setNewReferenceUrl] = useState("");
  const [selectedCapcutDraftId, setSelectedCapcutDraftId] = useState("");
  const [replacementProjectId, setReplacementProjectId] = useState("");
  const [detailProjectId, setDetailProjectId] = useState("");
  const [notice, setNotice] = useState("");
  const [busyProjectId, setBusyProjectId] = useState("");
  const [creationBusy, setCreationBusy] = useState(false);
  const [pendingCreatedCapcut, setPendingCreatedCapcut] = useState<EmptyCapcutProject | null>(null);
  const [lockedCreationTitle, setLockedCreationTitle] = useState<string | null>(null);
  const [createEmptyCapcutProject] = useCreateEmptyCapcutProjectMutation();
  const [createCanonicalProject] = useCreateCanonicalProjectMutation();
  const creationBusyRef = useRef(false);
  const creationAttemptRef = useRef<{ projectId: string; capcutRequestId: string; capcutRequestTitle?: string } | null>(null);
  const creationDestinationLocked = Boolean(pendingCreatedCapcut || lockedCreationTitle !== null);
  const newProjectTitleRef = useRef<HTMLInputElement>(null);
  const createStepHeadingRef = useRef<HTMLHeadingElement>(null);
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
    const timer = window.setTimeout(() => {
      if (!replacementProjectId && creationStep === 0) newProjectTitleRef.current?.focus();
      else createStepHeadingRef.current?.focus();
    }, 0);
    return () => window.clearTimeout(timer);
  }, [creationMode, creationStep, isCreating, replacementProjectId]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      // Do not unmount the manager while the final CapCut/Studio transaction
      // is in flight: doing so would discard its idempotency key and retry state.
      if (creationBusyRef.current) return;
      if (detailProjectId) {
        closeProjectDetails();
        return;
      }
      if (creationDestinationLocked && !window.confirm(pendingCreatedCapcut
        ? `Le brouillon « ${pendingCreatedCapcut.name} » existe déjà dans CapCut et restera non lié. Fermer quand même ?`
        : `Une demande de création CapCut a déjà été envoyée pour « ${lockedCreationTitle} ». Son résultat peut être incertain et un brouillon non lié peut exister. Fermer quand même ?`)) return;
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
  }, [creationDestinationLocked, detailProjectId, lockedCreationTitle, onClose, open, pendingCreatedCapcut]);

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
  const exactTitleCapcutProjects = availableCapcutProjects.filter((project) => project.name === newProjectTitle);
  const selectedExactTitleCapcutDraftId = exactTitleCapcutProjects.some((project) => project.draftId === selectedCapcutDraftId)
    ? selectedCapcutDraftId
    : exactTitleCapcutProjects[0]?.draftId || "";

  async function createProject(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setNotice("");
    if (!replacementProjectId && creationStep < CREATE_STEPS.length - 1) {
      if (creationStep === 0 && (!newProjectTitle.trim() || newProjectTitle !== newProjectTitle.trim() || newProjectTitle.length > 120)) {
        setNotice("Saisis le titre exact du projet (1 à 120 caractères, sans espace au début ou à la fin). Tu pourras encore le corriger avant la confirmation finale.");
        return;
      }
      if (creationStep === 1 && (!productionObjectiveChosen || (productionIntentDraft.objective === "custom" && !productionIntentDraft.customObjective.trim()))) {
        setNotice("Choisis un objectif de production ou décris un objectif personnalisé avant de continuer. Rien n’est prérempli à ta place.");
        return;
      }
      // Use the rendered step value rather than a functional increment so two
      // rapid submits cannot skip a wizard step.
      setCreationStep(Math.min(CREATE_STEPS.length - 1, creationStep + 1));
      return;
    }
    if (creationBusyRef.current) return;
    creationBusyRef.current = true;
    setCreationBusy(true);
    try {
      const latestAudit = await refreshRegistryAudit().unwrap();
      if (latestAudit.status !== "in_sync" || (replacementProjectId ? !latestAudit.mutationGate.ready : !latestAudit.mutationGate.creationReady)) {
        throw new Error(projectRegistryBlockMessage(latestAudit, false));
      }
      if (!replacementProjectId) {
        const { project } = await createCanonicalProject({
          title: newProjectTitle, format: newFormat, channel: newChannel.trim(), referenceUrl: newReferenceUrl.trim(),
          productionIntent: createProductionIntent(productionIntentDraft),
          ...(creationMode === "existing" ? { draftId: selectedExactTitleCapcutDraftId } : {}),
        }).unwrap();
        await dispatch(upsertProject(project)).unwrap();
        setFilter("active"); setQuery(""); setIsCreating(false); setNewProjectTitle(""); setCreationStep(0);
        creationAttemptRef.current = null; setPendingCreatedCapcut(null); setLockedCreationTitle(null);
        setNotice(`Projet « ${project.title} » créé dans le registre commun et vérifié dans Desktop.`);
        onSelect(project.projectId, project.capcutDrafts[0]?.draftId || "");
        return;
      }
      const replacement = replacementProjectId
        ? projects.find((item) => item.projectId === replacementProjectId)
        : undefined;
      if (replacementProjectId && !replacement) {
        throw new Error("Le projet Studio à remplacer n’est plus disponible. Actualise la liste avant de continuer.");
      }
      const attempt = creationAttemptRef.current || {
        projectId: replacement?.projectId || `projet-${crypto.randomUUID()}`,
        capcutRequestId: `studio-create-${crypto.randomUUID()}`,
      };
      creationAttemptRef.current = attempt;
      const projectId = attempt.projectId;
      // Validate the complete intent before making the external CapCut write.
      const confirmedIntent = replacement ? replacement.productionIntent : createProductionIntent(productionIntentDraft);
      let project: ContentProductionProject;
      if (creationMode === "existing") {
        if (!capcutInventory?.inventoryReady) throw new Error("L’inventaire CapCut local n’est pas disponible. Lance le serveur local puis actualise.");
        const selected = exactTitleCapcutProjects.find((item) => item.draftId === selectedExactTitleCapcutDraftId);
        if (!selected) throw new Error("Aucun brouillon CapCut disponible ne porte exactement le titre saisi. Choisis un brouillon vide ou corrige le titre.");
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
        } : {
          ...makeBlankProductionProject(projectId, selected.name),
          format: newFormat,
          publicationChannel: newChannel.trim(),
          referenceUrl: newReferenceUrl.trim(),
          productionIntent: confirmedIntent,
        };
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
        if (pendingCreatedCapcut && title !== pendingCreatedCapcut.name) {
          throw new Error(`Le brouillon CapCut « ${pendingCreatedCapcut.name} » a déjà été créé. Termine son association sous ce titre exact.`);
        }
        if (!pendingCreatedCapcut && attempt.capcutRequestTitle && title !== attempt.capcutRequestTitle) {
          throw new Error(`La demande CapCut précédente concernait le titre exact « ${attempt.capcutRequestTitle} ». Réessaie avec ce titre ou annule cette tentative.`);
        }
        if (!pendingCreatedCapcut) {
          attempt.capcutRequestTitle = title;
          setLockedCreationTitle(title);
        }
        const capcut = pendingCreatedCapcut || await createEmptyCapcutProject({ title, requestId: attempt.capcutRequestId }).unwrap();
        if (!pendingCreatedCapcut) {
          setPendingCreatedCapcut(capcut);
          setNewProjectTitle(capcut.name);
        }
        if (capcut.name !== title) throw new Error(`CapCut a créé le brouillon sous le titre exact « ${capcut.name} ». Réessaie avec ce titre pour terminer la liaison.`);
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
        } : {
          ...makeBlankProductionProject(projectId, capcut.name),
          format: newFormat,
          publicationChannel: newChannel.trim(),
          referenceUrl: newReferenceUrl.trim(),
          productionIntent: confirmedIntent,
        };
        project.capcutDrafts = [{
          draftId: capcut.draftId,
          label: capcut.name,
          linkedAt: new Date().toISOString(),
          relation: "created",
        }];
      }
      await dispatch(upsertProject(project)).unwrap();
      // Once upsertProject succeeds, the project and its CapCut draft are
      // queued by the existing workspace store. A remote
      // outage is a deferred sync, not a failed creation that can be retried
      // as a second CapCut project.
      creationAttemptRef.current = null;
      setPendingCreatedCapcut(null);
      setLockedCreationTitle(null);
      try {
        await dispatch(flushWorkspaceDocument({ kind: "project", id: project.projectId })).unwrap();
      } catch (syncError) {
        setFilter("active");
        setQuery("");
        setIsCreating(false);
        setReplacementProjectId("");
        setNewProjectTitle("");
        setCreationStep(0);
        setNotice(`Projet « ${project.title} » enregistré localement avec sa liaison CapCut; synchronisation en attente. Il est déjà créé : ne relance pas l’assistant. ${syncError instanceof Error ? syncError.message : ""}`.trim());
        onSelect(project.projectId, project.capcutDrafts[0]?.draftId || project.comparison?.capcutDraftId || "");
        return;
      }
      setFilter("active");
      setQuery("");
      setIsCreating(false);
      setReplacementProjectId("");
      setNewProjectTitle("");
      setCreationStep(0);
      setNotice(`${replacement ? "Projet Studio remplacé et réactivé" : "Projet Studio créé"} · lié à « ${project.capcutDrafts[0].label} ».`);
      onSelect(project.projectId, project.capcutDrafts[0]?.draftId || project.comparison?.capcutDraftId || "");
    } catch (error) {
      setNotice(requestErrorMessage(error, "La création du projet a échoué; vérifie le statut du registre avant de réessayer."));
    } finally {
      creationBusyRef.current = false;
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
      const latestAudit = await refreshRegistryAudit().unwrap();
      if (latestAudit.status !== "in_sync" || !latestAudit.mutationGate.ready) {
        throw new Error(projectRegistryBlockMessage(latestAudit, false));
      }
      await dispatch(saveProject(next)).unwrap();
      await dispatch(flushWorkspaceDocument({ kind: "project", id: project.projectId })).unwrap();
      if (isArchiving && project.projectId === activeProjectId) {
        const replacement = projects.find(
          (item) => item.projectId !== project.projectId && !item.archivedAt,
        );
        if (replacement) onSelect(replacement.projectId);
      }
      setNotice(isArchiving ? "Projet archivé dans les archives." : "Projet restauré dans les projets actifs.");
    } catch (error) {
      setNotice(requestErrorMessage(error, "Le changement du projet a échoué; vérifie le statut du registre avant de réessayer."));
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
    setCreationStep(CREATE_STEPS.length - 1);
    setIsCreating(true);
  }

  function cancelCreation() {
    if (creationBusyRef.current || creationBusy) return;
    if (creationDestinationLocked && !window.confirm(pendingCreatedCapcut
      ? `Le brouillon « ${pendingCreatedCapcut.name} » existe déjà dans CapCut et restera non lié. Fermer quand même ?`
      : `Une demande de création CapCut a déjà été envoyée pour « ${lockedCreationTitle} ». Son résultat peut être incertain et un brouillon non lié peut exister. Fermer quand même ?`)) return;
    setIsCreating(false);
    setReplacementProjectId("");
    setNewProjectTitle("");
    setCreationStep(0);
    setProductionIntentDraft(initialProductionIntent());
    setProductionObjectiveChosen(false);
    setNewFormat(PRODUCTION_FORMATS[0]);
    setNewChannel("");
    setNewReferenceUrl("");
    creationAttemptRef.current = null;
    setPendingCreatedCapcut(null);
    setLockedCreationTitle(null);
    onClose();
  }

  function changeObjective(objective: ProductionIntent["objective"]) {
    setProductionObjectiveChosen(true);
    setProductionIntentDraft((current) => {
      const previousRequired = new Set(requiredOperationsForObjective(current.objective));
      const userOperations = current.operations.filter((operation) => !previousRequired.has(operation.treatment));
      const userTreatments = new Set(userOperations.map((operation) => operation.treatment));
      const required = requiredOperationsForObjective(objective)
        .filter((treatment) => !userTreatments.has(treatment))
        .map((treatment) => ({ id: `base-${objective}-${treatment}`, treatment, note: "" }));
      return {
        ...current,
        objective,
        customObjective: objective === "custom" ? current.customObjective : "",
        operations: [...required, ...userOperations],
      };
    });
  }

  function togglePlannedSource(kind: "existingDetails" | "aiDetails", detail: string, checked: boolean) {
    setProductionIntentDraft((current) => {
      const list = current.sources[kind] as string[];
      const next = checked ? [...list, detail] : list.filter((item) => item !== detail);
      const existingDetails = kind === "existingDetails" ? next as ProductionIntent["sources"]["existingDetails"] : current.sources.existingDetails;
      const aiDetails = kind === "aiDetails" ? next as ProductionIntent["sources"]["aiDetails"] : current.sources.aiDetails;
      return { ...current, sources: { status: existingDetails.length || aiDetails.length ? "specified" : "unknown", existingDetails, aiDetails } };
    });
  }

  function moveOperation(index: number, direction: -1 | 1) {
    setProductionIntentDraft((current) => {
      const target = index + direction;
      if (target < 0 || target >= current.operations.length) return current;
      const operations = [...current.operations];
      [operations[index], operations[target]] = [operations[target], operations[index]];
      return { ...current, operations };
    });
  }

  function openProjectDetails(projectId: string, trigger: HTMLButtonElement) {
    detailTriggerRef.current = trigger;
    setDetailProjectId(projectId);
  }

  if (!open) return null;

  const targetDuration = productionIntentDraft.targetDurationSeconds;
  const durationInvalid = targetDuration !== null && (!Number.isSafeInteger(targetDuration) || targetDuration < 1 || targetDuration > 86_400);
  let productionPlanPreview = null;
  if (!durationInvalid) {
    try {
      productionPlanPreview = createProductionPlan({ intent: productionIntentDraft, format: newFormat, channel: newChannel, referenceUrl: newReferenceUrl });
    } catch {
      // The preview stays absent until required descriptions (notably “Autre”) are valid.
    }
  }

  return (
    <div
      className="studio-project-manager-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.currentTarget === event.target && !creationBusyRef.current) {
          if (isCreating) cancelCreation();
          else onClose();
        }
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
          <button type="button" className="studio-project-manager-close" onClick={() => isCreating ? cancelCreation() : onClose()} disabled={creationBusy} aria-label="Fermer le gestionnaire de projets">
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

          <section className="studio-project-manager-registry" aria-live="polite" aria-label="Synchronisation du registre de projets">
            <div>
              <strong>État des projets : {projectRegistryStatusLabel(registryAudit, Boolean(registryAuditError), registryAuditFetching)}</strong>
              <span>
                {registryAudit
                  ? [
                    `${registryAudit.canonicalRegistry.total ?? "—"} canonique`,
                    `${registryAudit.index.folderCount ?? "—"} Index`,
                    `${registryAudit.studioD1.total ?? "—"} Studio (${registryAudit.studioD1.active ?? "—"} actifs, ${registryAudit.studioD1.archived ?? "—"} archivés)`,
                    `${registryAudit.desktopSqlite.total ?? "—"} Desktop (${registryAudit.desktopSqlite.active ?? "—"} actifs, ${registryAudit.desktopSqlite.archived ?? "—"} archivés)`,
                    `${registryAudit.desktopDossiers.total ?? "—"} dossiers Desktop`,
                    `${registryAudit.capcut.linkedRegisteredDrafts ?? "—"} draftIds trouvés sur ${registryAudit.capcut.allDrafts ?? "—"} brouillons CapCut`,
                  ].join(" · ")
                  : "Les nombres seront affichés après le contrôle local."}
              </span>
              <p>{projectIdentityBlockMessage}</p>
              {registryAudit ? <small>Contrôle {registryAudit.auditId} · action {registryAudit.action} · opération identité {registryAudit.operationId || "aucune (lecture seule)"} · {new Date(registryAudit.checkedAt).toLocaleString("fr-FR")}</small> : null}
            </div>
            <button type="button" onClick={() => void refreshRegistryAudit()} disabled={registryAuditFetching}>
              {registryAuditFetching ? "Contrôle…" : "Actualiser"}
            </button>
            {registryAudit && (registryAudit.findings.length > 0 || registryAudit.unavailable.length > 0) ? (
              <details>
                <summary>Détails du contrôle ({registryAudit.findings.length + registryAudit.unavailable.length})</summary>
                <ul>
                  {registryAudit.findings.map((finding) => <li key={`finding:${finding}`}>{finding}</li>)}
                  {registryAudit.unavailable.map((item) => <li key={`unavailable:${item}`}>Non vérifié : {item}</li>)}
                </ul>
              </details>
            ) : null}
          </section>

          {isCreating ? (
            <form className={`studio-project-create-form ${replacementProjectId ? "is-replacement" : "is-guided"}`} onSubmit={createProject}>
              {!(replacementProjectId ? projectIdentityMutationsReady : projectCreationReady) ? <p id="project-identity-mutation-block" className="studio-project-create-replacement" role="alert">Création suspendue : {projectIdentityBlockMessage}</p> : null}
              {replacementProjectId ? <>
                <p className="studio-project-create-replacement">Remplacement du lien CapCut uniquement : le dossier, ses données éditoriales, ses médias et son intention de production sont conservés.</p>
                <h3 ref={createStepHeadingRef} tabIndex={-1} className="production-wizard-replacement-heading">Remplacer la destination CapCut</h3>
                <fieldset className="studio-project-create-modes">
                  <legend>Nouvelle destination CapCut</legend>
                  <label htmlFor="studio-project-mode-existing" aria-label="Lier un projet CapCut existant">
                    <input id="studio-project-mode-existing" type="radio" name="studio-project-creation-mode" checked={creationMode === "existing"} disabled={creationDestinationLocked} onChange={() => setCreationMode("existing")} />
                    <span><strong>Lier un projet CapCut existant</strong><small>Le titre doit être strictement identique à « {projects.find((item) => item.projectId === replacementProjectId)?.title} ».</small></span>
                  </label>
                  <label htmlFor="studio-project-mode-empty" aria-label="Créer un projet CapCut vide">
                    <input id="studio-project-mode-empty" type="radio" name="studio-project-creation-mode" checked={creationMode === "empty"} disabled={creationDestinationLocked} onChange={() => setCreationMode("empty")} />
                    <span><strong>Créer un projet CapCut vide</strong><small>Le brouillon sera créé uniquement après confirmation finale.</small></span>
                  </label>
                </fieldset>
                {creationMode === "existing" ? <label className="studio-project-field">
                  <span>Projet CapCut au titre exact</span>
                  <select id="studio-project-creation-existing" value={selectedAvailableCapcutDraftId} onChange={(event) => setSelectedCapcutDraftId(event.target.value)} disabled={!capcutInventory?.inventoryReady || !availableCapcutProjects.length}>
                    {!availableCapcutProjects.length ? <option value="">Aucun CapCut disponible</option> : availableCapcutProjects.map((project) => <option key={project.draftId} value={project.draftId}>{project.name} · {project.draftId.slice(0, 8)}</option>)}
                  </select>
                  <small>{capcutInventory?.inventoryReady ? "Seuls les projets non liés sont proposés; le titre exact sera revérifié avant sauvegarde." : "Actualise l’inventaire CapCut pour afficher les brouillons."}</small>
                </label> : <label className="studio-project-field">
                  <span>Nom exact conservé</span>
                  <input ref={newProjectTitleRef} value={newProjectTitle} onChange={(event) => setNewProjectTitle(event.target.value)} maxLength={120} required disabled />
                  <small>{pendingCreatedCapcut ? `Brouillon déjà créé sous « ${pendingCreatedCapcut.name} »; terminer cette association ou fermer en le conservant non lié.` : lockedCreationTitle ? `Tentative envoyée sous « ${lockedCreationTitle} »; réessaie avec ce titre exact ou annule après confirmation.` : "Le nouveau brouillon reprend ce titre sans renommage automatique."}</small>
                </label>}
                <div className="studio-project-create-actions">
                  <button type="button" className="studio-project-secondary-button" onClick={cancelCreation} disabled={creationBusy}>Annuler</button>
                  <button type="submit" className="studio-project-primary-button" aria-describedby={!projectIdentityMutationsReady ? "project-identity-mutation-block" : undefined} disabled={creationBusy || !projectIdentityMutationsReady || (creationMode === "existing" && !selectedAvailableCapcutDraftId)}>{creationBusy ? "Liaison…" : "Confirmer le remplacement du lien"}</button>
                </div>
              </> : <>
                <div className="production-wizard-progress" aria-label={`Étape ${creationStep + 1} sur ${CREATE_STEPS.length}`}>
                  {CREATE_STEPS.map((label, index) => <span key={label} className={index === creationStep ? "is-current" : index < creationStep ? "is-complete" : ""}><i>{index + 1}</i>{label}</span>)}
                </div>

                {creationStep === 0 ? <section className="production-wizard-panel" aria-labelledby="production-wizard-title-title">
                  <span className="production-wizard-eyebrow">ÉTAPE 1 · IDENTITÉ DU PROJET</span>
                  <h3 ref={createStepHeadingRef} tabIndex={-1} id="production-wizard-title-title">Quel est le titre exact de ce projet ?</h3>
                  <p>Le même titre sera repris dans le dossier de production, Studio et le brouillon CapCut lié. Le titre est la première information demandée; les identifiants sont attribués automatiquement.</p>
                  <label className="production-wizard-field"><span>Titre du projet</span><input ref={newProjectTitleRef} value={newProjectTitle} onChange={(event) => setNewProjectTitle(event.target.value)} placeholder="Ex. Comparatif maisons" maxLength={120} required disabled={creationDestinationLocked} /><small>1 à 120 caractères, sans espace au début/à la fin ni changement automatique.</small></label>
                  <fieldset className="studio-project-create-modes">
                    <legend>Comment veux-tu commencer ?</legend>
                    <label htmlFor="studio-project-mode-existing" aria-label="Lier un projet CapCut existant">
                      <input id="studio-project-mode-existing" type="radio" name="studio-project-creation-mode" checked={creationMode === "existing"} disabled={creationDestinationLocked} onChange={() => setCreationMode("existing")} />
                      <span><strong>Lier un brouillon CapCut existant</strong><small>Il devra être disponible, non lié et porter exactement ce titre.</small></span>
                    </label>
                    <label htmlFor="studio-project-mode-empty" aria-label="Créer un brouillon CapCut vide">
                      <input id="studio-project-mode-empty" type="radio" name="studio-project-creation-mode" checked={creationMode === "empty"} disabled={creationDestinationLocked} onChange={() => setCreationMode("empty")} />
                      <span><strong>Créer un brouillon CapCut vide</strong><small>Le brouillon ne sera créé qu’après la confirmation finale.</small></span>
                    </label>
                  </fieldset>
                  {creationMode === "existing" ? <p>{exactTitleCapcutProjects.length ? `${exactTitleCapcutProjects.length} brouillon(s) disponible(s) portent exactement ce titre.` : "Aucun brouillon disponible ne porte encore ce titre; tu peux choisir de créer un brouillon vide."}</p> : null}
                </section> : null}

                {creationStep === 1 ? <section className="production-wizard-panel" aria-labelledby="production-wizard-objective-title">
                  <span className="production-wizard-eyebrow">ÉTAPE 2 · INTENTION</span>
                  <h3 ref={createStepHeadingRef} tabIndex={-1} id="production-wizard-objective-title">Quel résultat veux-tu produire ?</h3>
                  <p>L’objectif fournit les étapes de base; tu pourras les compléter et les ordonner à l’étape suivante.</p>
                  <div className="production-objective-grid" role="radiogroup" aria-label="Objectif de production">
                    {PRODUCTION_OBJECTIVES.map((objective) => <label key={objective} className={productionObjectiveChosen && productionIntentDraft.objective === objective ? "is-selected" : ""}>
                      <input type="radio" name="production-objective" value={objective} checked={productionObjectiveChosen && productionIntentDraft.objective === objective} onChange={() => changeObjective(objective)} />
                      <span>{PRODUCTION_OBJECTIVE_LABELS[objective]}</span>
                    </label>)}
                  </div>
                  {productionObjectiveChosen && productionIntentDraft.objective === "custom" ? <label className="production-wizard-field"><span>Décris l’objectif personnalisé</span><textarea value={productionIntentDraft.customObjective} maxLength={500} required onChange={(event) => setProductionIntentDraft((current) => ({ ...current, customObjective: event.target.value }))} placeholder="Ex. transformer une démonstration longue en série de séquences courtes" /></label> : null}
                  {!productionObjectiveChosen ? <p className="production-plan-invalid">Aucun objectif n’est présélectionné. Choisis une option ou « Personnalisé ».</p> : null}
                </section> : null}

                {creationStep === 2 ? <section className="production-wizard-panel" aria-labelledby="production-wizard-sources-title">
                  <span className="production-wizard-eyebrow">ÉTAPE 3 · SOURCES PRÉVUES</span>
                  <h3 ref={createStepHeadingRef} tabIndex={-1} id="production-wizard-sources-title">Quelles catégories de sources sont prévues ?</h3>
                  <p>Cette déclaration décrit l’intention, pas la classification des médias. Tu pourras classer chaque média séparément lorsqu’il sera disponible.</p>
                  <button type="button" className={`production-source-unknown ${productionIntentDraft.sources.status === "unknown" ? "is-selected" : ""}`} onClick={() => setProductionIntentDraft((current) => ({ ...current, sources: { status: "unknown", existingDetails: [], aiDetails: [] } }))}>
                    {productionIntentDraft.sources.status === "unknown" ? "✓ " : "○ "}Je ne connais pas encore les sources
                  </button>
                  <div className="production-source-groups">
                    <fieldset><legend>Sources existantes</legend>{EXISTING_SOURCE_DETAILS.map((detail) => <label key={detail}><input type="checkbox" checked={productionIntentDraft.sources.existingDetails.includes(detail)} onChange={(event) => togglePlannedSource("existingDetails", detail, event.target.checked)} /><span>{EXISTING_SOURCE_LABELS[detail]}</span></label>)}</fieldset>
                    <fieldset><legend>Sources IA</legend>{AI_SOURCE_DETAILS.map((detail) => <label key={detail}><input type="checkbox" checked={productionIntentDraft.sources.aiDetails.includes(detail)} onChange={(event) => togglePlannedSource("aiDetails", detail, event.target.checked)} /><span>{AI_SOURCE_LABELS[detail]}</span></label>)}</fieldset>
                  </div>
                </section> : null}

                {creationStep === 3 ? <section className="production-wizard-panel" aria-labelledby="production-wizard-operations-title">
                  <span className="production-wizard-eyebrow">ÉTAPE 4 · TRAITEMENTS ORDONNÉS</span>
                  <h3 ref={createStepHeadingRef} tabIndex={-1} id="production-wizard-operations-title">Quelles opérations faut-il prévoir ?</h3>
                  <p>Les opérations de base liées à l’objectif sont conservées. Réordonne la séquence et ajoute les traitements facultatifs.</p>
                  <ol className="production-operation-list">{productionIntentDraft.operations.map((operation, index) => {
                    const required = requiredOperationsForObjective(productionIntentDraft.objective).includes(operation.treatment);
                    return <li key={operation.id}>
                      <span className="production-operation-number">{index + 1}</span>
                      <div className="production-operation-copy"><strong>{MEDIA_TREATMENT_LABELS[operation.treatment]}{required ? " · requis" : ""}</strong>{operation.treatment === "other" ? <textarea aria-label="Description de l’autre opération" value={operation.note} maxLength={500} placeholder="Décris précisément cette opération" onChange={(event) => setProductionIntentDraft((current) => ({ ...current, operations: current.operations.map((item) => item.id === operation.id ? { ...item, note: event.target.value } : item) }))} /> : operation.note ? <small>{operation.note}</small> : null}</div>
                      <div className="production-operation-actions"><button type="button" aria-label={`Monter ${MEDIA_TREATMENT_LABELS[operation.treatment]}`} disabled={index === 0} onClick={() => moveOperation(index, -1)}>↑</button><button type="button" aria-label={`Descendre ${MEDIA_TREATMENT_LABELS[operation.treatment]}`} disabled={index === productionIntentDraft.operations.length - 1} onClick={() => moveOperation(index, 1)}>↓</button><button type="button" aria-label={`Retirer ${MEDIA_TREATMENT_LABELS[operation.treatment]}`} disabled={required} onClick={() => setProductionIntentDraft((current) => ({ ...current, operations: current.operations.filter((item) => item.id !== operation.id) }))}>×</button></div>
                    </li>;
                  })}</ol>
                  <label className="production-wizard-add-operation"><span>Ajouter une opération</span><select value="" onChange={(event) => {
                    const treatment = event.target.value as (typeof MEDIA_TREATMENTS)[number];
                    if (!treatment) return;
                    setProductionIntentDraft((current) => ({ ...current, operations: [...current.operations, { id: `op-${crypto.randomUUID()}`, treatment, note: "" }] }));
                  }}><option value="">Choisir un traitement…</option>{MEDIA_TREATMENTS.filter((treatment) => !productionIntentDraft.operations.some((operation) => operation.treatment === treatment)).map((treatment) => <option key={treatment} value={treatment}>{MEDIA_TREATMENT_LABELS[treatment]}</option>)}</select></label>
                </section> : null}

                {creationStep === 4 ? <section className="production-wizard-panel" aria-labelledby="production-wizard-output-title">
                  <span className="production-wizard-eyebrow">ÉTAPE 5 · SORTIE & APERÇU</span>
                  <h3 ref={createStepHeadingRef} tabIndex={-1} id="production-wizard-output-title">Format, canal et durée cible</h3>
                  <p>Le format et le canal sont enregistrés dans les champs éditoriaux existants du projet; seule la durée cible appartient à l’intention.</p>
                  <div className="production-output-fields">
                    <label className="production-wizard-field"><span>Format</span><select value={newFormat} onChange={(event) => setNewFormat(event.target.value)}>{PRODUCTION_FORMATS.map((format) => <option key={format} value={format}>{format}</option>)}</select></label>
                    <label className="production-wizard-field"><span>Canal de publication</span><input value={newChannel} maxLength={200} placeholder="Ex. TikTok, YouTube Shorts" onChange={(event) => setNewChannel(event.target.value)} /></label>
                    <label className="production-wizard-field"><span>Durée cible (secondes · facultative)</span><input type="number" min={1} max={86400} step={1} value={productionIntentDraft.targetDurationSeconds ?? ""} placeholder="Ex. 45" onChange={(event) => setProductionIntentDraft((current) => ({ ...current, targetDurationSeconds: event.target.value ? Number(event.target.value) : null }))} /></label>
                  </div>
                  {productionIntentDraft.objective === "derive-from-reference" ? <label className="production-wizard-field"><span>Référence du projet</span><input value={newReferenceUrl} maxLength={500} placeholder="URL ou nom de la référence" onChange={(event) => setNewReferenceUrl(event.target.value)} /><small>Ce champ remplit la référence éditoriale existante du projet; il n’est pas dupliqué dans l’intention.</small></label> : null}
                  {durationInvalid ? <p className="production-plan-invalid">La durée doit être un nombre entier compris entre 1 et 86&nbsp;400 secondes.</p> : productionPlanPreview ? <ProductionPlanPreview plan={productionPlanPreview} /> : <p className="production-plan-invalid">Complète la description obligatoire de chaque opération « Autre » pour afficher le plan.</p>}
                </section> : null}

                {creationStep === 5 ? <section className="production-wizard-panel" aria-labelledby="production-wizard-capcut-title">
                  <span className="production-wizard-eyebrow">ÉTAPE 6 · VÉRIFICATION ET CONFIRMATION</span>
                  <h3 ref={createStepHeadingRef} tabIndex={-1} id="production-wizard-capcut-title">Vérifier et créer le projet</h3>
                  <p>Relis le titre exact et la destination. Jusqu’au clic final, aucun nouveau brouillon CapCut n’est créé et aucune liaison n’est enregistrée.</p>
                  <div className="studio-project-create-replacement"><strong>{newProjectTitle || "Titre à saisir"}</strong><br />{creationMode === "existing" ? "Lier un brouillon CapCut portant exactement ce titre." : "Créer un brouillon CapCut vide portant exactement ce titre."}</div>
                  <fieldset className="studio-project-create-modes">
                    <legend>Destination</legend>
                    <label htmlFor="studio-project-mode-existing" aria-label="Lier un projet CapCut existant">
                      <input id="studio-project-mode-existing" type="radio" name="studio-project-creation-mode" checked={creationMode === "existing"} disabled={creationDestinationLocked} onChange={() => setCreationMode("existing")} />
                      <span><strong>Lier un projet CapCut existant</strong><small>Le titre du projet Studio reprendra exactement son nom.</small></span>
                    </label>
                    <label htmlFor="studio-project-mode-empty" aria-label="Créer un projet CapCut vide">
                      <input id="studio-project-mode-empty" type="radio" name="studio-project-creation-mode" checked={creationMode === "empty"} disabled={creationDestinationLocked} onChange={() => setCreationMode("empty")} />
                      <span><strong>Créer un projet CapCut vide</strong><small>Un brouillon vide sera créé seulement après le clic de confirmation.</small></span>
                    </label>
                  </fieldset>
                  {creationMode === "existing" ? <label className="studio-project-field">
                    <span>Brouillon CapCut disponible au titre exact « {newProjectTitle} »</span>
                    <select id="studio-project-creation-existing" value={selectedExactTitleCapcutDraftId} onChange={(event) => setSelectedCapcutDraftId(event.target.value)} disabled={!capcutInventory?.inventoryReady || !exactTitleCapcutProjects.length}>
                      {!exactTitleCapcutProjects.length ? <option value="">Aucun brouillon exact disponible</option> : exactTitleCapcutProjects.map((project) => <option key={project.draftId} value={project.draftId}>{project.name} · {project.draftId.slice(0, 8)}</option>)}
                    </select>
                    <small>{capcutInventory?.inventoryReady ? "Les brouillons déjà liés sont exclus; le titre exact sera revérifié avant chaque écriture." : "Actualise l’inventaire CapCut pour afficher les brouillons."}</small>
                  </label> : <label className="studio-project-field">
                    <span>Nom exact du brouillon vide à créer</span>
                    <input value={newProjectTitle} readOnly aria-readonly="true" />
                    <small>{pendingCreatedCapcut ? `Brouillon déjà créé dans CapCut sous « ${pendingCreatedCapcut.name} ». Termine sa liaison ou ferme en le conservant non lié.` : lockedCreationTitle ? `Tentative déjà envoyée sous le titre exact « ${lockedCreationTitle} ». Réessaie avec ce titre ou annule après confirmation.` : "Le dossier de production et le projet Studio reprendront aussi ce titre."}</small>
                  </label>}
                </section> : null}

                <div className="studio-project-create-actions">
                  <button type="button" className="studio-project-secondary-button" onClick={cancelCreation} disabled={creationBusy}>{creationDestinationLocked ? "Fermer · conserver le résultat CapCut" : "Annuler"}</button>
                  {creationStep > 0 ? <button type="button" className="studio-project-secondary-button" onClick={() => { setNotice(""); setCreationStep((step) => Math.max(0, step - 1)); }} disabled={creationBusy}>Retour</button> : null}
                  <button type="submit" className="studio-project-primary-button" disabled={creationBusy || (creationStep === CREATE_STEPS.length - 1 && !projectCreationReady) || (creationStep === 0 && (!newProjectTitle.trim() || newProjectTitle !== newProjectTitle.trim() || newProjectTitle.length > 120)) || (creationStep === 1 && (!productionObjectiveChosen || (productionIntentDraft.objective === "custom" && !productionIntentDraft.customObjective.trim()))) || (creationStep === 4 && durationInvalid) || (creationStep === 5 && creationMode === "existing" && (!selectedExactTitleCapcutDraftId || !capcutInventory?.inventoryReady)) || (creationStep === 5 && creationMode === "empty" && (!newProjectTitle.trim() || newProjectTitle !== newProjectTitle.trim() || newProjectTitle.length > 120)) || (creationStep === 3 && productionIntentDraft.operations.some((operation) => operation.treatment === "other" && !operation.note.trim()))}>
                    {creationBusy ? "Création…" : creationStep === CREATE_STEPS.length - 1 ? projectCreationReady ? "Confirmer, créer et lier" : "Synchronisation requise" : `Continuer · ${CREATE_STEPS[creationStep + 1]}`}
                  </button>
                </div>
              </>}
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
                        <small className={`studio-project-origin-badge is-${originBadge(project.classificationSummary.classification)}`}>{originLabel(project.classificationSummary.classification, project.classificationSummary.unclassifiedCount)}</small>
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
                    {project.archivedAt && !project.capcutDrafts.length ? <button type="button" className="studio-project-replace-button" onClick={() => beginReplacement(project)} disabled={!projectIdentityMutationsReady} title={!projectIdentityMutationsReady ? projectIdentityBlockMessage : undefined}>Remplacer CapCut</button> : null}
                    {!(project.archivedAt && !project.capcutDrafts.length) ? (
                      <button
                        type="button"
                        className="studio-project-archive-button"
                        onClick={() => void toggleArchive(project)}
                        disabled={busyProjectId === project.projectId || !projectIdentityMutationsReady}
                        title={!projectIdentityMutationsReady ? projectIdentityBlockMessage : undefined}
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
                  <div><dt>Origine calculée</dt><dd><span className={`studio-project-origin-badge is-${originBadge(detailProject.classificationSummary.classification)}`}>{originLabel(detailProject.classificationSummary.classification, detailProject.classificationSummary.unclassifiedCount)}</span></dd></div>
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
