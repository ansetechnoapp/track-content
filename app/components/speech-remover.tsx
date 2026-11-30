"use client";

import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type FormEvent } from "react";

type Sensitivity = "prudent" | "normal" | "agressif";
type ExportFormat = "zip" | "kdenlive-otio" | "portable-otio" | "otioz" | "premiere-xml" | "edl" | "preview-mp4" | "subtitles-srt" | "decisions-json" | "manifest-json";
type AnalysisState = "idle" | "analyzing" | "ready";
type SpeechServerState = "checking" | "ready" | "offline";
type SpeechProjectSaveState =
  | { projectId: string; kind: "pending" | "saving" | "saved" }
  | { projectId: string; kind: "failed"; message: string };
type AssistantKey = "mediaInfo" | "sceneDetection" | "subtitleSync";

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
  sourceHash?: string;
  analysisFingerprint?: string;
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
  optionalTools?: AssistantAvailability;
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
type AssistantAvailability = { mediaInfo: boolean; sceneDetection: boolean; subtitleSync: boolean };
type ToolReport = { key: string; name: string; status: "used" | "unavailable" | "not-selected" | "manual"; detail: string };
type ReferenceSubtitleMeta = { name: string; size: number; lastModified: number; type?: string };
type SpeechProject = {
  projectId: string;
  sourceName: string;
  sourceType: string;
  analysis: SpeechAnalysis | null;
  editableSegments: SpeechSegment[];
  reviewApproved: boolean;
  sensitivity: Sensitivity;
  keepAmbiguous: boolean;
  mergeShortGaps: boolean;
  referenceSubtitle: ReferenceSubtitleMeta | null;
  stateRevision?: number;
};

const SPEECH_SERVER = `http://127.0.0.1:${import.meta.env.VITE_TRACK_SPEECH_PORT || "8789"}`;
const SPEECH_SERVER_UNAVAILABLE = "Le serveur local est indisponible. Lancez « pnpm run dev » (pas « pnpm run dev:app »), puis vérifiez la connexion.";
const SPEECH_SERVER_TIMEOUT_MS = 6000;
const SPEECH_SAVE_TIMEOUT_MS = 12000;
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const AUTOMATED_ASSISTANTS: AssistantSelection = { mediaInfo: true, sceneDetection: true, subtitleSync: false };

function projectSourceUrl(projectId: string): string {
  return `${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(projectId)}/source`;
}

const RESEARCH_TOOLS: ResearchTool[] = [
  { name: "whisper.cpp", category: "Transcription locale", description: "Confirme les mots prononcés et fournit des timecodes exploitables.", value: "Déjà utilisé pour l’analyse CPU", status: "déjà utilisé", url: "https://github.com/ggml-org/whisper.cpp" },
  { name: "Silero VAD", category: "Limites de parole", description: "Resserre le début et la fin des voix avant la transcription.", value: "Déjà utilisé si le modèle est présent", status: "déjà utilisé", url: "https://github.com/snakers4/silero-vad" },
  { name: "inaSpeechSegmenter", category: "Musique / parole / bruit", description: "Classe les zones en parole, musique, bruit ou silence avant la confirmation Whisper.", value: "Filtre intégré · activation CPU après installation", status: "intégré", url: "https://github.com/ina-foss/inaSpeechSegmenter" },
  { name: "PySceneDetect", category: "Changements de plan", description: "Repère automatiquement les changements de plan pour sécuriser les limites exportées vers Kdenlive.", value: "Exécuté automatiquement sur CPU si disponible", status: "intégré", url: "https://www.scenedetect.com/docs/latest/" },
  { name: "MediaInfo", category: "Contrôle média", description: "Contrôle automatiquement le codec, la résolution, le débit, la durée et les pistes avant l’analyse.", value: "Exécuté en arrière-plan · FFmpeg reste le secours", status: "intégré", url: "https://mediaarea.net/MediaInfo" },
  { name: "FFsubsync", category: "Vérification des timings", description: "Compare automatiquement les timecodes avec un SRT/VTT de référence lorsqu’il est fourni.", value: "Activé automatiquement avec un fichier de référence", status: "option", url: "https://github.com/smacke/ffsubsync" },
];

const SENSITIVITY_OPTIONS: Array<{ value: Sensitivity; label: string; note: string }> = [
  { value: "prudent", label: "Prudent", note: "Préserve davantage l’ambiance" },
  { value: "normal", label: "Normal", note: "Retrait fiable des paroles" },
  { value: "agressif", label: "Agressif", note: "Retire davantage de voix" },
];

const EXPORT_FORMAT_OPTIONS: Array<{ value: ExportFormat; label: string; buttonLabel: string; description: string }> = [
  { value: "zip", label: "Pack complet (.zip)", buttonLabel: "Exporter le pack (.zip)", description: "Tous les formats, le média source, le README et le manifeste." },
  { value: "kdenlive-otio", label: "Kdenlive (.otio)", buttonLabel: "Exporter Kdenlive (.otio)", description: "Timeline avec les chemins locaux du projet original." },
  { value: "portable-otio", label: "OTIO portable (.otio)", buttonLabel: "Exporter l’OTIO portable (.otio)", description: "Timeline relative pour DaVinci Resolve, Premiere récent ou Avid." },
  { value: "otioz", label: "OTIOZ portable (.otioz)", buttonLabel: "Exporter OTIOZ portable (.otioz)", description: "Timeline portable avec le média source inclus." },
  { value: "premiere-xml", label: "Premiere Pro 2023 (.xml)", buttonLabel: "Exporter Premiere Pro 2023 (.xml)", description: "Séquence vidéo et audio importable dans Premiere ancien." },
  { value: "edl", label: "EDL (.edl)", buttonLabel: "Exporter l’EDL (.edl)", description: "Échange de secours avec les coupes audio et vidéo." },
  { value: "preview-mp4", label: "Aperçu montage (.mp4)", buttonLabel: "Exporter l’aperçu montage (.mp4)", description: "Vidéo aplatie des passages conservés, sans titres finaux." },
  { value: "subtitles-srt", label: "Sous-titres (.srt)", buttonLabel: "Exporter les sous-titres (.srt)", description: "Sous-titres recalés sur les passages conservés." },
  { value: "decisions-json", label: "Décisions (.json)", buttonLabel: "Exporter les décisions (.json)", description: "Décisions de conservation et de suppression détaillées." },
  { value: "manifest-json", label: "Manifeste (.json)", buttonLabel: "Exporter le manifeste (.json)", description: "Informations sur le projet et les profils d’échange." },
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
  const [projectId, setProjectId] = useState<string | null>(null);
  const [projectSourceName, setProjectSourceName] = useState<string | null>(null);
  const [projectCreating, setProjectCreating] = useState(false);
  const [projectReady, setProjectReady] = useState(false);
  const [duration, setDuration] = useState<number | null>(null);
  const [sensitivity, setSensitivity] = useState<Sensitivity>("normal");
  const [keepAmbiguous, setKeepAmbiguous] = useState(false);
  const [mergeShortGaps, setMergeShortGaps] = useState(true);
  const [referenceSubtitle, setReferenceSubtitle] = useState<File | null>(null);
  const [analysis, setAnalysis] = useState<SpeechAnalysis | null>(null);
  const [editableSegments, setEditableSegments] = useState<SpeechSegment[]>([]);
  const [selectedSegmentId, setSelectedSegmentId] = useState<string | null>(null);
  const [reviewApproved, setReviewApproved] = useState(false);
  const [state, setState] = useState<AnalysisState>("idle");
  const [timelineExporting, setTimelineExporting] = useState(false);
  const [timelineExported, setTimelineExported] = useState(false);
  const [exportFormat, setExportFormat] = useState<ExportFormat>("zip");
  const [error, setError] = useState<string | null>(null);
  const [projectSaveState, setProjectSaveState] = useState<SpeechProjectSaveState | null>(null);
  const [saveRetryCounter, setSaveRetryCounter] = useState(0);
  const [serverState, setServerState] = useState<SpeechServerState>("checking");
  const [serverMessage, setServerMessage] = useState("Vérification du moteur local…");
  const [serverCapabilities, setServerCapabilities] = useState<SpeechServerCapabilities>({ analysisVersion: null, ffmpeg: false, vad: false, ina: false, model: null });
  const [toolAvailability, setToolAvailability] = useState<AssistantAvailability>({ mediaInfo: false, sceneDetection: false, subtitleSync: false });
  const [referenceSubtitleName, setReferenceSubtitleName] = useState<string | null>(null);
  const [previewModalOpen, setPreviewModalOpen] = useState(false);
  const [deleteLocalMediaOnReset, setDeleteLocalMediaOnReset] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const projectInteractionRef = useRef(false);
  const [referenceSubtitleMeta, setReferenceSubtitleMeta] = useState<ReferenceSubtitleMeta | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const modalVideoRef = useRef<HTMLVideoElement | null>(null);
  const previewCloseButtonRef = useRef<HTMLButtonElement | null>(null);
  const projectRequestRef = useRef(0);
  const stateRevisionRef = useRef(0);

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
          setToolAvailability({ mediaInfo: false, sceneDetection: false, subtitleSync: false });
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
        stateRevisionRef.current = Number(project.stateRevision || 0);
        setProjectSourceName(project.sourceName);
        setSourceUrl(projectSourceUrl(project.projectId));
        setAnalysis(project.analysis);
        const restoredSegments = ensureSegmentIds(Array.isArray(project.editableSegments) ? project.editableSegments : []);
        setEditableSegments(restoredSegments);
        setSelectedSegmentId(null);
        setReviewApproved(Boolean(project.reviewApproved));
        setSensitivity(project.sensitivity || "normal");
        setKeepAmbiguous(Boolean(project.keepAmbiguous));
        setMergeShortGaps(project.mergeShortGaps !== false);
        setReferenceSubtitle(null);
        setReferenceSubtitleMeta(project.referenceSubtitle || null);
        setReferenceSubtitleName(project.referenceSubtitle?.name || null);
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
    if (sourceUrl?.startsWith("blob:")) URL.revokeObjectURL(sourceUrl);
  }, [sourceUrl]);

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
  const hasReferenceSubtitle = Boolean(referenceSubtitle || referenceSubtitleMeta || referenceSubtitleName);
  const automatedAssistants = useMemo(() => ({ ...AUTOMATED_ASSISTANTS, subtitleSync: hasReferenceSubtitle }), [hasReferenceSubtitle]);
  const segmentsForRemoval = useMemo(() => editableSegments.filter((segment) => segment.review !== "keep"), [editableSegments]);
  const speechDuration = useMemo(
    () => segmentsForRemoval.reduce((total, segment) => total + Math.max(0, segment.end - segment.start), 0),
    [segmentsForRemoval],
  );
  const analysisRequestSignature = useMemo(() => JSON.stringify({
    sensitivity,
    keepAmbiguous,
    mergeShortGaps,
    automatedAssistants,
    referenceSubtitle: referenceSubtitle
      ? { name: referenceSubtitle.name, size: referenceSubtitle.size, lastModified: referenceSubtitle.lastModified }
      : referenceSubtitleMeta || (referenceSubtitleName ? { name: referenceSubtitleName, size: 0, lastModified: 0 } : null),
  }), [automatedAssistants, keepAmbiguous, mergeShortGaps, referenceSubtitle, referenceSubtitleMeta, referenceSubtitleName, sensitivity]);
  const nonSpeechSegments = useMemo(() => buildNonSpeechSegments(timelineDuration, segmentsForRemoval), [segmentsForRemoval, timelineDuration]);
  const percentage = Math.min(100, Math.round((speechDuration / timelineDuration) * 100));
  const nonSpeechDuration = useMemo(() => nonSpeechSegments.reduce((total, segment) => total + Math.max(0, segment.end - segment.start), 0), [nonSpeechSegments]);

  useEffect(() => {
    if (!projectId || !projectReady) return;
    let cancelled = false;
    let controller: AbortController | null = null;
    const pendingTimer = window.setTimeout(() => {
      if (!cancelled) setProjectSaveState({ projectId, kind: "pending" });
    }, 0);
    const saveTimer = window.setTimeout(() => {
      if (cancelled) return;
      const stateRevision = stateRevisionRef.current + 1;
      stateRevisionRef.current = stateRevision;
      setProjectSaveState({ projectId, kind: "saving" });
      const saveController = new AbortController();
      controller = saveController;
      const timeout = window.setTimeout(() => saveController.abort(), SPEECH_SAVE_TIMEOUT_MS);
      void fetch(`${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(projectId)}/state`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        signal: saveController.signal,
        body: JSON.stringify({
          stateRevision,
          status: "active",
          analysis,
          editableSegments,
          reviewApproved,
          sensitivity,
          keepAmbiguous,
          mergeShortGaps,
          processingProfile: "automatique",
          assistants: automatedAssistants,
          referenceSubtitle: referenceSubtitle
            ? { name: referenceSubtitle.name, size: referenceSubtitle.size, lastModified: referenceSubtitle.lastModified, type: referenceSubtitle.type }
            : referenceSubtitleMeta,
        }),
      }).then(async (response) => {
        const payload = await response.json().catch(() => null) as { error?: string; project?: { stateRevision?: number } } | null;
        if (!response.ok) {
          throw new Error(payload?.error || `La sauvegarde a échoué (HTTP ${response.status}).`);
        }
        const savedRevision = Number(payload?.project?.stateRevision);
        if (Number.isSafeInteger(savedRevision)) {
          stateRevisionRef.current = Math.max(stateRevisionRef.current, savedRevision);
        }
        if (savedRevision !== stateRevision) {
          throw new Error("Le serveur n’a pas confirmé cette révision. Une autre version du projet peut être arrivée; réessaie pour enregistrer les modifications affichées.");
        }
        if (!cancelled) setProjectSaveState({ projectId, kind: "saved" });
      }).catch((reason: unknown) => {
        if (cancelled) return;
        setProjectSaveState({
          projectId,
          kind: "failed",
          message: formatSpeechError(reason, "Les décisions du projet n’ont pas pu être enregistrées."),
        });
      }).finally(() => window.clearTimeout(timeout));
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(pendingTimer);
      window.clearTimeout(saveTimer);
      controller?.abort();
    };
  }, [analysis, automatedAssistants, editableSegments, keepAmbiguous, mergeShortGaps, projectId, projectReady, referenceSubtitle, referenceSubtitleMeta, referenceSubtitleName, reviewApproved, saveRetryCounter, sensitivity]);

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
    stateRevisionRef.current = 0;
    setProjectReady(false);
    setProjectId(null);
    setProjectSourceName(null);
    setFile(nextFile);
    setAnalysis(null);
    setEditableSegments([]);
    setSelectedSegmentId(null);
    setReviewApproved(false);
    setTimelineExported(false);
    setExportFormat("zip");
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
    if (!targetVideo) return;
    const targetTime = Math.max(0, Math.min(start, end ?? timelineDuration));
    setCurrentTime(targetTime);
    targetVideo.currentTime = targetTime;
    void targetVideo.play().catch(() => undefined);
  }

  function handleVideoTimeUpdate(event: ChangeEvent<HTMLVideoElement>) {
    setCurrentTime(event.currentTarget.currentTime);
  }

  function selectSegment(index: number) {
    const segment = editableSegments[index];
    if (!segment || !segment.id) return;
    setSelectedSegmentId(segment.id);
    seekToSegment(segment.start, segment.end);
  }

  function invalidateAnalysis() {
    setReviewApproved(false);
    setTimelineExported(false);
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
    setError(null);
    invalidateAnalysis();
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
    setError(null);
    try {
      const formData = new FormData();
      formData.set("projectId", projectId);
      formData.set("sensitivity", sensitivity);
      formData.set("keepAmbiguous", String(keepAmbiguous));
      formData.set("mergeShortGaps", String(mergeShortGaps));
      formData.set("requestSignature", analysisRequestSignature);
      formData.set("assistants", JSON.stringify(automatedAssistants));
      if (referenceSubtitle) formData.set("referenceSubtitle", referenceSubtitle);
      const response = await fetch(`${SPEECH_SERVER}/api/speech/analyze`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as { error?: string; analysis?: SpeechAnalysis } | null;
      if (!response.ok || !payload?.analysis) throw new Error(payload?.error || "L’analyse locale a échoué.");
      setAnalysis({ ...payload.analysis, requestSignature: analysisRequestSignature });
      setEditableSegments(ensureSegmentIds(payload.analysis.segments.map((segment) => ({ ...segment, review: "remove" }))));
      setSelectedSegmentId(null);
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

  async function reset() {
    projectRequestRef.current += 1;
    stateRevisionRef.current = 0;
    projectInteractionRef.current = true;
    const activeProjectId = projectId;
    if (activeProjectId) {
      await fetch(`${SPEECH_SERVER}/api/speech/projects/${encodeURIComponent(activeProjectId)}/reset`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ deleteLocalFiles: deleteLocalMediaOnReset }) }).catch(() => undefined);
      setDeleteLocalMediaOnReset(false);
    }
    setProjectReady(false);
    setProjectCreating(false);
    setProjectId(null);
    setProjectSourceName(null);
    setFile(null);
    setAnalysis(null);
    setEditableSegments([]);
    setSelectedSegmentId(null);
    setReviewApproved(false);
    setTimelineExported(false);
    setExportFormat("zip");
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
    setPreviewModalOpen(false);
    if (fileInputRef.current) fileInputRef.current.value = "";
  }

  async function exportTimelinePack() {
    if (!projectId || !analysis) return;
    if (!reviewApproved) {
      setError("Validez la timeline avant l’export du pack de montage.");
      return;
    }
    if (!analysis.analysisVersion || analysis.analysisVersion !== serverCapabilities.analysisVersion) {
      setError("L’analyse affichée est ancienne. Relancez « Analyser les paroles » avant l’export.");
      return;
    }
    if (analysis.requestSignature !== analysisRequestSignature) {
      setError("Les réglages ont changé depuis l’analyse. Relancez « Analyser les paroles » avant l’export.");
      return;
    }
    setTimelineExporting(true);
    setTimelineExported(false);
    setError(null);
    try {
      const formData = new FormData();
      formData.set("projectId", projectId);
      formData.set("analysisVersion", analysis.analysisVersion);
      formData.set("analysisFingerprint", analysis.analysisFingerprint || "");
      formData.set("segments", JSON.stringify(segmentsForRemoval));
      formData.set("editableSegments", JSON.stringify(editableSegments));
      formData.set("manualReview", "true");
      formData.set("exportFormat", exportFormat);
      const response = await fetch(`${SPEECH_SERVER}/api/speech/timeline`, { method: "POST", body: formData });
      if (!response.ok) {
        const payload = await response.json().catch(() => null) as { error?: string } | null;
        throw new Error(payload?.error || "Le pack de montage n’a pas pu être créé.");
      }
      const blob = await response.blob();
      const downloadUrl = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = downloadUrl;
      link.download = response.headers.get("Content-Disposition")?.match(/filename="([^"]+)"/i)?.[1] || `montage-${projectId}.${exportFormat === "zip" ? "zip" : "bin"}`;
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
      setError(formatSpeechError(reason, "L’export du pack de montage a échoué."));
    } finally {
      setTimelineExporting(false);
    }
  }

  function setSegmentReview(index: number, review: "remove" | "keep") {
    const segment = editableSegments[index];
    if (!segment?.id) return;
    setEditableSegments((current) => current.map((item, segmentIndex) => segmentIndex === index ? { ...item, review } : item));
    setSelectedSegmentId(segment.id);
    setReviewApproved(false);
    setTimelineExported(false);
  }

  function handleVideoError() {
    setError("Le lecteur ne peut pas décoder ce rush. Réencodez-le en MP4/H.264 avec FFmpeg puis réimportez-le.");
  }

  function selectExportFormat(value: ExportFormat) {
    setExportFormat(value);
    setTimelineExported(false);
    setError(null);
  }

  const hasVideo = Boolean(file || projectId);
  const sourceLabel = projectSourceName || file?.name || "Choisir une vidéo locale";
  const selectedExportOption = EXPORT_FORMAT_OPTIONS.find((option) => option.value === exportFormat) || EXPORT_FORMAT_OPTIONS[0];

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
        {hasVideo ? (
          <div className="speech-reset-controls">
            <label className="speech-reset-delete-disk">
              <input
                type="checkbox"
                checked={deleteLocalMediaOnReset}
                onChange={(event) => setDeleteLocalMediaOnReset(event.target.checked)}
              />
              <span>
                Supprimer aussi les fichiers média locaux du disque
                {file ? ` (~${file.size >= 1024 ** 3 ? `${(file.size / (1024 ** 3)).toFixed(2)} Go` : `${(file.size / (1024 ** 2)).toFixed(1)} Mo`})` : ""}
              </span>
            </label>
            <button className="text-button speech-reset-button" type="button" onClick={() => void reset()}>Réinitialiser le projet</button>
          </div>
        ) : null}

        <div className="speech-remover-step"><span>02</span><div><strong>Préparer le montage</strong><p>Les passages parlés seront proposés à la suppression dans une timeline éditable. Le pack pourra être repris dans Kdenlive ou un éditeur compatible.</p></div></div>
          <div className="speech-goal" aria-label="Sortie sélectionnée"><strong>Exporter un pack multi-éditeur</strong><small>formats .otio/.otioz portables, XML Premiere, EDL, média source, aperçu MP4, SRT et manifeste restent alignés.</small></div>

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

        <div className="speech-remover-step"><span>05</span><div><strong>Contrôles automatiques</strong><p>Les outils utiles sont lancés automatiquement avant la décision de coupe. Aucun réglage technique n’est nécessaire.</p></div></div>
        <div className="speech-automation-card" aria-label="Contrôles automatiques">
          <ul>
            <li className={toolAvailability.mediaInfo ? "is-ready" : ""}><i aria-hidden="true" /><span><strong>MediaInfo</strong><small>{toolAvailability.mediaInfo ? "Contrôle média actif en arrière-plan." : "Non détecté ; FFmpeg prendra le relais."}</small></span></li>
            <li className={toolAvailability.sceneDetection ? "is-ready" : ""}><i aria-hidden="true" /><span><strong>PySceneDetect</strong><small>{toolAvailability.sceneDetection ? "Limites ajustées aux changements de plan." : "Non détecté ; les timecodes Whisper seront conservés."}</small></span></li>
            <li className={hasReferenceSubtitle && toolAvailability.subtitleSync ? "is-ready" : ""}><i aria-hidden="true" /><span><strong>FFsubsync</strong><small>{hasReferenceSubtitle ? toolAvailability.subtitleSync ? "Vérification SRT/VTT activée automatiquement." : "SRT/VTT fourni ; FFsubsync non détecté." : "S’active automatiquement avec un SRT/VTT."}</small></span></li>
          </ul>
          <div className="speech-subtitle-picker"><label htmlFor="speech-reference-subtitle">{referenceSubtitle?.name || referenceSubtitleName ? `Référence : ${referenceSubtitle?.name || referenceSubtitleName}` : "Ajouter un SRT/VTT de référence (facultatif)"}</label><input id="speech-reference-subtitle" type="file" accept=".srt,.vtt,text/vtt,application/x-subrip" onChange={selectReferenceSubtitle} /></div>
        </div>

        <div className="speech-quality-card" aria-live="polite">
          <div><span>RÉGLAGE ACTUEL</span><strong>{sensitivity === "prudent" ? "Prudent · priorité à la conservation" : sensitivity === "normal" ? "Normal · équilibre recommandé" : "Agressif · priorité au retrait"}</strong></div>
          <ul>
            <li className={serverState === "ready" ? "is-ready" : ""}><i aria-hidden="true" />{serverState === "ready" ? `Moteur prêt · ${serverCapabilities.ina ? "INA musique/parole actif" : "INA à configurer"} · ${serverCapabilities.vad ? "VAD Silero actif" : "VAD Silero à configurer"}` : "Moteur local à vérifier"}</li>
            <li className={hasVideo ? "is-ready" : ""}><i aria-hidden="true" />{hasVideo ? "Vidéo locale contrôlée · Médias traités localement" : "Ajoutez une vidéo pour lancer le contrôle"}</li>
            <li className={!keepAmbiguous && mergeShortGaps ? "is-ready" : ""}><i aria-hidden="true" />{!keepAmbiguous && mergeShortGaps ? "Priorité au retrait des paroles restantes" : "Protection personnalisée : vérifiez la timeline"}</li>
            <li className="is-ready"><i aria-hidden="true" />Contrôles automatiques · média, plans et SRT si fourni</li>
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
        <SpeechProjectSaveNotice
          state={projectSaveState?.projectId === projectId ? projectSaveState : null}
          onRetry={() => setSaveRetryCounter((current) => current + 1)}
        />
        {analysis ? <>
           <div className="speech-remover-step speech-review-step"><span>06</span><div><strong>Valider les propositions</strong><p>Écoutez les zones détectées et choisissez « conserver » si une musique ou une ambiance a été signalée par erreur. Le pack conservera les coupes et le média pour l’éditeur choisi.</p></div></div>
            <div className="speech-review-card">
              <strong>{reviewApproved ? "Propositions validées pour l’export" : "Validation nécessaire avant l’export"}</strong>
              <small>{reviewApproved ? "Les décisions seront transmises dans OTIO, OTIOZ et le manifeste. Les ajustements finaux restent dans l’éditeur choisi." : `${editableSegments.length} segment${editableSegments.length > 1 ? "s" : ""} à vérifier dans l’aperçu.`}</small>
            </div>
            <button className="secondary-button speech-review-button" type="button" onClick={() => setReviewApproved(true)} disabled={reviewApproved}>{reviewApproved ? "Propositions validées" : "Valider les propositions"}</button>
            <div className="speech-export-selector">
              <label htmlFor="speech-export-format"><strong>Format d’export</strong><span>Choisissez un fichier unique ou gardez le pack complet.</span></label>
              <select id="speech-export-format" value={exportFormat} onChange={(event) => selectExportFormat(event.target.value as ExportFormat)}>
                {EXPORT_FORMAT_OPTIONS.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
              </select>
              <small>{selectedExportOption.description}</small>
            </div>
            <button className="primary-button speech-kdenlive-button" type="button" onClick={() => void exportTimelinePack()} disabled={!reviewApproved || timelineExporting || serverState !== "ready"}>{timelineExporting ? "Création de l’export…" : selectedExportOption.buttonLabel}</button>
            {timelineExported ? <p className="speech-export-note" role="status">Export terminé : {selectedExportOption.label}. Le téléchargement a été lancé.</p> : null}
         </> : null}
         {error ? <div className="workspace-error" role="alert">{error}</div> : null}
         <p className="speech-remover-footnote">Cette page analyse et prépare les décisions de coupe. Le pack fournit une timeline éditable et un aperçu MP4 ; les titres, effets et l’export final restent dans l’éditeur choisi. Tout reste local et aucun compte payant n’est nécessaire.</p>
      </form>

      <div className="speech-remover-preview-column">
        <div className="speech-preview-heading">
          <div className="speech-preview-heading-copy">
             <div className="speech-preview-eyebrow-row"><p className="eyebrow">APERÇU DE L’ANALYSE</p><button className="speech-preview-open-button" type="button" onClick={() => setPreviewModalOpen(true)} aria-haspopup="dialog"><span aria-hidden="true">⛶</span> Agrandir l’aperçu</button></div>
             <strong>{analysis ? "Moments parlés proposés à la suppression" : "Vidéo source"}</strong>
          </div>
          <span>{formatDuration(timelineDuration)}</span>
        </div>
        <div className="speech-stage">
          {sourceUrl ? <video ref={videoRef} className="speech-video" src={sourceUrl} controls playsInline preload="metadata" onError={handleVideoError} onLoadedMetadata={readDuration} onTimeUpdate={handleVideoTimeUpdate}><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div className="speech-empty"><span>VOICE / CUT</span><p>La vidéo source et les propositions apparaîtront ici.</p></div>}
        </div>
        {analysis ? <SpeechTimeline analysis={analysis} duration={timelineDuration} segments={editableSegments} removalSegments={segmentsForRemoval} nonSpeechSegments={nonSpeechSegments} nonSpeechDuration={nonSpeechDuration} speechDuration={speechDuration} percentage={percentage} selectedId={selectedSegmentId} currentTime={currentTime} canSeek={Boolean(sourceUrl)} onSelect={selectSegment} onSetDecision={setSegmentReview} reviewApproved={reviewApproved} /> : <div className="speech-preview-hint"><strong>Ce que l’analyse vérifie</strong><span>voix confirmée · musique distinguée · bruit conservé si ambigu · plusieurs locuteurs regroupés</span></div>}
      </div>
    </div>

    {previewModalOpen ? <div className="speech-preview-modal" role="dialog" aria-modal="true" aria-labelledby="speech-preview-modal-title">
      <div className="speech-preview-modal-backdrop" aria-hidden="true" onClick={() => setPreviewModalOpen(false)} />
      <div className="speech-preview-modal-panel">
        <header className="speech-preview-modal-header">
          <div>
             <p className="eyebrow">APERÇU DE L’ANALYSE</p>
             <h2 id="speech-preview-modal-title">{analysis ? "Moments parlés proposés à la suppression" : "Vidéo source"}</h2>
          </div>
          <div className="speech-preview-modal-actions">
            <span>{formatDuration(timelineDuration)}</span>
            <button ref={previewCloseButtonRef} className="speech-preview-modal-close" type="button" onClick={() => setPreviewModalOpen(false)}><span aria-hidden="true">×</span> Fermer</button>
          </div>
        </header>
        <div className="speech-preview-modal-content">
          <div className="speech-preview-modal-video">
            <div className="speech-stage speech-modal-stage">
              {sourceUrl ? <video ref={modalVideoRef} className="speech-video" src={sourceUrl} controls playsInline preload="metadata" onError={handleVideoError} onLoadedMetadata={readDuration} onTimeUpdate={handleVideoTimeUpdate}><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div className="speech-empty"><span>VOICE / CUT</span><p>La vidéo source et les propositions apparaîtront ici.</p></div>}
            </div>
            {!analysis ? <div className="speech-preview-hint"><strong>Ce que l’analyse vérifie</strong><span>voix confirmée · musique distinguée · bruit conservé si ambigu · plusieurs locuteurs regroupés</span></div> : null}
           </div>
          {analysis ? <div className="speech-preview-modal-timeline">
            <div className="speech-modal-segment-heading"><h3>Liste des segments</h3><span>{editableSegments.length} détectés</span></div>
             <SpeechTimeline analysis={analysis} duration={timelineDuration} segments={editableSegments} removalSegments={segmentsForRemoval} nonSpeechSegments={nonSpeechSegments} nonSpeechDuration={nonSpeechDuration} speechDuration={speechDuration} percentage={percentage} selectedId={selectedSegmentId} currentTime={currentTime} canSeek={Boolean(sourceUrl)} onSelect={selectSegment} onSetDecision={setSegmentReview} reviewApproved={reviewApproved} />
          </div> : <div className="speech-preview-modal-empty"><strong>La timeline apparaîtra après l’analyse.</strong><span>Fermez ce panneau pour choisir une vidéo et lancer l’analyse locale.</span></div>}
        </div>
        {analysis ? <footer className="speech-preview-modal-footer">
          <div className="speech-modal-footer-summary">
            <span>Segments détectés : <strong>{editableSegments.length}</strong></span>
            <i aria-hidden="true" />
             <span>Durée conservée estimée : <strong>{formatDuration(nonSpeechDuration)}</strong></span>
            <i aria-hidden="true" />
            <span>Confiance de sélection : <strong>{percentage}%</strong></span>
          </div>
          <div className="speech-preview-modal-footer-actions">
             <button className="secondary-button speech-modal-validate" type="button" onClick={() => setReviewApproved(true)} disabled={reviewApproved}>{reviewApproved ? "Propositions validées" : "Valider les propositions"}</button>
             <button className="primary-button speech-modal-export" type="button" onClick={() => void exportTimelinePack()} disabled={!reviewApproved || timelineExporting || serverState !== "ready"}>{timelineExporting ? "Création de l’export…" : selectedExportOption.buttonLabel}</button>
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

function SpeechProjectSaveNotice({ state, onRetry }: { state: SpeechProjectSaveState | null; onRetry: () => void }) {
  if (!state) return null;
  if (state.kind === "failed") {
    return <div className="speech-save-status is-error" role="alert">
      <span>Les dernières décisions ne sont pas confirmées comme enregistrées. {state.message}</span>
      <button className="secondary-button" type="button" onClick={onRetry}>Réessayer</button>
    </div>;
  }

  const message = state.kind === "pending"
    ? "Modifications en attente d’enregistrement…"
    : state.kind === "saving"
      ? "Enregistrement des décisions locales…"
      : "Décisions enregistrées localement.";
  return <p className="speech-save-status" role="status">{message}</p>;
}

function SpeechTimeline({ analysis, duration, segments, removalSegments, nonSpeechSegments, nonSpeechDuration, speechDuration, percentage, selectedId, currentTime, canSeek, onSelect, onSetDecision, reviewApproved }: { analysis: SpeechAnalysis; duration: number; segments: SpeechSegment[]; removalSegments: SpeechSegment[]; nonSpeechSegments: SpeechSegment[]; nonSpeechDuration: number; speechDuration: number; percentage: number; selectedId: string | null; currentTime: number; canSeek: boolean; onSelect: (index: number) => void; onSetDecision: (index: number, review: "remove" | "keep") => void; reviewApproved: boolean }) {
  const displayedPlayhead = Math.max(0, Math.min(currentTime, duration));
  return <div className="speech-analysis-result">
    <div className="speech-review-banner"><strong>Étape 6 · Validation des propositions</strong><span>Cette vue est un aperçu non modifiable. Les coupes, ajustements et l’export final se feront dans l’éditeur choisi.</span></div>
    <div className="speech-analysis-metrics"><span><strong>{segments.length}</strong> segment{segments.length > 1 ? "s" : ""} détecté{segments.length > 1 ? "s" : ""}</span><span><strong>{formatDuration(speechDuration)}</strong> à supprimer</span><span><strong>{percentage}%</strong> de parole sélectionnée</span></div>
    <div className="speech-review-summary"><span>Durée conservée estimée <strong>{formatDuration(nonSpeechDuration)}</strong></span><span>{reviewApproved ? "Décisions validées · export du pack autorisé" : canSeek ? "Choisissez un segment pour l’écouter et vérifier sa décision" : "Analyse prête à être vérifiée"}</span></div>
    <div className="speech-analysis-strip" aria-label="Aperçu non modifiable des segments détectés">
      <div className="speech-analysis-strip-heading"><strong>Aperçu des décisions</strong><span>Lecture seule · cliquez sur un segment pour l’écouter</span></div>
      <div className="speech-analysis-strip-ruler" aria-hidden="true"><span>0:00</span><span>{formatDuration(duration)}</span></div>
      <div className="speech-analysis-strip-track">
        <div className="speech-waveform" aria-hidden="true">
          {SPEECH_WAVEFORM_LEVELS.map((level, index) => {
            const time = ((index + 0.5) / SPEECH_WAVEFORM_LEVELS.length) * duration;
            const isSpeech = segments.some((segment) => time >= segment.start && time <= segment.end);
            return <i key={index} className={isSpeech ? "is-speech" : "is-kept"} style={{ left: `${(index / SPEECH_WAVEFORM_LEVELS.length) * 100}%`, height: `${Math.round(level * 86)}%` }} />;
          })}
        </div>
        {segments.map((segment, index) => <button key={segment.id || `speech-${segment.start}-${segment.end}-${index}`} type="button" disabled={!canSeek} className={`speech-segment ${segment.review === "keep" ? "is-kept" : ""} ${selectedId === segment.id ? "is-selected" : ""}`} style={{ left: `${(segment.start / duration) * 100}%`, width: `${Math.max(0.7, ((segment.end - segment.start) / duration) * 100)}%` }} title={`${formatDuration(segment.start)} → ${formatDuration(segment.end)}`} onClick={() => onSelect(index)} aria-label={`Segment ${index + 1}, ${segment.review === "keep" ? "conservé" : "à supprimer"}`} />)}
        <span className="speech-playhead" style={{ left: `${(displayedPlayhead / duration) * 100}%` }} aria-hidden="true"><i /></span>
      </div>
      <div className="speech-timeline-legend"><span><i className="speech-legend-speech" /> Proposition à supprimer</span><span><i className="speech-legend-kept" /> Passage conservé</span><span><i className="speech-legend-playhead" /> Position de lecture</span></div>
    </div>
    <div className="speech-segment-list">{segments.length ? segments.map((segment, index) => <div className={`speech-segment-row ${selectedId === segment.id ? "is-selected" : ""} ${segment.review === "keep" ? "is-kept" : ""}`} key={segment.id || `${segment.start}-${segment.end}-${index}`}><button className="speech-segment-row-main" type="button" onClick={() => onSelect(index)} disabled={!canSeek}><span className="speech-segment-number">{String(index + 1).padStart(2, "0")}</span><span><strong>{formatDuration(segment.start)} → {formatDuration(segment.end)}</strong><small>{segment.text || "Parole confirmée"}</small></span><b>{segment.review === "keep" ? "conservé" : segment.confidence ? `${segment.confidenceEstimated ? "≈" : ""}${Math.round(segment.confidence * 100)}%` : "confirmé"}</b></button><button className="speech-segment-decision" type="button" onClick={() => onSetDecision(index, segment.review === "keep" ? "remove" : "keep")} disabled={!canSeek}>{segment.review === "keep" ? "Remettre à supprimer" : "Conserver"}</button></div>) : <p className="speech-no-segments">Aucune parole confirmée. Kdenlive pourra être utilisé pour toute coupe complémentaire.</p>}</div>
    {analysis.warnings.map((warning) => <p className="speech-warning" key={warning}>i&nbsp; {warning}</p>)}
    {analysis.assistants?.length ? <div className="speech-assistant-reports" aria-label="Rapport des assistants">
      <strong>Rapport des assistants</strong>
      {analysis.assistants.map((report) => <div className={`speech-assistant-report ${report.status}`} key={report.key}><span><i aria-hidden="true" />{report.name}</span><small>{report.detail}</small></div>)}
    </div> : null}
    <p className="speech-result-note">{removalSegments.length} segment{removalSegments.length > 1 ? "s" : ""} seront proposés à la suppression et {nonSpeechSegments.length} partie{nonSpeechSegments.length > 1 ? "s" : ""} sans parole seront décrites dans les timelines. Le pack contiendra OTIO, XML Premiere 2023, EDL, un aperçu MP4 et un SRT.</p>
  </div>;
}

function SpeechToolbox() {
  return <section className="speech-toolbox" aria-labelledby="speech-toolbox-title">
    <div className="speech-toolbox-heading"><div><p className="eyebrow">OUTILS GRATUITS · AUTOMATISATION LOCALE</p><h2 id="speech-toolbox-title">Les contrôles exécutés avant l’export</h2><p>Ces outils restent locaux et sont utilisés par la chaîne d’analyse. Le pack peut ensuite être ouvert dans Kdenlive ou transmis à un autre éditeur.</p></div><span>0 € · local d’abord</span></div>
    <div className="speech-tool-grid">{RESEARCH_TOOLS.map((tool) => { const active = tool.status === "déjà utilisé" || tool.status === "intégré"; return <article className={`speech-tool-card ${active ? "is-active" : ""}`} key={tool.name}><div className="speech-tool-card-top"><span>{tool.category}</span><b className={`speech-tool-status ${active ? "active" : tool.status === "à ajouter" ? "next" : "later"}`}>{tool.status}</b></div><h3>{tool.name}</h3><p>{tool.description}</p><small>{tool.value}</small><a href={tool.url} target="_blank" rel="noreferrer">Voir la source officielle <span aria-hidden="true">↗</span></a></article>; })}</div>
    <div className="speech-toolbox-note"><strong>Politique automatique</strong><span>inaSpeechSegmenter + Silero VAD + whisper.cpp restent le moteur principal. MediaInfo et PySceneDetect sont appelés automatiquement quand ils sont disponibles. FFsubsync s’active uniquement lorsqu’un SRT/VTT de référence est fourni ; les autres outils manuels restent hors de cette page.</span></div>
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

function isNetworkError(reason: unknown): boolean {
  if (!(reason instanceof Error)) return false;
  return reason.name === "AbortError" || /failed to fetch|networkerror|load failed/i.test(reason.message);
}

function formatSpeechError(reason: unknown, fallback: string): string {
  if (isNetworkError(reason)) return SPEECH_SERVER_UNAVAILABLE;
  return reason instanceof Error ? reason.message : fallback;
}
