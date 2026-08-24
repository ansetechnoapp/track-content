"use client";

import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type FormEvent, type PointerEvent as ReactPointerEvent } from "react";

type Sensitivity = "prudent" | "normal" | "agressif";
type AnalysisState = "idle" | "analyzing" | "ready";
type SpeechServerState = "checking" | "ready" | "offline";
type ProcessingProfile = "rapide" | "renforce";
type AssistantKey = "mediaInfo" | "sceneDetection" | "subtitleSync" | "visualCheck" | "losslessCut";

type SpeechSegment = {
  id?: string;
  start: number;
  end: number;
  text?: string;
  confidence?: number;
  confidenceEstimated?: boolean;
  reason?: string;
  review?: "remove" | "keep";
};

type SpeechAnalysis = {
  analysisVersion?: string;
  requestSignature?: string;
  duration: number;
  segments: SpeechSegment[];
  warnings: string[];
  assistants?: ToolReport[];
  engine: string;
};

type SpeechServerHealth = {
  analysisVersion?: string;
  ffmpeg?: boolean;
  ready?: boolean;
  vadReady?: boolean;
  inaReady?: boolean;
  whisperModel?: string | null;
  optionalTools?: Omit<AssistantAvailability, "losslessCut">;
  message?: string;
};

type SpeechServerCapabilities = {
  analysisVersion: string | null;
  ffmpeg: boolean;
  vad: boolean;
  ina: boolean;
  model: string | null;
};

type ResearchTool = {
  name: string;
  category: string;
  description: string;
  value: string;
  status: "déjà utilisé" | "intégré" | "à ajouter" | "option";
  url: string;
};

type AssistantSelection = Record<AssistantKey, boolean>;
type AssistantAvailability = { mediaInfo: boolean; sceneDetection: boolean; subtitleSync: boolean; visualCheck: boolean; losslessCut: boolean };
type ToolReport = { key: string; name: string; status: "used" | "unavailable" | "not-selected" | "manual"; detail: string };
type TimelineSelection = { start: number; end: number; id: string | null };
type ManualRange = { start: number; end: number };
type PersistedTimelineSelection = { start: number; end: number; index?: number | null; id?: string | null };
type ReferenceSubtitleMeta = { name: string; size: number; lastModified: number; type?: string };
type SpeechProject = {
  projectId: string;
  sourceName: string;
  sourceType: string;
  analysis: SpeechAnalysis | null;
  editableSegments: SpeechSegment[];
  selectedSegmentIndex: number | null;
  selectionRange: TimelineSelection | null;
  reviewApproved: boolean;
  sensitivity: Sensitivity;
  keepAmbiguous: boolean;
  mergeShortGaps: boolean;
  processingProfile: ProcessingProfile;
  assistants: AssistantSelection;
  referenceSubtitle: ReferenceSubtitleMeta | null;
  outputFile: string | null;
};

const SPEECH_SERVER = "http://127.0.0.1:8789";
const SPEECH_SERVER_UNAVAILABLE = "Le serveur local est indisponible. Lancez « npm run dev » (pas « npm run dev:app »), puis vérifiez la connexion.";
const SPEECH_SERVER_TIMEOUT_MS = 6000;
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const DEFAULT_ASSISTANTS: AssistantSelection = { mediaInfo: true, sceneDetection: true, subtitleSync: false, visualCheck: false, losslessCut: false };

function projectSourceUrl(projectId: string): string {
  return `${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(projectId)}/source`;
}

function projectOutputUrl(projectId: string): string {
  return `${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(projectId)}/output`;
}

function isObjectUrl(value: string | null): boolean {
  return Boolean(value?.startsWith("blob:"));
}

const RESEARCH_TOOLS: ResearchTool[] = [
  { name: "whisper.cpp", category: "Transcription locale", description: "Confirme les mots prononcés et fournit des timecodes exploitables.", value: "Déjà utilisé pour l’analyse CPU", status: "déjà utilisé", url: "https://github.com/ggml-org/whisper.cpp" },
  { name: "Silero VAD", category: "Limites de parole", description: "Resserre le début et la fin des voix avant la transcription.", value: "Déjà utilisé si le modèle est présent", status: "déjà utilisé", url: "https://github.com/snakers4/silero-vad" },
  { name: "inaSpeechSegmenter", category: "Musique / parole / bruit", description: "Classe les zones en parole, musique, bruit ou silence avant la confirmation Whisper.", value: "Filtre intégré · activation CPU après installation", status: "intégré", url: "https://github.com/ina-foss/inaSpeechSegmenter" },
  { name: "PySceneDetect", category: "Changements de plan", description: "Repère les coupes de scène pour éviter de créer des raccords maladroits.", value: "Choix du contrôle renforcé · ponctuel sur CPU", status: "option", url: "https://www.scenedetect.com/docs/latest/" },
  { name: "MediaInfo", category: "Contrôle média", description: "Vérifie codec, résolution, débit, durée et pistes avant le traitement.", value: "Choix du contrôle renforcé · FFmpeg reste le secours", status: "option", url: "https://mediaarea.net/MediaInfo" },
  { name: "FFsubsync", category: "Vérification des timings", description: "Recale un SRT/VTT sur l’audio pour comparer la parole détectée.", value: "Choix du contrôle renforcé · fichier de référence requis", status: "option", url: "https://github.com/smacke/ffsubsync" },
  { name: "OpenCV", category: "Contrôle visuel", description: "Échantillonne quelques images pour repérer des frames très sombres ou illisibles.", value: "Choix du contrôle renforcé · vérification légère", status: "option", url: "https://opencv.org/" },
  { name: "Subtitle Edit", category: "Relecture", description: "Permet de corriger une transcription et d’inspecter la waveform localement.", value: "Contrôle manuel avant publication", status: "à ajouter", url: "https://github.com/SubtitleEdit/subtitleedit" },
  { name: "LosslessCut", category: "Pré-découpe", description: "Retire les longues parties inutiles sans réencodage quand le format le permet.", value: "Gagne du temps et de l’espace disque", status: "option", url: "https://github.com/mifi/lossless-cut" },
  { name: "RNNoise", category: "Bruit audio", description: "Réduit le bruit de fond avant une nouvelle analyse de voix.", value: "À réserver aux prises très bruyantes", status: "option", url: "https://github.com/xiph/rnnoise" },
];

const SENSITIVITY_OPTIONS: Array<{ value: Sensitivity; label: string; note: string }> = [
  { value: "prudent", label: "Prudent", note: "Préserve davantage l’ambiance" },
  { value: "normal", label: "Normal", note: "Retrait fiable des paroles" },
  { value: "agressif", label: "Agressif", note: "Retire davantage de voix" },
];

const SPEECH_WAVEFORM_LEVELS = Array.from({ length: 128 }, (_, index) => {
  const pulse = Math.abs(Math.sin(index * 1.73) * 0.58 + Math.sin(index * 0.37) * 0.28);
  return Math.max(0.14, Math.min(0.96, 0.2 + pulse));
});

function createSegmentId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") return crypto.randomUUID();
  return `segment-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

function ensureSegmentIds(segments: SpeechSegment[]): SpeechSegment[] {
  const used = new Set<string>();
  return segments.map((segment) => {
    let id = segment.id || createSegmentId();
    while (used.has(id)) id = createSegmentId();
    used.add(id);
    return { ...segment, id };
  });
}

export default function SpeechRemover() {
  const [file, setFile] = useState<File | null>(null);
  const [sourceUrl, setSourceUrl] = useState<string | null>(null);
  const [outputUrl, setOutputUrl] = useState<string | null>(null);
  const [projectId, setProjectId] = useState<string | null>(null);
  const [projectSourceName, setProjectSourceName] = useState<string | null>(null);
  const [projectCreating, setProjectCreating] = useState(false);
  const [projectReady, setProjectReady] = useState(false);
  const [duration, setDuration] = useState<number | null>(null);
  const [sensitivity, setSensitivity] = useState<Sensitivity>("normal");
  const [keepAmbiguous, setKeepAmbiguous] = useState(false);
  const [mergeShortGaps, setMergeShortGaps] = useState(true);
  const [processingProfile, setProcessingProfile] = useState<ProcessingProfile>("rapide");
  const [assistants, setAssistants] = useState<AssistantSelection>(DEFAULT_ASSISTANTS);
  const [referenceSubtitle, setReferenceSubtitle] = useState<File | null>(null);
  const [analysis, setAnalysis] = useState<SpeechAnalysis | null>(null);
  const [editableSegments, setEditableSegments] = useState<SpeechSegment[]>([]);
  const [selectedSegmentId, setSelectedSegmentId] = useState<string | null>(null);
  const [selectionRange, setSelectionRange] = useState<TimelineSelection | null>(null);
  const [manualRangeDraft, setManualRangeDraft] = useState<ManualRange>({ start: 0, end: 1 });
  const [reviewApproved, setReviewApproved] = useState(false);
  const [state, setState] = useState<AnalysisState>("idle");
  const [rendering, setRendering] = useState(false);
  const [timelineExporting, setTimelineExporting] = useState(false);
  const [timelineExported, setTimelineExported] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [serverState, setServerState] = useState<SpeechServerState>("checking");
  const [serverMessage, setServerMessage] = useState("Vérification du moteur local…");
  const [serverCapabilities, setServerCapabilities] = useState<SpeechServerCapabilities>({ analysisVersion: null, ffmpeg: false, vad: false, ina: false, model: null });
  const [toolAvailability, setToolAvailability] = useState<AssistantAvailability>({ mediaInfo: false, sceneDetection: false, subtitleSync: false, visualCheck: false, losslessCut: true });
  const [referenceSubtitleName, setReferenceSubtitleName] = useState<string | null>(null);
  const [previewModalOpen, setPreviewModalOpen] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const projectInteractionRef = useRef(false);
  const [referenceSubtitleMeta, setReferenceSubtitleMeta] = useState<ReferenceSubtitleMeta | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const modalVideoRef = useRef<HTMLVideoElement | null>(null);
  const previewCloseButtonRef = useRef<HTMLButtonElement | null>(null);
  const projectRequestRef = useRef(0);

  const checkSpeechServer = useCallback(async () => {
    setServerState("checking");
    setServerMessage("Vérification du moteur local…");
    for (let attempt = 0; attempt < 3; attempt += 1) {
      const controller = new AbortController();
      const timeout = window.setTimeout(() => controller.abort(), SPEECH_SERVER_TIMEOUT_MS);
      try {
        const response = await fetch(`${SPEECH_SERVER}/health`, { signal: controller.signal, cache: "no-store" });
        const payload = await response.json().catch(() => null) as SpeechServerHealth | null;
        setServerCapabilities({ analysisVersion: payload?.analysisVersion || null, ffmpeg: Boolean(payload?.ffmpeg), vad: Boolean(payload?.vadReady), ina: Boolean(payload?.inaReady), model: payload?.whisperModel || null });
        setToolAvailability({
          mediaInfo: Boolean(payload?.optionalTools?.mediaInfo),
          sceneDetection: Boolean(payload?.optionalTools?.sceneDetection),
          subtitleSync: Boolean(payload?.optionalTools?.subtitleSync),
          visualCheck: Boolean(payload?.optionalTools?.visualCheck),
          losslessCut: true,
        });
        if (!response.ok || !payload?.ready || !payload.ffmpeg) {
          setServerState("offline");
          setServerMessage(payload?.message || "whisper.cpp et FFmpeg doivent être configurés localement.");
          return;
        }
        setServerState("ready");
        setServerMessage(payload.vadReady ? "whisper.cpp + Silero VAD + FFmpeg sont prêts." : "whisper.cpp + FFmpeg sont prêts ; Silero VAD peut encore améliorer les limites.");
        setError(null);
        return;
      } catch {
        if (attempt === 2) {
          setServerCapabilities({ analysisVersion: null, ffmpeg: false, vad: false, ina: false, model: null });
          setToolAvailability({ mediaInfo: false, sceneDetection: false, subtitleSync: false, visualCheck: false, losslessCut: true });
          setServerState("offline");
          setServerMessage(SPEECH_SERVER_UNAVAILABLE);
          return;
        }
        await new Promise((resolve) => window.setTimeout(resolve, 300));
      } finally {
        window.clearTimeout(timeout);
      }
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => void checkSpeechServer(), 0);
    return () => window.clearTimeout(timer);
  }, [checkSpeechServer]);

  useEffect(() => {
    let cancelled = false;
    async function restoreLatestProject() {
      try {
        const response = await fetch(`${SPEECH_SERVER}/api/speech/projects/latest`, { cache: "no-store" });
        const payload = await response.json().catch(() => null) as { project?: SpeechProject | null } | null;
        const project = payload?.project;
        if (cancelled || projectInteractionRef.current || !response.ok || !project) return;
        setProjectId(project.projectId);
        setProjectSourceName(project.sourceName);
        setSourceUrl(projectSourceUrl(project.projectId));
        setAnalysis(project.analysis);
        const restoredSegments = ensureSegmentIds(Array.isArray(project.editableSegments) ? project.editableSegments : []);
        setEditableSegments(restoredSegments);
        const persistedSelection = project.selectionRange as PersistedTimelineSelection | null;
        const persistedSegmentId = persistedSelection?.id && restoredSegments.some((segment) => segment.id === persistedSelection.id)
          ? persistedSelection.id
          : null;
        const restoredSegmentId = persistedSegmentId || (persistedSelection?.index !== null && persistedSelection?.index !== undefined ? restoredSegments[persistedSelection.index]?.id || null : restoredSegments[project.selectedSegmentIndex ?? -1]?.id || null);
        setSelectedSegmentId(restoredSegmentId);
        setSelectionRange(persistedSelection ? { start: persistedSelection.start, end: persistedSelection.end, id: restoredSegmentId } : null);
        setManualRangeDraft(persistedSelection ? { start: persistedSelection.start, end: persistedSelection.end } : { start: 0, end: Math.min(project.analysis?.duration || 1, 1) });
        setReviewApproved(Boolean(project.reviewApproved));
        setSensitivity(project.sensitivity || "normal");
        setKeepAmbiguous(Boolean(project.keepAmbiguous));
        setMergeShortGaps(project.mergeShortGaps !== false);
        setProcessingProfile(project.processingProfile || "rapide");
        setAssistants(project.assistants || DEFAULT_ASSISTANTS);
        setReferenceSubtitle(null);
        setReferenceSubtitleMeta(project.referenceSubtitle || null);
        setReferenceSubtitleName(project.referenceSubtitle?.name || null);
        setOutputUrl(project.outputFile ? projectOutputUrl(project.projectId) : null);
        setCurrentTime(0);
        setState(project.analysis ? "ready" : "idle");
      } catch {
        // The local speech server may start after the page. The health check remains the source of truth.
      } finally {
        if (!cancelled) setProjectReady(true);
      }
    }
    void restoreLatestProject();
    return () => { cancelled = true; };
  }, []);

  useEffect(() => () => {
    if (sourceUrl && isObjectUrl(sourceUrl)) URL.revokeObjectURL(sourceUrl);
  }, [sourceUrl]);

  useEffect(() => () => {
    if (outputUrl && isObjectUrl(outputUrl)) URL.revokeObjectURL(outputUrl);
  }, [outputUrl]);

  useEffect(() => {
    if (!previewModalOpen) return;
    const previousOverflow = document.body.style.overflow;
    const modalVideo = modalVideoRef.current;
    document.body.style.overflow = "hidden";
    videoRef.current?.pause();
    previewCloseButtonRef.current?.focus();
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setPreviewModalOpen(false);
    };
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.body.style.overflow = previousOverflow;
      modalVideo?.pause();
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [previewModalOpen]);

  const timelineDuration = analysis?.duration || duration || 1;
  const segmentsForRemoval = useMemo(() => editableSegments.filter((segment) => segment.review !== "keep"), [editableSegments]);
  const speechDuration = useMemo(
    () => segmentsForRemoval.reduce((total, segment) => total + Math.max(0, segment.end - segment.start), 0),
    [segmentsForRemoval],
  );
  const analysisRequestSignature = useMemo(() => JSON.stringify({
    sensitivity,
    keepAmbiguous,
    mergeShortGaps,
    processingProfile,
    assistants: processingProfile === "renforce" ? assistants : null,
    referenceSubtitle: referenceSubtitle
      ? { name: referenceSubtitle.name, size: referenceSubtitle.size, lastModified: referenceSubtitle.lastModified }
      : referenceSubtitleMeta || (referenceSubtitleName ? { name: referenceSubtitleName, size: 0, lastModified: 0 } : null),
  }), [assistants, keepAmbiguous, mergeShortGaps, processingProfile, referenceSubtitle, referenceSubtitleMeta, referenceSubtitleName, sensitivity]);
  const nonSpeechSegments = useMemo(() => buildNonSpeechSegments(timelineDuration, segmentsForRemoval), [segmentsForRemoval, timelineDuration]);
  const percentage = Math.min(100, Math.round((speechDuration / timelineDuration) * 100));
  const nonSpeechDuration = useMemo(() => nonSpeechSegments.reduce((total, segment) => total + Math.max(0, segment.end - segment.start), 0), [nonSpeechSegments]);

  useEffect(() => {
    if (!projectId || !projectReady) return;
    const requestId = projectRequestRef.current;
    const selectedSegmentIndex = selectedSegmentId ? editableSegments.findIndex((segment) => segment.id === selectedSegmentId) : -1;
    const timer = window.setTimeout(() => {
      if (projectRequestRef.current !== requestId) return;
      void fetch(`${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(projectId)}/state`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          status: "active",
          analysis,
          editableSegments,
          selectedSegmentIndex: selectedSegmentIndex >= 0 ? selectedSegmentIndex : null,
          selectionRange: selectionRange ? { ...selectionRange, index: selectedSegmentIndex >= 0 ? selectedSegmentIndex : null } : null,
          reviewApproved,
          sensitivity,
          keepAmbiguous,
          mergeShortGaps,
          processingProfile,
          assistants,
          outputFile: outputUrl && projectId ? "output/video-sans-paroles.mp4" : null,
          referenceSubtitle: referenceSubtitle
            ? { name: referenceSubtitle.name, size: referenceSubtitle.size, lastModified: referenceSubtitle.lastModified, type: referenceSubtitle.type }
            : referenceSubtitleMeta,
        }),
      }).catch(() => undefined);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [analysis, assistants, editableSegments, keepAmbiguous, mergeShortGaps, outputUrl, processingProfile, projectId, projectReady, referenceSubtitle, referenceSubtitleMeta, referenceSubtitleName, reviewApproved, selectedSegmentId, selectionRange, sensitivity]);

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] ?? null;
    if (nextFile && nextFile.size > MAX_INPUT_BYTES) {
      setError("Cette vidéo dépasse la limite locale de 250 Mo.");
      event.target.value = "";
      return;
    }
    if (!nextFile) return;
    const requestId = projectRequestRef.current + 1;
    projectRequestRef.current = requestId;
    projectInteractionRef.current = true;
    setProjectReady(false);
    setProjectId(null);
    setProjectSourceName(null);
    setFile(nextFile);
    setAnalysis(null);
    setEditableSegments([]);
    setSelectedSegmentId(null);
    setSelectionRange(null);
    setManualRangeDraft({ start: 0, end: 1 });
    setReviewApproved(false);
    setTimelineExported(false);
    setOutputUrl(null);
    setError(null);
    setState("idle");
    setDuration(null);
    setReferenceSubtitle(null);
    setReferenceSubtitleMeta(null);
    setReferenceSubtitleName(null);
    const localSourceUrl = URL.createObjectURL(nextFile);
    setSourceUrl(localSourceUrl);
    void createProject(nextFile, requestId);
  }

  async function createProject(nextFile: File, requestId: number) {
    setProjectCreating(true);
    try {
      const formData = new FormData();
      formData.set("video", nextFile);
      const response = await fetch(`${SPEECH_SERVER}/api/speech/projects`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as { error?: string; project?: SpeechProject } | null;
      if (!response.ok || !payload?.project) throw new Error(payload?.error || "Le projet vidéo n’a pas pu être créé.");
      if (projectRequestRef.current !== requestId) {
        await fetch(`${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(payload.project.projectId)}/reset`, { method: "POST" }).catch(() => undefined);
        return;
      }
      setProjectId(payload.project.projectId);
      setProjectSourceName(payload.project.sourceName);
      setSourceUrl(projectSourceUrl(payload.project.projectId));
      setProjectReady(true);
    } catch (reason) {
      if (projectRequestRef.current !== requestId) return;
      setProjectReady(false);
      setError(formatSpeechError(reason, "Le projet vidéo local n’a pas pu être créé."));
    } finally {
      if (projectRequestRef.current === requestId) setProjectCreating(false);
    }
  }

  function seekToSegment(start: number, end?: number) {
    const targetVideo = previewModalOpen ? modalVideoRef.current : videoRef.current;
    if (!targetVideo || outputUrl) return;
    const selectionEnd = end ?? selectionRange?.end;
    const targetTime = Math.max(0, Math.min(start, selectionEnd ?? timelineDuration));
    setCurrentTime(targetTime);
    targetVideo.currentTime = targetTime;
    void targetVideo.play().catch(() => undefined);
  }

  function handleVideoTimeUpdate(event: ChangeEvent<HTMLVideoElement>) {
    setCurrentTime(event.currentTarget.currentTime);
    enforceSelectionBounds(event);
  }

  function enforceSelectionBounds(event: ChangeEvent<HTMLVideoElement>) {
    if (outputUrl || !selectionRange) return;
    const targetVideo = event.currentTarget;
    if (targetVideo.currentTime < selectionRange.start) {
      targetVideo.currentTime = selectionRange.start;
      return;
    }
    if (targetVideo.currentTime >= selectionRange.end) {
      targetVideo.pause();
      targetVideo.currentTime = selectionRange.end;
    }
  }

  useEffect(() => {
    if (!selectionRange) return;
    for (const targetVideo of [videoRef.current, modalVideoRef.current]) {
      if (!targetVideo) continue;
      if (targetVideo.currentTime < selectionRange.start || targetVideo.currentTime > selectionRange.end) targetVideo.currentTime = selectionRange.start;
    }
  }, [selectionRange]);

  function selectSegment(index: number) {
    const segment = editableSegments[index];
    if (!segment || !segment.id) return;
    setSelectedSegmentId(segment.id);
    setSelectionRange({ start: segment.start, end: segment.end, id: segment.id });
    setManualRangeDraft({ start: segment.start, end: segment.end });
    seekToSegment(segment.start, segment.end);
  }

  function selectManualRange(nextStart = manualRangeDraft.start, nextEnd = manualRangeDraft.end) {
    const start = Math.max(0, Math.min(nextStart, timelineDuration - 0.05));
    const end = Math.max(start + 0.05, Math.min(nextEnd, timelineDuration));
    setSelectedSegmentId(null);
    setSelectionRange({ start, end, id: null });
    setManualRangeDraft({ start, end });
    seekToSegment(start, end);
  }

  function clearSelection() {
    setSelectedSegmentId(null);
    setSelectionRange(null);
    videoRef.current?.pause();
    modalVideoRef.current?.pause();
  }

  function updateAssistant(key: AssistantKey, value: boolean) {
    setAssistants((current) => ({ ...current, [key]: value }));
    setOutputUrl(null);
    setState("idle");
  }

  function invalidateAnalysis() {
    setReviewApproved(false);
    setTimelineExported(false);
    setOutputUrl(null);
    setState("idle");
  }

  function selectSensitivity(value: Sensitivity) {
    setSensitivity(value);
    invalidateAnalysis();
  }

  function toggleKeepAmbiguous(value: boolean) {
    setKeepAmbiguous(value);
    invalidateAnalysis();
  }

  function toggleMergeShortGaps(value: boolean) {
    setMergeShortGaps(value);
    invalidateAnalysis();
  }

  function selectProcessingProfile(value: ProcessingProfile) {
    setProcessingProfile(value);
    invalidateAnalysis();
  }

  function selectReferenceSubtitle(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] ?? null;
    if (nextFile && nextFile.size > 10 * 1024 * 1024) {
      setError("Le fichier SRT/VTT dépasse la limite locale de 10 Mo.");
      event.target.value = "";
      return;
    }
    setReferenceSubtitle(nextFile);
    setReferenceSubtitleMeta(nextFile ? { name: nextFile.name, size: nextFile.size, lastModified: nextFile.lastModified, type: nextFile.type } : null);
    setReferenceSubtitleName(nextFile?.name || null);
    setOutputUrl(null);
    setError(null);
    if (nextFile && projectId) void saveReferenceSubtitleToProject(nextFile, projectId);
  }

  async function saveReferenceSubtitleToProject(nextFile: File, targetProjectId: string) {
    try {
      const formData = new FormData();
      formData.set("referenceSubtitle", nextFile);
      const response = await fetch(`${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(targetProjectId)}/reference`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as { error?: string } | null;
      if (!response.ok) throw new Error(payload?.error || "Le fichier de référence n’a pas pu être sauvegardé.");
    } catch (reason) {
      setError(formatSpeechError(reason, "Le fichier de référence n’a pas pu être sauvegardé."));
    }
  }

  function readDuration(event: ChangeEvent<HTMLVideoElement>) {
    const nextDuration = Number.isFinite(event.currentTarget.duration) ? event.currentTarget.duration : null;
    setDuration(nextDuration && nextDuration > 0 ? nextDuration : null);
  }

  function openFilePicker() {
    fileInputRef.current?.click();
  }

  async function analyze(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!file && !projectId) {
      setError("Choisissez d’abord une vidéo locale.");
      return;
    }
    if (projectCreating) {
      setError("La vidéo est encore en cours d’enregistrement dans son projet local.");
      return;
    }
    if (!projectId) {
      setError("Le projet vidéo local n’est pas prêt. Réessayez l’import de la vidéo.");
      return;
    }
    if (serverState !== "ready") {
      setError(serverState === "checking" ? "Vérification du moteur local en cours…" : SPEECH_SERVER_UNAVAILABLE);
      return;
    }
    setState("analyzing");
    setOutputUrl(null);
    setError(null);
    try {
      const formData = new FormData();
      formData.set("projectId", projectId);
      formData.set("sensitivity", sensitivity);
      formData.set("keepAmbiguous", String(keepAmbiguous));
      formData.set("mergeShortGaps", String(mergeShortGaps));
      formData.set("requestSignature", analysisRequestSignature);
      const selectedAssistants = processingProfile === "renforce" ? assistants : { mediaInfo: false, sceneDetection: false, subtitleSync: false, visualCheck: false, losslessCut: false };
      formData.set("assistants", JSON.stringify(selectedAssistants));
      if (referenceSubtitle) formData.set("referenceSubtitle", referenceSubtitle);
      const response = await fetch(`${SPEECH_SERVER}/api/speech/analyze`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as { error?: string; analysis?: SpeechAnalysis } | null;
      if (!response.ok || !payload?.analysis) throw new Error(payload?.error || "L’analyse locale a échoué.");
      setAnalysis({ ...payload.analysis, requestSignature: analysisRequestSignature });
      setEditableSegments(ensureSegmentIds(payload.analysis.segments.map((segment) => ({ ...segment, review: "remove" }))));
      setSelectedSegmentId(null);
      setSelectionRange(null);
      setReviewApproved(false);
      setTimelineExported(false);
      setState("ready");
    } catch (reason) {
      setState("idle");
      if (isNetworkError(reason)) {
        setServerState("offline");
        setServerMessage(SPEECH_SERVER_UNAVAILABLE);
      }
      setError(formatSpeechError(reason, "L’analyse locale a échoué."));
    }
  }

  async function exportVideo() {
    if ((!file && !projectId) || !analysis) return;
    if (serverState !== "ready") {
      setError(SPEECH_SERVER_UNAVAILABLE);
      return;
    }
    if (!analysis.analysisVersion || analysis.analysisVersion !== serverCapabilities.analysisVersion) {
      setError("L’analyse affichée est ancienne. Relancez « Analyser les paroles » avant de créer la vidéo finale.");
      return;
    }
    if (analysis.requestSignature !== analysisRequestSignature) {
      setError("Les réglages ont changé depuis l’analyse. Relancez « Analyser les paroles » avant de créer la vidéo finale.");
      return;
    }
    setRendering(true);
    setError(null);
    setOutputUrl(null);
    try {
      const formData = new FormData();
      formData.set("projectId", projectId || "");
      formData.set("mode", "remove-speech");
      formData.set("analysisVersion", analysis.analysisVersion);
      formData.set("segments", JSON.stringify(segmentsForRemoval));
      formData.set("protectedSegments", JSON.stringify(editableSegments.filter((segment) => segment.review === "keep")));
      formData.set("manualReview", String(reviewApproved));
      formData.set("sensitivity", sensitivity);
      formData.set("keepAmbiguous", String(keepAmbiguous));
      formData.set("mergeShortGaps", String(mergeShortGaps));
      const response = await fetch(`${SPEECH_SERVER}/api/speech/remove`, { method: "POST", body: formData });
      if (!response.ok) {
        const payload = await response.json().catch(() => null) as { error?: string } | null;
        throw new Error(payload?.error || "La vidéo finale n’a pas pu être créée.");
      }
      setOutputUrl(projectId ? `${projectOutputUrl(projectId)}?v=${Date.now()}` : URL.createObjectURL(await response.blob()));
    } catch (reason) {
      if (isNetworkError(reason)) {
        setServerState("offline");
        setServerMessage(SPEECH_SERVER_UNAVAILABLE);
      }
      setError(formatSpeechError(reason, "L’export local a échoué."));
    } finally {
      setRendering(false);
    }
  }

  async function reset() {
    projectRequestRef.current += 1;
    projectInteractionRef.current = true;
    const activeProjectId = projectId;
    if (activeProjectId) {
      await fetch(`${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(activeProjectId)}/reset`, { method: "POST" }).catch(() => undefined);
    }
    setProjectReady(false);
    setProjectCreating(false);
    setProjectId(null);
    setProjectSourceName(null);
    setFile(null);
    setAnalysis(null);
    setEditableSegments([]);
    setSelectedSegmentId(null);
    setSelectionRange(null);
    setManualRangeDraft({ start: 0, end: 1 });
    setReviewApproved(false);
    setTimelineExported(false);
    setOutputUrl(null);
    setError(null);
    setState("idle");
    setDuration(null);
    setSourceUrl(null);
    setReferenceSubtitle(null);
    setReferenceSubtitleMeta(null);
    setReferenceSubtitleName(null);
    setSensitivity("normal");
    setKeepAmbiguous(false);
    setMergeShortGaps(true);
    setProcessingProfile("rapide");
    setAssistants(DEFAULT_ASSISTANTS);
    setPreviewModalOpen(false);
    if (fileInputRef.current) fileInputRef.current.value = "";
  }

  async function exportKdenliveTimeline() {
    if (!projectId || !analysis) return;
    if (!reviewApproved) {
      setError("Validez la timeline avant de l’exporter vers Kdenlive.");
      return;
    }
    if (!analysis.analysisVersion || analysis.analysisVersion !== serverCapabilities.analysisVersion) {
      setError("L’analyse affichée est ancienne. Relancez « Analyser les paroles » avant l’export Kdenlive.");
      return;
    }
    if (analysis.requestSignature !== analysisRequestSignature) {
      setError("Les réglages ont changé depuis l’analyse. Relancez « Analyser les paroles » avant l’export Kdenlive.");
      return;
    }
    setTimelineExporting(true);
    setTimelineExported(false);
    setError(null);
    try {
      const formData = new FormData();
      formData.set("projectId", projectId);
      formData.set("analysisVersion", analysis.analysisVersion);
      formData.set("segments", JSON.stringify(segmentsForRemoval));
      formData.set("editableSegments", JSON.stringify(editableSegments));
      formData.set("manualReview", "true");
      const response = await fetch(`${SPEECH_SERVER}/api/speech/timeline`, { method: "POST", body: formData });
      if (!response.ok) {
        const payload = await response.json().catch(() => null) as { error?: string } | null;
        throw new Error(payload?.error || "La timeline Kdenlive n’a pas pu être créée.");
      }
      const blob = await response.blob();
      const downloadUrl = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = downloadUrl;
      link.download = `timeline-kdenlive-${projectId}.otio`;
      document.body.appendChild(link);
      link.click();
      link.remove();
      window.setTimeout(() => URL.revokeObjectURL(downloadUrl), 1000);
      setTimelineExported(true);
    } catch (reason) {
      if (isNetworkError(reason)) {
        setServerState("offline");
        setServerMessage(SPEECH_SERVER_UNAVAILABLE);
      }
      setError(formatSpeechError(reason, "L’export Kdenlive a échoué."));
    } finally {
      setTimelineExporting(false);
    }
  }

  function continueEditing() {
    setOutputUrl(null);
    setReviewApproved(false);
    setTimelineExported(false);
    setError(null);
  }

  function keepSelectedSegment() {
    const index = selectedSegmentId ? editableSegments.findIndex((segment) => segment.id === selectedSegmentId) : -1;
    if (index >= 0) setSegmentReview(index, "keep");
  }

  function updateSegmentBounds(index: number, side: "start" | "end", value: string) {
    const numericValue = Number(value);
    if (!Number.isFinite(numericValue)) return;
    const currentSegment = editableSegments[index];
    if (!currentSegment) return;
    const nextStart = side === "start"
      ? Math.min(Math.max(0, Math.min(numericValue, timelineDuration - 0.05)), currentSegment.end - 0.05)
      : currentSegment.start;
    const nextEnd = side === "end"
      ? Math.max(0.05, Math.min(numericValue, timelineDuration, currentSegment.start + Math.max(0.05, numericValue - currentSegment.start)))
      : currentSegment.end;
    setEditableSegments((current) => current.map((segment, segmentIndex) => {
      if (segmentIndex !== index) return segment;
      if (side === "start") {
        return { ...segment, start: nextStart };
      }
      return { ...segment, end: Math.max(nextEnd, segment.start + 0.05) };
    }));
    if (selectedSegmentId === currentSegment.id) {
      const nextSelection = { start: side === "start" ? nextStart : currentSegment.start, end: side === "end" ? Math.max(nextEnd, currentSegment.start + 0.05) : currentSegment.end, id: currentSegment.id || null };
      setSelectionRange(nextSelection);
      setManualRangeDraft({ start: nextSelection.start, end: nextSelection.end });
    }
    setReviewApproved(false);
    setTimelineExported(false);
  }

  function updateSelectionBounds(side: "start" | "end", value: string) {
    const numericValue = Number(value);
    if (!Number.isFinite(numericValue) || !selectionRange) return;
    const start = side === "start" ? Math.max(0, Math.min(numericValue, selectionRange.end - 0.05)) : selectionRange.start;
    const end = side === "end" ? Math.min(timelineDuration, Math.max(numericValue, selectionRange.start + 0.05)) : selectionRange.end;
    const nextSelection = { ...selectionRange, start, end };
    setSelectionRange(nextSelection);
    if (selectionRange.id) {
      setEditableSegments((current) => current.map((segment) => segment.id === selectionRange.id ? { ...segment, start, end } : segment));
    }
    setManualRangeDraft({ start, end });
    setReviewApproved(false);
    setTimelineExported(false);
  }

  function updateManualRangeDraft(side: "start" | "end", value: string) {
    const numericValue = Number(value);
    if (!Number.isFinite(numericValue)) return;
    setManualRangeDraft((current) => side === "start"
      ? { start: Math.max(0, Math.min(numericValue, current.end - 0.05)), end: current.end }
      : { start: current.start, end: Math.min(timelineDuration, Math.max(numericValue, current.start + 0.05)) });
  }

  function deleteSelectedRange() {
    if (!selectionRange) return;
    if (selectionRange.id) {
      setEditableSegments((current) => current.map((segment) => segment.id === selectionRange.id ? { ...segment, review: "remove" } : segment));
    } else {
      const manualSegment: SpeechSegment = { id: createSegmentId(), start: selectionRange.start, end: selectionRange.end, text: "Découpe manuelle", confidence: 1, review: "remove" };
      setEditableSegments((current) => {
        if (current.some((segment) => Math.abs(segment.start - manualSegment.start) < 0.01 && Math.abs(segment.end - manualSegment.end) < 0.01)) return current;
        return [...current, manualSegment].sort((a, b) => a.start - b.start || a.end - b.end);
      });
    }
    setReviewApproved(false);
    setTimelineExported(false);
    clearSelection();
  }

  function setSegmentReview(index: number, review: "remove" | "keep") {
    const segment = editableSegments[index];
    if (!segment?.id) return;
    setEditableSegments((current) => current.map((item, segmentIndex) => segmentIndex === index ? { ...item, review } : item));
    setSelectedSegmentId(segment.id);
    setSelectionRange({ start: segment.start, end: segment.end, id: segment.id });
    setManualRangeDraft({ start: segment.start, end: segment.end });
    setReviewApproved(false);
    setTimelineExported(false);
  }

  const hasVideo = Boolean(file || projectId);
  const sourceLabel = projectSourceName || file?.name || "Choisir une vidéo locale";

  return <section className="workspace-frame speech-remover-space">
    <div className="workspace-heading speech-remover-heading">
      <div>
        <p className="eyebrow">NETTOYEUR DE PAROLES · LOCAL</p>
        <h1>Retirer uniquement les moments parlés.</h1>
        <p>La musique, l’ambiance et les bruits restent dans la vidéo. Après analyse, l’export Kdenlive prépare trois groupes alignés : la version complète segmentée, les passages parlés proposés à la suppression et les passages sans parole à conserver.</p>
      </div>
      <div className="speech-engine-status" role="status" aria-live="polite">
        <span className={`speech-engine-dot ${serverState}`} aria-hidden="true" />
        <span><strong>{serverState === "ready" ? "Moteur local prêt" : serverState === "checking" ? "Connexion au moteur…" : "Moteur local indisponible"}</strong><small>{serverMessage}</small></span>
        {serverState !== "ready" ? <button type="button" onClick={() => void checkSpeechServer()} disabled={serverState === "checking"}>Réessayer</button> : null}
      </div>
    </div>

    <div className="speech-remover-layout">
      <form className="speech-remover-controls" onSubmit={analyze}>
        <div className="speech-remover-step"><span>01</span><div><strong>Importer une vidéo</strong><p>MP4, MOV ou autre format lisible par FFmpeg · 250 Mo maximum.</p></div></div>
        <label className="speech-file-picker" htmlFor="speech-remover-file">
          <span>{hasVideo ? "Changer de vidéo" : "Choisir une vidéo locale"}</span>
          <small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo · projet local prêt` : projectSourceName ? `${sourceLabel} · projet local restauré` : "La vidéo ne quitte pas ton ordinateur · 250 Mo maximum"}</small>
        </label>
        <input ref={fileInputRef} id="speech-remover-file" className="sr-only" type="file" accept="video/*" onChange={selectFile} />
        {hasVideo ? <button className="text-button speech-reset-button" type="button" onClick={() => void reset()}>Réinitialiser le projet</button> : null}

        <div className="speech-remover-step"><span>02</span><div><strong>Résultat final</strong><p>Uniquement les parties sans parole humaine seront conservées ; les passages où quelqu’un parle seront retirés.</p></div></div>
        <div className="speech-goal" aria-label="Résultat sélectionné"><strong>Garder uniquement les passages sans parole humaine</strong><small>Couper l’image et le son pendant les paroles · rassembler les plans non parlés</small></div>

        <div className="speech-remover-step"><span>03</span><div><strong>Régler la prudence</strong><p>La prudence agit sur la décision de couper les segments ambigus.</p></div></div>
        <div className="speech-sensitivity-grid" aria-label="Sensibilité de la détection">
          {SENSITIVITY_OPTIONS.map((option) => <button key={option.value} type="button" className={sensitivity === option.value ? "selected" : ""} onClick={() => selectSensitivity(option.value)} aria-pressed={sensitivity === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
        </div>

        <div className="speech-remover-step"><span>04</span><div><strong>Protéger le résultat</strong><p>inaSpeechSegmenter classe musique, bruit et silence avant que VAD + Whisper ne confirment une parole à couper.</p></div></div>
        <div className="speech-options">
          <div className="speech-option"><input id="speech-option-music" type="checkbox" checked readOnly disabled /><label htmlFor="speech-option-music"><strong>Musique ou ambiance protégée</strong><small>VAD + transcription + confiance sont exigés avant toute suppression.</small></label></div>
          <div className="speech-option"><input id="speech-option-ambiguous" type="checkbox" checked={keepAmbiguous} onChange={(event) => toggleKeepAmbiguous(event.target.checked)} /><label htmlFor="speech-option-ambiguous"><strong>Conserver les passages incertains</strong><small>À activer seulement si l’analyse coupe trop de musique ou d’ambiance.</small></label></div>
          <div className="speech-option"><input id="speech-option-gaps" type="checkbox" checked={mergeShortGaps} onChange={(event) => toggleMergeShortGaps(event.target.checked)} /><label htmlFor="speech-option-gaps"><strong>Fusionner les micro-coupures</strong><small>Évite de laisser des bouts de syllabes entre deux paroles.</small></label></div>
        </div>

        <div className="speech-remover-step"><span>05</span><div><strong>Choisir la vitesse de contrôle</strong><p>Rapide conserve l’automatisation actuelle. Le contrôle renforcé lance uniquement les assistants cochés.</p></div></div>
        <div className="speech-profile-grid" aria-label="Vitesse de contrôle">
          <button type="button" className={processingProfile === "rapide" ? "selected" : ""} onClick={() => selectProcessingProfile("rapide")} aria-pressed={processingProfile === "rapide"}><strong>Rapide</strong><small>INA + whisper.cpp + Silero VAD + FFmpeg · recommandé</small></button>
          <button type="button" className={processingProfile === "renforce" ? "selected" : ""} onClick={() => selectProcessingProfile("renforce")} aria-pressed={processingProfile === "renforce"}><strong>Contrôle renforcé</strong><small>Assistants facultatifs · plus de vérifications, donc plus lent</small></button>
        </div>
        {processingProfile === "renforce" ? <fieldset className="speech-assistant-options">
          <legend>Assistants facultatifs</legend>
          <div className="speech-assistant-option">
            <input id="speech-assistant-mediainfo" type="checkbox" checked={assistants.mediaInfo} onChange={(event) => updateAssistant("mediaInfo", event.target.checked)} />
            <label htmlFor="speech-assistant-mediainfo"><strong>MediaInfo</strong><small>Contrôle codec, durée, résolution et pistes · {toolAvailability.mediaInfo ? "disponible" : "non détecté par le serveur local"}</small></label>
          </div>
          <div className="speech-assistant-option">
            <input id="speech-assistant-scenes" type="checkbox" checked={assistants.sceneDetection} onChange={(event) => updateAssistant("sceneDetection", event.target.checked)} />
            <label htmlFor="speech-assistant-scenes"><strong>PySceneDetect</strong><small>Aligne les coupures de parole sur les changements de plan · {toolAvailability.sceneDetection ? "disponible" : "non détecté par le serveur local"}</small></label>
          </div>
          <div className="speech-assistant-option">
            <input id="speech-assistant-visual" type="checkbox" checked={assistants.visualCheck} onChange={(event) => updateAssistant("visualCheck", event.target.checked)} />
            <label htmlFor="speech-assistant-visual"><strong>OpenCV</strong><small>Vérifie rapidement la lisibilité des images échantillonnées · {toolAvailability.visualCheck ? "disponible" : "non détecté par le serveur local"}</small></label>
          </div>
            <div className="speech-assistant-subtitle">
            <div className="speech-assistant-option">
              <input id="speech-assistant-subtitle" type="checkbox" checked={assistants.subtitleSync} onChange={(event) => updateAssistant("subtitleSync", event.target.checked)} />
              <label htmlFor="speech-assistant-subtitle"><strong>FFsubsync</strong><small>Compare les paroles détectées avec un fichier SRT/VTT de référence · {toolAvailability.subtitleSync ? "disponible" : "non détecté par le serveur local"}</small></label>
            </div>
              <div className="speech-subtitle-picker"><label htmlFor="speech-reference-subtitle">{referenceSubtitle?.name || referenceSubtitleName ? `Référence : ${referenceSubtitle?.name || referenceSubtitleName}` : "Ajouter un SRT/VTT de référence (facultatif)"}</label><input id="speech-reference-subtitle" type="file" accept=".srt,.vtt,text/vtt,application/x-subrip" onChange={selectReferenceSubtitle} /></div>
          </div>
          <div className="speech-assistant-option">
            <input id="speech-assistant-losslesscut" type="checkbox" checked={assistants.losslessCut} onChange={(event) => updateAssistant("losslessCut", event.target.checked)} />
            <label htmlFor="speech-assistant-losslesscut"><strong>LosslessCut</strong><small>Déclare une pré-découpe manuelle faite avant l’analyse · aucun réencodage automatique ajouté</small></label>
          </div>
          <p className="speech-assistant-note">Les outils indisponibles sont signalés dans le rapport sans bloquer l’analyse principale.</p>
        </fieldset> : null}

        <div className="speech-quality-card" aria-live="polite">
          <div><span>RÉGLAGE ACTUEL</span><strong>{sensitivity === "prudent" ? "Prudent · priorité à la conservation" : sensitivity === "normal" ? "Normal · équilibre recommandé" : "Agressif · priorité au retrait"}</strong></div>
          <ul>
            <li className={serverState === "ready" ? "is-ready" : ""}><i aria-hidden="true" />{serverState === "ready" ? `Moteur prêt · ${serverCapabilities.ina ? "INA musique/parole actif" : "INA à configurer"} · ${serverCapabilities.vad ? "VAD Silero actif" : "VAD Silero à configurer"}` : "Moteur local à vérifier"}</li>
            <li className={hasVideo ? "is-ready" : ""}><i aria-hidden="true" />{hasVideo ? "Vidéo locale contrôlée · aucun upload externe" : "Ajoutez une vidéo pour lancer le contrôle"}</li>
            <li className={!keepAmbiguous && mergeShortGaps ? "is-ready" : ""}><i aria-hidden="true" />{!keepAmbiguous && mergeShortGaps ? "Priorité au retrait des paroles restantes" : "Protection personnalisée : vérifiez la timeline"}</li>
            <li className={processingProfile === "rapide" ? "is-ready" : ""}><i aria-hidden="true" />{processingProfile === "rapide" ? "Mode rapide · assistants désactivés" : "Mode renforcé · assistants cochés à vérifier"}</li>
          </ul>
        </div>

        <button
          className={`primary-button speech-analyze-button ${state === "analyzing" ? "is-loading" : ""}`}
          type={hasVideo ? "submit" : "button"}
          onClick={!hasVideo ? openFilePicker : undefined}
          disabled={state === "analyzing" || projectCreating || serverState === "checking"}
          title={hasVideo ? "Lancer l’analyse locale" : "Sélectionner une vidéo locale"}
        >
          {projectCreating ? "Création du projet local…" : state === "analyzing" ? "Analyse locale en cours…" : hasVideo ? "Analyser les paroles" : "Choisir une vidéo"}
        </button>
        {analysis ? <>
          <div className="speech-remover-step speech-review-step"><span>06</span><div><strong>Prévisualiser et valider la timeline</strong><p>Écoutez les zones détectées, ajustez leurs bornes et choisissez « conserver » si une musique ou une ambiance a été signalée par erreur.</p></div></div>
          <div className="speech-review-card">
            <strong>{reviewApproved ? "Timeline validée manuellement" : "Validation nécessaire avant l’export"}</strong>
            <small>{reviewApproved ? "Les segments rouges seront supprimés. Vous pouvez encore modifier la timeline pour recommencer la vérification." : `${editableSegments.length} segment${editableSegments.length > 1 ? "s" : ""} à vérifier dans la prévisualisation.`}</small>
          </div>
          <button className="secondary-button speech-review-button" type="button" onClick={() => setReviewApproved(true)} disabled={reviewApproved || rendering}>{reviewApproved ? "Timeline validée" : "Valider la timeline"}</button>
          <button className="secondary-button speech-export-button" type="button" onClick={() => void exportVideo()} disabled={!reviewApproved || rendering || timelineExporting || serverState !== "ready"}>{rendering ? "Assemblage FFmpeg en cours…" : "Créer la vidéo finale"}</button>
           <button className="secondary-button speech-kdenlive-button" type="button" onClick={() => void exportKdenliveTimeline()} disabled={!reviewApproved || rendering || timelineExporting || serverState !== "ready"}>{timelineExporting ? "Export des 3 versions en cours…" : "Exporter les 3 versions pour Kdenlive (.otio)"}</button>
           {timelineExported ? <p className="speech-export-note" role="status">Timeline OTIO téléchargée avec 3 groupes alignés : complète segmentée, passages parlés à supprimer et passages sans parole à conserver. Ouvrez-la dans Kdenlive ; le média source reste dans le projet local.</p> : null}
        </> : null}
        {error ? <div className="workspace-error" role="alert">{error}</div> : null}
        <p className="speech-remover-footnote">L’export MP4 coupe l’image et le son des seuls intervalles rouges validés, puis conserve et concatène l’image avec l’audio original des intervalles verts. L’export Kdenlive ajoute les trois groupes sur la timeline pour continuer le montage. Tout reste local et aucun compte payant n’est nécessaire.</p>
      </form>

      <div className="speech-remover-preview-column">
        <div className="speech-preview-heading">
          <div className="speech-preview-heading-copy">
            <div className="speech-preview-eyebrow-row"><p className="eyebrow">APERÇU ET TIMELINE</p><button className="speech-preview-open-button" type="button" onClick={() => setPreviewModalOpen(true)} aria-haspopup="dialog"><span aria-hidden="true">⛶</span> Ouvrir l’éditeur</button></div>
            <strong>{outputUrl ? "Vidéo finale sans moments parlés" : analysis ? "Moments parlés à supprimer" : "Vidéo source"}</strong>
          </div>
          <span>{formatDuration(timelineDuration)}</span>
        </div>
        <div className="speech-stage">
          {outputUrl ? <video className="speech-video" src={outputUrl} controls playsInline><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : sourceUrl ? <video ref={videoRef} className="speech-video" src={sourceUrl} controls playsInline onLoadedMetadata={readDuration} onTimeUpdate={handleVideoTimeUpdate}><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div className="speech-empty"><span>VOICE / CUT</span><p>La vidéo source et sa timeline apparaîtront ici.</p></div>}
        </div>
        {analysis ? <SpeechTimeline analysis={analysis} duration={timelineDuration} segments={editableSegments} removalSegments={segmentsForRemoval} nonSpeechSegments={nonSpeechSegments} nonSpeechDuration={nonSpeechDuration} speechDuration={speechDuration} percentage={percentage} selectedId={selectedSegmentId} currentTime={currentTime} selectionRange={selectionRange} manualRangeDraft={manualRangeDraft} canSeek={!outputUrl} onSelect={selectSegment} onSeek={seekToSegment} onSetDecision={setSegmentReview} onSetBounds={updateSegmentBounds} onSetSelectionBounds={updateSelectionBounds} onSetManualRange={updateManualRangeDraft} onSelectManualRange={selectManualRange} onClearSelection={clearSelection} onDeleteSelection={deleteSelectedRange} reviewApproved={reviewApproved} /> : <div className="speech-preview-hint"><strong>Ce que l’analyse vérifie</strong><span>voix confirmée · musique distinguée · bruit conservé si ambigu · plusieurs locuteurs regroupés</span></div>}
         {outputUrl ? <><button className="secondary-button speech-edit-output" type="button" onClick={continueEditing}>Modifier la timeline</button><a className="secondary-button speech-download" href={outputUrl} download="video-sans-moments-parles.mp4">Télécharger le MP4 sans moments parlés</a></> : null}
      </div>
    </div>

    {previewModalOpen ? <div className="speech-preview-modal" role="dialog" aria-modal="true" aria-labelledby="speech-preview-modal-title">
      <div className="speech-preview-modal-backdrop" aria-hidden="true" onClick={() => setPreviewModalOpen(false)} />
      <div className="speech-preview-modal-panel">
        <header className="speech-preview-modal-header">
          <div>
            <p className="eyebrow">APERÇU ET TIMELINE</p>
            <h2 id="speech-preview-modal-title">{outputUrl ? "Vidéo finale sans moments parlés" : analysis ? "Moments parlés à supprimer" : "Vidéo source"}</h2>
          </div>
          <div className="speech-preview-modal-actions">
            <span>{formatDuration(timelineDuration)}</span>
            <button ref={previewCloseButtonRef} className="speech-preview-modal-close" type="button" onClick={() => setPreviewModalOpen(false)}><span aria-hidden="true">×</span> Fermer</button>
          </div>
        </header>
        <div className="speech-preview-modal-content">
          <div className="speech-preview-modal-video">
            <div className="speech-stage speech-modal-stage">
              {outputUrl ? <video className="speech-video" src={outputUrl} controls playsInline><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : sourceUrl ? <video ref={modalVideoRef} className="speech-video" src={sourceUrl} controls playsInline onLoadedMetadata={readDuration} onTimeUpdate={handleVideoTimeUpdate}><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div className="speech-empty"><span>VOICE / CUT</span><p>La vidéo source et sa timeline apparaîtront ici.</p></div>}
            </div>
            {!analysis ? <div className="speech-preview-hint"><strong>Ce que l’analyse vérifie</strong><span>voix confirmée · musique distinguée · bruit conservé si ambigu · plusieurs locuteurs regroupés</span></div> : null}
             {outputUrl ? <><button className="secondary-button speech-edit-output" type="button" onClick={continueEditing}>Modifier la timeline</button><a className="secondary-button speech-download" href={outputUrl} download="video-sans-moments-parles.mp4">Télécharger le MP4 sans moments parlés</a></> : null}
          </div>
          {analysis ? <div className="speech-preview-modal-timeline">
            <div className="speech-modal-segment-heading"><h3>Liste des segments</h3><span>{editableSegments.length} détectés</span></div>
            <SpeechTimeline analysis={analysis} duration={timelineDuration} segments={editableSegments} removalSegments={segmentsForRemoval} nonSpeechSegments={nonSpeechSegments} nonSpeechDuration={nonSpeechDuration} speechDuration={speechDuration} percentage={percentage} selectedId={selectedSegmentId} currentTime={currentTime} selectionRange={selectionRange} manualRangeDraft={manualRangeDraft} canSeek={!outputUrl} onSelect={selectSegment} onSeek={seekToSegment} onSetDecision={setSegmentReview} onSetBounds={updateSegmentBounds} onSetSelectionBounds={updateSelectionBounds} onSetManualRange={updateManualRangeDraft} onSelectManualRange={selectManualRange} onClearSelection={clearSelection} onDeleteSelection={deleteSelectedRange} reviewApproved={reviewApproved} />
          </div> : <div className="speech-preview-modal-empty"><strong>La timeline apparaîtra après l’analyse.</strong><span>Fermez ce panneau pour choisir une vidéo et lancer l’analyse locale.</span></div>}
        </div>
        {analysis ? <footer className="speech-preview-modal-footer">
          <div className="speech-modal-footer-summary">
            <span>Segments détectés : <strong>{editableSegments.length}</strong></span>
            <i aria-hidden="true" />
            <span>Durée finale estimée : <strong>{formatDuration(nonSpeechDuration)}</strong></span>
            <i aria-hidden="true" />
            <span>Confiance de sélection : <strong>{percentage}%</strong></span>
          </div>
          <div className="speech-preview-modal-footer-actions">
            <button className="secondary-button speech-modal-preview-selection" type="button" onClick={() => selectionRange && seekToSegment(selectionRange.start, selectionRange.end)} disabled={!selectionRange || rendering}>Aperçu de la sélection</button>
            {selectionRange ? <button className="speech-modal-delete-selection" type="button" onClick={deleteSelectedRange} disabled={rendering}>Supprimer la sélection</button> : null}
            {selectionRange && selectedSegmentId ? <button className="speech-modal-keep-selection" type="button" onClick={keepSelectedSegment} disabled={rendering}>Conserver ce passage</button> : null}
            <button className="secondary-button speech-modal-validate" type="button" onClick={() => setReviewApproved(true)} disabled={reviewApproved || rendering}>{reviewApproved ? "Timeline validée" : "Valider la timeline"}</button>
            <button className="primary-button speech-modal-export" type="button" onClick={() => void exportVideo()} disabled={!reviewApproved || rendering || timelineExporting || serverState !== "ready"}>{rendering ? "Assemblage en cours…" : "Créer la vidéo finale"}</button>
            <button className="speech-modal-kdenlive" type="button" onClick={() => void exportKdenliveTimeline()} disabled={!reviewApproved || rendering || timelineExporting || serverState !== "ready"}>{timelineExporting ? "Export des 3 versions…" : "3 versions Kdenlive (.otio)"}</button>
          </div>
        </footer> : null}
      </div>
    </div> : null}

    <div className="speech-safety-grid" aria-label="Protections de l’analyse">
      <article><span>01</span><strong>Musique</strong><p>La musique seule est conservée : elle ne déclenche pas une coupure sans parole confirmée.</p></article>
      <article><span>02</span><strong>Audio conservé</strong><p>La musique, l’ambiance et les bruits restent audibles dans chaque intervalle gardé ; seule la parole détectée est retirée avec son image.</p></article>
      <article><span>03</span><strong>Plusieurs voix</strong><p>Les locuteurs sont regroupés comme « parole » si l’objectif est de tous les retirer.</p></article>
    </div>

    <SpeechToolbox />
  </section>;
}

function SpeechTimeline({ analysis, duration, segments, removalSegments, nonSpeechSegments, nonSpeechDuration, speechDuration, percentage, selectedId, currentTime, selectionRange, manualRangeDraft, canSeek, onSelect, onSeek, onSetDecision, onSetBounds, onSetSelectionBounds, onSetManualRange, onSelectManualRange, onClearSelection, onDeleteSelection, reviewApproved }: { analysis: SpeechAnalysis; duration: number; segments: SpeechSegment[]; removalSegments: SpeechSegment[]; nonSpeechSegments: SpeechSegment[]; nonSpeechDuration: number; speechDuration: number; percentage: number; selectedId: string | null; currentTime: number; selectionRange: TimelineSelection | null; manualRangeDraft: ManualRange; canSeek: boolean; onSelect: (index: number) => void; onSeek: (start: number, end?: number) => void; onSetDecision: (index: number, review: "remove" | "keep") => void; onSetBounds: (index: number, side: "start" | "end", value: string) => void; onSetSelectionBounds: (side: "start" | "end", value: string) => void; onSetManualRange: (side: "start" | "end", value: string) => void; onSelectManualRange: (start?: number, end?: number) => void; onClearSelection: () => void; onDeleteSelection: () => void; reviewApproved: boolean }) {
  const [zoom, setZoom] = useState(1);
  const [localPlayhead, setLocalPlayhead] = useState(currentTime);
  const [dragRange, setDragRange] = useState<{ start: number; end: number; pointerId: number } | null>(null);
  const [handleDrag, setHandleDrag] = useState<{ side: "start" | "end"; pointerId: number } | null>(null);
  const timelineCanvasRef = useRef<HTMLDivElement | null>(null);
  const timelineTrackRef = useRef<HTMLDivElement | null>(null);
  const selectedIndex = selectedId ? segments.findIndex((segment) => segment.id === selectedId) : -1;
  const selectedSegment = selectedIndex >= 0 ? segments[selectedIndex] : null;
  const selectedManual = Boolean(selectionRange && !selectionRange.id);
  const displayedManualStart = Math.min(manualRangeDraft.start, Math.max(0, duration - 0.05));
  const displayedManualEnd = Math.min(Math.max(manualRangeDraft.end, displayedManualStart + 0.05), duration);
  const activeRange = dragRange || selectionRange;
  const displayedPlayhead = dragRange || handleDrag ? localPlayhead : Math.max(0, Math.min(currentTime, duration));
  const tickStep = getTimelineTickStep(duration, zoom);
  const ticks = [];

  for (let time = 0; time <= duration + 0.001; time += tickStep) {
    ticks.push(Math.min(time, duration));
    if (time >= duration) break;
  }

  function pointerToTime(event: ReactPointerEvent<HTMLDivElement>): number {
    const element = timelineTrackRef.current;
    if (!element) return 0;
    const bounds = element.getBoundingClientRect();
    return Math.max(0, Math.min(duration, ((event.clientX - bounds.left) / Math.max(1, bounds.width)) * duration));
  }

  function handleTimelinePointerDown(event: ReactPointerEvent<HTMLDivElement>) {
    if (!canSeek || (event.pointerType === "mouse" && event.button !== 0) || (event.target instanceof Element && event.target.closest("button"))) return;
    event.preventDefault();
    const time = pointerToTime(event);
    setLocalPlayhead(time);
    setDragRange({ start: time, end: time, pointerId: event.pointerId });
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function handleTimelinePointerMove(event: ReactPointerEvent<HTMLDivElement>) {
    if (!canSeek) return;
    const time = pointerToTime(event);
    if (handleDrag?.pointerId === event.pointerId) {
      setLocalPlayhead(time);
      onSetSelectionBounds(handleDrag.side, time.toFixed(2));
      return;
    }
    if (dragRange?.pointerId === event.pointerId) {
      setLocalPlayhead(time);
      setDragRange({ ...dragRange, end: time });
    }
  }

  function finishPointer(event: ReactPointerEvent<HTMLDivElement>) {
    if (handleDrag?.pointerId === event.pointerId) {
      setHandleDrag(null);
      if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
      return;
    }
    if (dragRange?.pointerId !== event.pointerId) return;
    const start = Math.min(dragRange.start, dragRange.end);
    const end = Math.max(dragRange.start, dragRange.end);
    setDragRange(null);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    if (end - start < 0.08) {
      onClearSelection();
      onSeek(start);
      return;
    }
    onSelectManualRange(start, end);
  }

  function beginHandleDrag(event: ReactPointerEvent<HTMLButtonElement>, side: "start" | "end") {
    if (!canSeek || !selectionRange) return;
    event.preventDefault();
    event.stopPropagation();
    setLocalPlayhead(side === "start" ? selectionRange.start : selectionRange.end);
    setHandleDrag({ side, pointerId: event.pointerId });
    timelineCanvasRef.current?.setPointerCapture(event.pointerId);
  }

  function seek(start: number, end?: number) {
    setLocalPlayhead(start);
    onSeek(start, end);
  }

  const selectionStart = activeRange ? Math.min(activeRange.start, activeRange.end) : 0;
  const selectionEnd = activeRange ? Math.max(activeRange.start, activeRange.end) : 0;
  return <div className="speech-analysis-result">
    <div className="speech-review-banner"><strong>Étape 6 · Éditeur de timeline</strong><span>Faites glisser la souris sur la piste pour choisir une plage. Rouge = à supprimer · vert = à conserver · jaune = sélection active.</span></div>
    <div className="speech-analysis-metrics"><span><strong>{segments.length}</strong> segment{segments.length > 1 ? "s" : ""} détecté{segments.length > 1 ? "s" : ""}</span><span><strong>{formatDuration(speechDuration)}</strong> à supprimer</span><span><strong>{percentage}%</strong> de parole sélectionnée</span></div>
    <div className="speech-review-summary"><span>Durée finale estimée <strong>{formatDuration(nonSpeechDuration)}</strong></span><span>{reviewApproved ? "Timeline validée · export autorisé" : canSeek ? "Glissez sur la timeline ou choisissez un segment" : "Vidéo finale prête à écouter"}</span></div>
    <div className="speech-timeline" aria-label="Timeline de validation manuelle">
      <div className="speech-timeline-toolbar">
        <button className="speech-timeline-play" type="button" onClick={() => seek(activeRange ? selectionStart : currentTime, activeRange ? selectionEnd : undefined)} disabled={!canSeek} aria-label="Lire la sélection ou la position actuelle">▶</button>
        <div><strong>Timeline de manipulation</strong><span>{activeRange ? `Sélection ${formatPreciseDuration(selectionStart)} → ${formatPreciseDuration(selectionEnd)}` : "Cliquez-glissez pour sélectionner une zone"}</span></div>
        <div className="speech-timeline-zoom" aria-label="Zoom de la timeline"><button type="button" onClick={() => setZoom((value) => Math.max(1, Number((value - 0.5).toFixed(1))))} disabled={zoom <= 1} aria-label="Réduire le zoom">−</button><span>{Math.round(zoom * 100)}%</span><button type="button" onClick={() => setZoom((value) => Math.min(8, Number((value + 0.5).toFixed(1))))} disabled={zoom >= 8} aria-label="Augmenter le zoom">+</button><button type="button" onClick={() => setZoom(1)}>Ajuster</button></div>
      </div>
      <div className="speech-timeline-viewport">
        <div className="speech-timeline-canvas" ref={timelineCanvasRef} style={{ width: `${Math.max(100, zoom * 100)}%` }} onPointerDown={handleTimelinePointerDown} onPointerMove={handleTimelinePointerMove} onPointerUp={finishPointer} onPointerCancel={finishPointer}>
          <div className="speech-timeline-ruler" aria-hidden="true">{ticks.map((time, index) => <span key={`${time}-${index}`} style={{ left: `${(time / duration) * 100}%` }}><i />{formatDuration(time)}</span>)}</div>
          <div className="speech-timeline-track" ref={timelineTrackRef}>
            <div className="speech-waveform" aria-hidden="true">
              {SPEECH_WAVEFORM_LEVELS.map((level, index) => {
                const time = ((index + 0.5) / SPEECH_WAVEFORM_LEVELS.length) * duration;
                const isSpeech = segments.some((segment) => time >= segment.start && time <= segment.end);
                return <i key={index} className={isSpeech ? "is-speech" : "is-kept"} style={{ left: `${(index / SPEECH_WAVEFORM_LEVELS.length) * 100}%`, height: `${Math.round(level * 86)}%` }} />;
              })}
            </div>
            {activeRange ? <span className="speech-selection-window" style={{ left: `${(selectionStart / duration) * 100}%`, width: `${Math.max(0.7, ((selectionEnd - selectionStart) / duration) * 100)}%` }} aria-hidden={Boolean(dragRange)}>
            {selectionRange && !dragRange ? <><button type="button" className="speech-selection-handle speech-selection-handle-start" onPointerDown={(event) => beginHandleDrag(event, "start")} aria-label={`Déplacer le début à ${formatPreciseDuration(selectionRange.start)}`} /><button type="button" className="speech-selection-handle speech-selection-handle-end" onPointerDown={(event) => beginHandleDrag(event, "end")} aria-label={`Déplacer la fin à ${formatPreciseDuration(selectionRange.end)}`} /></> : null}
            </span> : null}
            <span className="speech-playhead" style={{ left: `${(displayedPlayhead / duration) * 100}%` }} aria-hidden="true"><i /></span>
            {nonSpeechSegments.map((segment, index) => <span key={`keep-${segment.start}-${index}`} className="speech-kept-segment" style={{ left: `${(segment.start / duration) * 100}%`, width: `${Math.max(0.35, ((segment.end - segment.start) / duration) * 100)}%` }} title={`Conserver ${formatDuration(segment.start)} → ${formatDuration(segment.end)}`} />)}
            {segments.map((segment, index) => <button key={segment.id || `speech-${segment.start}-${segment.end}-${index}`} type="button" disabled={!canSeek} className={`speech-segment ${segment.review === "keep" ? "is-kept" : ""} ${selectedId === segment.id || (selectedManual && selectionRange && Math.abs(selectionRange.start - segment.start) < 0.01 && Math.abs(selectionRange.end - segment.end) < 0.01) ? "is-selected" : ""}`} style={{ left: `${(segment.start / duration) * 100}%`, width: `${Math.max(0.7, ((segment.end - segment.start) / duration) * 100)}%` }} title={`${formatDuration(segment.start)} → ${formatDuration(segment.end)}`} onClick={() => onSelect(index)} aria-label={`Segment ${index + 1}, ${segment.review === "keep" ? "conservé" : "à supprimer"}`} />)}
          </div>
        </div>
      </div>
      <div className="speech-timeline-legend"><span><i className="speech-legend-speech" /> À supprimer</span><span><i className="speech-legend-kept" /> À conserver</span><span><i className="speech-legend-selection" /> Sélection</span><span><i className="speech-legend-playhead" /> Tête de lecture</span></div>
    </div>
    {canSeek && selectionRange ? <div className="speech-segment-editor" aria-label="Modifier la sélection">
      <div className="speech-segment-editor-heading"><strong>{selectedSegment ? `Segment ${String(selectedIndex + 1).padStart(2, "0")}` : "Découpe manuelle"}</strong><span>{selectedSegment ? selectedSegment.review === "keep" ? "À conserver" : "À supprimer" : "Zone personnalisée"}</span></div>
      <p className="speech-selection-readout">Sélection active : <strong>{formatPreciseDuration(selectionRange.start)} → {formatPreciseDuration(selectionRange.end)}</strong> · {formatPreciseDuration(Math.max(0, selectionRange.end - selectionRange.start))}</p>
      <p>{selectedSegment?.text || "Cette plage sera ajoutée aux suppressions si vous cliquez sur l’action de suppression."}</p>
      <div className="speech-bound-fields"><label>Début (s)<input type="number" min="0" max={duration} step="0.01" value={selectionRange.start.toFixed(2)} onChange={(event) => selectedSegment && selectedIndex >= 0 ? onSetBounds(selectedIndex, "start", event.target.value) : onSetSelectionBounds("start", event.target.value)} /></label><label>Fin (s)<input type="number" min="0" max={duration} step="0.01" value={selectionRange.end.toFixed(2)} onChange={(event) => selectedSegment && selectedIndex >= 0 ? onSetBounds(selectedIndex, "end", event.target.value) : onSetSelectionBounds("end", event.target.value)} /></label></div>
      <div className="speech-segment-actions"><button type="button" onClick={() => seek(selectionRange.start, selectionRange.end)}>▶ Écouter de {formatPreciseDuration(selectionRange.start)} à {formatPreciseDuration(selectionRange.end)}</button><button type="button" className="speech-delete-selection" onClick={onDeleteSelection}>✂ Supprimer de {formatPreciseDuration(selectionRange.start)} à {formatPreciseDuration(selectionRange.end)}</button>{selectedSegment ? <button type="button" className={selectedSegment.review === "keep" ? "is-remove" : ""} onClick={() => onSetDecision(selectedIndex, selectedSegment.review === "keep" ? "remove" : "keep")}>{selectedSegment.review === "keep" ? "Remettre à supprimer" : `Conserver de ${formatPreciseDuration(selectionRange.start)} à ${formatPreciseDuration(selectionRange.end)}`}</button> : null}<button type="button" onClick={onClearSelection}>Annuler la sélection</button></div>
    </div> : canSeek ? <div className="speech-segment-editor speech-manual-cut-editor" aria-label="Créer une découpe manuelle">
      <div className="speech-segment-editor-heading"><strong>Découpe manuelle</strong><span>Aucune sélection</span></div>
      <p>Entrez une plage précise ou faites-la glisser directement sur la timeline.</p>
      <div className="speech-bound-fields"><label>Début (s)<input type="number" min="0" max={duration} step="0.01" value={displayedManualStart.toFixed(2)} onChange={(event) => onSetManualRange("start", event.target.value)} /></label><label>Fin (s)<input type="number" min="0" max={duration} step="0.01" value={displayedManualEnd.toFixed(2)} onChange={(event) => onSetManualRange("end", event.target.value)} /></label></div>
      <div className="speech-segment-actions"><button type="button" onClick={() => seek(displayedManualStart, displayedManualEnd)}>▶ Écouter de {formatPreciseDuration(displayedManualStart)} à {formatPreciseDuration(displayedManualEnd)}</button><button type="button" onClick={() => onSelectManualRange(displayedManualStart, displayedManualEnd)}>Sélectionner de {formatPreciseDuration(displayedManualStart)} à {formatPreciseDuration(displayedManualEnd)}</button></div>
    </div> : <div className="speech-no-selection">Aucune zone sélectionnée. La vidéo finale peut être écoutée dans son ensemble.</div>}
    <div className="speech-segment-list">{segments.length ? segments.map((segment, index) => <div className={`speech-segment-row ${selectedId === segment.id ? "is-selected" : ""} ${segment.review === "keep" ? "is-kept" : ""}`} key={segment.id || `${segment.start}-${segment.end}-${index}`}><button className="speech-segment-row-main" type="button" onClick={() => onSelect(index)} disabled={!canSeek}><span className="speech-segment-number">{String(index + 1).padStart(2, "0")}</span><span><strong>{formatDuration(segment.start)} → {formatDuration(segment.end)}</strong><small>{segment.text || "Parole confirmée"}</small></span><b>{segment.review === "keep" ? "conservé" : segment.confidence ? `${segment.confidenceEstimated ? "≈" : ""}${Math.round(segment.confidence * 100)}%` : "confirmé"}</b></button><button className="speech-segment-decision" type="button" onClick={() => onSetDecision(index, segment.review === "keep" ? "remove" : "keep")} disabled={!canSeek}>{segment.review === "keep" ? "Supprimer" : "Conserver"}</button></div>) : <p className="speech-no-segments">Aucune parole confirmée. Utilisez la découpe manuelle si une zone doit tout de même être supprimée.</p>}</div>
    {analysis.warnings.map((warning) => <p className="speech-warning" key={warning}>i&nbsp; {warning}</p>)}
    {analysis.assistants?.length ? <div className="speech-assistant-reports" aria-label="Rapport des assistants">
      <strong>Rapport des assistants</strong>
      {analysis.assistants.map((report) => <div className={`speech-assistant-report ${report.status}`} key={report.key}><span><i aria-hidden="true" />{report.name}</span><small>{report.detail}</small></div>)}
    </div> : null}
    <p className="speech-result-note">{removalSegments.length} segment{removalSegments.length > 1 ? "s" : ""} seront supprimé{removalSegments.length > 1 ? "s" : ""} et {nonSpeechSegments.length} partie{nonSpeechSegments.length > 1 ? "s" : ""} sans parole seront assemblées. Les plages manuelles sont conservées avec les mêmes contrôles que les segments détectés.</p>
  </div>;
}

function SpeechToolbox() {
  return <section className="speech-toolbox" aria-labelledby="speech-toolbox-title">
    <div className="speech-toolbox-heading"><div><p className="eyebrow">OUTILS GRATUITS · PLAN D’AMÉLIORATION</p><h2 id="speech-toolbox-title">Une chaîne locale pour de meilleurs résultats</h2><p>Les outils ci-dessous sont sans abonnement. Les liens ouvrent leurs pages officielles : rien ne s’installe automatiquement et les vidéos restent sur l’ordinateur.</p></div><span>0 € · local d’abord</span></div>
    <div className="speech-tool-grid">{RESEARCH_TOOLS.map((tool) => { const active = tool.status === "déjà utilisé" || tool.status === "intégré"; return <article className={`speech-tool-card ${active ? "is-active" : ""}`} key={tool.name}><div className="speech-tool-card-top"><span>{tool.category}</span><b className={`speech-tool-status ${active ? "active" : tool.status === "à ajouter" ? "next" : "later"}`}>{tool.status}</b></div><h3>{tool.name}</h3><p>{tool.description}</p><small>{tool.value}</small><a href={tool.url} target="_blank" rel="noreferrer">Voir la source officielle <span aria-hidden="true">↗</span></a></article>; })}</div>
    <div className="speech-toolbox-note"><strong>Automatisation conservée</strong><span>Le mode Rapide utilise inaSpeechSegmenter + whisper.cpp + Silero VAD + FFmpeg lorsque l’environnement INA est installé. Sinon, le repli Whisper + Silero reste actif. Passez en Contrôle renforcé seulement pour activer MediaInfo, PySceneDetect, FFsubsync, OpenCV ou déclarer une pré-découpe LosslessCut.</span></div>
  </section>;
}

function buildNonSpeechSegments(duration: number, speechSegments: SpeechSegment[]): SpeechSegment[] {
  if (!speechSegments.length) return duration > 0 ? [{ start: 0, end: duration }] : [];
  const ordered = speechSegments.map((segment) => ({ start: Math.max(0, segment.start), end: Math.min(duration, segment.end) })).filter((segment) => segment.end > segment.start).sort((a, b) => a.start - b.start);
  const kept: SpeechSegment[] = [];
  let cursor = 0;
  for (const segment of ordered) {
    if (segment.start > cursor + 0.25) kept.push({ start: cursor, end: segment.start });
    cursor = Math.max(cursor, segment.end);
  }
  if (cursor < duration - 0.25) kept.push({ start: cursor, end: duration });
  return kept;
}

function formatDuration(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0:00";
  const minutes = Math.floor(value / 60);
  const seconds = Math.floor(value % 60);
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

function formatPreciseDuration(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0:00.00";
  const minutes = Math.floor(value / 60);
  const seconds = (value % 60).toFixed(2);
  return `${minutes}:${seconds.padStart(5, "0")}`;
}

function getTimelineTickStep(duration: number, zoom: number): number {
  const targetStep = duration / Math.max(6, 10 * zoom);
  const power = 10 ** Math.floor(Math.log10(Math.max(1, targetStep)));
  const normalized = targetStep / power;
  const multiplier = normalized <= 1 ? 1 : normalized <= 2 ? 2 : normalized <= 5 ? 5 : 10;
  return Math.max(1, multiplier * power);
}

function isNetworkError(reason: unknown): boolean {
  if (!(reason instanceof Error)) return false;
  return reason.name === "AbortError" || /failed to fetch|networkerror|load failed/i.test(reason.message);
}

function formatSpeechError(reason: unknown, fallback: string): string {
  if (isNetworkError(reason)) return SPEECH_SERVER_UNAVAILABLE;
  return reason instanceof Error ? reason.message : fallback;
}
