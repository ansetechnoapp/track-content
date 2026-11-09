"use client";

import type { ToolId } from "../domain/tool-catalog.ts";
import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useCallback, useEffect, useMemo, useRef, useState, type SyntheticEvent } from "react";
import {
  canonicalizeTikTokUrl,
  blankVideoComparisonProject,
  comparisonToCapCutMarkdown,
  comparisonTemplateLabel,
  comparisonTemplateSequenceLabel,
  comparisonTemplates,
  comparisonTimelineForSources,
  comparisonTimelineForTemplate,
  COMPARISON_TIMELINE_PROFILE,
  DEFAULT_COMPARISON_TEMPLATE_ID,
  defaultComparisonSourceA,
  defaultComparisonSourceB,
  sourceKey,
  type ComparisonLayout,
  type ComparisonAudio,
  type ComparisonCapcutSettings,
  type ComparisonPrice,
  type ComparisonSource,
  type ComparisonTemplateId,
  type ComparisonUsageStatus,
  type VideoComparisonProject,
} from "../domain/video-comparison";
import { type CapCutDraftLink, type ContentProductionProject } from "../domain/content-production";
import { failureMessage } from "../features/production/failure-message";
import { downloadTextFile } from "../features/production/workspace-store";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { useCreateToolsArtifactMutation } from "../store/api";
import { toolRunUpserted } from "../store/tools-slice";
import { flushWorkspaceDocument, patchProject } from "../store/workspace-thunks";
import { StudioContextBarSurface } from "./studio-context-bar";

type SourceRole = "a" | "b";
type CapcutAutomationResult = {
  projectPath: string;
  draftId: string;
  templateName: string;
  durationSeconds: number;
  videoTrackCount: number;
  textSegmentCount: number;
  textTrackCount?: number;
  timelineProfile?: string;
  timelineMode?: string;
  emptyVideoTrackCount?: number;
  audioTrackCount: number;
  launched: boolean;
};

const CAPCUT_API_ROOT = "/api/capcut";
const CAPCUT_CREATE_TIMEOUT_MS = 120_000;
const CAPCUT_REQUEST_TIMEOUT_MS = 120_000;
const EMPTY_CAPTIONS_TRACK = "data:text/vtt,WEBVTT%0A";

const usageOptions: ComparisonUsageStatus[] = ["à étudier", "étudiée", "utilisée", "publiée"];
const layoutOptions: Array<{ value: ComparisonLayout; label: string }> = [
  { value: "text-only", label: "Texte seul" },
  { value: "split", label: "A en haut · B en bas" },
  { value: "source-a-full", label: "A plein écran" },
  { value: "source-b-full", label: "B plein écran" },
  { value: "source-a-overlay-on-b-full", label: "A incrustée · B plein écran" },
];

const workflowSteps = [
  { number: 1, label: "Sources" },
  { number: 2, label: "Fichiers locaux" },
  { number: 3, label: "Structure & contenu" },
  { number: 4, label: "Paramètres & audio" },
  { number: 5, label: "Modèle de montage" },
  { number: 6, label: "Création" },
];

function formatComparisonValue(price: ComparisonPrice): string {
  if (price.min === null && price.max === null) return "À renseigner";
  if (price.min === null) return `≤ ${price.max} ${price.currency}`;
  if (price.max === null) return `≥ ${price.min} ${price.currency}`;
  return `${price.min}–${price.max} ${price.currency}`;
}

function sourceLabel(source: ComparisonSource, role: SourceRole): string {
  return source.label || `Vidéo ${role.toUpperCase()}`;
}

function sameSource(left: ComparisonSource, right: ComparisonSource): boolean {
  const leftKey = sourceKey(left);
  const rightKey = sourceKey(right);
  return Boolean(leftKey && rightKey && leftKey === rightKey);
}

function hasRealLocalPath(value: string): boolean {
  const path = value.trim();
  return Boolean(path) && !path.startsWith("Fichier choisi dans le navigateur");
}

function capcutFailureMessage(cause: unknown): string {
  if (cause instanceof Error && cause.name === "AbortError") {
    return "Le service local CapCut n’a pas répondu après 120 secondes. Vérifie qu’il est démarré et que CapCut est fermé, puis réessaie.";
  }
  if (cause instanceof TypeError && /fetch|network/i.test(cause.message)) {
    return "Impossible de contacter le service local CapCut depuis l’interface. Vérifie que le serveur vidéo est démarré, puis réessaie.";
  }
  return failureMessage(cause, "La création du brouillon CapCut a échoué sans message exploitable. Consulte le journal du service local, puis réessaie.");
}

function workspaceFailureMessage(cause: unknown): string {
  return failureMessage(cause, "La sauvegarde du projet Studio a échoué.");
}

function workspaceLocalFailureNotice(cause: unknown, subject: string): string {
  return `${subject} non enregistré localement : ${workspaceFailureMessage(cause)}`;
}

function workspaceSyncPendingNotice(message: string, subject: string): string {
  return `${subject} enregistré sur cet appareil; synchronisation D1 en attente : ${message}`;
}

function newCapcutRequestId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") return crypto.randomUUID();
  return `comparison-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

async function fetchCapcut(input: RequestInfo | URL, init: RequestInit = {}, timeoutMs = CAPCUT_REQUEST_TIMEOUT_MS): Promise<Response> {
  const controller = new AbortController();
  const timeoutId = window.setTimeout(() => controller.abort(), timeoutMs);
  try {
    return await fetch(input, { ...init, signal: controller.signal });
  } finally {
    window.clearTimeout(timeoutId);
  }
}

function timelineIsContiguous(timeline: VideoComparisonProject["timeline"], targetDuration: number): boolean {
  if (!timeline.length || !Number.isFinite(targetDuration) || targetDuration <= 0) return false;
  let cursor = 0;
  for (const segment of timeline) {
    if (!Number.isFinite(segment.startSeconds) || !Number.isFinite(segment.endSeconds)) return false;
    if (!Number.isFinite(segment.sourceAStartSeconds) || !Number.isFinite(segment.sourceBStartSeconds) || segment.sourceAStartSeconds < 0 || segment.sourceBStartSeconds < 0) return false;
    if (Math.abs(segment.startSeconds - cursor) > 0.001 || segment.endSeconds <= segment.startSeconds) return false;
    if (segment.endSeconds > targetDuration + 0.001) return false;
    cursor = segment.endSeconds;
  }
  return Math.abs(cursor - targetDuration) <= 0.001;
}

function sourceDurationIsKnown(value: number | null | undefined): value is number {
  return typeof value === "number" && Number.isFinite(value) && value > 0;
}

function sourceAlignedTimeline(
  templateId: ComparisonTemplateId,
  sourceADurationSeconds: number | null | undefined,
  sourceBDurationSeconds: number | null | undefined,
) {
  if (templateId === "custom" || !sourceDurationIsKnown(sourceADurationSeconds) || !sourceDurationIsKnown(sourceBDurationSeconds)) return null;
  return comparisonTimelineForSources(templateId, sourceADurationSeconds, sourceBDurationSeconds);
}

function comparisonTimelinesEqual(
  left: VideoComparisonProject["timeline"],
  right: VideoComparisonProject["timeline"],
): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export default function VideoComparisonBuilder({ projectId = "", onCreateStudioProject, embedded = false }: { projectId?: string; onCreateStudioProject?: (title: string) => void; embedded?: boolean } = {}) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const workspace = useAppSelector((state) => state.workspace);
  const selectedProject = workspace.projects.find((item) => item.projectId === projectId);
  const project = selectedProject;
  const activeProject = project as ContentProductionProject;
  const projectRef = useRef(project);
  const [draft, setDraft] = useState<VideoComparisonProject | null>(null);
  const draftRef = useRef<VideoComparisonProject | null>(null);
  const [previewUrls, setPreviewUrls] = useState<{ a: string; b: string }>({ a: "", b: "" });
  const [registryQuery, setRegistryQuery] = useState("");
  const [notice, setNotice] = useState("");
  const [showComparativeData, setShowComparativeData] = useState(false);
  const [draftDirty, setDraftDirty] = useState(false);
  const [autoSaveBlocked, setAutoSaveBlocked] = useState(false);
  const [localPersistenceFailed, setLocalPersistenceFailed] = useState(false);
  const [autoSaveEpoch, setAutoSaveEpoch] = useState(0);
  const [previewErrors, setPreviewErrors] = useState<{ a: boolean; b: boolean }>({ a: false, b: false });
  const [capcutAutomation, setCapcutAutomation] = useState<"idle" | "uploading" | "creating" | "saving" | "done" | "error">("idle");
  const [capcutError, setCapcutError] = useState("");
  const [persistenceError, setPersistenceError] = useState("");
  const [capcutPersistencePending, setCapcutPersistencePending] = useState(false);
  const [capcutResult, setCapcutResult] = useState<CapcutAutomationResult | null>(null);
  const [workflowStep, setWorkflowStep] = useState(1);
  const [audioPreviewUrl, setAudioPreviewUrl] = useState("");
  const [introMotionPreviewUrl, setIntroMotionPreviewUrl] = useState("");
  const [newComparisonDialogOpen, setNewComparisonDialogOpen] = useState(false);
  const [newComparisonTitle, setNewComparisonTitle] = useState("");
  const [sourceUploadState, setSourceUploadState] = useState<Record<SourceRole, "idle" | "uploading" | "ready" | "error">>({ a: "idle", b: "idle" });
  const [sourceUploadErrors, setSourceUploadErrors] = useState<Record<SourceRole, string>>({ a: "", b: "" });
  const newComparisonTitleInput = useRef<HTMLInputElement>(null);
  const capcutCreationInFlight = useRef(false);
  const capcutCreationRequestId = useRef<string | null>(null);
  const autoSaveInFlight = useRef(false);
  const draftEditVersion = useRef(0);
  const componentMounted = useRef(true);
  const persistProjectDocument = useCallback(async (patch: Partial<Omit<ContentProductionProject, "projectId">>) => {
    if (!projectId) return;
    await dispatch(patchProject({ projectId, patch })).unwrap();
    try {
      await dispatch(flushWorkspaceDocument({ kind: "project", id: projectId })).unwrap();
      return null;
    } catch (cause) {
      return workspaceFailureMessage(cause);
    }
  }, [dispatch, projectId]);

  function commitDraft(next: VideoComparisonProject | null) {
    draftRef.current = next;
    setDraft(next);
  }

  function updateDraftState(update: (current: VideoComparisonProject | null) => VideoComparisonProject | null) {
    commitDraft(update(draftRef.current));
  }

  function markDraftDirty(): boolean {
    if (["uploading", "creating", "saving"].includes(capcutAutomation)) {
      setNotice("Le plan est verrouillé pendant la création ou la sauvegarde du projet CapCut. Réessaie après la fin de l’opération.");
      return false;
    }
    draftEditVersion.current += 1;
    setDraftDirty(true);
    setAutoSaveBlocked(false);
    setLocalPersistenceFailed(false);
    setPersistenceError("");
    return true;
  }

  useEffect(() => () => {
    componentMounted.current = false;
  }, []);

  useEffect(() => {
    projectRef.current = project;
  }, [project]);

  useEffect(() => {
    const selectedProject = projectRef.current;
    if (!selectedProject) return;
    // This mirrors the hydrated workspace record into local editing state.
    const initialDraft = selectedProject.comparison || blankVideoComparisonProject();
    const initialAlignedTimeline = !initialDraft.capcutDraftId && !initialDraft.capcutProjectPath
      ? sourceAlignedTimeline(initialDraft.comparisonTemplateId || DEFAULT_COMPARISON_TEMPLATE_ID, initialDraft.sourceA.durationSeconds, initialDraft.sourceB.durationSeconds)
      : null;
    const alignedTimelineChanged = Boolean(initialAlignedTimeline && (
      initialDraft.timelineMode !== "full-sources-aligned-v1"
      || !comparisonTimelinesEqual(initialDraft.timeline, initialAlignedTimeline)
      || initialDraft.targetDurationSeconds !== initialAlignedTimeline.at(-1)?.endSeconds
    ));
    const hydratedDraft = alignedTimelineChanged && initialAlignedTimeline
      ? { ...initialDraft, timeline: initialAlignedTimeline, targetDurationSeconds: initialAlignedTimeline.at(-1)?.endSeconds || initialDraft.targetDurationSeconds, timelineMode: "full-sources-aligned-v1" as const }
      : initialDraft;
    commitDraft(hydratedDraft);
    setDraftDirty(false);
    setPreviewErrors({ a: false, b: false });
    setCapcutError("");
    setPersistenceError("");
    setCapcutPersistencePending(false);
    setSourceUploadState({
      a: hasRealLocalPath(hydratedDraft.sourceA.localPath) ? "ready" : "idle",
      b: hasRealLocalPath(hydratedDraft.sourceB.localPath) ? "ready" : "idle",
    });
    setSourceUploadErrors({ a: "", b: "" });
    capcutCreationRequestId.current = null;

    let cancelled = false;
    const missingSources = (["a", "b"] as const).filter((role) => {
      const source = role === "a" ? hydratedDraft.sourceA : hydratedDraft.sourceB;
      return Boolean(source.fileName && !hasRealLocalPath(source.localPath));
    });
    if (alignedTimelineChanged && initialAlignedTimeline) {
      const saveVersion = draftEditVersion.current;
      void persistProjectDocument({ comparison: hydratedDraft, updatedAt: hydratedDraft.updatedAt })
        .then((syncMessage) => {
          if (!componentMounted.current) return;
          if (draftEditVersion.current === saveVersion) setDraftDirty(false);
          setAutoSaveBlocked(false);
          setLocalPersistenceFailed(false);
          setPersistenceError(syncMessage || "");
          setNotice(syncMessage ? workspaceSyncPendingNotice(syncMessage, "Timeline réparée") : "Timeline réparée et enregistrée.");
        })
        .catch((cause: unknown) => {
          if (componentMounted.current) {
            const message = workspaceFailureMessage(cause);
            setPersistenceError(message);
            if (draftEditVersion.current === saveVersion) {
              setLocalPersistenceFailed(true);
              setDraftDirty(true);
              setAutoSaveBlocked(true);
            }
            setNotice(workspaceLocalFailureNotice(cause, "Timeline réparée"));
          }
        });
    }
    if (!missingSources.length) return undefined;
    void Promise.all(missingSources.map(async (role) => {
      const source = role === "a" ? hydratedDraft.sourceA : hydratedDraft.sourceB;
      try {
        const response = await fetchCapcut(`${CAPCUT_API_ROOT}/comparison/source?role=${role}&fileName=${encodeURIComponent(source.fileName)}`, { cache: "no-store" });
        if (!response.ok) return null;
        const payload = await response.json().catch(() => ({})) as { source?: { fileName?: string; path?: string; durationSeconds?: number; width?: number; height?: number } };
        const imported = payload.source;
        if (!imported?.path) return null;
        return { role, imported };
      } catch {
        return null;
      }
    })).then((imports) => {
      if (cancelled) return;
      const recovered = imports.filter((item): item is { role: SourceRole; imported: { fileName?: string; path: string; durationSeconds?: number; width?: number; height?: number } } => Boolean(item?.imported?.path));
      if (!recovered.length) return;
      const latestDraft = draftRef.current || hydratedDraft;
      const applicableRecoveries = recovered.filter(({ role, imported }) => {
        const key = role === "a" ? "sourceA" : "sourceB";
        const latestSource = latestDraft[key];
        const initialSource = hydratedDraft[key];
        return latestSource.fileName === initialSource.fileName
          && !hasRealLocalPath(latestSource.localPath)
          && (!imported.fileName || imported.fileName === latestSource.fileName);
      });
      if (!applicableRecoveries.length) return;
      const recoveredDraft = applicableRecoveries.reduce((current, item) => {
        const key = item.role === "a" ? "sourceA" : "sourceB";
        const source = current[key];
        return {
          ...current,
          [key]: {
            ...source,
            fileName: item.imported.fileName || source.fileName,
            localPath: item.imported.path,
            durationSeconds: Number.isFinite(Number(item.imported.durationSeconds)) ? Number(item.imported.durationSeconds) : source.durationSeconds,
            width: Number(item.imported.width) || source.width,
            height: Number(item.imported.height) || source.height,
          },
        };
      }, latestDraft);
      const recoveredTimeline = !recoveredDraft.capcutDraftId && !recoveredDraft.capcutProjectPath
        ? sourceAlignedTimeline(
          recoveredDraft.comparisonTemplateId || DEFAULT_COMPARISON_TEMPLATE_ID,
          recoveredDraft.sourceA.durationSeconds,
          recoveredDraft.sourceB.durationSeconds,
        )
        : null;
      const recoveredWithTimeline = recoveredTimeline
        ? { ...recoveredDraft, timeline: recoveredTimeline, targetDurationSeconds: recoveredTimeline.at(-1)?.endSeconds || recoveredDraft.targetDurationSeconds, timelineMode: "full-sources-aligned-v1" as const }
        : recoveredDraft;
      const saveVersion = draftEditVersion.current;
      commitDraft(recoveredWithTimeline);
      setSourceUploadState((current) => ({ ...current, ...Object.fromEntries(applicableRecoveries.map(({ role }) => [role, "ready"])) } as Record<SourceRole, "idle" | "uploading" | "ready" | "error">));
      void persistProjectDocument({ comparison: recoveredWithTimeline, updatedAt: recoveredWithTimeline.updatedAt })
        .then((syncMessage) => {
          if (componentMounted.current) {
            if (draftEditVersion.current === saveVersion) setDraftDirty(false);
            setAutoSaveBlocked(false);
            setLocalPersistenceFailed(false);
            setPersistenceError(syncMessage || "");
            setNotice(syncMessage
              ? workspaceSyncPendingNotice(syncMessage, "Fichiers reconnectés")
              : "Les fichiers déjà copiés ont été reconnectés automatiquement au montage.");
          }
        })
        .catch((cause: unknown) => {
          if (componentMounted.current) {
            const message = workspaceFailureMessage(cause);
            setPersistenceError(message);
            if (draftEditVersion.current === saveVersion) {
              setDraftDirty(true);
              setAutoSaveBlocked(true);
              setLocalPersistenceFailed(true);
            }
            setNotice(workspaceLocalFailureNotice(cause, "Fichiers reconnectés"));
          }
        });
    });
    return () => { cancelled = true; };
  }, [dispatch, persistProjectDocument, project?.projectId]);

  useEffect(() => {
    const selectedProject = projectRef.current;
    if (!draftDirty || autoSaveBlocked || autoSaveInFlight.current || !draft || !selectedProject || !workspace.hydrated) return;
    const saveVersion = draftEditVersion.current;
    const timer = window.setTimeout(() => {
      const saved: VideoComparisonProject = { ...draft, updatedAt: new Date().toISOString() };
      autoSaveInFlight.current = true;
      commitDraft(saved);
      setPersistenceError("");
      setLocalPersistenceFailed(false);
      void persistProjectDocument({ comparison: saved, updatedAt: saved.updatedAt })
        .then((syncMessage) => {
          if (componentMounted.current) {
            if (draftEditVersion.current === saveVersion) setDraftDirty(false);
            setAutoSaveBlocked(false);
            setLocalPersistenceFailed(false);
            setPersistenceError(syncMessage || "");
            setNotice(syncMessage ? workspaceSyncPendingNotice(syncMessage, "Modification") : "");
          }
        })
        .catch((cause: unknown) => {
          if (!componentMounted.current) return;
          const message = workspaceFailureMessage(cause);
          const unchanged = draftEditVersion.current === saveVersion;
          if (unchanged) {
            setDraftDirty(true);
            setAutoSaveBlocked(true);
            setLocalPersistenceFailed(true);
          }
          setPersistenceError(message);
          setNotice(workspaceLocalFailureNotice(cause, "Modification"));
        })
        .finally(() => {
          autoSaveInFlight.current = false;
          if (componentMounted.current) setAutoSaveEpoch((current) => current + 1);
        });
    }, 900);
    return () => window.clearTimeout(timer);
  }, [autoSaveBlocked, autoSaveEpoch, draft, draftDirty, persistProjectDocument, project?.projectId, workspace.hydrated]);

  useEffect(() => () => {
    if (previewUrls.a) URL.revokeObjectURL(previewUrls.a);
    if (previewUrls.b) URL.revokeObjectURL(previewUrls.b);
  }, [previewUrls.a, previewUrls.b]);

  useEffect(() => () => {
    if (audioPreviewUrl) URL.revokeObjectURL(audioPreviewUrl);
  }, [audioPreviewUrl]);

  useEffect(() => () => {
    if (introMotionPreviewUrl) URL.revokeObjectURL(introMotionPreviewUrl);
  }, [introMotionPreviewUrl]);

  useEffect(() => {
    if (!newComparisonDialogOpen) return;
    const focusFrame = window.requestAnimationFrame(() => newComparisonTitleInput.current?.focus());
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") setNewComparisonDialogOpen(false);
    }
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      window.cancelAnimationFrame(focusFrame);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [newComparisonDialogOpen]);

  const registryMatches = useMemo(() => {
    if (!project || !draft) return { a: [], b: [] };
    const otherProjects = workspace.projects.filter((item) => item.projectId !== project.projectId);
    const findMatches = (source: ComparisonSource) => otherProjects.flatMap((item) => {
      const sources = item.comparison ? [item.comparison.sourceA, item.comparison.sourceB] : [];
      return sources.some((candidate) => sameSource(candidate, source)) ? [item] : [];
    });
    return { a: findMatches(draft.sourceA), b: findMatches(draft.sourceB) };
  }, [draft, project, workspace.projects]);

  const registryEntries = useMemo(() => workspace.projects.flatMap((item) => item.comparison ? [
    { projectId: item.projectId, projectTitle: item.title, role: "A" as const, source: item.comparison.sourceA },
    { projectId: item.projectId, projectTitle: item.title, role: "B" as const, source: item.comparison.sourceB },
  ] : []), [workspace.projects]);
  const registryResults = useMemo(() => {
    const query = registryQuery.trim().toLocaleLowerCase();
    if (!query) return [];
    return registryEntries.filter((entry) => [entry.source.label, entry.source.canonicalUrl, entry.source.videoId, entry.source.creator, entry.source.fileName, entry.projectTitle].some((value) => value.toLocaleLowerCase().includes(query))).slice(0, 12);
  }, [registryEntries, registryQuery]);

  const sourcesReady = Boolean(draft && sourceLabel(draft.sourceA, "a").trim() && sourceLabel(draft.sourceB, "b").trim());
  const filesReady = Boolean(draft && hasRealLocalPath(draft.sourceA.localPath) && hasRealLocalPath(draft.sourceB.localPath));
  const copyReady = Boolean(draft && draft.hook.trim() && draft.reveal.trim() && draft.cta.trim());
  const structureReady = Boolean(draft && timelineIsContiguous(draft.timeline, draft.targetDurationSeconds));
  const audioReady = Boolean(draft && (!draft.audio.enabled || hasRealLocalPath(draft.audio.localPath)));
  const introMotionReady = Boolean(draft && (!draft.introMotion.enabled || hasRealLocalPath(draft.introMotion.localPath)));
  const settingsReady = Boolean(draft && draft.capcutSettings.width > 0 && draft.capcutSettings.height > 0 && draft.capcutSettings.frameRate > 0);
  const capcutDraftId = project?.capcutDrafts[0]?.draftId || project?.comparison?.capcutDraftId || "";
  const capcutLinkBlocked = Boolean(capcutDraftId);
  const canPrepare = Boolean(sourcesReady && copyReady && structureReady);
  const filesUploading = Object.values(sourceUploadState).some((state) => state === "uploading");
  const canAutomateCapcut = Boolean(canPrepare && filesReady && audioReady && introMotionReady && settingsReady && !filesUploading && !["uploading", "creating", "saving"].includes(capcutAutomation));
  const canRetryCapcutLink = Boolean(capcutPersistencePending && capcutResult?.draftId && capcutAutomation !== "saving");
  const capcutActionDisabled = !canAutomateCapcut && !canRetryCapcutLink;
  const readinessItems = draft ? [
    { label: "Sources identifiées", ready: sourcesReady },
    { label: "Fichiers locaux", ready: filesReady },
    { label: "Structure continue", ready: structureReady },
    { label: "Textes de commande", ready: copyReady },
    { label: "Paramètres cohérents", ready: settingsReady },
    { label: "Audio optionnel", ready: audioReady },
    { label: "Intro optionnelle", ready: introMotionReady },
  ] : [];
  const readinessCompleted = readinessItems.filter((item) => item.ready).length;
  const readinessPercent = readinessItems.length ? Math.round((readinessCompleted / readinessItems.length) * 100) : 0;
  const autosaveLabel = localPersistenceFailed
    ? "Échec de sauvegarde locale · à réessayer"
    : workspace.cacheError && (workspace.phase === "offline" || workspace.phase === "conflict")
      ? "Échec D1 + copie locale · récupération requise"
    : workspace.cacheError
      ? "Copie locale indisponible · vérifie la sauvegarde"
    : draftDirty
      ? "Modifications en attente…"
    : workspace.phase === "conflict"
      ? "Conflit à vérifier"
      : workspace.phase === "offline"
        ? "Enregistré localement · hors ligne"
        : workspace.phase === "saving"
          ? "Synchronisation…"
          : project?.comparison
            ? "Enregistré automatiquement"
            : "Brouillon local · à enregistrer";
  const autosaveClassName = `comparison-save-state ${localPersistenceFailed || workspace.phase === "conflict" ? "is-conflict" : draftDirty ? "is-pending" : workspace.cacheError || workspace.phase === "offline" ? "is-offline" : ""}`;
  const workflowStepCompletion: Record<number, boolean> = {
    1: sourcesReady,
    2: filesReady && introMotionReady,
    3: structureReady && copyReady,
    4: settingsReady && audioReady,
    5: structureReady,
    6: !capcutPersistencePending && (capcutAutomation === "done" || Boolean(draft?.capcutDraftId)),
  };

  if (!workspace.hydrated) {
    return <section className="comparison-builder comparison-builder-loading" aria-busy="true"><p>Ouverture du comparateur…</p></section>;
  }
  if (!project) {
    return <section className="comparison-builder"><p>{projectId ? `Le projet Studio « ${projectId} » est introuvable ou n’est plus accessible.` : "Crée d’abord un projet vidéo dans Production."}</p></section>;
  }
  if (!draft) {
    return <section className="comparison-builder comparison-builder-loading" aria-busy="true"><p>Préparation du montage…</p></section>;
  }
  const currentDraft = draft as VideoComparisonProject;
  const firstSegment = currentDraft.timeline[0];
  const introductionEndSeconds = firstSegment && firstSegment.startSeconds === 0 && firstSegment.layout === "text-only" && Number.isFinite(firstSegment.endSeconds) && firstSegment.endSeconds > 0 ? firstSegment.endSeconds : 5;
  const selectedTemplateId: ComparisonTemplateId = currentDraft.comparisonTemplateId || DEFAULT_COMPARISON_TEMPLATE_ID;
  const capcutActionLabel = capcutAutomation === "uploading"
    ? "Copie des fichiers…"
    : capcutAutomation === "creating"
      ? "Création dans CapCut…"
      : capcutAutomation === "saving"
        ? "Enregistrement de la liaison…"
        : capcutPersistencePending
          ? "Réessayer la liaison Studio"
          : capcutAutomation === "error"
            ? "Réessayer dans CapCut"
            : "Créer et ouvrir dans CapCut";
  const capcutActionHandler = capcutPersistencePending ? retryCapcutLink : createCapcutProject;
  const operationError = capcutError || persistenceError;
  const operationErrorTitle = capcutError
    ? capcutPersistencePending
      ? "Liaison Studio impossible"
      : capcutError.startsWith("Import CapCut")
        ? "Import CapCut impossible"
        : "Création CapCut impossible"
    : "Sauvegarde Studio impossible";
  const operationErrorNote = capcutError
    ? capcutPersistencePending
      ? "Le brouillon existe déjà dans CapCut ; réessaie uniquement l’enregistrement du lien Studio."
      : "Les 7 contrôles indiquent que le plan est prêt ; ils ne confirment pas que CapCut a accepté l’écriture."
    : localPersistenceFailed
      ? "L’enregistrement local a échoué. Les modifications restent visibles dans ce formulaire seulement; corrige la cause et réessaie avant de quitter."
      : workspace.cacheError && (workspace.phase === "offline" || workspace.phase === "conflict")
        ? "D1 n’a pas confirmé la sauvegarde et IndexedDB n’a pas confirmé de copie locale. Les modifications restent visibles en mémoire; utilise l’export de récupération, puis réessaie avant de quitter."
      : workspace.cacheError
        ? "La copie locale IndexedDB a échoué. Consulte l’état de synchronisation; D1 peut avoir enregistré la modification, mais aucune copie hors ligne n’est confirmée."
      : "La modification est enregistrée dans le workspace local; la synchronisation D1 sera retentée automatiquement."
  const capcutNotice = operationError ? (
    <div className="comparison-notice-error">
      <strong>{operationErrorTitle}</strong>
      <span>{operationError}</span>
      <small>{operationErrorNote}</small>
    </div>
  ) : notice ? <strong>{notice}</strong> : null;

  function markDraftEdited(current: VideoComparisonProject, patch: Partial<VideoComparisonProject>): VideoComparisonProject {
    const next: VideoComparisonProject = {
      ...current,
      ...patch,
      planStatus: "brouillon",
      capcutProjectPath: "",
      capcutDraftId: "",
      capcutCreatedAt: "",
      capcutTimelineProfile: undefined,
      updatedAt: new Date().toISOString(),
    };
    return patch.comparisonTemplateId === "custom" ? { ...next, timelineMode: undefined } : next;
  }

  function updateDraft(patch: Partial<VideoComparisonProject>): boolean {
    if (!markDraftDirty()) return false;
    capcutCreationRequestId.current = null;
    setCapcutResult(null);
    setCapcutError("");
    setPersistenceError("");
    setCapcutPersistencePending(false);
    updateDraftState((current) => current ? markDraftEdited(current, patch) : current);
    setNotice("");
    return true;
  }

  async function applyComparisonTemplate(templateId: ComparisonTemplateId) {
    if (templateId === "custom") return;
    const alignedTimeline = sourceAlignedTimeline(templateId, currentDraft.sourceA.durationSeconds, currentDraft.sourceB.durationSeconds);
    const timeline = alignedTimeline
      || comparisonTimelineForTemplate(templateId);
    const patch = {
      comparisonTemplateId: templateId,
      timeline,
      targetDurationSeconds: timeline.at(-1)?.endSeconds || 61,
      timelineMode: alignedTimeline
        ? "full-sources-aligned-v1"
        : undefined,
    } satisfies Partial<VideoComparisonProject>;
    const nextDraft = markDraftEdited(currentDraft, patch);
    if (!updateDraft(patch)) return;
    // A radio-card choice is a discrete navigation decision. Persist it now
    // so leaving the step before the debounce cannot lose the selected model.
    commitDraft(nextDraft);
    const saveVersion = draftEditVersion.current;
    try {
      const syncMessage = await persistProjectDocument({ comparison: nextDraft, updatedAt: nextDraft.updatedAt });
      if (draftEditVersion.current === saveVersion) setDraftDirty(false);
      setAutoSaveBlocked(false);
      setLocalPersistenceFailed(false);
      setPersistenceError(syncMessage || "");
      setNotice(syncMessage
        ? workspaceSyncPendingNotice(syncMessage, "Modèle appliqué")
        : `Modèle « ${comparisonTemplateLabel(templateId)} » appliqué. ${alignedTimeline ? "Les deux sources sont recalculées jusqu’à leur vraie fin, reste inclus." : "Ajoute les deux durées pour activer la couverture complète."} Le plan CapCut précédent doit être recréé.`);
    } catch (cause) {
      const message = workspaceFailureMessage(cause);
      if (draftEditVersion.current === saveVersion) {
        setDraftDirty(true);
        setAutoSaveBlocked(true);
        setLocalPersistenceFailed(true);
      }
      setPersistenceError(message);
      setNotice(workspaceLocalFailureNotice(cause, "Modèle appliqué"));
    }
  }

  function updateSource(role: SourceRole, patch: Partial<ComparisonSource>) {
    capcutCreationRequestId.current = null;
    if (!markDraftDirty()) return;
    updateDraftState((current) => {
      if (!current) return current;
      const key = role === "a" ? "sourceA" : "sourceB";
      const otherKey = role === "a" ? "sourceB" : "sourceA";
      const nextSource = { ...current[key], ...patch };
      const nextOther = patch.placement ? { ...current[otherKey], placement: patch.placement === "top" ? "bottom" : "top" } : current[otherKey];
      const templateId = current.comparisonTemplateId || DEFAULT_COMPARISON_TEMPLATE_ID;
      const timeline = sourceAlignedTimeline(templateId, nextSource.durationSeconds, nextOther.durationSeconds);
      return markDraftEdited(current, {
        [key]: nextSource,
        [otherKey]: nextOther,
        ...(timeline ? { timeline, targetDurationSeconds: timeline.at(-1)?.endSeconds || current.targetDurationSeconds, timelineMode: "full-sources-aligned-v1" as const } : { timelineMode: undefined }),
      });
    });
    setCapcutResult(null);
    setCapcutError("");
    setPersistenceError("");
    setCapcutPersistencePending(false);
    setNotice("");
  }

  function updatePrice(role: SourceRole, patch: Partial<ComparisonPrice>) {
    capcutCreationRequestId.current = null;
    if (!markDraftDirty()) return;
    updateDraftState((current) => {
      if (!current) return current;
      const key = role === "a" ? "priceA" : "priceB";
      return markDraftEdited(current, { [key]: { ...current[key], ...patch } });
    });
    setCapcutResult(null);
    setCapcutError("");
    setPersistenceError("");
    setCapcutPersistencePending(false);
    setNotice("");
  }

  function updateAudio(patch: Partial<ComparisonAudio>) {
    if (!markDraftDirty()) return;
    capcutCreationRequestId.current = null;
    setCapcutResult(null);
    setCapcutError("");
    setPersistenceError("");
    setCapcutPersistencePending(false);
    updateDraftState((current) => current ? markDraftEdited(current, { audio: { ...current.audio, ...patch } }) : current);
    setNotice("");
  }

  function updateCapcutSettings(patch: Partial<ComparisonCapcutSettings>) {
    if (!markDraftDirty()) return;
    capcutCreationRequestId.current = null;
    setCapcutResult(null);
    setCapcutError("");
    setPersistenceError("");
    setCapcutPersistencePending(false);
    updateDraftState((current) => current ? markDraftEdited(current, {
      capcutSettings: { ...current.capcutSettings, ...patch },
      ...(patch.width !== undefined ? { width: patch.width } : {}),
      ...(patch.height !== undefined ? { height: patch.height } : {}),
      ...(patch.frameRate !== undefined ? { frameRate: patch.frameRate } : {}),
    }) : current);
    setNotice("");
  }

  function updateUrl(role: SourceRole, value: string) {
    const normalized = canonicalizeTikTokUrl(value);
    updateSource(role, { canonicalUrl: normalized.url, videoId: normalized.videoId, platform: normalized.url.toLocaleLowerCase().includes("tiktok.com") ? "TikTok" : "Autre" });
  }

  async function handleFile(role: SourceRole, file: File | undefined) {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setPreviewUrls((current) => {
      const old = current[role];
      if (old) URL.revokeObjectURL(old);
      return { ...current, [role]: url };
    });
    setPreviewErrors((current) => ({ ...current, [role]: false }));
    setSourceUploadState((current) => ({ ...current, [role]: "uploading" }));
    setSourceUploadErrors((current) => ({ ...current, [role]: "" }));
    updateSource(role, { fileName: file.name, localPath: "", durationSeconds: null, width: null, height: null });
    setCapcutAutomation("uploading");
    setNotice(`Copie locale de la source ${role.toUpperCase()} en cours…`);
    try {
      const form = new FormData();
      form.set("role", role);
      form.set("file", file);
      const response = await fetchCapcut(`${CAPCUT_API_ROOT}/comparison/source`, { method: "POST", body: form });
      const payload = await response.json().catch(() => ({})) as { error?: string; source?: { fileName?: string; path?: string; durationSeconds?: number; width?: number; height?: number } };
      if (!response.ok) throw new Error(payload.error || "La copie locale de la source a échoué.");
      const source = payload.source || {};
      updateSource(role, {
        fileName: source.fileName || file.name,
        localPath: source.path || "",
        durationSeconds: Number.isFinite(Number(source.durationSeconds)) ? Number(source.durationSeconds) : null,
        width: Number(source.width) || null,
        height: Number(source.height) || null,
      });
      if (!source.path) throw new Error(`Le chemin local de la source ${role.toUpperCase()} n’a pas été retourné par le service.`);
      setSourceUploadState((current) => ({ ...current, [role]: "ready" }));
      setSourceUploadErrors((current) => ({ ...current, [role]: "" }));
      setCapcutAutomation("idle");
      setNotice(`Source ${role.toUpperCase()} copiée localement et prête pour CapCut.`);
    } catch (cause) {
      const message = capcutFailureMessage(cause);
      setSourceUploadState((current) => ({ ...current, [role]: "error" }));
      setSourceUploadErrors((current) => ({ ...current, [role]: message }));
      setCapcutAutomation("error");
      setCapcutError(`Import CapCut impossible : ${message}`);
      setNotice(message);
    }
  }

  async function handleAudioFile(file: File | undefined) {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setAudioPreviewUrl((current) => {
      if (current) URL.revokeObjectURL(current);
      return url;
    });
    updateAudio({ enabled: true, fileName: file.name, localPath: "" });
    setCapcutAutomation("uploading");
    setNotice("Copie locale de l’audio en cours…");
    try {
      const form = new FormData();
      form.set("file", file);
      const response = await fetchCapcut(`${CAPCUT_API_ROOT}/comparison/audio`, { method: "POST", body: form });
      const payload = await response.json().catch(() => ({})) as { error?: string; audio?: { fileName?: string; path?: string; durationSeconds?: number } };
      if (!response.ok) throw new Error(payload.error || "La copie locale de l’audio a échoué.");
      const audio = payload.audio || {};
      updateAudio({ enabled: true, fileName: audio.fileName || file.name, localPath: audio.path || "", durationSeconds: Number.isFinite(Number(audio.durationSeconds)) ? Number(audio.durationSeconds) : null });
      setCapcutAutomation("idle");
      setNotice("Audio copié localement et prêt à être placé dans CapCut.");
    } catch (cause) {
      const message = capcutFailureMessage(cause);
      setCapcutAutomation("error");
      setCapcutError(`Import CapCut impossible : ${message}`);
      setNotice(message);
    }
  }

  async function handleIntroMotionFile(file: File | undefined) {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setIntroMotionPreviewUrl((current) => {
      if (current) URL.revokeObjectURL(current);
      return url;
    });
    updateDraft({ introMotion: { ...currentDraft.introMotion, enabled: true, fileName: file.name, localPath: "" } });
    setCapcutAutomation("uploading");
    setNotice("Copie locale de l’intro motion en cours…");
    try {
      const form = new FormData();
      form.set("file", file);
      const response = await fetchCapcut(`${CAPCUT_API_ROOT}/comparison/intro-motion`, { method: "POST", body: form });
      const payload = await response.json().catch(() => ({})) as { error?: string; introMotion?: { fileName?: string; path?: string; durationSeconds?: number; width?: number; height?: number } };
      if (!response.ok) throw new Error(payload.error || "La copie locale de l’intro motion a échoué.");
      const introMotion = payload.introMotion || {};
      updateDraft({ introMotion: { ...currentDraft.introMotion, enabled: true, fileName: introMotion.fileName || file.name, localPath: introMotion.path || "", durationSeconds: Number.isFinite(Number(introMotion.durationSeconds)) ? Number(introMotion.durationSeconds) : null, width: Number(introMotion.width) || null, height: Number(introMotion.height) || null } });
      setCapcutAutomation("idle");
      setNotice(`Intro motion copiée localement et prête à être placée dans CapCut de 0 à ${introductionEndSeconds} s.`);
    } catch (cause) {
      const message = capcutFailureMessage(cause);
      setCapcutAutomation("error");
      setCapcutError(`Import CapCut impossible : ${message}`);
      setNotice(message);
    }
  }

  function updateVideoMetadata(role: SourceRole, event: SyntheticEvent<HTMLVideoElement>) {
    const video = event.currentTarget;
    updateSource(role, {
      durationSeconds: Number.isFinite(video.duration) ? Number(video.duration.toFixed(2)) : null,
      width: video.videoWidth || null,
      height: video.videoHeight || null,
    });
  }

  function reuseSource(role: SourceRole, source: ComparisonSource) {
    updateSource(role, { ...source, sourceId: `comparison-source-${role}`, placement: role === "a" ? "top" : "bottom", usageStatus: source.usageStatus === "à étudier" ? "étudiée" : source.usageStatus });
    setRegistryQuery("");
    setSourceUploadState((current) => ({ ...current, [role]: hasRealLocalPath(source.localPath) ? "ready" : "idle" }));
    setSourceUploadErrors((current) => ({ ...current, [role]: "" }));
    setNotice(`Source ${role.toUpperCase()} reprise depuis le registre.`);
  }

  async function save() {
    const saved: VideoComparisonProject = { ...currentDraft, updatedAt: new Date().toISOString() };
    const saveVersion = draftEditVersion.current;
    commitDraft(saved);
    setAutoSaveBlocked(false);
    setLocalPersistenceFailed(false);
    setPersistenceError("");
    const operation = createScopedToolRun(
      "comparison" as unknown as ToolId,
      { projectId, draftId: saved.capcutDraftId || activeProject.capcutDrafts[0]?.draftId || "" },
      [saved.sourceA.fileName, saved.sourceB.fileName, saved.updatedAt],
      { action: "save-plan", template: saved.comparisonTemplateId || DEFAULT_COMPARISON_TEMPLATE_ID },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const syncMessage = await persistProjectDocument({ comparison: saved, updatedAt: saved.updatedAt });
      if (draftEditVersion.current === saveVersion) setDraftDirty(false);
      try {
        const artifact = await createToolsArtifact({
          projectId,
          toolId: "comparison" as unknown as ToolId,
          name: `${activeProject.title.replace(/[^a-zA-Z0-9À-ÿ._-]+/g, "-") || "comparaison"}-plan.json`,
          kind: "json",
          mimeType: "application/json",
          data: saved,
          prompt: comparisonToCapCutMarkdown(saved, activeProject.title),
          metadata: { action: "save-plan", sourceA: saved.sourceA.fileName, sourceB: saved.sourceB.fileName, durationSeconds: saved.targetDurationSeconds },
          artifactId: operation.operationId + "-result",
        }).unwrap();
        dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true }, updatedAt: new Date().toISOString() }));
      } catch {
        dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { persisted: false }, nextAction: "Télécharger le plan CapCut avant de fermer.", updatedAt: new Date().toISOString() }));
      }
      setPersistenceError(syncMessage || "");
      setNotice(syncMessage
        ? workspaceSyncPendingNotice(syncMessage, "Montage")
        : "Montage enregistré dans le dossier vidéo actif et disponible pour les recherches futures.");
    } catch (cause) {
      const message = workspaceFailureMessage(cause);
      if (draftEditVersion.current === saveVersion) {
        setDraftDirty(true);
        setAutoSaveBlocked(true);
        setLocalPersistenceFailed(true);
      }
      setPersistenceError(message);
      setNotice(workspaceLocalFailureNotice(cause, "Montage"));
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    }
  }

  async function copyPlan() {
    const plan = comparisonToCapCutMarkdown(currentDraft, activeProject.title);
    try {
      await navigator.clipboard.writeText(plan);
      setNotice("Plan CapCut copié. Tu peux le coller dans tes notes de montage.");
    } catch {
      setNotice("Copie bloquée par le navigateur. Utilise Télécharger le plan.");
    }
  }

  async function copyMemory() {
    try {
      const response = await fetch("/api/memory/index", { cache: "no-store" });
      if (!response.ok) throw new Error("Le référentiel mémoire n’est pas disponible.");
      await navigator.clipboard.writeText(await response.text());
      setNotice("memory/index.md copié depuis l’interface.");
    } catch {
      setNotice("Copie impossible pour le moment. Ouvre ou télécharge memory/index.md depuis l’interface.");
    }
  }

  async function downloadMemory() {
    try {
      const response = await fetch("/api/memory/index?download=1", { cache: "no-store" });
      if (!response.ok) throw new Error("Le référentiel mémoire n’est pas disponible.");
      downloadTextFile("memory-index.md", await response.text(), "text/markdown");
      setNotice("memory/index.md téléchargé depuis l’interface.");
    } catch {
      setNotice("Téléchargement impossible pour le moment. Vérifie que le serveur local est démarré.");
    }
  }

  async function prepareForCapCut() {
    const prepared: VideoComparisonProject = {
      ...currentDraft,
      planStatus: "prêt pour CapCut",
      capcutProjectPath: "",
      capcutDraftId: "",
      capcutCreatedAt: "",
      capcutTimelineProfile: undefined,
      updatedAt: new Date().toISOString(),
    };
    capcutCreationRequestId.current = null;
    setCapcutResult(null);
    setCapcutError("");
    setPersistenceError("");
    setCapcutPersistencePending(false);
    commitDraft(prepared);
    const saveVersion = draftEditVersion.current;
    try {
      const syncMessage = await persistProjectDocument({ comparison: prepared, updatedAt: prepared.updatedAt });
      if (draftEditVersion.current === saveVersion) setDraftDirty(false);
      setAutoSaveBlocked(false);
      setLocalPersistenceFailed(false);
      setPersistenceError(syncMessage || "");
      setNotice(syncMessage
        ? workspaceSyncPendingNotice(syncMessage, "Plan préparé")
        : "Plan enregistré. Les fichiers locaux seront utilisés automatiquement pour créer le brouillon CapCut.");
    } catch (cause) {
      const message = workspaceFailureMessage(cause);
      if (draftEditVersion.current === saveVersion) {
        setDraftDirty(true);
        setAutoSaveBlocked(true);
        setLocalPersistenceFailed(true);
      }
      setPersistenceError(message);
      setNotice(workspaceLocalFailureNotice(cause, "Plan préparé"));
    }
  }

  async function persistCapcutLink(linkedProject: ContentProductionProject) {
    return persistProjectDocument({
      comparison: linkedProject.comparison,
      capcutDrafts: linkedProject.capcutDrafts,
      updatedAt: linkedProject.updatedAt,
    });
  }

  async function retryCapcutLink() {
    if (!capcutResult?.draftId || capcutAutomation === "saving") return;
    const updated: VideoComparisonProject = {
      ...currentDraft,
      planStatus: "monté dans CapCut",
      capcutProjectPath: capcutResult.projectPath,
      capcutDraftId: capcutResult.draftId,
      capcutCreatedAt: currentDraft.capcutCreatedAt || new Date().toISOString(),
      capcutTimelineProfile: capcutResult.timelineProfile === COMPARISON_TIMELINE_PROFILE ? COMPARISON_TIMELINE_PROFILE : undefined,
      updatedAt: new Date().toISOString(),
    };
    const capcutLink: CapCutDraftLink = {
      draftId: capcutResult.draftId,
      label: activeProject.title,
      linkedAt: updated.capcutCreatedAt || updated.updatedAt,
      relation: "created",
    };
    setCapcutAutomation("saving");
    setCapcutError("");
    setPersistenceError("");
    commitDraft(updated);
    try {
      const syncMessage = await persistCapcutLink({ ...activeProject, comparison: updated, capcutDrafts: [capcutLink], updatedAt: updated.updatedAt });
      setCapcutPersistencePending(false);
      setPersistenceError(syncMessage || "");
      setCapcutAutomation("done");
      setNotice(syncMessage
        ? workspaceSyncPendingNotice(syncMessage, "Liaison CapCut/Studio")
        : "La liaison du brouillon CapCut avec le projet Studio est enregistrée.");
    } catch (cause) {
      const message = workspaceFailureMessage(cause);
      setCapcutPersistencePending(true);
      setCapcutAutomation("error");
      setCapcutError(`Liaison Studio impossible : ${message}`);
      setNotice(`Le brouillon CapCut existe, mais sa liaison Studio reste en attente : ${message}`);
    }
  }

  async function createCapcutProject() {
    if (!canAutomateCapcut) return;
    if (capcutCreationInFlight.current) return;
    if (capcutLinkBlocked) {
      const currentLinkLabel = activeProject.capcutDrafts[0]?.label || capcutDraftId || "existant";
      const confirmed = window.confirm(`Le projet Studio « ${activeProject.title} » est déjà lié à « ${currentLinkLabel} ». Créer ce nouveau brouillon remplacera explicitement cette liaison. L’ancien projet CapCut ne sera pas supprimé. Continuer ?`);
      if (!confirmed) return;
    }
    capcutCreationInFlight.current = true;
    setCapcutAutomation("creating");
    setCapcutError("");
    setPersistenceError("");
    setCapcutResult(null);
    setNotice("CapCut prépare le nouveau brouillon : contrôle des vidéos, copie du modèle et écriture de la timeline…");
    const requestId = capcutCreationRequestId.current || newCapcutRequestId();
    capcutCreationRequestId.current = requestId;
    let createdResult: CapcutAutomationResult | null = null;
    try {
      const response = await fetchCapcut(`${CAPCUT_API_ROOT}/comparison/create`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title: activeProject.title, comparison: currentDraft, launch: true, requestId }),
      }, CAPCUT_CREATE_TIMEOUT_MS);
      const payload = await response.json().catch(() => ({})) as { error?: string; result?: CapcutAutomationResult };
      if (!response.ok) throw new Error(payload.error || "La création du brouillon CapCut a échoué.");
      const result = payload.result as CapcutAutomationResult;
      if (!result?.projectPath || !result.draftId) throw new Error("Le service CapCut a répondu sans chemin de projet ni draftId. Aucun brouillon n’a été lié.");
      createdResult = result;
      setCapcutResult(result);
      const updated: VideoComparisonProject = {
        ...currentDraft,
        planStatus: "monté dans CapCut",
        capcutProjectPath: result.projectPath,
        capcutDraftId: result.draftId,
        capcutCreatedAt: new Date().toISOString(),
        capcutTimelineProfile: result.timelineProfile === COMPARISON_TIMELINE_PROFILE ? COMPARISON_TIMELINE_PROFILE : undefined,
        updatedAt: new Date().toISOString(),
      };
      commitDraft(updated);
      const capcutLink: CapCutDraftLink = {
        draftId: result.draftId,
        label: activeProject.title,
        linkedAt: updated.capcutCreatedAt || updated.updatedAt,
        relation: "created",
      };
      const syncMessage = await persistCapcutLink({ ...activeProject, comparison: updated, capcutDrafts: [capcutLink], updatedAt: updated.updatedAt });
      capcutCreationRequestId.current = null;
      setCapcutPersistencePending(false);
      setPersistenceError(syncMessage || "");
      setCapcutAutomation("done");
      setNotice(syncMessage
        ? workspaceSyncPendingNotice(syncMessage, "Liaison du projet CapCut")
        : result.launched ? "Projet CapCut créé et ouvert automatiquement dans l’éditeur." : "Projet CapCut créé et enregistré. Ouvre CapCut pour le retrouver dans les brouillons locaux.");
    } catch (cause) {
      const message = createdResult ? workspaceFailureMessage(cause) : capcutFailureMessage(cause);
      const fullMessage = createdResult
        ? `Le brouillon CapCut a été créé, mais la liaison Studio n’a pas été enregistrée localement : ${message}`
        : message;
      setCapcutAutomation("error");
      setCapcutPersistencePending(Boolean(createdResult));
      setCapcutError(fullMessage);
      setNotice(`Création CapCut impossible : ${fullMessage}`);
    } finally {
      capcutCreationInFlight.current = false;
    }
  }

  function updateSegment(id: string, patch: Partial<VideoComparisonProject["timeline"][number]>) {
    const timeline = currentDraft.timeline.map((segment) => segment.id === id ? { ...segment, ...patch } : segment);
    const lastEnd = timeline.at(-1)?.endSeconds;
    const targetDurationSeconds = typeof lastEnd === "number" && Number.isFinite(lastEnd) && lastEnd > 0 ? lastEnd : currentDraft.targetDurationSeconds;
    updateDraft({ comparisonTemplateId: "custom", timeline, targetDurationSeconds });
  }

  function removeSegment(id: string) {
    const timeline = currentDraft.timeline.filter((segment) => segment.id !== id);
    const lastEnd = timeline.at(-1)?.endSeconds;
    const targetDurationSeconds = typeof lastEnd === "number" && Number.isFinite(lastEnd) && lastEnd > 0 ? lastEnd : 0;
    updateDraft({ comparisonTemplateId: "custom", timeline, targetDurationSeconds });
  }

  function addSegment() {
    const last = currentDraft.timeline.at(-1);
    const hasFinalTextSegment = last?.layout === "text-only";
    const insertAt = hasFinalTextSegment ? currentDraft.timeline.length - 1 : currentDraft.timeline.length;
    const previous = currentDraft.timeline[insertAt - 1];
    const start = previous?.endSeconds || 0;
    let sequence = currentDraft.timeline.length + 1;
    let id = `comparison-segment-${sequence}`;
    while (currentDraft.timeline.some((segment) => segment.id === id)) {
      sequence += 1;
      id = `comparison-segment-${sequence}`;
    }
    const added = { id, startSeconds: start, endSeconds: start + 5, layout: "split" as const, caption: "Nouveau plan", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "" };
    const timeline = hasFinalTextSegment && last
      ? [...currentDraft.timeline.slice(0, insertAt), added, { ...last, startSeconds: last.startSeconds + 5, endSeconds: last.endSeconds + 5 }]
      : [...currentDraft.timeline, added];
    updateDraft({ comparisonTemplateId: "custom", targetDurationSeconds: timeline.at(-1)?.endSeconds || start + 5, timeline });
  }

  function openNewComparisonDialog() {
    if (!onCreateStudioProject) return;
    setNewComparisonTitle("");
    setNewComparisonDialogOpen(true);
    setNotice("");
  }

  async function createNewComparison() {
    const title = newComparisonTitle.trim();
    if (!title) {
      setNotice("Donne un titre au nouveau montage avant de le créer.");
      return;
    }
    if (title.length > 120) {
      setNotice("Le titre doit contenir au maximum 120 caractères.");
      return;
    }
    setNewComparisonDialogOpen(false);
    setNewComparisonTitle("");
    onCreateStudioProject?.(title);
    setNotice(`Le gestionnaire de projets va créer « ${title} » avec une liaison CapCut obligatoire.`);
  }

  function goToWorkflowStep(step: number) {
    const next = Math.min(workflowSteps.length, Math.max(1, step));
    setWorkflowStep(next);
    window.requestAnimationFrame(() => {
      document.getElementById(`comparison-step-panel-${next}`)?.parentElement?.scrollIntoView({ behavior: "smooth", block: "start" });
    });
  }

  function defaultLocalPreviewUrl(role: SourceRole, source: ComparisonSource): string {
    const reference = role === "a" ? defaultComparisonSourceA() : defaultComparisonSourceB();
    if (source.canonicalUrl !== reference.canonicalUrl || source.fileName !== reference.fileName) return "";
    return `/api/video/local-source?key=${role}`;
  }

  function renderOverviewSource(role: SourceRole) {
    const source = role === "a" ? currentDraft.sourceA : currentDraft.sourceB;
    const previewUrl = previewUrls[role] || defaultLocalPreviewUrl(role, source);
    const duration = source.durationSeconds ? `${source.durationSeconds} s` : "Durée à contrôler";
    const dimensions = source.width && source.height ? `${source.width} × ${source.height}` : "Dimensions à contrôler";
    const fileReady = hasRealLocalPath(source.localPath);
    return (
      <article className={`comparison-overview-source comparison-overview-source-${role}`} key={role}>
        <div className="comparison-overview-source-heading"><span className="comparison-eyebrow">SOURCE {role.toUpperCase()}</span><span className={fileReady ? "comparison-overview-status is-ready" : "comparison-overview-status"}>{fileReady ? "Fichier prêt" : "Fichier à choisir"}</span></div>
        <div className="comparison-overview-source-body">
          <div className="comparison-overview-thumb" aria-label={`Aperçu de la source ${role.toUpperCase()}`}>
            {previewUrl ? <video src={previewUrl} muted playsInline preload="metadata" /> : <span>{role.toUpperCase()}</span>}
          </div>
          <div className="comparison-overview-source-copy"><strong>{sourceLabel(source, role)}</strong><span>{source.fileName || "Aucun fichier local relié"}</span><div><small>{duration}</small><small>{dimensions}</small><small>{source.platform || "Plateforme à préciser"}</small></div></div>
        </div>
        <button type="button" className="comparison-overview-link" onClick={() => goToWorkflowStep(1)}>Modifier la source <span aria-hidden="true">→</span></button>
      </article>
    );
  }

  function previewDownloadUrl(value: string): string {
    return value.startsWith("/api/video/local-source") ? `${value}&download=1` : value;
  }

  function renderSource(role: SourceRole) {
    const source = role === "a" ? currentDraft.sourceA : currentDraft.sourceB;
    const matches = role === "a" ? registryMatches.a : registryMatches.b;
    return (
      <article className="comparison-source-card">
        <div className="comparison-source-heading">
          <div><span className="comparison-eyebrow">SOURCE {role.toUpperCase()}</span><h3>{sourceLabel(source, role)}</h3></div>
          <span className={`comparison-placement comparison-placement-${source.placement}`}>{source.placement === "top" ? "Haut" : "Bas"}</span>
        </div>
        <label>Nom affiché<input value={source.label} onChange={(event) => updateSource(role, { label: event.target.value })} /></label>
        <label>URL de référence (facultative)<input value={source.canonicalUrl} onChange={(event) => updateUrl(role, event.target.value)} placeholder="https://…" />{source.canonicalUrl ? <a className="comparison-source-link" href={source.canonicalUrl} target="_blank" rel="noreferrer">Ouvrir la référence ↗</a> : null}</label>
        <p className="comparison-help">Identifiant détecté : <code>{source.videoId || "à renseigner"}</code></p>
        <div className="comparison-form-grid">
          <label>Plateforme<select value={source.platform} onChange={(event) => updateSource(role, { platform: event.target.value as ComparisonSource["platform"] })}><option value="Autre">Autre</option><option value="TikTok">TikTok</option></select></label>
          <label>Créateur<input value={source.creator} onChange={(event) => updateSource(role, { creator: event.target.value })} /></label>
          <label>Statut d’utilisation<select value={source.usageStatus} onChange={(event) => updateSource(role, { usageStatus: event.target.value as ComparisonUsageStatus })}>{usageOptions.map((value) => <option key={value}>{value}</option>)}</select></label>
          <label>Placement par défaut<select value={source.placement} onChange={(event) => updateSource(role, { placement: event.target.value as "top" | "bottom" })}><option value="top">A en haut</option><option value="bottom">B en bas</option></select></label>
        </div>
        <div className={`comparison-registry ${matches.length || source.usageStatus !== "à étudier" ? "has-match" : ""}`}>
          <strong>{matches.length ? `Déjà retrouvée dans ${matches.length} projet${matches.length > 1 ? "s" : ""}` : source.usageStatus === "à étudier" ? "Pas encore retrouvée dans un autre projet" : `Statut enregistré : ${source.usageStatus}`}</strong>
          {matches.length ? <span>{matches.map((item) => item.title).join(" · ")}</span> : <span>{source.usageStatus === "à étudier" ? "Enregistre ce comparatif pour que cette URL soit retrouvable à l’avenir." : "Mets à jour le statut après chaque étude, utilisation ou publication."}</span>}
        </div>
      </article>
    );
  }

  function renderLocalSource(role: SourceRole) {
    const source = role === "a" ? currentDraft.sourceA : currentDraft.sourceB;
    const preview = previewUrls[role];
    const localPreview = defaultLocalPreviewUrl(role, source);
    const previewSource = preview || localPreview;
    const previewFailed = previewErrors[role];
    return (
      <article className="comparison-source-card comparison-local-source-card">
        <div className="comparison-source-heading"><div><span className="comparison-eyebrow">FICHIER LOCAL {role.toUpperCase()}</span><h3>{sourceLabel(source, role)}</h3></div><span className="comparison-placement comparison-placement-local">MP4</span></div>
        <label>Chemin local géré automatiquement<textarea value={source.localPath} readOnly rows={3} placeholder="Le chemin sera rempli automatiquement après la sélection du MP4." /></label>
        <label className="comparison-file-picker">Choisir un MP4 depuis cette interface<input type="file" accept="video/*,.mp4" onChange={(event) => void handleFile(role, event.target.files?.[0])} /></label>
        <div className="comparison-source-meta"><span>{source.fileName || "Nom de fichier à renseigner"}</span><span>{source.width && source.height ? `${source.width}×${source.height}` : "dimensions à contrôler"}</span><span>{source.durationSeconds ? `${source.durationSeconds} s` : "durée à contrôler"}</span><span>{sourceUploadState[role] === "uploading" ? "Copie en cours…" : sourceUploadState[role] === "ready" ? "Prêt pour CapCut" : sourceUploadState[role] === "error" ? "Copie à relancer" : "En attente du MP4"}</span></div>
        {sourceUploadErrors[role] ? <p className="comparison-upload-error" role="alert">{sourceUploadErrors[role]}</p> : null}
        {previewSource && !previewFailed ? <div className="comparison-source-preview-wrap"><video className="comparison-source-preview" src={previewSource} controls muted playsInline onLoadedMetadata={(event) => updateVideoMetadata(role, event)} onError={() => setPreviewErrors((current) => ({ ...current, [role]: true }))}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} /></video><a className="comparison-source-download" href={previewDownloadUrl(previewSource)} download>Ouvrir / télécharger depuis l’interface ↗</a></div> : <div className="comparison-source-empty">{previewFailed ? "L’aperçu local n’a pas pu être ouvert. Choisis le MP4 ci-dessus pour le recopier localement." : "Choisis le MP4 pour vérifier l’aperçu ici."}</div>}
        <label>Notes de provenance<textarea value={source.notes} onChange={(event) => updateSource(role, { notes: event.target.value })} rows={2} /></label>
      </article>
    );
  }

  function renderIntroMotion() {
    const intro = currentDraft.introMotion;
    return (
      <article className="comparison-source-card comparison-intro-motion-card">
        <div className="comparison-source-heading"><div><span className="comparison-eyebrow">INTRO MOTION RÉELLE</span><h3>{intro.label}</h3></div><span className="comparison-placement comparison-placement-local">0–{introductionEndSeconds} s</span></div>
        <p className="comparison-help">Place cette vidéo d’introduction sur la piste basse de 0 à {introductionEndSeconds} s. Les textes déjà présents restent dans l’image ; CapCut n’ajoutera donc pas d’accroche en doublon.</p>
        <label className="comparison-capcut-options"><span><input type="checkbox" checked={intro.enabled} onChange={(event) => updateDraft({ introMotion: { ...intro, enabled: event.target.checked } })} /> Utiliser cette intro motion dans le nouveau brouillon CapCut</span></label>
        <label>Nom affiché<input value={intro.label} onChange={(event) => updateDraft({ introMotion: { ...intro, label: event.target.value } })} /></label>
        <label>Chemin local géré automatiquement<textarea value={intro.localPath} readOnly rows={3} placeholder="Le chemin sera rempli automatiquement après la sélection de la vidéo." /></label>
        <label className="comparison-file-picker">Choisir la vidéo motion depuis cette interface<input type="file" accept="video/*,.mp4,.webm" onChange={(event) => void handleIntroMotionFile(event.target.files?.[0])} /></label>
        <div className="comparison-source-meta"><span>{intro.fileName || "Aucune intro motion sélectionnée"}</span><span>{intro.width && intro.height ? `${intro.width}×${intro.height}` : "dimensions à contrôler"}</span><span>{intro.durationSeconds ? `${intro.durationSeconds} s` : "durée à contrôler"}</span><span>{intro.enabled ? "Intro active" : "Intro ignorée"}</span></div>
        {introMotionPreviewUrl ? <div className="comparison-source-preview-wrap"><video className="comparison-source-preview" src={introMotionPreviewUrl} controls muted playsInline><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} /></video><a className="comparison-source-download" href={introMotionPreviewUrl} download={intro.fileName || "intro-motion"}>Ouvrir / télécharger depuis l’interface ↗</a></div> : null}
        <label>Notes de provenance<textarea value={intro.notes} onChange={(event) => updateDraft({ introMotion: { ...intro, notes: event.target.value } })} rows={2} /></label>
      </article>
    );
  }

  function renderPrice(role: SourceRole) {
    const price = role === "a" ? currentDraft.priceA : currentDraft.priceB;
    return (
      <article className="comparison-price-card">
        <div className="comparison-card-heading"><div><span className="comparison-eyebrow">DONNÉE {role.toUpperCase()}</span><h3>{formatComparisonValue(price)}</h3></div><span className="comparison-confidence">Confiance {price.confidence}</span></div>
        <div className="comparison-form-grid comparison-price-fields">
          <label>Valeur min.<input type="number" min="0" value={price.min ?? ""} onChange={(event) => updatePrice(role, { min: event.target.value === "" ? null : Number(event.target.value) })} placeholder="ex. 25" /></label>
          <label>Valeur max.<input type="number" min="0" value={price.max ?? ""} onChange={(event) => updatePrice(role, { max: event.target.value === "" ? null : Number(event.target.value) })} placeholder="ex. 45" /></label>
          <label>Unité<input value={price.currency} onChange={(event) => updatePrice(role, { currency: event.target.value.toUpperCase() })} placeholder="EUR, points, km…" /></label>
          <label>Périmètre<input value={price.region} onChange={(event) => updatePrice(role, { region: event.target.value })} placeholder="pays, période, catégorie…" /></label>
          <label>Niveau de confiance<select value={price.confidence} onChange={(event) => updatePrice(role, { confidence: event.target.value as ComparisonPrice["confidence"] })}><option>inconnue</option><option>faible</option><option>moyenne</option><option>élevée</option></select></label>
        </div>
        <label>Hypothèses obligatoires<textarea value={price.assumptions} onChange={(event) => updatePrice(role, { assumptions: event.target.value })} rows={3} /></label>
        <div className="comparison-form-grid"><label>Comprend<input value={price.includes} onChange={(event) => updatePrice(role, { includes: event.target.value })} /></label><label>Ne comprend pas<input value={price.excludes} onChange={(event) => updatePrice(role, { excludes: event.target.value })} /></label></div>
        <p className="comparison-help">Présente une fourchette et ses hypothèses, jamais une valeur inventée à partir d’une vidéo.</p>
      </article>
    );
  }

  function renderMoreActions() {
    return <div>
      {onCreateStudioProject ? <button type="button" className="comparison-button" onClick={openNewComparisonDialog}>Nouveau montage</button> : null}
      <button type="button" className="comparison-button" onClick={() => void copyPlan()}>Copier le plan CapCut</button>
      <button type="button" className="comparison-button" onClick={() => downloadTextFile(`${activeProject.projectId}-assemblage-capcut.md`, comparisonToCapCutMarkdown(currentDraft, activeProject.title), "text/markdown")}>Télécharger le plan</button>
      <button type="button" className="comparison-button" onClick={() => void copyMemory()}>Copier memory/index.md</button>
      <button type="button" className="comparison-button" onClick={() => void downloadMemory()}>Télécharger memory/index.md</button>
      <a className="comparison-button comparison-button-dark" href="https://www.capcut.com/" target="_blank" rel="noreferrer">Ouvrir CapCut ↗</a>
    </div>;
  }

  function renderTimelineEditor() {
    return <div className="comparison-timeline-table">
      <div className="comparison-timeline-head"><span>Temps</span><span>Disposition</span><span>Texte / intention</span><span>Départ A / B</span><span>Action</span></div>
      {currentDraft.timeline.map((segment) => <div className="comparison-timeline-row" key={segment.id}>
        <div className="comparison-time-fields"><input type="number" min="0" step="0.1" value={segment.startSeconds} onChange={(event) => updateSegment(segment.id, { startSeconds: Number(event.target.value) })} aria-label="Début en secondes" /><span>→</span><input type="number" min="0" step="0.1" value={segment.endSeconds} onChange={(event) => updateSegment(segment.id, { endSeconds: Number(event.target.value) })} aria-label="Fin en secondes" /></div>
        <select value={segment.layout} onChange={(event) => updateSegment(segment.id, { layout: event.target.value as ComparisonLayout })}>{layoutOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select>
        <label className="comparison-inline-field"><span className="sr-only">Texte du plan</span><input value={segment.caption} onChange={(event) => updateSegment(segment.id, { caption: event.target.value })} /></label>
        <div className="comparison-time-fields"><input type="number" min="0" step="0.1" value={segment.sourceAStartSeconds} onChange={(event) => updateSegment(segment.id, { sourceAStartSeconds: Number(event.target.value) })} aria-label="Départ source A" /><span>/</span><input type="number" min="0" step="0.1" value={segment.sourceBStartSeconds} onChange={(event) => updateSegment(segment.id, { sourceBStartSeconds: Number(event.target.value) })} aria-label="Départ source B" /></div>
        <button type="button" className="comparison-icon-button" onClick={() => removeSegment(segment.id)} aria-label={`Supprimer ${segment.caption}`}>×</button>
        <textarea className="comparison-timeline-note" value={segment.note} onChange={(event) => updateSegment(segment.id, { note: event.target.value })} rows={1} placeholder="Note CapCut" />
      </div>)}
    </div>;
  }

  function renderCreationActions() {
    return <>
      <div className="comparison-capcut-checklist">
        <strong>Ce qui sera créé automatiquement dans CapCut</strong>
        <span>☑ Nouveau projet local distinct</span>
        {currentDraft.introMotion.enabled ? <span>☑ Intro motion optionnelle sur la piste basse pendant 0 à 5 s</span> : <span>☑ Accroche de 0 à 5 s sur texte seul</span>}
        <span>☑ Modèle : {comparisonTemplateLabel(currentDraft.comparisonTemplateId)}</span>
        <span>☑ Séquence : {comparisonTemplateSequenceLabel(currentDraft.comparisonTemplateId)} · répétée sur les blocs de 3 s</span>
        <span>☑ A en haut et B en bas sur les plans partagés</span>
        <span>☑ Chaque source avance seulement lorsqu’elle est affichée ; les plans deux vues utilisent la suite de A et B</span>
        <span>☑ Textes de fin séparés sur deux pistes CapCut</span>
        <span>☑ Audio optionnel injecté s’il est activé et fourni</span>
      </div>
      <div className="comparison-capcut-actions">
        <button type="button" className="comparison-button" disabled={!canPrepare} onClick={prepareForCapCut}>Enregistrer le plan</button>
        <button type="button" className="comparison-button comparison-button-dark comparison-prepare-button" disabled={capcutActionDisabled} onClick={() => void capcutActionHandler()}>{capcutActionLabel}</button>
      </div>
      {!canAutomateCapcut && !capcutPersistencePending ? <p className="comparison-help">{capcutLinkBlocked ? `Ce projet Studio est déjà lié à « ${activeProject.capcutDrafts[0]?.label || capcutDraftId || "un projet CapCut"} ». Le bouton de création demandera une confirmation avant de remplacer explicitement cette liaison ; l’ancien projet ne sera pas supprimé.` : "Pour activer l’automatisation : sélectionne les deux MP4, renseigne les textes et vérifie les paramètres. Les fichiers sélectionnés sont copiés et leurs chemins sont remplis automatiquement. Les données comparatives restent facultatives."}</p> : null}
      {operationError ? <div className="comparison-capcut-error" role="alert"><strong>{operationErrorTitle}</strong><span>{operationError}</span><small>{operationErrorNote}</small></div> : null}
      {capcutResult || currentDraft.capcutProjectPath ? <div className="comparison-capcut-result" role="status"><strong>Projet CapCut généré</strong><span>{capcutResult?.videoTrackCount ?? 2} pistes vidéo · {capcutResult?.audioTrackCount ?? 0} piste audio · {capcutResult?.textSegmentCount ?? 3} textes · {capcutResult?.textTrackCount ?? 2} pistes texte · {Math.round((capcutResult?.durationSeconds ?? currentDraft.targetDurationSeconds) * 10) / 10} s</span><code>{capcutResult?.projectPath || currentDraft.capcutProjectPath}</code><small>{capcutResult?.launched ? "CapCut a été ouvert automatiquement sur ce brouillon." : "Ouvre CapCut pour retrouver ce brouillon local."}</small></div> : null}
    </>;
  }

  return (
    <section className={`comparison-builder ${embedded ? "comparison-builder-embedded" : ""}`}>
      {embedded ? <StudioContextBarSurface surface="tool:comparison">
        <div className="studio-contextbar-workflow-head">
          <span className="studio-contextbar-label"><small>MONTAGE DANS LE DOSSIER STUDIO LIÉ</small><strong>{activeProject.title}</strong></span>
          <span className={`studio-contextbar-status ${autosaveClassName}`}>{autosaveLabel}</span>
          <span className="studio-contextbar-chip studio-contextbar-chip-warning">{readinessCompleted}/{readinessItems.length} contrôles</span>
        </div>
        <span className="studio-contextbar-spacer" />
        <div className="studio-contextbar-workflow-actions">
          {onCreateStudioProject ? <button type="button" className="studio-contextbar-action" onClick={openNewComparisonDialog}>＋ Nouveau montage</button> : null}
          <button type="button" className="studio-contextbar-action" onClick={prepareForCapCut} disabled={!canPrepare}>Enregistrer le plan</button>
          <button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => void capcutActionHandler()} disabled={capcutActionDisabled}>{capcutAutomation === "saving" ? "Enregistrement…" : capcutPersistencePending ? "Réessayer la liaison" : capcutAutomation === "creating" ? "Création…" : capcutAutomation === "error" ? "Réessayer" : "Créer dans CapCut"}</button>
          <details className="studio-contextbar-menu">
            <summary className="studio-contextbar-action" aria-label="Plus d’actions">Actions <span aria-hidden="true">⌄</span></summary>
            <div className="studio-contextbar-menu-panel"><button type="button" className="studio-contextbar-menu-action" onClick={save}>Sauvegarder dans le projet</button></div>
          </details>
        </div>
        <div className="studio-contextbar-stepper" aria-label="Étapes du comparateur">{workflowSteps.map((step) => <button type="button" key={step.number} className={workflowStep === step.number ? "active" : ""} onClick={() => goToWorkflowStep(step.number)}><b>{workflowStepCompletion[step.number] ? "✓" : String(step.number).padStart(2, "0")}</b><span>{step.label}</span></button>)}</div>
      </StudioContextBarSurface> : null}
      <header className="comparison-builder-header">
        <div><p className="comparison-eyebrow">OUTIL D’ASSEMBLAGE · CAPCUT LOCAL · 0 €</p><h1>Assembler Vidéo A + Vidéo B</h1><p>Prépare un montage unique à partir de deux vidéos choisies par toi dans le dossier Studio lié « {activeProject.title} » ; les deux sources sont identifiées comme Vidéo A et Vidéo B.</p></div>
        <div className="comparison-header-actions"><button type="button" className="comparison-button comparison-button-primary" onClick={save}>Enregistrer dans le projet actif</button><details className="comparison-more-actions"><summary>Plus d’actions</summary><div>{onCreateStudioProject ? <button type="button" className="comparison-button" onClick={openNewComparisonDialog}>Nouveau montage</button> : null}<button type="button" className="comparison-button" onClick={() => void copyPlan()}>Copier le plan CapCut</button><button type="button" className="comparison-button" onClick={() => downloadTextFile(`${activeProject.projectId}-assemblage-capcut.md`, comparisonToCapCutMarkdown(currentDraft, activeProject.title), "text/markdown")}>Télécharger le plan</button><button type="button" className="comparison-button" onClick={() => void copyMemory()}>Copier memory/index.md</button><button type="button" className="comparison-button" onClick={() => void downloadMemory()}>Télécharger memory/index.md</button><a className="comparison-button comparison-button-dark" href="https://www.capcut.com/" target="_blank" rel="noreferrer">Ouvrir CapCut ↗</a></div></details></div>
      </header>

      <div className="comparison-mobile-status" aria-label="État du montage mobile"><span className={autosaveClassName}>{autosaveLabel}</span><span className="comparison-mobile-controls">{readinessCompleted}/{readinessItems.length} contrôles</span></div>
      <div className="comparison-mobile-actions">
        <button type="button" className="comparison-button comparison-button-primary" disabled={capcutActionDisabled} onClick={() => void capcutActionHandler()}>{capcutActionLabel === "Créer et ouvrir dans CapCut" ? "✦  Créer dans CapCut" : capcutActionLabel}</button>
        <div className="comparison-mobile-secondary-actions"><button type="button" className="comparison-button" disabled={!canPrepare} onClick={prepareForCapCut}>Enregistrer le plan</button><details className="comparison-more-actions comparison-mobile-more-actions"><summary className="comparison-button">Actions</summary>{renderMoreActions()}</details></div>
      </div>

      <div className={`comparison-notice ${operationError ? "is-error" : ""}`} role={operationError ? "alert" : "status"}><span>{operationError ? (capcutPersistencePending ? "Liaison en attente" : capcutError ? "Création refusée" : "Synchronisation en attente") : currentDraft.planStatus}</span><span className={autosaveClassName}>{autosaveLabel}</span><p>{projectId ? `Le dossier vidéo affiché est le dossier actif « ${activeProject.title} ». ` : "Un dossier Studio lié à CapCut est obligatoire. "}« Nouveau montage » ouvre le gestionnaire central pour créer ou lier le prochain dossier. La création CapCut génère ensuite un brouillon séparé. CapCut doit être fermé pendant l’écriture.</p>{capcutNotice}</div>
      <div className="comparison-workspace-layout">
         <div className={`comparison-content-column comparison-content-step-${workflowStep}`}>
           <div id="comparison-workflow-panel" className="comparison-workflow-accordion" aria-label="Étapes de préparation CapCut">
             <article className={`comparison-step-card ${workflowStep === 1 ? "is-active" : ""} ${workflowStepCompletion[1] ? "is-complete" : ""}`}>
               <button type="button" className="comparison-workflow-step" aria-expanded={workflowStep === 1} aria-controls="comparison-step-panel-1" aria-current={workflowStep === 1 ? "step" : undefined} onClick={() => goToWorkflowStep(1)}><span className="comparison-workflow-step-number">{workflowStepCompletion[1] ? "✓" : "01"}</span><span className="comparison-workflow-step-copy"><strong>Sources</strong><small>{workflowStepCompletion[1] ? "Validée" : workflowStep === 1 ? "En cours" : "À faire"}</small></span><span className="comparison-workflow-step-chevron" aria-hidden="true">{workflowStep === 1 ? "⌃" : "⌄"}</span></button>
               <div id="comparison-step-panel-1" className="comparison-step-content" role="region" aria-label="Sources" hidden={workflowStep !== 1}>
                 <div className="comparison-source-quick-actions"><strong>Indique les vidéos de départ</strong><div><label className="comparison-source-quick-button"><span aria-hidden="true">▷</span> Sélectionner Vidéo A<input type="file" accept="video/*,.mp4" onChange={(event) => void handleFile("a", event.target.files?.[0])} /></label><label className="comparison-source-quick-button"><span aria-hidden="true">▷</span> Sélectionner Vidéo B<input type="file" accept="video/*,.mp4" onChange={(event) => void handleFile("b", event.target.files?.[0])} /></label></div></div>

      <section id="comparison-step-platform" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 1 · SOURCES ET REGISTRE</span><h2>Identifier les deux sources</h2></div><p>Conserve, si tu en as une, l’URL de référence, la plateforme et le contexte de chaque vidéo. Ces informations servent à retrouver la source et à documenter son usage.</p></div><div className="comparison-registry-search"><label>Rechercher une source déjà étudiée<input value={registryQuery} onChange={(event) => setRegistryQuery(event.target.value)} placeholder="URL, identifiant, créateur, fichier…" /></label>{registryQuery.trim() ? <div className="comparison-registry-results" role="listbox" aria-label="Résultats du registre">{registryResults.length ? registryResults.map((entry) => <div className="comparison-registry-result" key={`${entry.projectId}-${entry.role}`}><div><strong>{entry.source.label}</strong><span>{entry.source.videoId || entry.source.canonicalUrl} · {entry.projectTitle} · Source {entry.role}</span></div><div><button type="button" className="comparison-button" onClick={() => reuseSource("a", entry.source)}>Reprendre en A</button><button type="button" className="comparison-button" onClick={() => reuseSource("b", entry.source)}>Reprendre en B</button></div></div>) : <p>Aucun résultat dans les montages enregistrés.</p>}</div> : <p className="comparison-help">La recherche porte sur les sources enregistrées dans tes projets. Enregistre cette fiche pour qu’elle apparaisse ici plus tard.</p>}</div><div className="comparison-source-grid">{renderSource("a")}{renderSource("b")}</div></section>
               </div>
             </article>
             <article className={`comparison-step-card ${workflowStep === 2 ? "is-active" : ""} ${workflowStepCompletion[2] ? "is-complete" : ""}`}>
               <button type="button" className="comparison-workflow-step" aria-expanded={workflowStep === 2} aria-controls="comparison-step-panel-2" aria-current={workflowStep === 2 ? "step" : undefined} onClick={() => goToWorkflowStep(2)}><span className="comparison-workflow-step-number">{workflowStepCompletion[2] ? "✓" : "02"}</span><span className="comparison-workflow-step-copy"><strong>Fichiers locaux</strong><small>{workflowStepCompletion[2] ? "Validée" : workflowStep === 2 ? "En cours" : "À faire"}</small></span><span className="comparison-workflow-step-chevron" aria-hidden="true">{workflowStep === 2 ? "⌃" : "⌄"}</span></button>
               <div id="comparison-step-panel-2" className="comparison-step-content" role="region" aria-label="Fichiers locaux" hidden={workflowStep !== 2}>

      <section id="comparison-step-local" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 2 · FICHIERS LOCAUX</span><h2>Relier les MP4 au montage</h2></div><p>Renseigne le chemin local ou choisis le fichier ici. Les fichiers choisis sont recopiés dans l’espace de travail pour que l’injection CapCut reste reproductible.</p></div><div className="comparison-source-grid">{renderLocalSource("a")}{renderLocalSource("b")}</div><details className="comparison-intro-motion-dropdown"><summary className="comparison-intro-motion-summary"><span className="comparison-intro-motion-summary-copy"><span className="comparison-eyebrow">OPTIONNEL · INTRO MOTION</span><strong>Ajouter une intro motion réelle</strong><small>{currentDraft.introMotion.fileName ? `${currentDraft.introMotion.fileName} · ${currentDraft.introMotion.enabled ? "active" : "sélectionnée mais ignorée"}` : "La section reste cachée tant qu’elle n’est pas ouverte."}</small></span><span className="comparison-intro-motion-summary-chevron" aria-hidden="true">⌄</span></summary><div className="comparison-intro-motion-grid">{renderIntroMotion()}</div></details></section>
               </div>
             </article>
             <article className={`comparison-step-card ${workflowStep === 3 ? "is-active" : ""} ${workflowStepCompletion[3] ? "is-complete" : ""}`}>
               <button type="button" className="comparison-workflow-step" aria-expanded={workflowStep === 3} aria-controls="comparison-step-panel-3" aria-current={workflowStep === 3 ? "step" : undefined} onClick={() => goToWorkflowStep(3)}><span className="comparison-workflow-step-number">{workflowStepCompletion[3] ? "✓" : "03"}</span><span className="comparison-workflow-step-copy"><strong>Structure & contenu</strong><small>{workflowStepCompletion[3] ? "Validée" : workflowStep === 3 ? "En cours" : "À faire"}</small></span><span className="comparison-workflow-step-chevron" aria-hidden="true">{workflowStep === 3 ? "⌃" : "⌄"}</span></button>
               <div id="comparison-step-panel-3" className="comparison-step-content" role="region" aria-label="Structure et contenu" hidden={workflowStep !== 3}>

      <section className="comparison-section comparison-optional-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">OPTIONNEL · DONNÉE COMPARATIVE</span><h2>Ajouter une donnée à révéler</h2></div><button type="button" className="comparison-button" aria-expanded={showComparativeData} onClick={() => setShowComparativeData((current) => !current)}>{showComparativeData ? "Masquer les champs" : "Afficher les champs"}</button></div><p className="comparison-section-intro">Prix, score, durée, distance ou autre valeur : cette information peut enrichir la révélation, mais elle ne bloque jamais l’assemblage des deux vidéos.</p>{showComparativeData ? <><div className="comparison-price-grid">{renderPrice("a")}{renderPrice("b")}</div><p className="comparison-help">Pour injecter une valeur dans un texte, utilise <code>[donnée A]</code>, <code>[donnée A min]</code>, <code>[donnée A max]</code> et les mêmes jetons pour B. Les anciens jetons <code>[prix A]</code> restent compatibles.</p></> : <div className="comparison-optional-collapsed"><strong>Aucune donnée comparative obligatoire</strong><span>Les textes peuvent rester génériques. Ouvre cette section seulement si une valeur documentée doit apparaître à l’écran.</span></div>}</section>

          <section id="comparison-step-copy" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">PRÉPARATION · NARRATION</span><h2>Retenir l’attention avant la révélation</h2></div><p>Ne révèle pas le résultat comparatif pendant les cinq premières secondes. Le contenu exact reste entièrement paramétrable.</p></div><div className="comparison-copy-grid"><label><span>Accroche · 0 à 5 s</span><textarea value={currentDraft.hook} onChange={(event) => updateDraft({ hook: event.target.value })} rows={4} /></label><label><span>Révélation comparative</span><textarea value={currentDraft.reveal} onChange={(event) => updateDraft({ reveal: event.target.value })} rows={4} /></label><label><span>Appel à l’action final</span><textarea value={currentDraft.cta} onChange={(event) => updateDraft({ cta: event.target.value })} rows={4} /></label></div><details className="comparison-narration-notes-dropdown"><summary className="comparison-narration-notes-summary"><span className="comparison-narration-notes-summary-copy"><strong>Ajouter une voix off ou une musique</strong><small>Options facultatives pour enrichir le montage</small></span><span className="comparison-narration-notes-summary-chevron" aria-hidden="true">⌄</span></summary><div className="comparison-form-grid comparison-notes-grid"><label>Voix off<textarea value={currentDraft.voiceOverNote} onChange={(event) => updateDraft({ voiceOverNote: event.target.value })} rows={3} /></label><label>Musique<textarea value={currentDraft.musicNote} onChange={(event) => updateDraft({ musicNote: event.target.value })} rows={3} /></label></div></details></section>
               </div>
             </article>
             <article className={`comparison-step-card ${workflowStep === 4 ? "is-active" : ""} ${workflowStepCompletion[4] ? "is-complete" : ""}`}>
               <button type="button" className="comparison-workflow-step" aria-expanded={workflowStep === 4} aria-controls="comparison-step-panel-4" aria-current={workflowStep === 4 ? "step" : undefined} onClick={() => goToWorkflowStep(4)}><span className="comparison-workflow-step-number">{workflowStepCompletion[4] ? "✓" : "04"}</span><span className="comparison-workflow-step-copy"><strong>Paramètres & audio</strong><small>{workflowStepCompletion[4] ? "Validée" : workflowStep === 4 ? "En cours" : "À faire"}</small></span><span className="comparison-workflow-step-chevron" aria-hidden="true">{workflowStep === 4 ? "⌃" : "⌄"}</span></button>
               <div id="comparison-step-panel-4" className="comparison-step-content" role="region" aria-label="Paramètres et audio" hidden={workflowStep !== 4}>

      <section id="comparison-step-capcut" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 3 · PARAMÈTRES CAPCUT</span><h2>Définir le brouillon à générer</h2></div><p>Ces réglages sont écrits dans le nouveau projet CapCut : introduction texte de {introductionEndSeconds} s, puis blocs vidéo de 3 s avec dernier bloc partiel si nécessaire. Chaque source avance uniquement lorsqu’elle est visible ; les deux sources sont conservées jusqu’à leur vraie fin.</p></div><div className="comparison-form-grid comparison-capcut-settings-grid"><label>Largeur<input type="number" min="1" value={currentDraft.capcutSettings.width} onChange={(event) => updateCapcutSettings({ width: Number(event.target.value) })} /></label><label>Hauteur<input type="number" min="1" value={currentDraft.capcutSettings.height} onChange={(event) => updateCapcutSettings({ height: Number(event.target.value) })} /></label><label>Images par seconde<input type="number" min="1" step="1" value={currentDraft.capcutSettings.frameRate} onChange={(event) => updateCapcutSettings({ frameRate: Number(event.target.value) })} /></label></div><div className="comparison-settings-summary"><span>Durée cible</span><strong>{currentDraft.targetDurationSeconds} s</strong><small>{currentDraft.timelineMode === "full-sources-aligned-v1" ? "Calculée avec le cycle A grand plan → B grand plan → deux plans, puis le reste de la source la plus longue + 8 s de révélation/CTA." : "Calculée depuis la fin du dernier plan. Les deux durées sources activeront le calcul complet."}</small></div><div className="comparison-capcut-options"><label><input type="checkbox" checked={currentDraft.capcutSettings.sourceAudioMuted} onChange={(event) => updateCapcutSettings({ sourceAudioMuted: event.target.checked })} /> Couper l’audio original des deux vidéos</label><label><input type="checkbox" checked={currentDraft.capcutSettings.addTextOverlays} onChange={(event) => updateCapcutSettings({ addTextOverlays: event.target.checked })} /> Ajouter automatiquement la donnée comparative et le CTA comme textes CapCut</label><label><input type="checkbox" checked={currentDraft.capcutSettings.openAfterCreate} onChange={(event) => updateCapcutSettings({ openAfterCreate: event.target.checked })} /> Lancer CapCut après la création</label></div><div className="comparison-capcut-checklist"><strong>Réglage appliqué</strong><span>☑ Nouveau brouillon séparé des projets existants</span>{currentDraft.introMotion.enabled ? <span>☑ Intro motion réelle de 0 à {introductionEndSeconds} s sur la piste basse, sans accroche dupliquée</span> : <span>☑ Accroche texte seule de 0 à {introductionEndSeconds} s</span>}<span>☑ Modèle « {comparisonTemplateLabel(selectedTemplateId)} »</span><span>☑ Séquence après l’introduction : {comparisonTemplateSequenceLabel(selectedTemplateId)} · blocs de 3 s + reste calculé</span><span>☑ Chaque source avance uniquement lorsqu’elle est affichée ; le surplus de la plus longue est ajouté sans saut</span><span>☑ Textes de fin selon la timeline sur deux pistes CapCut</span></div></section>

      <section id="comparison-step-audio" className="comparison-section"><details className="comparison-audio-dropdown"><summary className="comparison-audio-summary"><span className="comparison-audio-summary-copy"><span className="comparison-eyebrow">ÉTAPE 4 · AUDIO OPTIONNEL</span><strong>Ajouter une voix ou une musique si disponible</strong><small>Sans fichier audio, l’étape est ignorée. Ajoute un fichier seulement si le montage en a besoin.</small></span><span className="comparison-audio-summary-chevron" aria-hidden="true">⌄</span></summary><div className="comparison-audio-dropdown-content"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 4 · AUDIO OPTIONNEL</span><h2>Ajouter une voix ou une musique si disponible</h2></div><p>Sans fichier audio, l’étape est simplement ignorée. Avec un fichier local, il est copié puis ajouté automatiquement comme piste audio CapCut.</p></div><div className="comparison-audio-card"><label className="comparison-audio-toggle"><input type="checkbox" checked={currentDraft.audio.enabled} onChange={(event) => updateAudio({ enabled: event.target.checked })} /> Ajouter cet audio au brouillon</label><label>Chemin local géré automatiquement<textarea value={currentDraft.audio.localPath} readOnly rows={3} placeholder="Le chemin sera rempli automatiquement après la sélection de l’audio." /></label><label className="comparison-file-picker">Choisir un fichier audio depuis cette interface<input type="file" accept="audio/*,.wav,.mp3,.m4a,.flac,.ogg,.opus,.aac,.webm" onChange={(event) => void handleAudioFile(event.target.files?.[0])} /></label><div className="comparison-source-meta"><span>{currentDraft.audio.fileName || "Aucun audio sélectionné"}</span><span>{currentDraft.audio.durationSeconds ? `${currentDraft.audio.durationSeconds} s` : "durée à contrôler"}</span><span>{currentDraft.audio.enabled ? "Audio actif" : "Audio ignoré"}</span></div>{audioPreviewUrl ? <div className="comparison-audio-preview"><audio controls src={audioPreviewUrl}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} />Ton navigateur ne peut pas lire cet audio.</audio><a className="comparison-source-download" href={audioPreviewUrl} download={currentDraft.audio.fileName || "audio-comparatif"}>Ouvrir / télécharger depuis l’interface ↗</a></div> : null}<div className="comparison-form-grid comparison-audio-fields"><label>Début dans la timeline (s)<input type="number" min="0" step="0.1" value={currentDraft.audio.startSeconds} onChange={(event) => updateAudio({ startSeconds: Number(event.target.value) })} /></label><label>Volume<input type="number" min="0" max="1" step="0.05" value={currentDraft.audio.volume} onChange={(event) => updateAudio({ volume: Number(event.target.value) })} /></label><label>Fondu entrée (s)<input type="number" min="0" step="0.1" value={currentDraft.audio.fadeInSeconds} onChange={(event) => updateAudio({ fadeInSeconds: Number(event.target.value) })} /></label><label>Fondu sortie (s)<input type="number" min="0" step="0.1" value={currentDraft.audio.fadeOutSeconds} onChange={(event) => updateAudio({ fadeOutSeconds: Number(event.target.value) })} /></label></div><label>Notes audio<textarea value={currentDraft.audio.notes} onChange={(event) => updateAudio({ notes: event.target.value })} rows={2} /></label></div></div></details></section>
               </div>
             </article>
             <article className={`comparison-step-card ${workflowStep === 5 ? "is-active" : ""} ${workflowStepCompletion[5] ? "is-complete" : ""}`}>
               <button type="button" className="comparison-workflow-step" aria-expanded={workflowStep === 5} aria-controls="comparison-step-panel-5" aria-current={workflowStep === 5 ? "step" : undefined} onClick={() => goToWorkflowStep(5)}><span className="comparison-workflow-step-number">{workflowStepCompletion[5] ? "✓" : "05"}</span><span className="comparison-workflow-step-copy"><strong>Modèle de montage</strong><small>{workflowStepCompletion[5] ? "Validée" : workflowStep === 5 ? "En cours" : "À faire"}</small></span><span className="comparison-workflow-step-chevron" aria-hidden="true">{workflowStep === 5 ? "⌃" : "⌄"}</span></button>
               <div id="comparison-step-panel-5" className="comparison-step-content" role="region" aria-label="Modèle de montage" hidden={workflowStep !== 5}>
                 <section className="comparison-section comparison-template-section">
                   <div className="comparison-section-heading"><div><span className="comparison-eyebrow">MODÈLE DE MONTAGE</span><h2>Choisir le rythme du comparatif</h2></div><span className="comparison-template-selected-label">{comparisonTemplateLabel(selectedTemplateId)}</span></div>
                    <p className="comparison-section-intro">Choisis une séquence prédéfinie. L’accroche reste seule de 0 à 5 s. Chaque source avance seulement lorsqu’elle est affichée : A grand plan, B grand plan, puis deux plans avec les intervalles suivants. Le reste de la plus longue est ajouté sans suppression.</p>
                   <fieldset className="comparison-template-options">
                     <legend className="sr-only">Modèles de montage disponibles</legend>
                      {comparisonTemplates.map((template) => <label key={template.id} aria-label={template.label} className={`comparison-template-card ${selectedTemplateId === template.id ? "is-selected" : ""}`}>
                       <input type="radio" name="comparison-template" value={template.id} checked={selectedTemplateId === template.id} onChange={() => applyComparisonTemplate(template.id)} />
                       <span className="comparison-template-card-body"><strong>{template.label}</strong><small>{template.description}</small><span className="comparison-template-sequence">{template.sequenceLabel}</span></span>
                     </label>)}
                   </fieldset>
                   {selectedTemplateId === "custom" ? <div className="comparison-template-custom-note"><strong>Plan manuel conservé</strong><span>Cette timeline existante ne correspond pas à un modèle prédéfini. Elle reste disponible dans l’étape Création.</span></div> : null}
                   <div className="comparison-template-timeline" aria-label="Timeline textuelle du modèle sélectionné">
                     {currentDraft.timeline.map((segment) => <span className={`comparison-template-timeline-item comparison-template-timeline-${segment.layout}`} key={segment.id}><small>{segment.startSeconds}–{segment.endSeconds} s</small><strong>{segment.caption}</strong></span>)}
                   </div>
                   <p className="comparison-help">Le modèle sélectionné sera écrit dans le nouveau brouillon CapCut. Changer de modèle invalide le résultat CapCut précédent afin d’éviter de mélanger deux plans de montage.</p>
                 </section>
               </div>
             </article>
             <article className={`comparison-step-card ${workflowStep === 6 ? "is-active" : ""} ${workflowStepCompletion[6] ? "is-complete" : ""}`}>
               <button type="button" className="comparison-workflow-step" aria-expanded={workflowStep === 6} aria-controls="comparison-step-panel-6" aria-current={workflowStep === 6 ? "step" : undefined} onClick={() => goToWorkflowStep(6)}><span className="comparison-workflow-step-number">{workflowStepCompletion[6] ? "✓" : "06"}</span><span className="comparison-workflow-step-copy"><strong>Création</strong><small>{workflowStepCompletion[6] ? "Validée" : workflowStep === 6 ? "En cours" : "À faire"}</small></span><span className="comparison-workflow-step-chevron" aria-hidden="true">{workflowStep === 6 ? "⌃" : "⌄"}</span></button>
               <div id="comparison-step-panel-6" className="comparison-step-content" role="region" aria-label="Création" hidden={workflowStep !== 6}>
                 <section id="comparison-step-create" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 6 · CRÉATION DU BROUILLON</span><h2>Tout mettre en place dans CapCut</h2></div><button type="button" className="comparison-button comparison-button-primary" onClick={addSegment}>+ Ajouter un plan</button></div>{renderTimelineEditor()}{renderCreationActions()}</section>
               </div>
             </article>
           </div>
          <div className="comparison-step-footer">
            <button type="button" className="comparison-button" onClick={() => goToWorkflowStep(workflowStep - 1)} disabled={workflowStep === 1}>← Retour</button>
            <span>Étape {workflowStep} sur {workflowSteps.length}</span>
           {workflowStep < workflowSteps.length ? <button type="button" className="comparison-button comparison-button-primary" onClick={() => goToWorkflowStep(workflowStep + 1)}>Continuer vers {workflowSteps[workflowStep].label} →</button> : <span className="comparison-step-footer-ready">Dernière étape · vérifie les contrôles à droite</span>}
           </div>
           </div>
        <aside className="comparison-status-panel" aria-labelledby="comparison-status-title">
          <div className="comparison-status-panel-heading"><span className="comparison-eyebrow">ÉTAT DU MONTAGE</span><h2 id="comparison-status-title">Suivi de préparation</h2><div className="comparison-status-progress" aria-hidden="true"><span style={{ width: `${readinessPercent}%` }} /></div><p><strong>{readinessCompleted}/{readinessItems.length}</strong> contrôles validés · {readinessPercent}%</p></div>
          <section className="comparison-overview-card" aria-labelledby="comparison-overview-title">
            <div className="comparison-overview-heading"><div><span className="comparison-eyebrow">APERÇU DU MONTAGE</span><h3 id="comparison-overview-title">Deux vidéos, un montage</h3><p>Vidéo A et Vidéo B restent distinctes dans le registre, puis sont assemblées selon le modèle choisi.</p></div><span className="comparison-overview-local">Projet actif · 0 €</span></div>
            <div className="comparison-overview-sources">{renderOverviewSource("a")}{renderOverviewSource("b")}</div>
            <div className="comparison-overview-rule"><div><span className="comparison-eyebrow">MODÈLE SÉLECTIONNÉ</span><strong>{comparisonTemplateLabel(selectedTemplateId)}</strong><small>{comparisonTemplateSequenceLabel(selectedTemplateId)} · {currentDraft.targetDurationSeconds} s · blocs de 3 s · nouveau brouillon CapCut · audio source muet</small></div><button type="button" className="comparison-button" onClick={() => goToWorkflowStep(5)}>Modifier le modèle</button></div>
          </section>
          <div className="comparison-status-trust"><span aria-hidden="true">●</span><div><strong>Traitement local</strong><small>0 € · Médias traités localement</small></div></div>
        </aside>
      </div>
      <div className="comparison-mobile-safety" role="note"><div><span>{operationError ? (capcutPersistencePending ? "LIAISON EN ATTENTE" : capcutError ? "CRÉATION REFUSÉE" : "SYNCHRONISATION EN ATTENTE") : "BROUILLON"}</span><span className={autosaveClassName}>{autosaveLabel}</span></div><p>{projectId ? `Le dossier affiché est le dossier vidéo actif « ${activeProject.title} ».` : "Un dossier Studio lié à CapCut est obligatoire."} « Nouveau montage » ouvre le gestionnaire central avant toute nouvelle création.</p>{operationError ? <strong className="comparison-mobile-error">{operationError}</strong> : notice ? <strong>{notice}</strong> : null}</div>
      {newComparisonDialogOpen && onCreateStudioProject ? <div className="comparison-new-project-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setNewComparisonDialogOpen(false); }}>
        <section className="comparison-new-project-dialog" role="dialog" aria-modal="true" aria-labelledby="comparison-new-project-title">
          <div className="comparison-new-project-dialog-heading"><div><span className="comparison-eyebrow">NOUVEAU MONTAGE</span><h2 id="comparison-new-project-title">Nommer le nouveau projet</h2></div><button type="button" className="comparison-new-project-close" onClick={() => setNewComparisonDialogOpen(false)} aria-label="Fermer">×</button></div>
          <p>Un nouveau montage crée un nouveau projet Studio. Après validation, ce projet devient automatiquement le projet actif et sera prêt à recevoir Vidéo A et Vidéo B.</p>
          <form onSubmit={(event) => { event.preventDefault(); createNewComparison(); }}>
            <label htmlFor="comparison-new-project-name">Titre du nouveau projet</label>
            <input ref={newComparisonTitleInput} id="comparison-new-project-name" value={newComparisonTitle} onChange={(event) => setNewComparisonTitle(event.target.value)} maxLength={120} placeholder="Ex. Comparatif vidéo du jour" />
            <div className="comparison-new-project-dialog-footer"><small>{newComparisonTitle.length}/120 caractères</small><div><button type="button" className="comparison-button" onClick={() => setNewComparisonDialogOpen(false)}>Annuler</button><button type="submit" className="comparison-button comparison-button-primary" disabled={!newComparisonTitle.trim()}>Créer le projet actif</button></div></div>
          </form>
        </section>
      </div> : null}
    </section>
   );
}
