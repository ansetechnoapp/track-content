"use client";

import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { createToolRun } from "../domain/tools-workspace";
import { readableErrorMessage } from "../domain/errors";
import { AUDIO_PIPELINE_STATE_LABELS } from "../domain/audacity-pipeline";
import { useAudioPipelineStatusQuery, useCreateToolsArtifactMutation } from "../store/api";
import { useAppDispatch } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";
import { StudioContextBarSurface } from "./studio-context-bar";
import ToolsQueryError from "./tools-query-error";

type VoiceSource = "generated" | "recorded";
type VoicePace = "normal" | "calm" | "fast";
type VoiceHum = "auto" | "off" | "50" | "60";
type VoiceStatus = "idle" | "processing" | "ready" | "error";
type TtsVoice = "male" | "female" | "henri";
type TtsLanguage = "auto" | "fr" | "en" | "es" | "it" | "de" | "pt";
type TtsStatus = "idle" | "processing" | "ready" | "error";
type VoiceFlow = "choose" | "generate" | "polish" | "audacity";
type TtsSettings = {
  rate: number;
  pitch: number;
  volume: number;
  bass: number;
  presence: number;
  brilliance: number;
};
type TtsProfileValue = "natural" | "warm" | "clear" | "dynamic";
type TtsBatchStatus = "processing" | "ready" | "error";
type TtsBatchEntry = {
  batchId: string;
  profileValue: TtsProfileValue;
  profileLabel: string;
  profileNote: string;
  settings: TtsSettings;
  status: TtsBatchStatus;
  result: TtsResult | null;
  error: string | null;
  inputVersion: number;
};

type VolumeAnalysis = {
  maxVolumeDb: number | null;
  meanVolumeDb: number | null;
  clippingLikely?: boolean;
};

type VoiceReport = {
  source: VoiceSource;
  pace: VoicePace;
  hum?: { requested: VoiceHum; applied: string };
  analysis?: { before?: VolumeAnalysis; after?: VolumeAnalysis };
  coverage?: { deClick?: string; deClip?: string; deHum?: string; voiceDeNoise?: string; deReverb?: string };
  notes?: string[];
  limitations?: string[];
};

type VoiceResult = {
  jobId: string;
  audioUrl: string;
  reportUrl: string;
  report: VoiceReport;
  subtitleUrl?: string;
  subtitleDownloadName?: string;
  wordCues?: WordCue[];
  wordTimingAudit?: WordTimingAudit;
  sync?: { ttsJobId: string; audioDurationSeconds?: number; durationDeltaSeconds?: number };
  syncSkipped?: { reason: string; message: string };
};

type WordCue = { index: number; text: string; startUs: number; durationUs: number };
type WordTimingAudit = { cueCount: number; firstStartSeconds: number; lastEndSeconds: number; pauseSeconds: number; syncMode: string };

type TtsResult = {
  jobId: string;
  audioUrl: string;
  downloadName: string;
  voice: TtsVoice;
  voiceLabel: string;
  language: Exclude<TtsLanguage, "auto">;
  languageLabel: string;
  languageConfidence: "high" | "medium" | "low" | "manual";
  languageSource: "auto" | "manual";
  characterCount: number;
  textAudit: {
    characterCount: number;
    wordCount: number;
    paragraphCount: number;
    textHash: string;
  };
  audioAudit: {
    byteCount: number;
    durationSeconds: number;
  };
  wordCues: WordCue[];
  wordTimingAudit: WordTimingAudit;
  subtitleUrl: string;
  subtitleDownloadName: string;
  settings?: TtsSettings;
  syncSkipped?: { reason: string; message: string };
};

type VoicePolishPanelProps = {
  embedded?: boolean;
  studioProjectId?: string;
  studioProjectTitle?: string;
  linkedCapcutDraftId?: string;
  onReplaceCapcutDraft?: (previousDraftId: string, nextDraftId: string, label: string, projectPath?: string) => Promise<void>;
  onOpenAudioCockpit?: () => void;
};

const SPEECH_SERVER = "http://127.0.0.1:8789";
const MAX_INPUT_BYTES = 100 * 1024 * 1024;
const MAX_TTS_CHARACTERS = 20000;
const LOCAL_HEALTH_TIMEOUT_MS = 8000;
const TTS_GENERATION_TIMEOUT_MS = 5 * 60 * 1000 + 15000;
const TTS_VOICES: Array<{ value: TtsVoice; label: string; note: string }> = [
  { value: "male", label: "Masculine", note: "voix masculine · Rémy en français · paire native selon la langue" },
  { value: "female", label: "Féminine", note: "voix féminine · Vivienne en français · paire native selon la langue" },
  { value: "henri", label: "Henri", note: "voix masculine · Henri · option française supplémentaire" },
];
const TTS_LANGUAGES: Array<{ value: TtsLanguage; label: string }> = [
  { value: "auto", label: "Détection automatique" },
  { value: "fr", label: "Français (France)" },
  { value: "en", label: "English (United States)" },
  { value: "es", label: "Español (España)" },
  { value: "it", label: "Italiano (Italia)" },
  { value: "de", label: "Deutsch (Deutschland)" },
  { value: "pt", label: "Português (Brasil)" },
];
const DEFAULT_TTS_SETTINGS: TtsSettings = { rate: 2, pitch: 0, volume: 0, bass: 0, presence: 0, brilliance: 0 };

async function fetchLocalHealth<T>(url: string): Promise<{ ok: boolean; payload: T | null }> {
  const controller = new AbortController();
  const timeoutId = window.setTimeout(() => controller.abort(), LOCAL_HEALTH_TIMEOUT_MS);
  try {
    const response = await fetch(url, { cache: "no-store", signal: controller.signal });
    return { ok: response.ok, payload: await response.json().catch(() => null) as T | null };
  } finally {
    window.clearTimeout(timeoutId);
  }
}

const TTS_PRESETS: Array<{ value: TtsProfileValue; label: string; note: string; settings: TtsSettings }> = [
  { value: "natural", label: "Naturelle", note: "équilibre d’origine", settings: DEFAULT_TTS_SETTINGS },
  { value: "warm", label: "Chaleureuse", note: "plus grave et douce", settings: { rate: 0, pitch: -4, volume: 0, bass: 3, presence: -1, brilliance: -2 } },
  { value: "clear", label: "Claire", note: "diction plus présente", settings: { rate: 2, pitch: 2, volume: 0, bass: -1, presence: 3, brilliance: 2 } },
  { value: "dynamic", label: "Dynamique", note: "rythme plus énergique", settings: { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 } },
];
function formatTtsSetting(value: number, unit: string) {
  return `${value > 0 ? "+" : ""}${value} ${unit}`;
}

export default function VoicePolishPanel({ embedded = false, studioProjectId = "", studioProjectTitle = "", linkedCapcutDraftId = "", onReplaceCapcutDraft, onOpenAudioCockpit }: VoicePolishPanelProps = {}) {
  const dispatch = useAppDispatch();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const [flow, setFlow] = useState<VoiceFlow>("choose");
  const [file, setFile] = useState<File | null>(null);
  const [source, setSource] = useState<VoiceSource>("generated");
  const [pace, setPace] = useState<VoicePace>("normal");
  const [hum, setHum] = useState<VoiceHum>("auto");
  const [declip, setDeclip] = useState(false);
  const [inputUrl, setInputUrl] = useState<string | null>(null);
  const [status, setStatus] = useState<VoiceStatus>("idle");
  const [result, setResult] = useState<VoiceResult | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [voiceServerState, setVoiceServerState] = useState<"checking" | "ready" | "offline">("checking");
  const [ttsText, setTtsText] = useState("");
  const [ttsVoice, setTtsVoice] = useState<TtsVoice>("male");
  const [ttsLanguage, setTtsLanguage] = useState<TtsLanguage>("auto");
  const [ttsStatus, setTtsStatus] = useState<TtsStatus>("idle");
  const [ttsBatches, setTtsBatches] = useState<TtsBatchEntry[]>([]);
  const [ttsBatchWordIndexes, setTtsBatchWordIndexes] = useState<Record<string, number>>({});
  const [ttsInputVersion, setTtsInputVersion] = useState(0);
  const [polishedSource, setPolishedSource] = useState<{ entryKey: string; jobId: string; profileLabel: string } | null>(null);
  const [groupPlaying, setGroupPlaying] = useState(false);
  const [ttsMessage, setTtsMessage] = useState<string | null>(null);
  const [ttsEngineState, setTtsEngineState] = useState<"checking" | "ready" | "offline" | "outdated">("checking");
  const [loadingGeneratedVoice, setLoadingGeneratedVoice] = useState(false);
  const [downloadingAudio, setDownloadingAudio] = useState(false);
  const [healthCheckAttempt, setHealthCheckAttempt] = useState(0);
  const [capcutSyncStatus, setCapcutSyncStatus] = useState<"idle" | "processing" | "ready" | "error">("idle");
  const [capcutSyncMessage, setCapcutSyncMessage] = useState<string | null>(null);
  const [capcutSyncResult, setCapcutSyncResult] = useState<{ draftId: string; projectPath: string; timelineCount: number; textSegmentCount: number } | null>(null);
  const [capcutOperationId, setCapcutOperationId] = useState("");
  const [capcutOffsetSeconds, setCapcutOffsetSeconds] = useState(0);
  const groupAudioRefs = useRef(new Map<string, HTMLAudioElement | null>());
  const groupPlaybackActiveRef = useRef(false);
  const groupPlaybackFailuresRef = useRef(new Set<string>());

  useEffect(() => {
    let cancelled = false;
    fetchLocalHealth<{ ready?: boolean }>(`${SPEECH_SERVER}/api/speech/voice-polish/health`)
      .then(({ ok, payload }) => { if (!cancelled) setVoiceServerState(ok && payload?.ready ? "ready" : "offline"); })
      .catch(() => { if (!cancelled) setVoiceServerState("offline"); });
    return () => { cancelled = true; };
  }, [healthCheckAttempt]);

  useEffect(() => {
    let cancelled = false;
    fetchLocalHealth<{ ready?: boolean; supportsFullTextAudit?: boolean; supportsWordTiming?: boolean }>(`${SPEECH_SERVER}/api/speech/tts/health`)
      .then(({ ok, payload }) => { if (!cancelled) setTtsEngineState(ok && payload?.ready ? payload.supportsFullTextAudit && payload.supportsWordTiming ? "ready" : "outdated" : "offline"); })
      .catch(() => { if (!cancelled) setTtsEngineState("offline"); });
    return () => { cancelled = true; };
  }, [healthCheckAttempt]);

  useEffect(() => () => {
    if (inputUrl?.startsWith("blob:")) URL.revokeObjectURL(inputUrl);
  }, [inputUrl]);

  const outputUrl = result ? `${SPEECH_SERVER}${result.audioUrl}` : null;
  // Le serveur normalise \r\n en \n avant ses audits ; le client doit compter et
  // hacher exactement la même chaîne ou l’audit complet rejette les quatre profils.
  const ttsCharacterCount = [...ttsText.replace(/\r\n/g, "\n")].length;
  const downloadName = useMemo(() => `${file?.name.replace(/\.[^.]+$/, "") || "voix"}-propre.wav`, [file]);
  const canProcess = Boolean(file) && voiceServerState === "ready" && status !== "processing";
  const ttsBusy = ttsStatus === "processing";
  const hasValidTtsText = Boolean(ttsText.trim()) && ttsCharacterCount <= MAX_TTS_CHARACTERS;
  const canGenerateTts = hasValidTtsText && ttsEngineState === "ready" && !ttsBusy;
  const ttsReadyCount = ttsBatches.filter((entry) => entry.status === "ready" && entry.result).length;
  const latestBatchId = ttsBatches[0]?.batchId ?? "";
  const latestBatchReadyCount = ttsBatches.filter((entry) => entry.batchId === latestBatchId && entry.status === "ready" && entry.result).length;
  const staleBatchCount = ttsBatches.filter((entry) => entry.inputVersion !== ttsInputVersion).length;
  const ttsFlowStatus = ttsBusy ? "creating" : ttsStatus === "error" ? "error" : ttsReadyCount ? "ready" : "";
  const ttsFlowLabel = ttsBusy ? "GÉNÉRATION PARALLÈLE" : latestBatchReadyCount ? `${latestBatchReadyCount} ${latestBatchReadyCount > 1 ? "VERSIONS" : "VERSION"} PRÊTE${latestBatchReadyCount > 1 ? "S" : ""}` : ttsStatus === "error" ? "À VÉRIFIER" : "EN ATTENTE";

  const syncBatchWord = useCallback((entry: TtsBatchEntry) => {
    const element = groupAudioRefs.current.get(ttsEntryKey(entry));
    if (!entry.result || !element) return;
    const currentUs = element.currentTime * 1_000_000;
    const index = entry.result.wordCues.findIndex((cue) => currentUs >= cue.startUs && currentUs < cue.startUs + cue.durationUs);
    setTtsBatchWordIndexes((previous) => (previous[ttsEntryKey(entry)] === index ? previous : { ...previous, [ttsEntryKey(entry)]: index }));
  }, []);

  function replaceVoiceFile(nextFile: File | null, options: { keepPolishedSource?: boolean } = {}) {
    if (inputUrl?.startsWith("blob:")) URL.revokeObjectURL(inputUrl);
    setFile(nextFile);
    setInputUrl(nextFile ? URL.createObjectURL(nextFile) : null);
    setResult(null);
    setStatus("idle");
    setMessage(null);
    setCapcutOperationId("");
    setCapcutSyncResult(null);
    setCapcutSyncStatus("idle");
    setCapcutSyncMessage(null);
    if (!options.keepPolishedSource) setPolishedSource(null);
  }

  function chooseGenerate() {
    setFlow("generate");
    setMessage(null);
  }

  function chooseImport() {
    replaceVoiceFile(null);
    setSource("recorded");
    setFlow("polish");
  }

  function chooseAudacity() {
    setFlow("audacity");
    setMessage(null);
  }

  function returnToChoice() {
    setFlow("choose");
    setMessage(null);
  }

  function selectAudio(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] || null;
    if (!nextFile) {
      replaceVoiceFile(null);
      return;
    }
    if (nextFile.size > MAX_INPUT_BYTES) {
      replaceVoiceFile(null);
      setStatus("error");
      setMessage("La voix doit faire moins de 100 Mo.");
      event.target.value = "";
      return;
    }
    replaceVoiceFile(nextFile);
    setSource("recorded");
    setFlow("polish");
  }

  async function processVoice(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault();
    if (!file) {
      setMessage("Choisis un fichier audio avant le traitement.");
      return;
    }
    setStatus("processing");
    setResult(null);
    setMessage(null);
    setCapcutOperationId("");
    setCapcutSyncResult(null);
    setCapcutSyncStatus("idle");
    setCapcutSyncMessage(null);
    const operation = createToolRun(
      "voice",
      { projectId: studioProjectId, draftId: linkedCapcutDraftId },
      [`${file.name}:${file.size}:${file.lastModified}`],
      { action: "polish", source, pace, hum: source === "recorded" ? hum : "off", declip },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const formData = new FormData();
      formData.set("audio", file);
      formData.set("source", source);
      formData.set("pace", pace);
      formData.set("hum", source === "recorded" ? hum : "off");
      formData.set("declip", String(declip));
      if (source === "generated" && polishedSource?.jobId) formData.set("ttsJobId", polishedSource.jobId);
      const response = await fetch(`${SPEECH_SERVER}/api/speech/voice-polish`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as Partial<VoiceResult> & { error?: string } | null;
      if (!response.ok || !payload?.jobId || !payload.audioUrl || !payload.reportUrl || !payload.report) throw new Error(payload?.error || "Le traitement vocal a échoué.");
      setResult(payload as VoiceResult);
      let persisted = false;
      try {
        const artifact = await createToolsArtifact({
          projectId: studioProjectId,
          toolId: "voice",
          name: `${file.name.replace(/\.[^.]+$/, "") || "voix"}-rapport.json`,
          kind: "report",
          mimeType: "application/json",
          data: payload,
          metadata: { action: "polish", sourceName: file.name, jobId: payload.jobId },
          artifactId: operation.operationId + "-result",
        }).unwrap();
        dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { jobId: payload.jobId, persisted: true }, updatedAt: new Date().toISOString() }));
        persisted = true;
      } catch {
        dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { jobId: payload.jobId, persisted: false }, nextAction: "Télécharger la voix et relancer l’enregistrement local.", updatedAt: new Date().toISOString() }));
      }
      setStatus("ready");
      setMessage(`Voix nettoyée localement${persisted ? " et rapport conservé" : " ; télécharge le résultat avant de fermer"}. Écoute l’avant / après avant de l’utiliser dans le rendu final.`);
    } catch (reason) {
      setStatus("error");
      setMessage(reason instanceof Error ? reason.message : "Le traitement vocal a échoué.");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: reason instanceof Error ? reason.message : "Le traitement vocal a échoué.", updatedAt: new Date().toISOString() }));
    }
  }

  function resetTtsValidation() {
    setTtsStatus("idle");
    setTtsMessage(null);
    setTtsInputVersion((version) => version + 1);
  }

  async function requestTts(text: string, timeoutMs: number, settings: TtsSettings): Promise<TtsResult> {
    const controller = new AbortController();
    const timeoutId = window.setTimeout(() => controller.abort(), timeoutMs);
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/speech/tts`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text, voice: ttsVoice, language: ttsLanguage, settings }),
        signal: controller.signal,
      });
      const payload = await response.json().catch(() => null) as Partial<TtsResult> & { error?: string } | null;
      if (!response.ok || !payload?.jobId || !payload.audioUrl || !payload.downloadName || !payload.languageLabel || !payload.textAudit || !payload.audioAudit || !Array.isArray(payload.wordCues) || !payload.subtitleUrl || !payload.subtitleDownloadName || !payload.wordTimingAudit) {
        throw new Error(payload?.error || "La génération de la narration a échoué.");
      }
      const expectedCharacterCount = [...text].length;
      const expectedWordCount = text.match(/\S+/gu)?.filter((token) => /[\p{L}\p{N}]/u.test(token)).length || 0;
      const expectedParagraphCount = text.split(/\n+/u).filter((paragraph) => paragraph.trim()).length;
      const expectedTextHash = await hashTtsText(text);
      const hashMismatch = expectedTextHash !== null && payload.textAudit.textHash !== expectedTextHash;
      if (payload.textAudit.characterCount !== expectedCharacterCount || payload.textAudit.wordCount !== expectedWordCount || payload.textAudit.paragraphCount !== expectedParagraphCount || hashMismatch) {
        throw new Error("L’audit du texte complet ne correspond pas au texte envoyé. La narration n’est pas validée.");
      }
      let previousCueEndUs = 0;
      let cueSequenceValid = payload.wordCues.length === expectedWordCount;
      for (const cue of payload.wordCues) {
        const startUs = Number(cue?.startUs);
        const durationUs = Number(cue?.durationUs);
        const endUs = startUs + durationUs;
        if (!Number.isSafeInteger(startUs) || !Number.isSafeInteger(durationUs) || !Number.isSafeInteger(endUs) || startUs < previousCueEndUs || durationUs <= 0) {
          cueSequenceValid = false;
          break;
        }
        previousCueEndUs = endUs;
      }
      if (!cueSequenceValid || payload.wordTimingAudit.cueCount !== expectedWordCount) {
        throw new Error("L’audit mot par mot ne couvre pas exactement le texte envoyé. La narration n’est pas validée.");
      }
      if (!Number.isSafeInteger(payload.audioAudit.byteCount) || payload.audioAudit.byteCount <= 0 || !Number.isFinite(payload.audioAudit.durationSeconds) || payload.audioAudit.durationSeconds <= 0) {
        throw new Error("Le fichier audio complet est vide ou illisible. La narration n’est pas validée.");
      }
      return payload as TtsResult;
    } catch (reason) {
      if (reason instanceof DOMException && reason.name === "AbortError") {
        throw new Error("Le serveur vocal n’a pas répondu à temps. Vérifie qu’il est démarré, puis réessaie.");
      }
      throw reason;
    } finally {
      window.clearTimeout(timeoutId);
    }
  }

  async function hashTtsText(text: string): Promise<string | null> {
    if (!window.crypto?.subtle) return null;
    try {
      const digest = await window.crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
      return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
    } catch {
      return null;
    }
  }

  async function downloadAudioFile(url: string, name: string) {
    if (downloadingAudio) return;
    setDownloadingAudio(true);
    try {
      const response = await fetch(url, { cache: "no-store" });
      if (!response.ok) throw new Error("Le fichier audio est introuvable. Génère-le à nouveau.");
      const blob = await response.blob();
      const objectUrl = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = objectUrl;
      link.download = name;
      link.rel = "noopener";
      document.body.appendChild(link);
      link.click();
      link.remove();
      window.setTimeout(() => URL.revokeObjectURL(objectUrl), 0);
    } finally {
      setDownloadingAudio(false);
    }
  }

  function ttsEntryAudioUrl(entry: TtsBatchEntry): string {
    return entry.result ? `${SPEECH_SERVER}${entry.result.audioUrl}` : "";
  }

  function isStaleEntry(entry: TtsBatchEntry): boolean {
    return entry.inputVersion !== ttsInputVersion;
  }

  function profiledDownloadName(entry: TtsBatchEntry): string {
    const base = entry.result?.downloadName || "narration.mp3";
    return base.replace(/(\.[^./]+)$/, `-${entry.profileValue}$1`);
  }

  function profiledSubtitleName(entry: TtsBatchEntry): string {
    const base = entry.result?.subtitleDownloadName || "narration-mot-par-mot.srt";
    return base.replace(/(\.[^./]+)$/, `-${entry.profileValue}$1`);
  }

  async function downloadBatchAudio(entry: TtsBatchEntry) {
    if (!entry.result || !ttsEntryAudioUrl(entry)) return;
    try {
      await downloadAudioFile(ttsEntryAudioUrl(entry), profiledDownloadName(entry));
      setTtsMessage(`La narration « ${entry.profileLabel} » a été exportée sur ton appareil.`);
    } catch (reason) {
      setTtsStatus("error");
      setTtsMessage(reason instanceof Error ? reason.message : "L’export de la narration a échoué.");
    }
  }

  async function downloadBatchSubtitles(entry: TtsBatchEntry) {
    if (!entry.result) return;
    try {
      await downloadAudioFile(`${SPEECH_SERVER}${entry.result.subtitleUrl}`, profiledSubtitleName(entry));
      setTtsMessage(`Les sous-titres mot par mot de « ${entry.profileLabel} » ont été exportés.`);
    } catch (reason) {
      setTtsStatus("error");
      setTtsMessage(reason instanceof Error ? reason.message : "L’export des sous-titres a échoué.");
    }
  }

  function registerGroupAudio(entry: TtsBatchEntry, element: HTMLAudioElement | null) {
    if (!element) {
      groupAudioRefs.current.delete(ttsEntryKey(entry));
      return;
    }
    groupAudioRefs.current.set(ttsEntryKey(entry), element);
  }

  function startGroupPlayback() {
    const latestBatchId = ttsBatches[0]?.batchId;
    const elements = ttsBatches
      .filter((entry) => entry.batchId === latestBatchId && entry.status === "ready" && entry.result)
      .map((entry) => groupAudioRefs.current.get(ttsEntryKey(entry)))
      .filter((element): element is HTMLAudioElement => Boolean(element));
    if (!elements.length) return;
    // Les quatre événements « play » déclenchés ici passent par handleCardPlayAudio :
    // ce marqueur évite qu’ils effacent l’état groupé juste après son activation.
    groupPlaybackActiveRef.current = true;
    groupPlaybackFailuresRef.current.clear();
    setGroupPlaying(true);
    setTtsMessage("Lecture groupée : les quatre versions démarrent en même temps. Utilise « Arrêt groupé » pour tout couper.");
    for (const entry of ttsBatches) {
      if (entry.batchId !== latestBatchId || entry.status !== "ready" || !entry.result) continue;
      const element = groupAudioRefs.current.get(ttsEntryKey(entry));
      if (!element) continue;
      element.currentTime = 0;
      void element.play().catch(() => {
        groupPlaybackFailuresRef.current.add(ttsEntryKey(entry));
        evaluateGroupState();
      });
    }
  }

  // Un seul endroit décide si la lecture groupée est terminée : un élément qui
  // démarre lentement (mise en mémoire tampon, readyState bas) reste compté
  // comme membre du groupe jusqu’à ce qu’il joue, se termine ou échoue.
  function evaluateGroupState() {
    if (!groupPlaybackActiveRef.current) return;
    const latestBatchId = ttsBatches[0]?.batchId;
    const stillGrouped = [...groupAudioRefs.current.entries()].some(([key, element]) => {
      if (!element || !key.startsWith(`${latestBatchId}:`) || !element.src) return false;
      if (groupPlaybackFailuresRef.current.has(key)) return false;
      const entryByKey = ttsBatches.find((item) => ttsEntryKey(item) === key);
      if (entryByKey?.status !== "ready") return false;
      if (!element.paused && !element.ended) return true;
      return !element.ended && !element.error && element.readyState < 3;
    });
    if (!stillGrouped) {
      groupPlaybackActiveRef.current = false;
      setGroupPlaying(false);
    }
  }

  function handleCardPlayAudio() {
    if (groupPlaybackActiveRef.current) return;
    setGroupPlaying(false);
    setTtsMessage("Lecture mot par mot : un seul mot reste visible pendant sa prononciation.");
  }

  function handleGroupElementEnded(entry: TtsBatchEntry) {
    syncBatchWord(entry);
    evaluateGroupState();
  }

  function stopGroupPlayback() {
    for (const element of groupAudioRefs.current.values()) {
      if (!element) continue;
      element.pause();
      element.currentTime = 0;
    }
    groupPlaybackActiveRef.current = false;
    groupPlaybackFailuresRef.current.clear();
    setGroupPlaying(false);
    setTtsBatchWordIndexes({});
    setTtsMessage("Lecture groupée arrêtée. Les versions générées restent disponibles dans leurs lecteurs.");
  }

  async function downloadPolishedSubtitles() {
    if (!result?.subtitleUrl) return;
    try {
      await downloadAudioFile(`${SPEECH_SERVER}${result.subtitleUrl}`, result.subtitleDownloadName || "narration-mot-par-mot.srt");
      setMessage("Les sous-titres mot par mot ont été exportés.");
    } catch (reason) {
      setStatus("error");
      setMessage(reason instanceof Error ? reason.message : "L’export des sous-titres a échoué.");
    }
  }

  async function addVoiceToCapcut() {
    if (!result?.wordCues?.length || !result.jobId || !linkedCapcutDraftId || !studioProjectTitle) {
      setCapcutSyncStatus("error");
      setCapcutSyncMessage("Sélectionne d’abord un projet CapCut lié au projet Studio et conserve la cadence normale pour synchroniser les mots.");
      return;
    }
    setCapcutSyncStatus("processing");
    setCapcutSyncMessage(null);
    try {
      const body = JSON.stringify({ title: studioProjectTitle, voiceJobId: result.jobId, offsetSeconds: capcutOffsetSeconds, audioDurationSeconds: result.sync?.audioDurationSeconds || 0, ...(capcutOperationId ? { operationId: capcutOperationId } : {}) });
      const preflightResponse = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(linkedCapcutDraftId)}/voice-sync/preflight`, { method: "POST", headers: { "Content-Type": "application/json" }, body });
      const preflight = await preflightResponse.json().catch(() => null) as { operationId?: string; error?: string } | null;
      if (!preflightResponse.ok || !preflight?.operationId) throw new Error(preflight?.error || "La préparation CapCut a échoué.");
      setCapcutOperationId(preflight.operationId);
      const applyResponse = await fetch(`${SPEECH_SERVER}/api/capcut/control/projects/${encodeURIComponent(linkedCapcutDraftId)}/voice-sync/apply`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ title: studioProjectTitle, voiceJobId: result.jobId, offsetSeconds: capcutOffsetSeconds, audioDurationSeconds: result.sync?.audioDurationSeconds || 0, operationId: preflight.operationId }) });
      const applied = await applyResponse.json().catch(() => null) as { result?: { draftId?: string; projectPath?: string; audit?: { ok?: boolean; timelineCount?: number; textSegmentCount?: number } }; error?: string } | null;
      if (!applyResponse.ok || !applied?.result?.draftId || !applied.result.projectPath || applied.result.audit?.ok !== true) throw new Error(applied?.error || "L’audit CapCut n’a pas validé la copie créée.");
      setCapcutSyncResult({ draftId: applied.result.draftId, projectPath: applied.result.projectPath, timelineCount: applied.result.audit.timelineCount || 0, textSegmentCount: applied.result.audit.textSegmentCount || 0 });
      if (onReplaceCapcutDraft) await onReplaceCapcutDraft(linkedCapcutDraftId, applied.result.draftId, studioProjectTitle, applied.result.projectPath);
      setCapcutOperationId("");
      setCapcutSyncStatus("ready");
      setCapcutSyncMessage("Copie CapCut sûre créée : voix propre et un mot à la fois ajoutés, projet original protégé.");
    } catch (reason) {
      setCapcutSyncStatus("error");
      setCapcutSyncMessage(reason instanceof Error ? reason.message : "L’ajout CapCut a échoué.");
    }
  }

  async function downloadPolishedAudio() {
    if (!outputUrl) return;
    try {
      await downloadAudioFile(outputUrl, downloadName);
      setMessage("La voix propre a été exportée sur ton appareil.");
    } catch (reason) {
      setMessage(reason instanceof Error ? reason.message : "L’export de la voix propre a échoué.");
      setStatus("error");
    }
  }

  async function generateAllVoiceProfiles(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault();
    // Même normalisation que le serveur (\r\n → \n) : le hachage et les compteurs
    // envoyés doivent correspondre octet pour octet à ce que le serveur audite.
    const text = ttsText.replace(/\r\n/g, "\n").trim();
    if (!text) {
      setTtsStatus("error");
      setTtsMessage("Colle un texte avant de générer la voix.");
      return;
    }
    if (ttsCharacterCount > MAX_TTS_CHARACTERS) {
      setTtsStatus("error");
      setTtsMessage(`Le texte doit faire moins de ${MAX_TTS_CHARACTERS.toLocaleString("fr-FR")} caractères.`);
      return;
    }
    setTtsStatus("processing");
    setTtsMessage(null);
    const textFingerprint = await hashTtsText(text) || `text:${text.length}`;
    const batchId = `batch-${crypto.randomUUID()}`;
    const entries: TtsBatchEntry[] = TTS_PRESETS.map((preset) => ({
      batchId,
      profileValue: preset.value,
      profileLabel: preset.label,
      profileNote: preset.note,
      settings: { ...preset.settings },
      status: "processing" as TtsBatchStatus,
      result: null,
      error: null,
      inputVersion: ttsInputVersion,
    }));
    setTtsBatches((previous) => [...entries, ...previous]);
    const failures: string[] = [];
    await Promise.all(entries.map(async (entry) => {
      const operation = createToolRun(
        "voice",
        { projectId: studioProjectId, draftId: linkedCapcutDraftId },
        [textFingerprint],
        { action: "tts", profile: entry.profileValue, voice: ttsVoice, language: ttsLanguage, settings: JSON.stringify(entry.settings) },
      );
      dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
      try {
        const payload = await requestTts(text, TTS_GENERATION_TIMEOUT_MS, entry.settings);
        setTtsBatches((previous) => previous.map((item) => item.batchId === entry.batchId && item.profileValue === entry.profileValue ? { ...item, status: "ready" as TtsBatchStatus, result: payload, error: null } : item));
        try {
          const artifact = await createToolsArtifact({
            projectId: studioProjectId,
            toolId: "voice",
            name: `${payload.downloadName.replace(/\.[^.]+$/, "") || "narration"}-${entry.profileValue}-rapport.json`,
            kind: "report",
            mimeType: "application/json",
            data: payload,
            prompt: text,
            metadata: { action: "tts", jobId: payload.jobId, profile: entry.profileLabel, voice: payload.voiceLabel, language: payload.languageLabel },
            artifactId: operation.operationId + "-result",
          }).unwrap();
          dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { jobId: payload.jobId, persisted: true, profile: entry.profileValue }, updatedAt: new Date().toISOString() }));
        } catch {
          dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { jobId: payload.jobId, persisted: false, profile: entry.profileValue }, nextAction: "Télécharge l’audio et les sous-titres avant de fermer.", updatedAt: new Date().toISOString() }));
        }
      } catch (reason) {
        const reasonMessage = reason instanceof Error ? reason.message : "La génération de la narration a échoué.";
        setTtsBatches((previous) => previous.map((item) => item.batchId === entry.batchId && item.profileValue === entry.profileValue ? { ...item, status: "error" as TtsBatchStatus, error: reasonMessage } : item));
        failures.push(`${entry.profileLabel} : ${reasonMessage}`);
        dispatch(toolRunUpserted({ ...operation, status: "failed", error: reasonMessage, updatedAt: new Date().toISOString() }));
      }
    }));
    if (failures.length === TTS_PRESETS.length) {
      setTtsStatus("error");
      setTtsMessage(`Aucune version n’a été générée. ${failures[0]}`);
      return;
    }
    setTtsStatus("ready");
    const failureNote = failures.length ? ` Versions en échec : ${failures.join(" · ")}.` : "";
    setTtsMessage(`Les quatre profils ont été générés séparément avec le même texte, la même langue et la même voix.${failureNote} Compare-les avec les quatre lecteurs côte à côte.`);
  }

  async function prepareEntryForPolish(entry: TtsBatchEntry) {
    if (!entry.result || !ttsEntryAudioUrl(entry)) return;
    setLoadingGeneratedVoice(true);
    setTtsMessage(null);
    try {
      const response = await fetch(ttsEntryAudioUrl(entry), { cache: "no-store" });
      if (!response.ok) throw new Error("La narration générée est introuvable. Génère-la à nouveau.");
      const blob = await response.blob();
      const generatedFile = new File([blob], profiledDownloadName(entry), { type: blob.type || "audio/mpeg" });
      replaceVoiceFile(generatedFile, { keepPolishedSource: true });
      setSource("generated");
      setFlow("polish");
      setPolishedSource({ entryKey: ttsEntryKey(entry), jobId: entry.result.jobId, profileLabel: entry.profileLabel });
      setMessage(`Version « ${entry.profileLabel} » chargée. Nettoie-la maintenant avant le rendu final.`);
    } catch (reason) {
      setTtsStatus("error");
      setTtsMessage(reason instanceof Error ? reason.message : "La narration générée ne peut pas être préparée pour le nettoyage.");
    } finally {
      setLoadingGeneratedVoice(false);
    }
  }

  return <section className={`ccs-voice-panel ${embedded ? "ccs-voice-embedded" : ""}`} aria-labelledby="ccs-voice-title">
    {embedded ? <StudioContextBarSurface surface="tool:voice">
      <span className="studio-contextbar-label"><small>PARCOURS VOIX OFF</small><strong>{flow === "choose" ? "Choisir une source" : flow === "generate" ? "Générer une voix" : "Nettoyer avant le rendu"}</strong></span>
      <div className="studio-contextbar-linear studio-contextbar-grow">
        <span className="studio-contextbar-step">1</span><button type="button" className={`studio-contextbar-action ${flow === "choose" ? "studio-contextbar-primary" : ""}`} onClick={returnToChoice}>Choisir</button>
        <span className="studio-contextbar-arrow" aria-hidden="true">→</span>
        <span className="studio-contextbar-step">2</span><span className="studio-contextbar-action studio-contextbar-quiet">{flow === "generate" ? "Générer" : flow === "polish" ? "Nettoyer" : "Générer / importer"}</span>
      </div>
      <span className="studio-contextbar-spacer" />
      <span className="studio-contextbar-note">{flow === "polish" && file ? file.name : flow === "generate" ? "Texte vers voix" : "Une seule étape à la fois"}</span>
    </StudioContextBarSurface> : null}
    <div className="ccs-voice-heading"><div><p className="ccs-eyebrow">MODULE LOCAL · VOIX OFF</p><h1 id="ccs-voice-title">Préparer une voix pour le rendu.</h1><p>Choisis d’abord une seule source : générer une voix à partir d’un texte ou importer une voix existante à nettoyer.</p></div><span className={`ccs-inline-state ${ttsBusy || status === "processing" ? "creating" : ttsStatus === "ready" || status === "ready" ? "ready" : ttsStatus === "error" || status === "error" ? "error" : ""}`}>{flow === "choose" ? "CHOIX À FAIRE" : ttsStatus === "processing" ? "GÉNÉRATION PARALLÈLE" : status === "processing" ? "TRAITEMENT" : ttsStatus === "ready" ? "TEXTE INTÉGRAL PRÊT" : status === "ready" ? "PRÊT À ÉCOUTER" : ttsStatus === "error" || status === "error" ? "À VÉRIFIER" : flow === "generate" ? "ÉTAPE 2 · GÉNÉRER" : "ÉTAPE 2 · NETTOYER"}</span></div>
    {flow === "choose" ? <section className="ccs-voice-chooser" aria-labelledby="ccs-voice-choice-title">
      <div className="ccs-voice-chooser-heading"><div><p className="ccs-eyebrow">ÉTAPE 1 · SOURCE</p><h2 id="ccs-voice-choice-title">Comment veux-tu préparer ta voix ?</h2><p>Choisis un parcours pour continuer. L’autre formulaire restera masqué jusqu’à ton choix.</p></div><span className="ccs-voice-chooser-count">1 choix</span></div>
      <div className="ccs-voice-route-grid">
        <button type="button" className="ccs-voice-route-card" onClick={chooseGenerate}><span className="ccs-voice-route-icon">✦</span><span><strong>Générer une voix</strong><small>Voix générée depuis un texte, avec choix de la langue et du timbre.</small></span><span className="ccs-voice-route-arrow">→</span></button>
        <button type="button" className="ccs-voice-route-card" onClick={chooseImport}><span className="ccs-voice-route-icon">↥</span><span><strong>Importer ma voix</strong><small>Ma voix existante à nettoyer localement avant de l’utiliser.</small></span><span className="ccs-voice-route-arrow">→</span></button>
        <button type="button" className="ccs-voice-route-card" onClick={chooseAudacity}><span className="ccs-voice-route-icon">◉</span><span><strong>Utiliser un projet Audacity</strong><small>Charger une prise déjà traitée par le pipeline, ou rejoindre le cockpit audio.</small></span><span className="ccs-voice-route-arrow">→</span></button>
      </div>
      <p className="ccs-voice-chooser-note"><strong>Parcours possible :</strong> générer une voix maintenant, importer un fichier, ou suivre le projet Audacity lié dans le cockpit audio. Une seule source à la fois.</p>
    </section> : null}
    {flow === "audacity" ? <AudacitySourcePanel
      studioProjectId={studioProjectId}
      studioProjectTitle={studioProjectTitle}
      linkedCapcutDraftId={linkedCapcutDraftId}
      onBack={returnToChoice}
      onOpenAudioCockpit={onOpenAudioCockpit}
      onFileReady={(nextFile) => { replaceVoiceFile(nextFile); setSource("recorded"); setFlow("polish"); setMessage("Variante Audacity chargée : poursuis le nettoyage ci-dessous ou retourne au cockpit audio pour la validation."); }}
    /> : null}
    {flow === "generate" ? <>
    <div className="ccs-voice-step-heading"><div><span>ÉTAPE 2</span><strong>Générer la voix</strong><small>Crée d’abord la narration. Le nettoyage viendra ensuite, si tu le demandes.</small></div><button type="button" className="ccs-secondary-button" onClick={returnToChoice}>Changer de parcours</button></div>
    <section className="ccs-tts-card" aria-labelledby="ccs-tts-title">
      <div className="ccs-tts-heading"><div><p className="ccs-eyebrow">NOUVEAU · TEXTE VERS VOIX</p><h2 id="ccs-tts-title">Colle ton texte puis génère ses quatre versions de lecture.</h2><p>Une seule action envoie le même texte intégral, avec la même langue et la même voix, aux quatre profils Naturelle, Chaleureuse, Claire et Dynamique en parallèle.</p></div><span className={`ccs-inline-state ${ttsFlowStatus}`}>{ttsFlowLabel}</span></div>
      <form className="ccs-tts-body" onSubmit={generateAllVoiceProfiles}>
        <div className="ccs-tts-text-column">
          <label className="ccs-field-label" htmlFor="ccs-tts-text">Texte de la narration</label>
          <textarea id="ccs-tts-text" className="ccs-tts-textarea" rows={7} value={ttsText} maxLength={MAX_TTS_CHARACTERS + 200} disabled={ttsBusy} onChange={(event) => { setTtsText(event.target.value); resetTtsValidation(); }} placeholder="Colle ici le texte que la voix doit lire…" aria-describedby="ccs-tts-text-note" />
          <div className="ccs-tts-text-meta" id="ccs-tts-text-note"><small>Tout le texte inséré sera lu, avec les paragraphes conservés. Aucun extrait court n’est généré.</small><span className={ttsCharacterCount > MAX_TTS_CHARACTERS ? "is-over" : ""}>{ttsCharacterCount.toLocaleString("fr-FR")} / {MAX_TTS_CHARACTERS.toLocaleString("fr-FR")}</span></div>
        </div>
        <div className="ccs-tts-options">
          <label className="ccs-field-label" htmlFor="ccs-tts-language">Langue du texte</label>
          <select id="ccs-tts-language" className="ccs-text-input ccs-tts-language" value={ttsLanguage} disabled={ttsBusy} onChange={(event) => { setTtsLanguage(event.target.value as TtsLanguage); resetTtsValidation(); }}>
            {TTS_LANGUAGES.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}
          </select>
          <small className="ccs-field-note ccs-tts-language-note">En automatique, la langue est vérifiée à partir des mots du texte avant de choisir la voix. Arbor et Sol restent propres à ChatGPT ; le site utilise leurs équivalents compatibles.</small>
          <span className="ccs-field-label">Voix</span>
          <div className="ccs-choice-grid ccs-tts-voice-grid" aria-label="Voix de narration">
            {TTS_VOICES.map((option) => <button key={option.value} type="button" className={ttsVoice === option.value ? "selected" : ""} disabled={ttsBusy} onClick={() => { setTtsVoice(option.value); resetTtsValidation(); }} aria-pressed={ttsVoice === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
          </div>
          {ttsVoice === "henri" ? <small className="ccs-field-note ccs-tts-voice-note">Henri reste une option séparée et fonctionne avec le français. Les voix Masculine et Féminine restent disponibles.</small> : null}
        </div>
        <div className="ccs-tts-generate-row">
          <button className="ccs-primary-button ccs-tts-full-button" type="submit" disabled={!canGenerateTts}>{ttsStatus === "processing" ? "Génération des quatre profils en cours…" : "Générer et lire tout le texte"}<span>▶</span></button>
          <div className="ccs-tts-engine-status"><small className="ccs-field-note">{ttsEngineState === "checking" ? "Vérification du moteur vocal…" : ttsEngineState === "ready" ? ttsStatus === "processing" ? "Les quatre versions démarrent en parallèle ; elles resteront côte à côte une fois prêtes." : ttsReadyCount ? "Les versions générées restent disponibles dans leurs lecteurs jusqu’à la prochaine génération." : "Le moteur générera les quatre profils Naturelle, Chaleureuse, Claire et Dynamique en parallèle." : ttsEngineState === "outdated" ? "Le serveur vocal est ancien. Redémarre-le puis recharge cette page pour activer l’audit complet et l’export." : "Le moteur vocal est hors ligne. Redémarre le serveur local."}</small>{ttsEngineState !== "ready" && !ttsBusy ? <button className="ccs-inline-retry" type="button" onClick={() => setHealthCheckAttempt((attempt) => attempt + 1)} disabled={ttsEngineState === "checking"}>{ttsEngineState === "checking" ? "Vérification…" : "Réessayer"}</button> : null}</div>
        </div>
      </form>
      {ttsBatches.length ? <div className="ccs-tts-batch-bar">
        <span>{ttsBusy ? "Génération parallèle : 4 profils" : `${latestBatchReadyCount}/4 versions prêtes · lecteurs indépendants`}{!ttsBusy && staleBatchCount ? ` · ${staleBatchCount} d’un texte antérieur` : ""}</span>
        {groupPlaying ? <button type="button" onClick={stopGroupPlayback}>Arrêt groupé</button> : <button type="button" onClick={startGroupPlayback} disabled={!latestBatchReadyCount || ttsBusy}>Tout écouter en même temps</button>}
      </div> : null}
      {ttsBatches.length ? <div className="ccs-tts-profile-grid">
        {ttsBatches.map((entry) => <ProfileResultCard key={ttsEntryKey(entry)} entry={entry} busy={ttsBusy} stale={isStaleEntry(entry)} downloadingAudio={downloadingAudio} loadingGeneratedVoice={loadingGeneratedVoice} wordIndex={ttsBatchWordIndexes[ttsEntryKey(entry)] ?? -1} onSyncWord={() => syncBatchWord(entry)} onRegisterAudio={(element) => registerGroupAudio(entry, element)} onPlayAudio={handleCardPlayAudio} onStopAudio={() => syncBatchWord(entry)} onEndedAudio={() => handleGroupElementEnded(entry)} onDownloadAudio={() => void downloadBatchAudio(entry)} onDownloadSubtitles={() => void downloadBatchSubtitles(entry)} onPreparePolish={() => void prepareEntryForPolish(entry)} />)}
      </div> : null}
      {ttsMessage ? <p className={`ccs-tts-message ${ttsStatus === "error" ? "is-error" : ""}`} role={ttsStatus === "error" ? "alert" : "status"}>{ttsMessage}</p> : null}
    </section>
    </> : null}
    {flow === "polish" ? <>
    <div className="ccs-voice-step-heading"><div><span>ÉTAPE 2 · AVANT RENDU FINAL</span><strong>Nettoyer la voix</strong><small>{source === "generated" ? "La voix générée est maintenant traitée comme une source audio." : "Importe ta prise, puis contrôle l’avant / après avant le rendu."}</small></div><button type="button" className="ccs-secondary-button" onClick={returnToChoice}>Changer de parcours</button></div>
    <div className="ccs-voice-layout">
      <form className="ccs-voice-controls" onSubmit={processVoice}>
        <label className="ccs-file-picker ccs-voice-file-picker" htmlFor="ccs-voice-file"><span>{file ? "Changer la voix" : "Importer une voix"}</span><small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : "WAV, MP3, M4A, FLAC, OGG ou WEBM · 100 Mo maximum"}</small></label>
        <input id="ccs-voice-file" className="sr-only" type="file" accept="audio/*,.wav,.mp3,.m4a,.flac,.ogg,.opus,.aac,.webm" onChange={selectAudio} />

        <div className="ccs-voice-source-badge"><span>{source === "generated" ? `VOIX GÉNÉRÉE${polishedSource ? ` · ${polishedSource.profileLabel}` : ""}` : "VOIX IMPORTÉE"}</span><strong>{source === "generated" ? "Nettoyage doux du timbre" : "Réduction du bruit et régularisation"}</strong></div>

        <span className="ccs-field-label">Cadence</span>
        <div className="ccs-choice-grid ccs-voice-pace-grid" aria-label="Cadence de la voix">
          {([{ value: "normal", label: "Normale", note: "sans changement" }, { value: "calm", label: "Posée", note: "−4 %" }, { value: "fast", label: "Rapide", note: "+4 %" }] as Array<{ value: VoicePace; label: string; note: string }>).map((option) => <button key={option.value} type="button" className={pace === option.value ? "selected" : ""} onClick={() => setPace(option.value)} aria-pressed={pace === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
        </div>

        {source === "recorded" ? <>
          <label className="ccs-field-label" htmlFor="ccs-voice-hum">Ronflette secteur</label>
          <select id="ccs-voice-hum" className="ccs-text-input" value={hum} onChange={(event) => setHum(event.target.value as VoiceHum)}><option value="auto">Détection automatique</option><option value="off">Désactivée</option><option value="50">Forcer 50 Hz</option><option value="60">Forcer 60 Hz</option></select>
          <div className="ccs-check-list"><label aria-label="Réparer le clipping"><input type="checkbox" checked={declip} onChange={(event) => setDeclip(event.target.checked)} /><span><strong>Réparer une saturation éventuelle</strong><small>À activer seulement si la prise atteint 0 dB et produit de la distorsion.</small></span></label></div>
        </> : <small className="ccs-field-note">Le profil généré évite les nettoyages agressifs pour ne pas donner un son artificiel.</small>}

        <button className="ccs-primary-button ccs-step-submit" type="submit" disabled={!canProcess}>{status === "processing" ? "Nettoyage local en cours…" : "Nettoyer la voix avant le rendu"}<span>→</span></button>
        {voiceServerState !== "ready" ? <small className="ccs-field-note">{voiceServerState === "checking" ? "Vérification du moteur voix…" : "Le serveur local voix doit être démarré pour traiter un fichier."}</small> : null}
      </form>

      <div className="ccs-voice-result" aria-live="polite">
        <div className="ccs-voice-result-heading"><div><span className="ccs-card-kicker">AVANT / APRÈS</span><h3>{result ? "Résultat à contrôler" : "Nettoyage avant rendu final"}</h3></div><span>{result?.report.hum?.applied && result.report.hum.applied !== "off" ? `hum ${result.report.hum.applied} Hz` : "local"}</span></div>
            {result && inputUrl && outputUrl ? <div className="ccs-voice-players"><label htmlFor="ccs-voice-source-preview"><span>Source</span><audio id="ccs-voice-source-preview" controls src={inputUrl}><track kind="captions" srcLang="fr" label="Pas de sous-titres audio" src="data:text/vtt,WEBVTT%0A" />Ton navigateur ne peut pas lire cet audio.</audio></label><label htmlFor="ccs-voice-result-preview"><span>Voix traitée</span><audio id="ccs-voice-result-preview" controls src={outputUrl}><track kind="captions" srcLang="fr" label={result.subtitleUrl ? "Sous-titres mot par mot" : "Pas de sous-titres audio"} src={result.subtitleUrl ? `${SPEECH_SERVER}${result.subtitleUrl}` : "data:text/vtt,WEBVTT%0A"} />Ton navigateur ne peut pas lire cet audio.</audio></label><button className="ccs-voice-download" type="button" onClick={() => void downloadPolishedAudio()} disabled={downloadingAudio}>{downloadingAudio ? "Export en cours…" : "Télécharger la voix propre"}<span>↓</span></button>{result.subtitleUrl ? <button className="ccs-voice-download" type="button" onClick={() => void downloadPolishedSubtitles()} disabled={downloadingAudio}>Télécharger les sous-titres <span>↓</span></button> : null}</div> : <div className="ccs-voice-empty"><strong>Étape de nettoyage à faire · Écoute obligatoire</strong><p>{file ? "Lance le nettoyage puis compare la source et la version propre avant de l’ajouter au rendu final." : "Sélectionne une voix pour lancer le nettoyage local avant le rendu final."}</p></div>}
        {result ? <div className="ccs-voice-report"><div><strong>{formatDb(result.report.analysis?.before?.meanVolumeDb)}</strong><small>niveau moyen avant</small></div><div><strong>{formatDb(result.report.analysis?.after?.meanVolumeDb)}</strong><small>niveau moyen après</small></div><div><strong>{result.report.hum?.applied === "off" ? "—" : `${result.report.hum?.applied} Hz`}</strong><small>ronflette traitée</small></div></div> : null}
        {result?.report.notes?.length ? <p className="ccs-voice-note">{result.report.notes[0]}</p> : null}
        {result?.report.coverage?.deReverb ? <p className="ccs-voice-note muted">Limite actuelle : la dés-réverbération avancée n’est pas activée dans ce profil.</p> : null}
      </div>
    </div>
    {result ? <div className="ccs-voice-ready"><strong>Voix prête pour le rendu final</strong><span>Écoute l’avant / après, puis télécharge la version propre pour ton montage.</span>{result.wordCues && result.wordCues.length > 0 && linkedCapcutDraftId ? <><label className="ccs-field-label" htmlFor="ccs-voice-offset">Décalage dans CapCut (secondes)</label><input id="ccs-voice-offset" className="ccs-text-input" type="number" min="0" step="0.01" value={capcutOffsetSeconds} onChange={(event) => setCapcutOffsetSeconds(Math.max(0, Number(event.target.value) || 0))} /><button className="ccs-primary-button ccs-step-submit" type="button" onClick={() => void addVoiceToCapcut()} disabled={capcutSyncStatus === "processing"}>{capcutSyncStatus === "processing" ? "Copie CapCut en cours…" : capcutSyncStatus === "ready" ? "Copie CapCut créée" : "Ajouter voix + mots dans une copie CapCut"}<span>→</span></button>{capcutSyncResult ? <small>Nouvelle copie : {capcutSyncResult.draftId} · audit validé : {capcutSyncResult.timelineCount} miroir(s), {capcutSyncResult.textSegmentCount} mot(s).</small> : null}</> : <small>La synchronisation mot par mot est automatique pour une narration générée à cadence normale ; une prise importée nécessite d’abord des timecodes.</small>}</div> : null}
    {capcutSyncMessage ? <div className={`ccs-${capcutSyncStatus === "error" ? "error" : "message"}`} role={capcutSyncStatus === "error" ? "alert" : "status"}>{capcutSyncMessage}</div> : null}
    {message ? <div className={`ccs-${status === "error" ? "error" : "message"}`} role={status === "error" ? "alert" : "status"}>{message}</div> : null}
    </> : null}
  </section>;
}

function formatDb(value: number | null | undefined): string {
  return typeof value === "number" && Number.isFinite(value) ? `${value.toFixed(1)} dB` : "—";
}

function formatAudioDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "durée inconnue";
  const rounded = Math.round(seconds);
  const minutes = Math.floor(rounded / 60);
  const rest = rounded % 60;
  return minutes ? `audio ${minutes} min ${rest.toString().padStart(2, "0")} s` : `audio ${rest} s`;
}

function formatAudioSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "taille inconnue";
  return `${(bytes / 1024).toLocaleString("fr-FR", { maximumFractionDigits: 0 })} Ko`;
}

function ttsEntryKey(entry: TtsBatchEntry): string {
  return `${entry.batchId}:${entry.profileValue}`;
}

const PROFILE_CARD_STATUS_LABEL: Record<TtsBatchStatus, string> = { processing: "GÉNÉRATION…", ready: "PRÊTE", error: "ÉCHEC" };

/**
 * Source « Utiliser un projet Audacity » du parcours voix : aperçu de la
 * dernière prise traitée par le pipeline, transfert d'une variante vers
 * l'étape de nettoyage et raccourci vers le cockpit audio pour la liaison,
 * la validation humaine et l'écriture CapCut. Les mêmes jobs et variantes
 * que le cockpit /tools?tool=audio sont réutilisés via la même API locale.
 */
function AudacitySourcePanel({ studioProjectId, studioProjectTitle, linkedCapcutDraftId, onBack, onFileReady, onOpenAudioCockpit }: {
  studioProjectId: string;
  studioProjectTitle: string;
  linkedCapcutDraftId: string;
  onBack: () => void;
  onFileReady: (file: File) => void;
  onOpenAudioCockpit?: () => void;
}) {
  const statusQuery = useAudioPipelineStatusQuery(
    { projectId: studioProjectId },
    { skip: !studioProjectId, pollingInterval: 5000 },
  );
  const status = statusQuery.currentData;
  const statusIsUnavailable = statusQuery.isError || (!status && !statusQuery.isFetching && !studioProjectId);
  const [busy, setBusy] = useState(false);
  const [panelMessage, setPanelMessage] = useState<string | null>(null);
  const latestRun = status?.runs?.[0] || null;
  const readyVariant = latestRun?.variants.find((variant) => variant.state === "ready") || null;
  const watcher = status?.watcher || null;
  const pipelineStateLabel = latestRun ? AUDIO_PIPELINE_STATE_LABELS[latestRun.state] || latestRun.state : "";
  const capcutWritten = latestRun?.state === "verified";

  async function loadVariantIntoPolish(runId: string, profile: string, fileName: string) {
    setBusy(true);
    setPanelMessage(null);
    try {
      const response = await fetch(`/api/audio-pipeline/runs/${encodeURIComponent(runId)}/file/${encodeURIComponent(`audio-${profile}`)}`, { cache: "no-store" });
      if (!response.ok) throw new Error("La variante Audacity est indisponible. Relance le cockpit audio.");
      const blob = await response.blob();
      onFileReady(new File([blob], fileName, { type: blob.type || "audio/wav" }));
    } catch (error) {
      setPanelMessage(error instanceof Error ? error.message : "Le transfert vers le nettoyage a échoué.");
    } finally {
      setBusy(false);
    }
  }

  return <section className="ccs-tts-card" aria-labelledby="audacity-source-title">
    <div className="ccs-tts-heading">
      <div>
        <p className="ccs-eyebrow">SOURCE · PRISE AUDACITY</p>
        <h2 id="audacity-source-title">Charger une prise Audacity déjà traitée</h2>
        <p>Ce panneau réutilise le pipeline audio du cockpit : il montre la dernière prise traitée et charge une variante dans le nettoyage. La liaison, la validation humaine et l’écriture CapCut restent dans le cockpit audio.</p>
      </div>
      <div className="ccs-audacity-source-actions">
        {latestRun ? <span className={`ccs-inline-state ${capcutWritten ? "ready" : latestRun.state === "failed" ? "error" : "creating"}`}>{pipelineStateLabel.toUpperCase()}</span> : null}
        <button type="button" className="ccs-secondary-button" onClick={onBack}>Changer de parcours</button>
      </div>
    </div>
    <div className="ccs-tts-body ccs-audacity-source-body">
      <div className="ccs-audacity-source-status">
        <span className="ccs-field-label">Projet surveillé</span>
        {watcher?.watcherEnabled ? <>
          <p className="ccs-audacity-source-strong">{watcher.title}</p>
          <small className="ccs-field-note">{watcher.appVersion} · piste « {watcher.selectedTrackName || "?"} » · {watcher.projectPath}</small>
        </> : <p className="ccs-audacity-source-strong">{statusQuery.isFetching && !status ? "Lecture de la surveillance…" : statusIsUnavailable ? "État de la surveillance indisponible" : !studioProjectId ? "Projet Studio non sélectionné" : "Aucune surveillance active"}</p>}
        {!watcher?.watcherEnabled && status && !statusQuery.isError ? <>{onOpenAudioCockpit ? <button type="button" className="ccs-audacity-source-cockpit" onClick={onOpenAudioCockpit}>Lier le projet .aup3 dans le cockpit audio<span aria-hidden="true">→</span></button> : <small className="ccs-field-note">Lie le projet .aup3 depuis le cockpit audio (/tools?tool=audio).</small>}</> : null}
        <small className="ccs-field-note">Projet Studio : {studioProjectTitle || "aucun"} · liaison CapCut : {linkedCapcutDraftId || "aucune"}</small>
      </div>
      <div className="ccs-audacity-source-take">
        <span className="ccs-field-label">Dernière prise traitée</span>
        {statusQuery.isFetching && !status ? <p className="ccs-audacity-source-strong" role="status">Lecture de l’état du pipeline…</p>
          : statusIsUnavailable ? <p className="ccs-audacity-source-strong">Statut du pipeline indisponible</p>
          : latestRun ? <>
            <p className="ccs-audacity-source-strong">{latestRun.take.durationSeconds.toFixed(1)} s · piste « {latestRun.selectedTrackName} »</p>
            <small className="ccs-field-note">État du pipeline : {pipelineStateLabel} · prise {latestRun.takeId.slice(0, 13)}</small>
            {readyVariant ? <div className="ccs-profile-card-actions">
              <button className="ccs-profile-card-step" type="button" disabled={busy} onClick={() => void loadVariantIntoPolish(latestRun.runId, readyVariant.profile, readyVariant.fileName)}>{busy ? "Chargement…" : `Charger « ${readyVariant.label} » dans le nettoyage`}<span>→</span></button>
              {onOpenAudioCockpit ? <button className="ccs-audacity-source-cockpit" type="button" onClick={onOpenAudioCockpit}>Comparer les 3 variantes dans le cockpit audio<span aria-hidden="true">→</span></button> : null}
            </div> : <small className="ccs-field-note">Aucune variante prête pour cette prise. Suis l’avancement dans le cockpit audio.</small>}
            {capcutWritten && latestRun.capcut?.draftId ? <small className="ccs-field-note ccs-audacity-source-written">✓ Écrite dans CapCut ({latestRun.capcut.variantProfile || "variante validée"}) · {latestRun.capcut.appliedAt ? new Date(latestRun.capcut.appliedAt).toLocaleString("fr-FR") : "date inconnue"}</small> : null}
          </>
          : <p className="ccs-audacity-source-strong">Aucune prise traitée pour ce projet</p>}
        {!latestRun && !statusIsUnavailable && !statusQuery.isFetching && studioProjectId ? <small className="ccs-field-note">Enregistre une prise dans Audacity : la surveillance déclenche automatiquement le pipeline (3 variantes + transcription). Ce panneau se mettra à jour tout seul.</small> : null}
      </div>
    </div>
    {statusQuery.isError ? <ToolsQueryError title="Lecture du pipeline audio impossible" message={readableErrorMessage(statusQuery.error, status ? "La dernière valeur connue reste affichée." : "Le statut du pipeline n’a pas pu être chargé.")} isRetrying={statusQuery.isFetching} onRetry={() => void statusQuery.refetch()} /> : null}
    {panelMessage ? <p className="ccs-tts-message is-error" role="alert">{panelMessage}</p> : null}
  </section>;
}

function ProfileResultCard({ entry, busy, stale, downloadingAudio, loadingGeneratedVoice, wordIndex, onSyncWord, onRegisterAudio, onPlayAudio, onStopAudio, onEndedAudio, onDownloadAudio, onDownloadSubtitles, onPreparePolish }: {
  entry: TtsBatchEntry;
  busy: boolean;
  stale: boolean;
  downloadingAudio: boolean;
  loadingGeneratedVoice: boolean;
  wordIndex: number;
  onSyncWord: () => void;
  onRegisterAudio: (element: HTMLAudioElement | null) => void;
  onPlayAudio: () => void;
  onStopAudio: () => void;
  onEndedAudio: () => void;
  onDownloadAudio: () => void;
  onDownloadSubtitles: () => void;
  onPreparePolish: () => void;
}) {
  const settings = entry.result?.settings ?? entry.settings;
  return <article className={`ccs-profile-card is-${entry.status}`}>
    <header className="ccs-profile-card-head">
      <div><span>PROFIL · {entry.profileLabel}</span><strong>{entry.profileLabel}</strong><small>{entry.profileNote}</small></div>
      <em>{PROFILE_CARD_STATUS_LABEL[entry.status]}</em>
    </header>
    <small className="ccs-profile-card-settings">Vitesse {formatTtsSetting(settings.rate, "%")} · hauteur {formatTtsSetting(settings.pitch, "Hz")} · volume {formatTtsSetting(settings.volume, "%")} · graves {formatTtsSetting(settings.bass, "dB")} · présence {formatTtsSetting(settings.presence, "dB")} · brillance {formatTtsSetting(settings.brilliance, "dB")}</small>
    {stale ? <small className="ccs-profile-card-stale">Version générée avec un texte ou une voix antérieurs ; elle reste écoutable et téléchargeable, mais « Nettoyer cette version » rechargera l’audio d’origine, pas le texte affiché.</small> : null}
    {entry.status === "ready" && entry.result ? <>
      <audio controls preload="metadata" src={`${SPEECH_SERVER}${entry.result.audioUrl}`} onTimeUpdate={onSyncWord} onPlay={onPlayAudio} onPause={onStopAudio} onEnded={onEndedAudio} ref={onRegisterAudio}><track kind="captions" srcLang={entry.result.language} label={`Sous-titres mot par mot · ${entry.profileLabel}`} src={`${SPEECH_SERVER}${entry.result.subtitleUrl}`} />Ton navigateur ne peut pas lire cet audio.</audio>
      <small className="ccs-profile-card-voice">{entry.result.languageLabel} · {entry.result.voiceLabel} · {entry.result.languageSource === "auto" ? `détection ${entry.result.languageConfidence}` : "langue choisie manuellement"}</small>
      <div className="ccs-profile-card-word" aria-live="polite">{wordIndex >= 0 ? entry.result.wordCues[wordIndex]?.text : " "}</div>
      <div className="ccs-tts-text-audit"><span className="sr-only">TEXTE INTÉGRAL CONTRÔLÉ</span><strong>✓ {entry.result.textAudit.characterCount.toLocaleString("fr-FR")} caractères · {entry.result.textAudit.wordCount.toLocaleString("fr-FR")} mots · {entry.result.wordTimingAudit.cueCount.toLocaleString("fr-FR")} mots horodatés · {formatAudioDuration(entry.result.audioAudit.durationSeconds)} · {formatAudioSize(entry.result.audioAudit.byteCount)}</strong></div>
      {entry.result.syncSkipped ? <small className="ccs-profile-card-sync-note">Synchronisation mot par mot non conservée ({entry.result.syncSkipped.reason}). Le montage dans CapCut utilisera l’audio sans timecodes.</small> : null}
      <div className="ccs-profile-card-actions">
        <button className="ccs-profile-card-step" type="button" onClick={onPreparePolish} disabled={loadingGeneratedVoice || busy}>{loadingGeneratedVoice ? "Préparation…" : "Nettoyer cette version"}<span>→</span></button>
        <button className="ccs-voice-download" type="button" onClick={onDownloadAudio} disabled={downloadingAudio || busy}>{downloadingAudio ? "Export en cours…" : `Télécharger « ${entry.profileLabel} »`}<span>↓</span></button>
        <button className="ccs-voice-download" type="button" onClick={onDownloadSubtitles} disabled={downloadingAudio || busy}>Sous-titres <span>↓</span></button>
      </div>
    </> : entry.status === "error" ? <p className="ccs-profile-card-error" role="alert">{entry.error}</p> : <div className="ccs-profile-card-pending" aria-live="polite"><span aria-hidden="true">◌</span>La version « {entry.profileLabel} » est en cours de génération…</div>
    }
  </article>;
}
