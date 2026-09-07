"use client";

import { useEffect, useMemo, useRef, useState, type ChangeEvent } from "react";
import V2Sidebar from "./v2-sidebar";
import { StudioContextBarSurface } from "./studio-context-bar";
import type { CapCutDraftLink } from "../domain/content-production";
import type { StudioRoute } from "../features/studio/studio-session";

type LocalState = "checking" | "ready" | "offline";
type ProjectState = "idle" | "creating" | "ready" | "error" | "session-uploaded" | "draft-created" | "recoverable-error";
type Sensitivity = "prudent" | "normal" | "agressif";
type CapCutWriteMode = "remove" | "separate";

type SpeechSegment = {
  start: number;
  end: number;
  text?: string;
  confidence?: number;
  sources?: string[];
  reason?: string;
  visualContext?: "human-visible" | "non-human-visible" | "unknown";
};

type SpeechAnalysis = {
  duration: number;
  segments: SpeechSegment[];
  sourceMediaId?: string | null;
  warnings?: string[];
  sourceHash?: string;
  analysisFingerprint?: string;
  visualHuman?: { status?: string; sampleFps?: number | null; sampleCount?: number; positiveCount?: number; rangeCount?: number; elapsedSeconds?: number };
};

type SpeechProject = {
  projectId: string;
  projectName: string;
  capcutPath: string;
  sourceName: string;
  sourceType: string;
  sourceMediaId?: string | null;
  sourcePath?: string | null;
  sourceAvailable?: boolean;
  automationMode?: "original-protected" | "working-copy" | "new-project";
  originDraftId?: string;
  originProjectPath?: string;
  analysis: SpeechAnalysis | null;
  editableSegments: SpeechSegment[];
  reviewApproved: boolean;
  sensitivity: Sensitivity;
  keepAmbiguous: boolean;
  mergeShortGaps: boolean;
  stateRevision?: number;
  capcutHistory?: CapCutHistoryEntry[];
  capcutLastRun?: CapCutLastRun | null;
  capcutLastRestore?: { at?: string; operationId?: string; projectPath?: string; backup?: string; timelineFingerprintBefore?: string; timelineFingerprintAfter?: string } | null;
  capcutLastPreflight?: { at?: string; operationId?: string; mode?: CapCutWriteMode; projectPath?: string; timelineFingerprint?: string; externalChange?: boolean; result?: CapCutOperationResult | null } | null;
};

type CapCutSpeechStateResponse = {
  project: CapCutLibraryProject;
  state: Omit<SpeechProject, "projectId" | "projectName" | "capcutPath" | "sourceName" | "sourceType"> & { draftId: string; projectPath: string; projectName: string; sourceMediaId?: string | null; sourcePath?: string; sourceName?: string };
  media?: CapCutMedia[];
  selectedMedia?: CapCutMedia | null;
  analysis?: SpeechAnalysis | null;
  history?: CapCutHistoryEntry[];
  lastOperation?: CapCutLastRun | null;
};

type CapCutSpeechSummary = CapCutLibraryProject & {
  speechStatus?: "untouched" | "analyzed" | "modified";
  speechStateAvailable?: boolean;
  speechOperationCount?: number;
  speechLastOperationAt?: string | null;
  speechLastOperationMode?: CapCutWriteMode | null;
};

type CapCutLibraryProject = {
  projectPath: string;
  name: string;
  draftId?: string;
  schemaVersion?: number;
  appVersion?: string;
  duration?: number;
  fps?: number;
  tracks?: Array<{ index: number; id: string; type: string; segments: number }>;
  materials?: CapCutMedia[];
  speechStatus?: "untouched" | "analyzed" | "modified";
  speechStateAvailable?: boolean;
  speechOperationCount?: number;
  speechLastOperationAt?: string | null;
  speechLastOperationMode?: CapCutWriteMode | null;
};

type CapCutMediaOccurrence = {
  materialId: string;
  trackId: string;
  segmentId: string;
  trackIndex: number;
  segmentIndex: number;
  sourceStart: number;
  sourceDuration: number;
  targetStart: number;
  targetDuration: number;
};

type CapCutMedia = {
  mediaId: string;
  path: string;
  fileName: string;
  name: string;
  duration: number;
  width: number;
  height: number;
  materialIds: string[];
  occurrenceCount: number;
  trackIndexes: number[];
  occurrences: CapCutMediaOccurrence[];
};

function mediaMatchesId(media: CapCutMedia, requestedId: string | null | undefined): boolean {
  const requested = String(requestedId || "").trim();
  return Boolean(requested && (media.mediaId === requested || (Array.isArray(media.materialIds) && media.materialIds.includes(requested))));
}

type AnalysisSession = {
  sessionId: string;
  sourceName: string;
  sourceSize: number;
  createdAt: string;
  updatedAt: string;
  media?: { duration: number; width: number; height: number; hasAudio?: boolean };
  analysis?: SpeechAnalysis | null;
  createdDraft?: { draftId: string; sourceMediaId?: string; sourcePath?: string } | null;
  sourceUrl?: string;
};

type CapCutLibraryResponse = {
  projects: CapCutLibraryProject[];
  defaultProject?: string;
};

type CapCutOperationResult = {
  operation?: CapCutWriteMode;
  operationId?: string;
  at?: string;
  backup?: string;
  original_duration_us?: number;
  new_duration_us?: number;
  removed_duration_us?: number;
  marked_duration_us?: number;
  removed_ranges_us?: number[][];
  created_track_count?: number;
  category_labels?: string[];
  category_count?: number;
  category_duration_us?: Record<string, number>;
  timeline_files_updated?: string[];
  timeline_fingerprint_before?: string;
  timeline_fingerprint_after?: string;
};

type CapCutLastRun = {
  at?: string;
  operationId?: string;
  operation?: string;
  projectPath?: string;
  backup?: string;
  originalDurationUs?: number;
  newDurationUs?: number;
  removedDurationUs?: number;
  markedDurationUs?: number;
  removedRangesUs?: number[][];
  createdTrackCount?: number;
  categoryLabels?: string[];
  categoryCount?: number;
  categoryDurationUs?: Record<string, number>;
  timelineFilesUpdated?: string[];
  timelineFingerprintBefore?: string;
  timelineFingerprintAfter?: string;
};

type CapCutHistoryEntry = {
  id?: string;
  type?: "preflight" | "apply" | "restore";
  operationId?: string;
  mode?: CapCutWriteMode | "restore";
  at?: string;
  status?: string;
  externalChange?: boolean;
  backup?: string;
  timelineFingerprint?: string;
  timelineFingerprintBefore?: string;
  timelineFingerprintAfter?: string;
  rangeCount?: number;
  categoryLabels?: string[];
  categoryCount?: number;
};

type CapCutAutomationState = "idle" | "discovering" | "preflighting" | "ready" | "applying" | "applied" | "error";
type CapCutWorkflowState = "idle" | "draft-selected" | "media-selected" | "session-uploaded" | "analyzing" | "analysis-ready" | "draft-creation-pending" | "draft-created" | "preflight-ready" | "applying" | "applied" | "recoverable-error";

const SPEECH_SERVER = "http://127.0.0.1:8789";
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const DEFAULT_CAPCUT_PATH = "";

type CapCutSpeechStudioProps = {
  embedded?: boolean;
  studioProjectId?: string;
  studioProjectTitle?: string;
  linkedDrafts?: CapCutDraftLink[];
  studioComparisonDraftId?: string;
  initialCapcutDraftId?: string;
  initialCapcutMediaId?: string;
  onNavigate?: (patch: Partial<StudioRoute>, replace?: boolean) => void;
  onLinkDraft?: (draftId: string, label: string, relation: CapCutDraftLink["relation"], studioProjectId?: string, explicitStudioTitle?: string) => Promise<void>;
  onUnlinkDraft?: (draftId: string) => Promise<void>;
  onCreateStudioProject?: (title: string) => Promise<string>;
  onRenameStudioProject?: (title: string, studioProjectId?: string) => Promise<void>;
};

export default function CapCutSpeechStudio({
  embedded = false,
  studioProjectId = "",
  studioProjectTitle = "",
  linkedDrafts = [],
  studioComparisonDraftId = "",
  initialCapcutDraftId = "",
  initialCapcutMediaId = "",
  onNavigate,
  onLinkDraft,
  onUnlinkDraft,
  onCreateStudioProject,
  onRenameStudioProject,
}: CapCutSpeechStudioProps = {}) {
  const projectRequestRef = useRef(0);
  const uploadAbortRef = useRef<AbortController | null>(null);
  const stateRevisionRef = useRef(0);
  const studioProjectRef = useRef(studioProjectId);
  const automationInFlightRef = useRef(false);
  const [file, setFile] = useState<File | null>(null);
  const [capcutProjects, setCapcutProjects] = useState<CapCutSpeechSummary[]>([]);
  const [activeProject, setActiveProject] = useState<SpeechProject | null>(null);
  const [projectId, setProjectId] = useState<string | null>(null);
  const [projectName, setProjectName] = useState("Projet CapCut");
  const [projectPath, setProjectPath] = useState(DEFAULT_CAPCUT_PATH);
  const [localState, setLocalState] = useState<LocalState>("checking");
  const [projectState, setProjectState] = useState<ProjectState>("idle");
  const [analysisSession, setAnalysisSession] = useState<AnalysisSession | null>(null);
  const [selectedMediaId, setSelectedMediaId] = useState(initialCapcutMediaId);
  const [expandedMediaId, setExpandedMediaId] = useState<string | null>(null);
  const [sensitivity, setSensitivity] = useState<Sensitivity>("normal");
  const [keepAmbiguous, setKeepAmbiguous] = useState(false);
  const [mergeShortGaps, setMergeShortGaps] = useState(true);
  const [analysisState, setAnalysisState] = useState<"idle" | "analyzing" | "ready">("idle");
  const [analysis, setAnalysis] = useState<SpeechAnalysis | null>(null);
  const [sourceDuration, setSourceDuration] = useState(0);
  const [sourceVideoError, setSourceVideoError] = useState(false);
  const [capcutLibraryLoading, setCapcutLibraryLoading] = useState(true);
  const [capcutLibraryError, setCapcutLibraryError] = useState<string | null>(null);
  const [projectQuery, setProjectQuery] = useState("");
  const [speechFilter, setSpeechFilter] = useState<"all" | "modified" | "untouched">("all");
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [capcutMatch, setCapcutMatch] = useState<CapCutLibraryProject | null>(null);
  const [capcutWriteMode, setCapcutWriteMode] = useState<CapCutWriteMode>("separate");
  const [, setCapcutOperationId] = useState<string | null>(null);
  const [capcutAutomationState, setCapcutAutomationState] = useState<CapCutAutomationState>("idle");
  const [capcutAutomationResult, setCapcutAutomationResult] = useState<CapCutOperationResult | null>(null);
  const [linkingDraft, setLinkingDraft] = useState(false);

  useEffect(() => {
    let cancelled = false;

    async function restoreWorkspace() {
      try {
        const [healthResponse, capcutResponse] = await Promise.all([
          fetch(`${SPEECH_SERVER}/health`, { cache: "no-store" }),
          fetch(`${SPEECH_SERVER}/api/capcut/control/projects`, { cache: "no-store" }),
        ]);
        const health = await healthResponse.json().catch(() => null) as { ready?: boolean } | null;
        const capcutLibrary = await capcutResponse.json().catch(() => null) as Partial<CapCutLibraryResponse> | null;
        if (cancelled) return;
        setLocalState(healthResponse.ok && health?.ready ? "ready" : "offline");
        if (capcutResponse.ok && Array.isArray(capcutLibrary?.projects)) {
          setCapcutProjects(capcutLibrary.projects as CapCutSpeechSummary[]);
          setCapcutLibraryError(null);
        } else {
          setCapcutLibraryError("Les projets CapCut réels ne sont pas accessibles pour le moment.");
        }
        setCapcutLibraryLoading(false);
        if (!capcutResponse.ok) throw new Error("Les projets CapCut locaux sont indisponibles.");
      } catch (reason) {
        if (cancelled) return;
        setCapcutLibraryLoading(false);
        setLocalState("offline");
        if (reason instanceof TypeError) return;
        setError(reason instanceof Error ? reason.message : "La bibliothèque CapCut est indisponible.");
      }
    }

    void restoreWorkspace();
    return () => { cancelled = true; };
  }, []);

  const duration = analysis?.duration || sourceDuration || 0;
  const sourceUrl = useMemo(() => {
    if (analysisSession && !projectId) return `${SPEECH_SERVER}/api/capcut/control/analysis-sessions/${encodeURIComponent(analysisSession.sessionId)}/source`;
    if (file) return URL.createObjectURL(file);
    return projectId && selectedMediaId
      ? `${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(projectId)}/speech/source?mediaId=${encodeURIComponent(selectedMediaId)}`
      : null;
  }, [analysisSession, file, projectId, selectedMediaId]);
  const segments = useMemo(() => analysis?.segments || [], [analysis]);
  const availableMedia = capcutMatch?.materials || [];
  const selectedMedia = availableMedia.find((media) => media.mediaId === selectedMediaId) || null;
  const stateLabel = analysisSession && !projectId
    ? analysisState === "analyzing" ? "ANALYSE EN COURS" : analysis ? "ANALYSE PRÊTE" : "SESSION IMPORTÉE"
    : projectState === "draft-created" ? "PROJET CRÉÉ" : projectState === "ready" ? "PRÊT" : projectState === "creating" ? "PRÉPARATION" : projectState === "error" ? "ERREUR" : "À FAIRE";
  const workflowState: CapCutWorkflowState = error || projectState === "recoverable-error" || capcutAutomationState === "error"
    ? "recoverable-error"
    : capcutAutomationState === "applied" ? "applied"
          : capcutAutomationState === "applying" ? "applying"
            : capcutAutomationState === "ready" ? "preflight-ready"
              : projectState === "creating" ? "draft-creation-pending"
                : projectState === "draft-created" ? "draft-created"
          : analysisState === "analyzing" ? "analyzing"
            : analysis ? "analysis-ready"
              : analysisSession ? "session-uploaded"
                : selectedMediaId ? "media-selected"
                  : projectId ? "draft-selected" : "idle";

  useEffect(() => () => {
    if (sourceUrl?.startsWith("blob:")) URL.revokeObjectURL(sourceUrl);
  }, [sourceUrl]);

  useEffect(() => {
    if (!initialCapcutDraftId || initialCapcutDraftId === projectId) return;
    void openProject(initialCapcutDraftId, false);
  // The shell keeps this component mounted while only the URL selection changes.
  // Opening is intentionally keyed by the draft identity, never by a path.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialCapcutDraftId]);

  useEffect(() => {
    if (studioProjectRef.current === studioProjectId) return;
    studioProjectRef.current = studioProjectId;
    if (!studioProjectId || !projectId) return;
    if (!linkedDrafts.some((draft) => draft.draftId === projectId) && studioComparisonDraftId !== projectId) startNewProject();
  // A studio project switch must never carry a CapCut draft or media selection
  // into another studio project unless the link is explicit.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [studioProjectId]);

  const speechDuration = useMemo(() => segments.reduce((sum, segment) => sum + segment.end - segment.start, 0), [segments]);
  const splitPoints = useMemo(() => [...new Set(segments.flatMap((segment) => [segment.start, segment.end]).map((point) => point.toFixed(3)))].map(Number).sort((a, b) => a - b), [segments]);
  const capcutCommand = `python .\\tools\\capcut_split.py remove "${projectPath}" --segments ${segments.map((segment) => `${formatTimecode(segment.start)}-${formatTimecode(segment.end)}`).join(",")} --require-capcut-closed --json`;
  const activeProjectName = activeProject?.projectName || projectName;
  const visibleCapcutProjects = useMemo(() => {
    const query = projectQuery.trim().toLocaleLowerCase();
    return capcutProjects.filter((project) => {
      const matchesQuery = !query || [project.name, project.projectPath, project.draftId].some((value) => String(value || "").toLocaleLowerCase().includes(query));
      const matchesFilter = speechFilter === "all" || (speechFilter === "modified" ? project.speechStatus === "modified" : project.speechStatus !== "modified");
      return matchesQuery && matchesFilter;
    });
  }, [capcutProjects, projectQuery, speechFilter]);
  const capcutOriginalSeconds = (capcutAutomationResult?.original_duration_us || 0) / 1_000_000;
  const capcutNewSeconds = (capcutAutomationResult?.new_duration_us || 0) / 1_000_000;
  const capcutIsSeparate = capcutAutomationResult?.operation === "separate";
  const capcutExternalChange = Boolean(activeProject?.capcutLastPreflight?.externalChange);
  const capcutMarkedSeconds = (capcutAutomationResult?.marked_duration_us || capcutAutomationResult?.removed_duration_us || Math.max(0, (capcutAutomationResult?.original_duration_us || 0) - (capcutAutomationResult?.new_duration_us || 0))) / 1_000_000;
  const capcutAppliedRangeCount = capcutAutomationResult?.removed_ranges_us?.length || 0;

  async function refreshCapcutProjects() {
    setCapcutLibraryLoading(true);
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects`, { cache: "no-store" });
      const payload = await response.json().catch(() => null) as Partial<CapCutLibraryResponse> | null;
      if (!response.ok || !Array.isArray(payload?.projects)) throw new Error("Les projets CapCut réels ne sont pas accessibles pour le moment.");
      setCapcutProjects(payload.projects as CapCutSpeechSummary[]);
      setCapcutLibraryError(null);
    } catch (reason) {
      setCapcutLibraryError(reason instanceof Error ? reason.message : "Les projets CapCut réels ne sont pas accessibles pour le moment.");
    } finally {
      setCapcutLibraryLoading(false);
    }
  }

  function hydrateProject(project: CapCutLibraryProject, state: CapCutSpeechStateResponse["state"]): SpeechProject {
    const lastRun = state.capcutLastRun;
    const sourceName = state.sourceName || "Aucun média choisi";
    return {
      ...state,
      projectId: project.draftId || "",
      projectName: project.name,
      capcutPath: project.projectPath,
      sourceName,
      sourceType: "video/mp4",
      capcutLastRun: lastRun || null,
    };
  }

  async function openProject(nextProjectId: string, announce = true) {
    const requestId = projectRequestRef.current + 1;
    projectRequestRef.current = requestId;
    setError(null);
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(nextProjectId)}/speech`, { cache: "no-store" });
      const payload = await response.json().catch(() => null) as CapCutSpeechStateResponse & { error?: string } | null;
      if (!response.ok || !payload?.project || !payload.state) throw new Error(payload?.error || "Le projet CapCut est introuvable.");
      if (requestId !== projectRequestRef.current) return;
      const project = hydrateProject(payload.project, payload.state);
      const mediaList = Array.isArray(payload.media) ? payload.media : (payload.project.materials || []);
      const requestedMediaId = initialCapcutDraftId === nextProjectId ? initialCapcutMediaId : "";
      const persistedMediaId = String(payload.state.sourceMediaId || project.analysis?.sourceMediaId || "");
      const requestedMedia = mediaList.find((media) => mediaMatchesId(media, requestedMediaId));
      const persistedMedia = mediaList.find((media) => mediaMatchesId(media, persistedMediaId));
      const nextMediaId = requestedMedia?.mediaId || persistedMedia?.mediaId || "";
      const persistedRemovedRanges = project.capcutLastRun?.removedRangesUs || project.capcutLastPreflight?.result?.removed_ranges_us;
      const persistedCapcutRun = project.capcutLastRun
        ? {
            operation: project.capcutLastRun.operation === "separate" ? "separate" as const : "remove" as const,
            operationId: project.capcutLastRun.operationId,
            at: project.capcutLastRun.at,
            backup: project.capcutLastRun.backup,
            original_duration_us: project.capcutLastRun.originalDurationUs,
            new_duration_us: project.capcutLastRun.newDurationUs,
            removed_duration_us: project.capcutLastRun.removedDurationUs,
            marked_duration_us: project.capcutLastRun.markedDurationUs,
            removed_ranges_us: persistedRemovedRanges,
            created_track_count: project.capcutLastRun.createdTrackCount,
            category_labels: project.capcutLastRun.categoryLabels,
            category_count: project.capcutLastRun.categoryCount,
            category_duration_us: project.capcutLastRun.categoryDurationUs,
            timeline_files_updated: project.capcutLastRun.timelineFilesUpdated,
            timeline_fingerprint_before: project.capcutLastRun.timelineFingerprintBefore,
            timeline_fingerprint_after: project.capcutLastRun.timelineFingerprintAfter,
          }
        : null;
      setActiveProject(project);
      stateRevisionRef.current = Number(project.stateRevision || 0);
      setProjectId(payload.project.draftId || "");
      setProjectName(project.projectName);
      setProjectPath(payload.project.projectPath);
      setCapcutMatch(payload.project);
      setSelectedMediaId(nextMediaId);
      setExpandedMediaId(null);
      setCapcutWriteMode(project.capcutLastRun?.operation === "remove-ripple" || project.capcutLastPreflight?.mode === "remove" ? "remove" : "separate");
      setCapcutOperationId(project.capcutLastRun?.operationId || project.capcutLastPreflight?.operationId || null);
      setCapcutAutomationState(persistedCapcutRun?.new_duration_us ? "applied" : "idle");
      setCapcutAutomationResult(persistedCapcutRun);
      setFile(null);
      setSourceDuration(0);
      setSourceVideoError(false);
      setProjectState("ready");
      setSensitivity(project.sensitivity || "normal");
      setKeepAmbiguous(Boolean(project.keepAmbiguous));
      setMergeShortGaps(project.mergeShortGaps !== false);
      const selectedProjectMedia = mediaList.find((media) => media.mediaId === nextMediaId);
      const analysisMatchesMedia = Boolean(project.analysis && selectedProjectMedia && mediaMatchesId(selectedProjectMedia, project.analysis.sourceMediaId));
      setAnalysis(analysisMatchesMedia ? project.analysis : null);
      setAnalysisState(analysisMatchesMedia ? "ready" : "idle");
      setLocalState("ready");
      setAnalysisSession(null);
      if (onNavigate) onNavigate({ capcutDraftId: nextProjectId, capcutMediaId: nextMediaId }, true);
      if (announce) setMessage(persistedCapcutRun
        ? `Dernière opération CapCut confirmée : ${formatDuration((persistedCapcutRun.new_duration_us || 0) / 1_000_000)} après coupe.`
        : `Projet CapCut « ${project.projectName} » sélectionné.`);
    } catch (reason) {
      if (requestId !== projectRequestRef.current) return;
      setError(reason instanceof Error ? reason.message : "Le projet CapCut est introuvable.");
    }
  }

  function startNewProject() {
    projectRequestRef.current += 1;
    uploadAbortRef.current?.abort();
    stateRevisionRef.current = 0;
    setFile(null);
    setActiveProject(null);
      setProjectId(null);
    setSelectedMediaId("");
    setAnalysisSession(null);
    setProjectName("Projet CapCut");
    setProjectPath(DEFAULT_CAPCUT_PATH);
    setCapcutMatch(null);
    onNavigate?.({ capcutDraftId: "", capcutMediaId: "" }, true);
    setCapcutWriteMode("separate");
    setCapcutOperationId(null);
    setCapcutAutomationState("idle");
    setCapcutAutomationResult(null);
    setProjectState("idle");
    setAnalysis(null);
    setSourceDuration(0);
    setSourceVideoError(false);
    setAnalysisState("idle");
    setMessage("Choisis un projet CapCut et une vidéo précise, ou importe un rush pour ouvrir une session temporaire.");
    setError(null);
  }

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] || null;
    setError(null);
    setMessage(null);
    setAnalysis(null);
    setAnalysisState("idle");
    setActiveProject(null);
    setProjectId(null);
    setSelectedMediaId("");
    setAnalysisSession(null);
    setCapcutMatch(null);
    onNavigate?.({ capcutDraftId: "", capcutMediaId: "" }, true);
    if (!nextFile) {
      setFile(null);
      setProjectState("idle");
      return;
    }
    if (nextFile.size > MAX_INPUT_BYTES) {
      setError("La vidéo doit faire moins de 250 Mo.");
      event.target.value = "";
      return;
    }
    const requestId = projectRequestRef.current + 1;
    projectRequestRef.current = requestId;
    uploadAbortRef.current?.abort();
    setFile(nextFile);
    const nextProjectName = removeExtension(nextFile.name) || "Projet CapCut";
    setProjectName(nextProjectName);
    setProjectPath(DEFAULT_CAPCUT_PATH);
    setSourceDuration(0);
    setProjectState("creating");
    void createAnalysisSession(nextFile, requestId);
  }

  async function createAnalysisSession(nextFile: File, requestId = projectRequestRef.current) {
    const controller = new AbortController();
    uploadAbortRef.current = controller;
    setProjectState("creating");
    try {
      const formData = new FormData();
      formData.set("video", nextFile);
      const response = await fetch(`${SPEECH_SERVER}/api/capcut/control/analysis-sessions`, { method: "POST", body: formData, signal: controller.signal });
      const payload = await response.json().catch(() => null) as { error?: string; session?: AnalysisSession } | null;
      if (!response.ok || !payload?.session) throw new Error(payload?.error || "La session temporaire n’a pas pu être créée.");
      if (requestId !== projectRequestRef.current) return;
      setAnalysisSession(payload.session);
      setProjectState("session-uploaded");
      setFile(null);
      setSourceDuration(Number(payload.session.media?.duration || 0));
      setLocalState("ready");
      setMessage("Vidéo importée dans une session temporaire. Analyse-la avant de créer le projet CapCut.");
    } catch (reason) {
      if (requestId !== projectRequestRef.current || controller.signal.aborted) return;
      setProjectState("recoverable-error");
      setLocalState("offline");
      setError(reason instanceof Error ? reason.message : "La session temporaire n’a pas pu être préparée.");
    }
  }

  async function createDraftFromAnalysisSession() {
    if (!analysisSession || !analysis) {
      setError("Analyse d’abord la vidéo avant de créer le projet CapCut.");
      return;
    }
    if (studioProjectId && (linkedDrafts.length || studioComparisonDraftId)) {
      setError(`Le projet Studio « ${studioProjectTitle || studioProjectId} » est déjà lié à un projet CapCut. Détache-le avant d’en créer un autre.`);
      return;
    }
    const requestedTitle = studioProjectId ? studioProjectTitle : (projectName || removeExtension(analysisSession.sourceName));
    if (!requestedTitle) {
      setError("Le projet CapCut doit recevoir un titre avant sa création.");
      return;
    }
    if (requestedTitle.length > 120) {
      setError("Le titre exact du projet doit contenir au maximum 120 caractères pour rester identique dans CapCut.");
      return;
    }
    setProjectState("creating");
    setError(null);
    let createdDraftId = "";
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/capcut/control/analysis-sessions/${encodeURIComponent(analysisSession.sessionId)}/create-draft`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title: requestedTitle, sensitivity, keepAmbiguous, mergeShortGaps }),
      });
      const payload = await response.json().catch(() => null) as { error?: string; project?: CapCutLibraryProject; state?: CapCutSpeechStateResponse["state"]; result?: AnalysisSession["createdDraft"] & { draftId: string; sourceMediaId: string }; idempotent?: boolean } | null;
      if (!response.ok || !payload?.project || !payload.state || !payload.result?.draftId || !payload.result.sourceMediaId) throw new Error(payload?.error || "Le projet CapCut n’a pas pu être créé après validation.");
      const nextProject = hydrateProject(payload.project, payload.state);
      createdDraftId = payload.result.draftId;
      setActiveProject(nextProject);
      stateRevisionRef.current = Number(nextProject.stateRevision || 0);
      setProjectId(payload.result.draftId);
      setSelectedMediaId(payload.result.sourceMediaId);
      setProjectName(nextProject.projectName);
      setProjectPath(nextProject.capcutPath);
      setCapcutMatch(payload.project);
      setCapcutWriteMode("separate");
      setCapcutOperationId(null);
      setCapcutAutomationState("idle");
      setCapcutAutomationResult(null);
      setProjectState("draft-created");
      setAnalysis(payload.state.analysis || analysis);
      setAnalysisState("ready");
      setAnalysisSession({ ...analysisSession, createdDraft: payload.result, analysis: payload.state.analysis || analysis });
      await refreshCapcutProjects();
      if (studioProjectId && onLinkDraft) {
        await linkCurrentDraft(payload.result.draftId, "created", requestedTitle);
      } else if (!studioProjectId && onCreateStudioProject) {
        const createdStudioId = await onCreateStudioProject(requestedTitle);
        if (onLinkDraft) await onLinkDraft(payload.result.draftId, requestedTitle, "created", createdStudioId);
        if (createdStudioId) setMessage(`Projet CapCut créé et projet studio « ${requestedTitle} » activé.`);
      } else {
        setMessage(payload.idempotent ? "Projet CapCut déjà créé pour cette session. Liaison studio à terminer." : "Projet CapCut créé après validation. Liaison au projet studio à terminer.");
      }
      onNavigate?.({ capcutDraftId: payload.result.draftId, capcutMediaId: payload.result.sourceMediaId }, true);
    } catch (reason) {
      setProjectState("recoverable-error");
      if (createdDraftId) setMessage("Projet CapCut créé — liaison au projet studio à terminer.");
      setError(reason instanceof Error ? reason.message : "La création du projet CapCut a échoué. La session reste récupérable.");
    }
  }

  async function persistProjectState(changes: Record<string, unknown>) {
    if (!projectId) return;
    const targetProjectId = projectId;
    const revision = stateRevisionRef.current + 1;
    stateRevisionRef.current = revision;
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(projectId)}/speech/state`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ...changes, stateRevision: revision }),
      });
      const payload = await response.json().catch(() => null) as { project?: CapCutLibraryProject; state?: CapCutSpeechStateResponse["state"]; error?: string } | null;
      if (!response.ok || !payload?.project || !payload.state) throw new Error(payload?.error || "Les réglages du projet n’ont pas été sauvegardés.");
      if (targetProjectId !== projectId || revision !== stateRevisionRef.current) return;
      setActiveProject(hydrateProject(payload.project, payload.state));
      await refreshCapcutProjects();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Les réglages du projet n’ont pas été sauvegardés.");
    }
  }

  async function selectMedia(mediaId: string) {
    const selected = availableMedia.find((media) => media.mediaId === mediaId);
    if (!projectId || !selected) {
      setError("Cette vidéo n’appartient pas au projet CapCut sélectionné.");
      return;
    }
    setSelectedMediaId(mediaId);
    setExpandedMediaId(mediaId);
    setAnalysis(null);
    setAnalysisState("idle");
    setCapcutOperationId(null);
    setCapcutAutomationState("idle");
    setCapcutAutomationResult(null);
    setSourceVideoError(false);
    onNavigate?.({ capcutDraftId: projectId, capcutMediaId: mediaId }, true);
    await persistProjectState({ sourceMediaId: mediaId, analysis: null, editableSegments: [], reviewApproved: false, reviewFingerprint: null, capcutLastPreflight: null, capcutLastRun: null });
    setMessage(`Média sélectionné : ${selected.fileName || selected.name}. L’analyse précédente a été invalidée.`);
  }

  async function linkCurrentDraft(draftId = projectId || "", relation: CapCutDraftLink["relation"] = "linked", explicitLabel = "") {
    if (!draftId || !onLinkDraft) return;
    setLinkingDraft(true);
    try {
      const observedProject = capcutMatch?.draftId === draftId
        ? capcutMatch
        : activeProject && projectId === draftId
          ? { name: activeProject.projectName }
          : null;
      const label = observedProject?.name || explicitLabel;
      if (!label) throw new Error("Le titre exact du projet CapCut est indisponible ; la liaison est bloquée.");
      if (observedProject && explicitLabel && observedProject.name !== explicitLabel) {
        throw new Error("Le titre CapCut observé ne correspond pas au titre utilisé pour la liaison.");
      }
      await onLinkDraft(draftId, label, relation);
      setMessage(`Projet CapCut « ${label} » lié au projet studio.`);
    } catch (reason) {
      setProjectState("recoverable-error");
      setError(reason instanceof Error ? reason.message : "La liaison au projet studio a échoué. Le projet CapCut reste disponible.");
      throw reason;
    } finally {
      setLinkingDraft(false);
    }
  }

  async function unlinkCurrentDraft() {
    if (!projectId || !onUnlinkDraft) return;
    setLinkingDraft(true);
    try {
      await onUnlinkDraft(projectId);
      setMessage("Projet CapCut détaché du projet studio. Il n’a pas été supprimé de CapCut.");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Le projet CapCut n’a pas pu être détaché.");
    } finally {
      setLinkingDraft(false);
    }
  }

  function updateDetection(changes: Record<string, unknown>) {
    setAnalysis(null);
    setAnalysisState("idle");
    setCapcutOperationId(null);
    setCapcutAutomationState("idle");
    setCapcutAutomationResult(null);
    void persistProjectState({ ...changes, capcutLastPreflight: null, capcutLastRun: null });
  }

  function changeCapcutWriteMode(mode: CapCutWriteMode) {
    setCapcutWriteMode(mode);
    setCapcutOperationId(null);
    setCapcutAutomationState("idle");
    setCapcutAutomationResult(null);
    void persistProjectState({ capcutLastPreflight: null, capcutLastRun: null });
  }

  async function analyzeSpeech() {
    if (!projectId && !analysisSession) {
      setError("Sélectionne un projet CapCut et une vidéo, ou importe une vidéo pour ouvrir une session temporaire.");
      return;
    }
    if (projectId && !selectedMediaId) {
      setError("Sélectionne explicitement la vidéo à traiter dans ce projet CapCut.");
      return;
    }
    setAnalysisState("analyzing");
    setCapcutOperationId(null);
    setCapcutAutomationState("idle");
    setCapcutAutomationResult(null);
    setError(null);
    setMessage(null);
    try {
      let response: Response;
      if (projectId) {
        const formData = new FormData();
        formData.set("draftId", projectId);
        formData.set("sourceMediaId", selectedMediaId);
        formData.set("sensitivity", sensitivity);
        formData.set("keepAmbiguous", String(keepAmbiguous));
        formData.set("mergeShortGaps", String(mergeShortGaps));
        formData.set("assistants", JSON.stringify({ mediaInfo: true, sceneDetection: true, visualHuman: true, subtitleSync: false }));
        response = await fetch(`${SPEECH_SERVER}/api/speech/analyze`, { method: "POST", body: formData });
      } else {
        response = await fetch(`${SPEECH_SERVER}/api/capcut/control/analysis-sessions/${encodeURIComponent(analysisSession!.sessionId)}/analyze`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ sensitivity, keepAmbiguous, mergeShortGaps }),
        });
      }
      const payload = await response.json().catch(() => null) as { error?: string; analysis?: SpeechAnalysis; session?: AnalysisSession } | null;
      if (!response.ok || !payload?.analysis) throw new Error(payload?.error || "L’analyse de la parole a échoué.");
      setAnalysis(payload.analysis);
      if (payload.session) setAnalysisSession(payload.session);
      setAnalysisState("ready");
      if (projectId) await refreshCapcutProjects();
       setMessage(projectId ? "Analyse terminée : les limites de coupe sont prêtes pour le projet sélectionné." : "Analyse terminée. Vérifie les plages avant de créer le projet CapCut.");
    } catch (reason) {
      setAnalysisState("idle");
      setLocalState("offline");
      setError(reason instanceof Error ? reason.message : "L’analyse de la parole a échoué.");
    }
  }

  async function copyCapCutCommand() {
    if (!analysis || !splitPoints.length) return;
    try {
      await navigator.clipboard.writeText(capcutCommand);
      setCopied(true);
      setMessage("Commande CapCut copiée.");
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setError("La copie automatique n’est pas disponible dans ce navigateur.");
    }
  }

  function workingCopyTitle() {
    const sourceTitle = (capcutMatch?.name || activeProject?.projectName || projectName || "Projet CapCut").trim();
    const suffix = " · Copie Paroles & humains";
    return `${sourceTitle.slice(0, Math.max(1, 120 - suffix.length)).trimEnd()}${suffix}`;
  }

  async function automateOnWorkingCopy() {
    if (!projectId || !selectedMediaId || !analysis || !projectPath.trim()) {
      setError("Sélectionne un projet CapCut et une vidéo, puis analyse cette vidéo avant l’automatisation.");
      return;
    }
    if (linkedDrafts.length || studioComparisonDraftId) {
      setError("Le projet Studio est déjà lié à un projet CapCut. Détache-le explicitement avant de créer une copie de travail.");
      return;
    }
    const title = workingCopyTitle();
    if (!title) {
      setError("Le projet Studio actif doit avoir un titre avant la création de la copie CapCut.");
      return;
    }
    if (title.length > 120) {
      setError("Le titre exact du projet Studio doit contenir au maximum 120 caractères pour rester identique dans CapCut.");
      return;
    }
    if (automationInFlightRef.current) return;
    const requestedMode = capcutWriteMode;
    const mustRenameStudio = Boolean(studioProjectId && studioProjectTitle !== title);
    if (mustRenameStudio && !onRenameStudioProject) {
      setError("Le projet Studio doit être renommé explicitement avant de créer la copie CapCut.");
      return;
    }
    if (mustRenameStudio && !window.confirm(`Le projet Studio « ${studioProjectTitle} » sera renommé « ${title} » pour identifier la copie de travail. Le projet CapCut original restera intact. Continuer ?`)) return;
    automationInFlightRef.current = true;
    setProjectState("creating");
    setCapcutWriteMode(requestedMode);
    setCapcutAutomationState("preflighting");
    setCapcutAutomationResult(null);
    setCapcutOperationId(null);
    setError(null);
    setMessage("Copie de travail CapCut en préparation. Le projet original ne sera pas modifié.");
    let copyDraftId = "";
    try {
      const copyResponse = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(projectId)}/speech/prepare-copy`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title, sourceMediaId: selectedMediaId, confirm: true }),
      });
      const copyPayload = await copyResponse.json().catch(() => null) as { error?: string; project?: CapCutLibraryProject; state?: CapCutSpeechStateResponse["state"]; sourceMediaId?: string; copy?: { draftId?: string } } | null;
      if (!copyResponse.ok || !copyPayload?.project || !copyPayload.state || !copyPayload.copy?.draftId || !copyPayload.sourceMediaId) throw new Error(copyPayload?.error || "La copie de travail CapCut n’a pas pu être créée.");
      copyDraftId = copyPayload.copy.draftId;
      const copiedProject = hydrateProject(copyPayload.project, copyPayload.state);
      stateRevisionRef.current = Number(copiedProject.stateRevision || 0);
      setActiveProject(copiedProject);
      setProjectId(copyDraftId);
      setSelectedMediaId(copyPayload.sourceMediaId);
      setProjectName(copiedProject.projectName);
      setProjectPath(copiedProject.capcutPath);
      setCapcutMatch(copyPayload.project);
      setAnalysis(copyPayload.state.analysis || analysis);
      setAnalysisState("ready");
      setProjectState("draft-created");
      onNavigate?.({ capcutDraftId: copyDraftId, capcutMediaId: copyPayload.sourceMediaId }, true);

      const preflightResponse = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(copyDraftId)}/speech/preflight`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ capcutPath: copiedProject.capcutPath, mode: requestedMode, sourceMediaId: copyPayload.sourceMediaId }),
      });
      const preflightPayload = await preflightResponse.json().catch(() => null) as { error?: string; project?: CapCutLibraryProject; state?: CapCutSpeechStateResponse["state"]; operationId?: string } | null;
      if (!preflightResponse.ok || !preflightPayload?.project || !preflightPayload.state || !preflightPayload.operationId) throw new Error(preflightPayload?.error || "Le contrôle de la copie CapCut a échoué.");
      setCapcutOperationId(preflightPayload.operationId);
      setCapcutMatch(preflightPayload.project);
      setProjectPath(preflightPayload.project.projectPath);
      setActiveProject(hydrateProject(preflightPayload.project, preflightPayload.state));

      setCapcutAutomationState("applying");
      const applyResponse = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(copyDraftId)}/speech/apply`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ capcutPath: preflightPayload.project.projectPath, mode: requestedMode, operationId: preflightPayload.operationId, sourceMediaId: copyPayload.sourceMediaId, confirm: true }),
      });
      const applyPayload = await applyResponse.json().catch(() => null) as { error?: string; result?: CapCutOperationResult; project?: CapCutLibraryProject; state?: CapCutSpeechStateResponse["state"]; operationId?: string } | null;
      if (!applyResponse.ok || !applyPayload?.result || !applyPayload.project || !applyPayload.state) throw new Error(applyPayload?.error || "L’écriture de la copie CapCut a échoué.");
      setCapcutOperationId(applyPayload.operationId || preflightPayload.operationId);
      setCapcutAutomationResult({ ...applyPayload.result, operationId: applyPayload.operationId || preflightPayload.operationId });
      setCapcutMatch(applyPayload.project);
      setProjectPath(applyPayload.project.projectPath);
      setActiveProject(hydrateProject(applyPayload.project, applyPayload.state));
      setProjectState("ready");
      setCapcutAutomationState("applied");

      if (mustRenameStudio) await onRenameStudioProject!(title, studioProjectId);
      if (studioProjectId && onLinkDraft) {
        await onLinkDraft(copyDraftId, title, "created", studioProjectId, title);
      } else if (!studioProjectId && onCreateStudioProject && onLinkDraft) {
        const createdStudioId = await onCreateStudioProject(title);
        await onLinkDraft(copyDraftId, title, "created", createdStudioId, title);
      }
      await refreshCapcutProjects();
      setMessage(requestedMode === "separate"
        ? `Copie de travail « ${title} » créée, séparée en trois pistes vidéo et vérifiée. L’original reste intact.`
        : `Copie de travail « ${title} » créée, découpée et vérifiée. L’original reste intact.`);
    } catch (reason) {
      setProjectState(copyDraftId ? "draft-created" : "recoverable-error");
      setCapcutAutomationState("error");
      if (copyDraftId) setMessage(`La copie de travail ${copyDraftId} existe et reste récupérable; l’étape automatique s’est arrêtée avant la fin.`);
      setError(reason instanceof Error ? reason.message : "L’automatisation sur la copie de travail a échoué.");
    } finally {
      automationInFlightRef.current = false;
    }
  }

  async function restoreCapcutBackup() {
    const backup = capcutAutomationResult?.backup || activeProject?.capcutLastRun?.backup || "";
    if (!projectId || !projectPath.trim() || !backup) {
      setError("Aucune sauvegarde CapCut restaurable n’est disponible.");
      return;
    }
    if (!window.confirm("CapCut doit être fermé. Restaurer la dernière sauvegarde et annuler l’opération actuelle ?")) return;
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(projectId)}/speech/restore`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ capcutPath: projectPath.trim(), backup, sourceMediaId: selectedMediaId, confirm: true }),
      });
      const payload = await response.json().catch(() => null) as { error?: string; project?: CapCutLibraryProject; state?: CapCutSpeechStateResponse["state"] } | null;
      if (!response.ok || !payload?.state || !payload.project) throw new Error(payload?.error || "La restauration CapCut a échoué.");
      setActiveProject(hydrateProject(payload.project, payload.state));
      await refreshCapcutProjects();
      setCapcutOperationId(null);
      setCapcutAutomationResult(null);
      setCapcutAutomationState("idle");
      setMessage("Sauvegarde CapCut restaurée et vérifiée. L’opération précédente est conservée dans l’historique.");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "La restauration CapCut a échoué.");
    }
  }

  return <main className={`ccs-shell ${embedded ? "ccs-embedded" : ""}`} data-capcut-state={workflowState}>
    {embedded ? <StudioContextBarSurface surface="tool:speech">
      <span className="studio-contextbar-label"><small>PROJET STUDIO</small><strong>{studioProjectTitle || "Aucun projet studio actif"}</strong></span>
       <span className="studio-contextbar-select studio-contextbar-grow" aria-label="Projet CapCut actif">{activeProject ? `${activeProject.projectName} · draftId ${projectId}` : "Aucun projet CapCut sélectionné"}</span>
       <span className="studio-contextbar-status">{analysis ? `${segments.length} plages détectées` : selectedMedia ? `Média : ${selectedMedia.name}` : activeProject ? "Choisis une vidéo à traiter" : "Sélectionne un projet CapCut ou importe une vidéo"}</span>
      <span className="studio-contextbar-spacer" />
      <button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={startNewProject}>＋ Nouvelle session vidéo</button>
    </StudioContextBarSurface> : null}
    {!embedded ? <V2Sidebar activeModule="speech" projectName={activeProjectName} sourceName={activeProject ? activeProject.sourceName : "Aucun rush sélectionné"} localState={localState} /> : null}

    <section className="ccs-content">
      {!embedded ? <header className="ccs-topbar"><div><span className="ccs-breadcrumb">CAPCUT STUDIO <b>/</b> NETTOYEUR PAROLE + HUMAIN</span><small>Un espace de travail clair pour préparer la timeline.</small></div><div className="ccs-topbar-right"><span className="ccs-version-pill">V2 · CAPCUT ONLY</span><a className="ccs-version-switch-button" href="/v1">Ouvrir V1 <span aria-hidden="true">←</span></a><span className="ccs-avatar">K</span></div></header> : null}
      <div className="ccs-page">
        <section className="ccs-hero"><div><p className="ccs-eyebrow">OUTIL CAPCUT · VERSION 2</p><h1>Repérer les paroles et les humains.</h1><p>Repère les moments parlés et les plans où une personne est visible, puis prépare leur suppression dans ta timeline CapCut.</p></div><div className={`ccs-hero-status ${capcutAutomationState === "applied" ? "applied" : ""}`}><span className="ccs-status-ring" /><div><strong>{capcutAutomationState === "applied" ? capcutIsSeparate ? "Séparation CapCut terminée" : "Opération CapCut terminée" : analysis ? "Analyse prête" : activeProject ? "Projet actif" : "Projet en préparation"}</strong><small>{capcutAutomationState === "applied" ? `${formatOperationDuration(capcutOriginalSeconds)} → ${formatOperationDuration(capcutNewSeconds)} · sauvegarde créée` : analysis ? `${segments.length} plages à vérifier` : activeProject ? activeProject.sourceName : "Importe un rush pour commencer"}</small></div></div></section>

        <section className="ccs-project-library" aria-labelledby="ccs-project-library-title">
          <div className="ccs-project-library-heading">
            <div>
              <p className="ccs-eyebrow">SÉLECTION CAPCUT</p>
               <h2 id="ccs-project-library-title">1. Projet studio → Projet CapCut</h2>
            </div>
            <div className="ccs-project-library-actions"><span>{capcutLibraryLoading ? "Détection…" : `${capcutProjects.length} disponible${capcutProjects.length > 1 ? "s" : ""}`}</span></div>
          </div>
           <div className="ccs-project-library-tools"><div className="ccs-library-tool-actions"><button type="button" className={`ccs-library-toggle ${speechFilter === "all" ? "active" : ""}`} onClick={() => setSpeechFilter("all")}>Tous</button><button type="button" className={`ccs-library-toggle ${speechFilter === "modified" ? "active" : ""}`} onClick={() => setSpeechFilter("modified")}>Traités</button><button type="button" className={`ccs-library-toggle ${speechFilter === "untouched" ? "active" : ""}`} onClick={() => setSpeechFilter("untouched")}>Non traités</button><button type="button" className="ccs-library-refresh" onClick={() => void refreshCapcutProjects()} disabled={capcutLibraryLoading}>↻ Actualiser</button></div><input className="ccs-project-search" value={projectQuery} onChange={(event) => setProjectQuery(event.target.value)} placeholder="Rechercher un projet…" aria-label="Rechercher un projet CapCut" /></div>
          {capcutLibraryError ? <p className="ccs-library-error" role="status">{capcutLibraryError} <button type="button" onClick={() => void refreshCapcutProjects()}>Réessayer</button></p> : null}
          <section className="ccs-library-group" aria-labelledby="ccs-capcut-real-title">
             {studioProjectId ? <div className="ccs-studio-link-banner"><strong>Projet studio : {studioProjectTitle || studioProjectId}</strong><span>{linkedDrafts.length} projet CapCut{linkedDrafts.length > 1 ? "s" : ""} lié{linkedDrafts.length > 1 ? "s" : ""}. Une liaison ne supprime jamais le projet CapCut.</span></div> : <div className="ccs-studio-link-banner is-warning"><strong>Aucun projet studio actif</strong><span>Tu pourras en créer un après validation de l’analyse et création du projet CapCut.</span></div>}
             <div className="ccs-library-group-heading"><div><p className="ccs-card-kicker">Projets CapCut locaux disponibles</p><h3 id="ccs-capcut-real-title">Sélectionner un projet CapCut</h3></div><strong aria-label={`${visibleCapcutProjects.length} projets affichés`}>{visibleCapcutProjects.length}</strong></div>
             {capcutLibraryLoading ? <p className="ccs-project-library-empty">Recherche des projets CapCut locaux…</p> : !visibleCapcutProjects.length ? <p className="ccs-project-library-empty">Aucun projet CapCut ne correspond à ce filtre.</p> : <div className="ccs-capcut-library-grid">{visibleCapcutProjects.map((project) => {
               const selected = projectId === project.draftId;
               const treated = project.speechStatus === "modified";
               const linkedToStudio = linkedDrafts.some((draft) => draft.draftId === project.draftId);
               const linkedTitleMismatch = Boolean(linkedToStudio && studioProjectId && project.name !== studioProjectTitle);
               const studioAlreadyLinked = linkedDrafts.length > 0 && !linkedToStudio;
               const titleMismatch = Boolean(studioProjectId && !linkedToStudio && project.name !== studioProjectTitle);
               return <article key={project.draftId || project.projectPath} className={`ccs-capcut-library-card ${selected ? "selected" : ""}`}>
              <div className="ccs-capcut-card-badges"><span className="ccs-project-badge real">CAPCUT RÉEL</span>{linkedTitleMismatch ? <span className="ccs-project-badge modified">TITRE À CORRIGER</span> : linkedToStudio ? <span className="ccs-project-badge">LIÉ AU STUDIO</span> : null}{treated ? <span className="ccs-project-badge modified">TRAITÉ PAR PAROLES &amp; HUMAINS</span> : null}{project.speechStatus === "analyzed" ? <span className="ccs-project-badge">ANALYSE PRÊTE</span> : null}</div>
               <div className="ccs-capcut-card-copy"><h4 title={`${project.name} · ${project.projectPath}`}>{project.name}</h4><p className="ccs-capcut-card-meta">{formatDuration(Number(project.duration || 0))} · {project.tracks?.length || 0} piste{project.tracks?.length === 1 ? "" : "s"} · {project.fps || 30} fps</p></div>
               <div className="ccs-card-actions"><button type="button" className="ccs-capcut-select-button" aria-label={selected ? "Projet sélectionné" : `Sélectionner ce projet : ${project.name}`} onClick={() => void openProject(project.draftId || "")}>{selected ? "Projet sélectionné" : "Sélectionner ce projet"}<span aria-hidden="true">→</span></button>{selected && studioProjectId && !linkedToStudio && !studioAlreadyLinked && !titleMismatch && onLinkDraft ? <button type="button" className="ccs-link-button" disabled={linkingDraft} onClick={() => void linkCurrentDraft(project.draftId || "", "linked")}>Lier au projet studio</button> : null}{selected && linkedTitleMismatch ? <span className="ccs-link-blocked" role="status">Le titre CapCut a changé : liaison à corriger</span> : null}{selected && titleMismatch ? <span className="ccs-link-blocked" role="status">Titre différent : liaison bloquée</span> : null}{selected && studioAlreadyLinked ? <span className="ccs-link-blocked" role="status">Ce projet Studio est déjà lié</span> : null}{selected && linkedToStudio && onUnlinkDraft ? <button type="button" className="ccs-link-button is-secondary" disabled={linkingDraft} onClick={() => void unlinkCurrentDraft()}>Détacher</button> : null}</div>
            </article>;
             })}</div>}
          </section>
        </section>

         {projectId ? (
           <section className="ccs-media-picker" aria-labelledby="ccs-media-picker-title">
             <div className="ccs-card-heading"><div><span className="ccs-card-kicker">2. MÉDIAS DU PROJET CAPCUT</span><h2 id="ccs-media-picker-title">Sélectionner la vidéo à traiter</h2></div><span className={`ccs-inline-state ${selectedMedia ? "ready" : "error"}`}>{selectedMedia ? "MÉDIA CHOISI" : "CHOIX REQUIS"}</span></div>
             <p className="ccs-field-note">Fichier importé = le fichier physique, donc une seule carte. Piste = une ligne de la timeline qui peut contenir plusieurs segments. Segment ou occurrence = un placement de ce fichier sur une piste, avec sa propre position et sa durée source. Les pistes texte et les identifiants internes CapCut sont du contexte technique : ils ne créent pas de nouvelles vidéos.</p>
             {availableMedia.length ? (
               <div className="ccs-media-grid">
                 {availableMedia.map((media) => {
                   const expanded = expandedMediaId === media.mediaId;
                   const displayFileName = media.fileName || media.name || "Média sans nom";
                   const trackLabel = media.trackIndexes.length
                     ? media.trackIndexes.map((trackIndex) => `Piste vidéo ${trackIndex + 1}`).join(" · ")
                     : "Piste vidéo non identifiée";
                   return <article key={media.mediaId} className={`ccs-media-card ${selectedMediaId === media.mediaId ? "selected" : ""}`}>
                     <div className="ccs-media-card-copy"><strong title={`${displayFileName} · ${media.name || "Nom CapCut absent"}`}>{displayFileName}</strong>{media.name && media.name !== displayFileName ? <small title={media.name}>Nom CapCut : {media.name}</small> : null}<small>{formatDuration(media.duration)} · {media.width || "?"}×{media.height || "?"}</small><small>{media.occurrenceCount || 0} occurrence{media.occurrenceCount === 1 ? "" : "s"} · {trackLabel}</small><small className="ccs-media-path" title={media.path}>{abbreviatePath(media.path)}</small></div>
                     <div className="ccs-media-card-actions"><button type="button" className="ccs-media-details-button" aria-expanded={expanded} aria-controls={`ccs-media-occurrences-${media.mediaId}`} onClick={() => setExpandedMediaId(expanded ? null : media.mediaId)}>{expanded ? "Masquer les segments" : "Voir les segments"}<span aria-hidden="true">{expanded ? "↑" : "↓"}</span></button><button type="button" className="ccs-capcut-select-button" onClick={() => void selectMedia(media.mediaId)}>{selectedMediaId === media.mediaId ? "Vidéo sélectionnée" : "Sélectionner cette vidéo"}<span aria-hidden="true">→</span></button></div>
                     {expanded ? <div id={`ccs-media-occurrences-${media.mediaId}`} className="ccs-media-occurrences"><strong>{media.occurrenceCount} segment{media.occurrenceCount === 1 ? "" : "s"} sur la timeline</strong>{media.occurrences.length ? <ol>{media.occurrences.map((occurrence) => <li key={`${occurrence.materialId}-${occurrence.trackId}-${occurrence.segmentId}`}><strong>Piste vidéo {occurrence.trackIndex + 1} · segment {occurrence.segmentIndex + 1}</strong><span>Timeline {formatTimecode(occurrence.targetStart)} → {formatTimecode(occurrence.targetStart + occurrence.targetDuration)} · source {formatTimecode(occurrence.sourceStart)} → {formatTimecode(occurrence.sourceStart + occurrence.sourceDuration)}</span></li>)}</ol> : <p>La position de ce média n’est pas disponible dans la timeline.</p>}</div> : null}
                   </article>;
                 })}
               </div>
             ) : <p className="ccs-project-library-empty">Ce projet CapCut ne contient aucun média vidéo exploitable.</p>}
             {selectedMedia ? <p className="ccs-selection-proof" role="status"><strong>Média traité :</strong> {selectedMedia.fileName || selectedMedia.name} · {formatDuration(selectedMedia.duration)} · {selectedMedia.width}×{selectedMedia.height} · {selectedMedia.occurrenceCount} occurrence{selectedMedia.occurrenceCount === 1 ? "" : "s"} · {selectedMedia.trackIndexes.length ? `${selectedMedia.trackIndexes.length} piste${selectedMedia.trackIndexes.length === 1 ? "" : "s"}` : "piste non identifiée"}</p> : null}
           </section>
         ) : null}

        <section className="ccs-flow" aria-label="Parcours du nettoyeur"><FlowStep number="01" title="Importer" active={projectState !== "idle"} /><span className="ccs-flow-line" /><FlowStep number="02" title="Analyser" active={analysisState === "analyzing" || analysisState === "ready"} /><span className="ccs-flow-line" /><FlowStep number="03" title={capcutAutomationState === "applied" ? "Appliqué" : "Préparer CapCut"} active={analysisState === "ready"} completed={capcutAutomationState === "applied"} /></section>

        <div className="ccs-workspace-grid">
          <form className="ccs-controls" onSubmit={(event) => { event.preventDefault(); void analyzeSpeech(); }}>
            <div className="ccs-card-heading"><div><span className="ccs-card-kicker">3. ANALYSE</span><h2>Analyser la vidéo choisie</h2></div><span className={`ccs-inline-state ${projectState}`}>{stateLabel}</span></div>
            <label className="ccs-file-picker" htmlFor="ccs-video-file"><span>{file ? "Import en cours dans une session temporaire" : "Importer une vidéo sans créer encore de projet CapCut"}</span><small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : activeProject ? `${selectedMedia ? selectedMedia.fileName || selectedMedia.name : "Aucune vidéo choisie"} · choisis un autre média dans la liste ci-dessus` : "MP4, MOV ou autre format vidéo · 250 Mo maximum"}</small></label>
            <input id="ccs-video-file" className="sr-only" type="file" accept="video/*" onChange={selectFile} />

            <div className="ccs-card-heading ccs-card-heading-spaced"><div><span className="ccs-card-kicker">02 · PRÉCISION</span><h2>Régler la détection</h2></div></div>
            <div className="ccs-choice-grid" aria-label="Précision de la détection">{([{ value: "prudent", label: "Préserver", note: "garde les zones ambiguës" }, { value: "normal", label: "Équilibré", note: "réglage recommandé" }, { value: "agressif", label: "Nettoyer plus", note: "retire davantage de parole" }] as Array<{ value: Sensitivity; label: string; note: string }>).map((option) => <button key={option.value} type="button" className={sensitivity === option.value ? "selected" : ""} onClick={() => { setSensitivity(option.value); updateDetection({ sensitivity: option.value }); }} aria-pressed={sensitivity === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}</div>
            <div className="ccs-check-list"><label aria-label="Conserver les segments incertains"><input type="checkbox" checked={keepAmbiguous} onChange={(event) => { setKeepAmbiguous(event.target.checked); updateDetection({ keepAmbiguous: event.target.checked }); }} /><span><strong>Conserver les segments incertains</strong><small>Évite de toucher à une ambiance qui ressemble à une voix.</small></span></label><label aria-label="Regrouper les micro-coupures"><input type="checkbox" checked={mergeShortGaps} onChange={(event) => { setMergeShortGaps(event.target.checked); updateDetection({ mergeShortGaps: event.target.checked }); }} /><span><strong>Regrouper les micro-coupures</strong><small>Garde une timeline CapCut plus lisible.</small></span></label></div>

            <div className="ccs-card-heading ccs-card-heading-spaced"><div><span className="ccs-card-kicker">03 · MODE D’ÉCRITURE</span><h2>Choisir le résultat CapCut</h2></div></div>
            <div className="ccs-choice-grid ccs-output-mode-grid" aria-label="Mode d’écriture CapCut">
              <button type="button" className={capcutWriteMode === "remove" ? "selected" : ""} onClick={() => changeCapcutWriteMode("remove")} aria-pressed={capcutWriteMode === "remove"}><strong>Découpe directe</strong><small>retire la parole et rapproche la timeline</small></button>
              <button type="button" className={capcutWriteMode === "separate" ? "selected" : ""} onClick={() => changeCapcutWriteMode("separate")} aria-pressed={capcutWriteMode === "separate"}><strong>Séparer en trois pistes</strong><small>PAROLE DÉTECTÉE + HUMAIN VISIBLE · PAROLE DÉTECTÉE + NON HUMAIN VISIBLE · RESTE</small></button>
            </div>
            {capcutWriteMode === "separate" ? <small className="ccs-field-note">« Non humain visible » signifie qu’aucun humain n’a été détecté par le modèle visuel local. Toute portion sans parole confirmée va dans RESTE.</small> : null}

             <div className="ccs-card-heading ccs-card-heading-spaced"><div><span className="ccs-card-kicker">4. ÉTAT DE LA CIBLE</span><h2>{projectId ? "Projet CapCut actif" : "Session temporaire"}</h2></div></div>
            <label className="ccs-field-label" htmlFor="ccs-project-name">Nom</label><input id="ccs-project-name" className="ccs-text-input" value={activeProject?.projectName || (analysisSession ? analysisSession.sourceName : projectName)} readOnly />
            <label className="ccs-field-label" htmlFor="ccs-project-path">Identité locale</label><input id="ccs-project-path" className="ccs-text-input" value={projectId ? `draftId : ${projectId}` : analysisSession ? `sessionId : ${analysisSession.sessionId}` : "Aucune cible sélectionnée"} readOnly /><small className="ccs-field-note">Un chemin local sert seulement à afficher l’emplacement. L’analyse et l’écriture exigent un <code>draftId</code> et un <code>mediaId</code> validés.</small>
            {activeProject?.automationMode === "working-copy" ? <small className="ccs-field-note"><strong>Copie de travail :</strong> ce brouillon est issu du draftId original <code>{activeProject.originDraftId || "inconnu"}</code>. L’original n’est pas écrit.</small> : projectId ? <small className="ccs-field-note"><strong>Projet original protégé :</strong> l’automatisation crée d’abord une copie avant toute écriture.</small> : null}
            <button className="ccs-primary-button ccs-full-button" type="submit" disabled={analysisState === "analyzing" || projectState === "creating" || (!projectId && !analysisSession) || (Boolean(projectId) && !selectedMediaId)}>{analysisState === "analyzing" ? "Analyse audio + visuelle…" : analysis ? "Actualiser l’analyse" : "Analyser cette vidéo"}<span>→</span></button>
             {!projectId && analysisSession && analysis ? <button className="ccs-primary-button ccs-full-button" type="button" onClick={() => void createDraftFromAnalysisSession()} disabled={projectState === "creating"}>{projectState === "creating" ? "Création du projet…" : "Créer le projet CapCut"}<span>→</span></button> : null}
            {projectId && analysis && capcutAutomationState !== "applied" ? <button className="ccs-primary-button ccs-full-button" type="button" onClick={() => void automateOnWorkingCopy()} disabled={capcutAutomationState === "preflighting" || capcutAutomationState === "applying" || linkingDraft}>{capcutAutomationState === "preflighting" ? "Copie + contrôle en cours…" : capcutAutomationState === "applying" ? "Écriture de la copie en cours…" : capcutWriteMode === "separate" ? "Automatiser sur une copie de travail (3 pistes)" : "Automatiser la découpe sur une copie de travail"}<span>→</span></button> : null}
            {capcutAutomationState === "applied" ? <div className="ccs-applied-inline" role="status"><strong>{capcutIsSeparate ? "SÉPARATION ÉCRITE DANS CAPCUT" : "MODIFICATION ÉCRITE DANS CAPCUT"}</strong><span>{capcutAppliedRangeCount} plages {capcutIsSeparate ? "classées sur trois pistes" : "retirées"} · {formatOperationDuration(capcutMarkedSeconds)} {capcutIsSeparate ? "classées" : "supprimées"} · sauvegarde créée</span>{capcutAutomationResult?.backup ? <button type="button" onClick={() => void restoreCapcutBackup()}>Restaurer la sauvegarde</button> : null}</div> : null}
            {analysis && capcutWriteMode === "remove" ? <button className="ccs-secondary-button ccs-full-button" type="button" onClick={() => void copyCapCutCommand()}>{copied ? "Commande de secours copiée" : "Copier la commande de coupe de secours"}<span>{copied ? "✓" : "⌘"}</span></button> : null}
          </form>

          <section className="ccs-preview-card" aria-label="Aperçu de la timeline CapCut"><div className="ccs-preview-heading"><div><span className="ccs-card-kicker">APERÇU DU RUSH ORIGINAL</span><h2>{analysis ? "Plages à classer avant opération" : "La timeline apparaîtra ici"}</h2></div><span>{formatDuration(duration)}</span></div><div className="ccs-video-stage">{sourceUrl ? <video src={sourceUrl} controls playsInline preload="metadata" onError={() => setSourceVideoError(true)} onLoadedMetadata={(event) => setSourceDuration(Number.isFinite(event.currentTarget.duration) ? event.currentTarget.duration : 0)}><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div><strong>CAPCUT / AUDIO + VISUEL</strong><p>Importe un rush pour voir son aperçu.</p></div>}</div>{sourceVideoError ? <p className="ccs-warning">Le lecteur ne peut pas décoder ce rush. Vérifie son format avec FFmpeg puis réimporte une copie MP4.</p> : sourceUrl ? <p className="ccs-field-note">Si la première image est noire, avance à 00:01 : certains rushs commencent par une image noire.</p> : null}<Timeline duration={duration} segments={segments} /><div className="ccs-legend"><span><i className="speech human" /> parole + humain visible</span><span><i className="speech non-human" /> parole + non humain détecté</span><span><i className="keep" /> reste</span><span><i className="cut" /> limite proposée</span></div><div className="ccs-result-grid"><ResultStat value={analysis ? String(segments.length).padStart(2, "0") : "—"} label="plages à classer" /><ResultStat value={analysis ? formatDuration(speechDuration) : "—"} label="durée parlée" /><ResultStat value={analysis && duration > 0 ? `${Math.round((speechDuration / duration) * 100)}%` : "—"} label="du rush original" /></div>{analysis?.visualHuman?.status === "used" ? <p className="ccs-operation-proof-path"><strong>Détection visuelle :</strong> {analysis.visualHuman.rangeCount || 0} plage{(analysis.visualHuman.rangeCount || 0) > 1 ? "s" : ""} · {analysis.visualHuman.sampleCount || 0} images analysées.</p> : null}{capcutAutomationState === "applied" ? <p className="ccs-applied-preview"><strong>Ce dessin reste le plan de détection original.</strong> La preuve de l’écriture CapCut est affichée ci-dessous avec la comparaison avant / après.</p> : null}{analysis?.warnings?.length ? <p className="ccs-warning">{analysis.warnings[0]}</p> : null}</section>
        </div>

        <section className="ccs-script-panel"><div className="ccs-script-heading"><div><p className="ccs-eyebrow">AUTOMATISATION CAPCUT</p><h2>{capcutAutomationState === "applied" ? capcutIsSeparate ? "Séparation CapCut terminée." : "Opération CapCut terminée." : "L’action CapCut est prête."}</h2><p>{analysis ? capcutWriteMode === "separate" ? "La copie de travail sera séparée en trois pistes vidéo : PAROLE + HUMAIN, PAROLE + SANS HUMAIN et RESTE. Les pistes audio, effet et texte du projet original ne sont pas réécrites." : "Le serveur local découvre le projet CapCut, contrôle la compatibilité et applique le retrait avec sauvegarde." : "Après l’analyse, le serveur local préparera automatiquement CapCut."}</p></div><span className={`ccs-script-badge ${capcutAutomationState === "applied" ? "applied" : ""}`}>{capcutAutomationState === "applied" ? "ÉCRIT ET VÉRIFIÉ" : analysis ? `${segments.length} segments` : "en attente"}</span></div><div className="ccs-script-body">{capcutAutomationState === "applied" && capcutAutomationResult ? <div className="ccs-operation-proof" role="status"><div className="ccs-operation-proof-title"><strong>PREUVE DE L’OPÉRATION</strong><span>Projet : {capcutMatch?.name || activeProject?.projectName || "CapCut"}</span></div><p className="ccs-operation-proof-copy">{capcutIsSeparate ? "Les paroles avec humain visible, les paroles sans humain détecté et le reste ont été séparés sur des pistes vidéo CapCut distinctes. Les autres types de pistes restent conservés." : "Les découpes que tu vois dans CapCut peuvent déjà exister dans ton travail initial. La comparaison ci-dessous montre ce que cette opération a réellement changé."}</p><div className="ccs-operation-proof-grid"><ResultStat value={formatOperationDuration(capcutOriginalSeconds)} label="avant opération" /><ResultStat value={formatOperationDuration(capcutNewSeconds)} label="après opération" /><ResultStat value={formatOperationDuration(capcutMarkedSeconds)} label={capcutIsSeparate ? "durée classée" : "durée retirée"} /><ResultStat value={String(capcutAppliedRangeCount)} label={capcutIsSeparate ? "plages séparées" : "plages écrites"} /></div>{capcutIsSeparate && capcutAutomationResult.created_track_count ? <p className="ccs-operation-proof-path"><strong>Pistes vidéo créées :</strong> {capcutAutomationResult.created_track_count} ({capcutAutomationResult.created_track_count / (capcutAutomationResult.category_count || 3)} d’origine × {capcutAutomationResult.category_count || 3} catégories)</p> : null}{capcutIsSeparate && capcutAutomationResult.category_labels?.length ? <p className="ccs-operation-proof-path"><strong>Catégories :</strong> {capcutAutomationResult.category_labels.join(" · ")}</p> : null}<p className="ccs-operation-proof-path"><strong>Sauvegarde :</strong> {capcutAutomationResult.backup || "créée, chemin non retourné"}</p>{activeProject?.capcutHistory?.length ? <p className="ccs-operation-proof-path"><strong>Historique local :</strong> {activeProject.capcutHistory.length} événement{activeProject.capcutHistory.length > 1 ? "s" : ""} conservé{activeProject.capcutHistory.length > 1 ? "s" : ""}</p> : null}{capcutExternalChange ? <p className="ccs-warning"><strong>Modification externe détectée :</strong> CapCut avait changé depuis l’opération précédente. Le plan actuel a été recalculé avant écriture.</p> : null}</div> : <pre>{analysis ? (capcutMatch ? `${capcutMatch.name}\n${capcutMatch.projectPath}` : "Projet CapCut non sélectionné : lance la découverte automatique.") : "Analyse un rush pour préparer CapCut…"}</pre>}<div className="ccs-script-note"><span>!</span><p><strong>Contrôle local.</strong> L’original est copié avant toute écriture. L’écriture est bloquée si CapCut est ouvert, si les miroirs divergent ou si la version n’est pas compatible. Une double séparation est bloquée et les changements externes sont signalés. Après l’écriture, ouvre uniquement la copie dans CapCut pour vérifier le résultat.</p></div></div></section>
        {activeProject?.capcutHistory?.length ? <section className="ccs-history-panel" aria-labelledby="ccs-history-title"><div className="ccs-history-heading"><div><p className="ccs-eyebrow">HISTORIQUE DU PROJET CAPCUT</p><h2 id="ccs-history-title">Opérations Paroles &amp; humains</h2><p>Les événements restent attachés à ce <code>draftId</code>. Une analyse seule n’est jamais considérée comme une modification.</p></div><strong>{activeProject.capcutHistory.length}</strong></div><div className="ccs-history-list">{activeProject.capcutHistory.slice(-12).reverse().map((entry) => <article key={entry.id || `${entry.type}-${entry.operationId}-${entry.at}`}><span className={`ccs-history-type ccs-history-${entry.type || "preflight"}`}>{capcutHistoryLabel(entry)}</span><div><strong>{entry.mode === "restore" || entry.type === "restore" ? "Sauvegarde restaurée" : entry.type === "apply" ? "Écriture CapCut vérifiée" : "Preflight validé"}</strong><small>{entry.at ? formatDate(entry.at) : "date inconnue"}{entry.operationId ? ` · ${entry.operationId}` : ""}</small></div><span>{entry.rangeCount ? `${entry.rangeCount} plage${entry.rangeCount > 1 ? "s" : ""}` : entry.backup ? "sauvegarde locale" : "contrôle"}</span></article>)}</div></section> : null}
        {message ? <div className="ccs-message" role="status">{message}</div> : null}{error ? <div className="ccs-error" role="alert">{error}</div> : null}
      </div>
    </section>
  </main>;
}

function FlowStep({ number, title, active, completed = false }: { number: string; title: string; active: boolean; completed?: boolean }) {
  return <div className={`ccs-flow-step ${active ? "active" : ""} ${completed ? "completed" : ""}`}><span>{completed ? "✓" : number}</span><strong>{title}</strong></div>;
}

function Timeline({ duration, segments }: { duration: number; segments: SpeechSegment[] }) {
  const safeDuration = duration > 0 ? duration : 1;
  return <div className="ccs-timeline"><div className="ccs-ruler"><span>00:00</span><span>{formatDuration(duration / 2)}</span><span>{formatDuration(duration)}</span></div><div className="ccs-timeline-track"><div className="ccs-timeline-base" />{segments.map((segment, index) => <span key={`${segment.start}-${index}`} className={`ccs-speech-segment ${segment.visualContext || "unknown"}`} style={{ left: `${(segment.start / safeDuration) * 100}%`, width: `${Math.max(1.5, ((segment.end - segment.start) / safeDuration) * 100)}%` }} />)}{segments.flatMap((segment, index) => [<i key={`start-${index}`} className="ccs-cut-line" style={{ left: `${(segment.start / safeDuration) * 100}%` }} />, <i key={`end-${index}`} className="ccs-cut-line" style={{ left: `${(segment.end / safeDuration) * 100}%` }} />])}</div></div>;
}

function ResultStat({ value, label }: { value: string; label: string }) {
  return <span className="ccs-result-stat"><strong>{value}</strong><small>{label}</small></span>;
}

function removeExtension(filename: string): string {
  return filename.replace(/\.[^.]+$/, "").trim();
}

function abbreviatePath(value: string): string {
  const normalized = String(value || "").replace(/\\/g, "/");
  if (normalized.length <= 72) return normalized || "Chemin local indisponible";
  return `…/${normalized.split("/").slice(-2).join("/")}`;
}

function formatDate(value: string | null | undefined): string {
  if (!value) return "date inconnue";
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) return "date inconnue";
  return new Intl.DateTimeFormat("fr-FR", { day: "2-digit", month: "2-digit", year: "numeric" }).format(parsed);
}

function capcutHistoryLabel(entry: CapCutHistoryEntry): string {
  if (entry.type === "apply") return "ÉCRITURE";
  if (entry.type === "restore") return "RESTAURATION";
  return "PREFLIGHT";
}

function formatTimecode(seconds: number): string {
  const safe = Math.max(0, Number.isFinite(seconds) ? seconds : 0);
  const minutes = Math.floor(safe / 60);
  const wholeSeconds = Math.floor(safe % 60);
  const milliseconds = Math.round((safe - Math.floor(safe)) * 1000);
  return `00:${String(minutes).padStart(2, "0")}:${String(wholeSeconds).padStart(2, "0")}.${String(milliseconds).padStart(3, "0")}`;
}

function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "--:--";
  const safe = Math.max(0, Math.round(seconds));
  return `${String(Math.floor(safe / 60)).padStart(2, "0")}:${String(safe % 60).padStart(2, "0")}`;
}

function formatOperationDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "--:--.--";
  const safe = Math.max(0, seconds);
  const minutes = Math.floor(safe / 60);
  const remainder = (safe % 60).toFixed(2).padStart(5, "0");
  return `${String(minutes).padStart(2, "0")}:${remainder}`;
}
