"use client";

import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { createToolRun } from "../domain/tools-workspace";
import { useCreateToolsArtifactMutation } from "../store/api";
import { useAppDispatch } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";
import { StudioContextBarSurface } from "./studio-context-bar";

type VoiceSource = "generated" | "recorded";
type VoicePace = "normal" | "calm" | "fast";
type VoiceHum = "auto" | "off" | "50" | "60";
type VoiceStatus = "idle" | "processing" | "ready" | "error";
type TtsVoice = "male" | "female" | "henri";
type TtsLanguage = "auto" | "fr" | "en" | "es" | "it" | "de" | "pt";
type TtsStatus = "idle" | "processing" | "ready" | "error";
type VoiceFlow = "choose" | "generate" | "polish";
type TtsSettings = {
  rate: number;
  pitch: number;
  volume: number;
  bass: number;
  presence: number;
  brilliance: number;
};
type TtsSettingKey = keyof TtsSettings;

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
};

type VoicePolishPanelProps = {
  embedded?: boolean;
  studioProjectId?: string;
  studioProjectTitle?: string;
  linkedCapcutDraftId?: string;
  onReplaceCapcutDraft?: (previousDraftId: string, nextDraftId: string, label: string, projectPath?: string) => Promise<void>;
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

const TTS_PRESETS: Array<{ value: string; label: string; note: string; settings: TtsSettings }> = [
  { value: "natural", label: "Naturelle", note: "équilibre d’origine", settings: DEFAULT_TTS_SETTINGS },
  { value: "warm", label: "Chaleureuse", note: "plus grave et douce", settings: { rate: 0, pitch: -4, volume: 0, bass: 3, presence: -1, brilliance: -2 } },
  { value: "clear", label: "Claire", note: "diction plus présente", settings: { rate: 2, pitch: 2, volume: 0, bass: -1, presence: 3, brilliance: 2 } },
  { value: "dynamic", label: "Dynamique", note: "rythme plus énergique", settings: { rate: 8, pitch: 3, volume: 2, bass: 0, presence: 2, brilliance: 1 } },
];
const TTS_CONTROLS: Array<{ key: TtsSettingKey; label: string; note: string; min: number; max: number; unit: string }> = [
  { key: "rate", label: "Vitesse", note: "Rythme de lecture", min: -30, max: 30, unit: "%" },
  { key: "pitch", label: "Hauteur", note: "Grave ou aigu, sans accélérer", min: -40, max: 40, unit: "Hz" },
  { key: "volume", label: "Volume", note: "Niveau envoyé par la synthèse", min: -20, max: 20, unit: "%" },
  { key: "bass", label: "Graves · 120 Hz", note: "Corps et chaleur de la voix", min: -6, max: 6, unit: "dB" },
  { key: "presence", label: "Présence · 3 kHz", note: "Intelligibilité des mots", min: -6, max: 6, unit: "dB" },
  { key: "brilliance", label: "Brillance · 8 kHz", note: "Air et détail des aigus", min: -6, max: 6, unit: "dB" },
];

function formatTtsSetting(value: number, unit: string) {
  return `${value > 0 ? "+" : ""}${value} ${unit}`;
}

export default function VoicePolishPanel({ embedded = false, studioProjectId = "", studioProjectTitle = "", linkedCapcutDraftId = "", onReplaceCapcutDraft }: VoicePolishPanelProps = {}) {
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
  const [ttsSettings, setTtsSettings] = useState<TtsSettings>(DEFAULT_TTS_SETTINGS);
  const [ttsStatus, setTtsStatus] = useState<TtsStatus>("idle");
  const [ttsResult, setTtsResult] = useState<TtsResult | null>(null);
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
  const ttsAudioRef = useRef<HTMLAudioElement | null>(null);
  const [activeWordIndex, setActiveWordIndex] = useState(-1);
  const [ttsPlaying, setTtsPlaying] = useState(false);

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
  const ttsOutputUrl = ttsResult ? `${SPEECH_SERVER}${ttsResult.audioUrl}` : null;
  const ttsCharacterCount = [...ttsText].length;
  const downloadName = useMemo(() => `${file?.name.replace(/\.[^.]+$/, "") || "voix"}-propre.wav`, [file]);
  const canProcess = Boolean(file) && voiceServerState === "ready" && status !== "processing";
  const ttsBusy = ttsStatus === "processing";
  const hasValidTtsText = Boolean(ttsText.trim()) && ttsCharacterCount <= MAX_TTS_CHARACTERS;
  const canGenerateTts = hasValidTtsText && ttsEngineState === "ready" && !ttsBusy;
  const activeTtsPreset = TTS_PRESETS.find((preset) => TTS_CONTROLS.every((control) => preset.settings[control.key] === ttsSettings[control.key]))?.value;
  const ttsFlowStatus = ttsBusy ? "creating" : ttsStatus === "error" ? "error" : ttsStatus === "ready" ? "ready" : "";
  const ttsFlowLabel = ttsStatus === "processing" ? "LECTURE COMPLÈTE EN COURS" : ttsStatus === "ready" ? "TEXTE INTÉGRAL PRÊT" : ttsStatus === "error" ? "À VÉRIFIER" : "EN ATTENTE";

  const syncActiveWord = useCallback(() => {
    const current = ttsAudioRef.current?.currentTime ?? 0;
    const index = ttsResult?.wordCues?.findIndex((cue) => current * 1_000_000 >= cue.startUs && current * 1_000_000 < cue.startUs + cue.durationUs) ?? -1;
    setActiveWordIndex(index);
  }, [ttsResult]);

  useEffect(() => {
    if (!ttsPlaying) return undefined;
    let frame = 0;
    const tick = () => {
      syncActiveWord();
      frame = window.requestAnimationFrame(tick);
    };
    frame = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(frame);
  }, [syncActiveWord, ttsPlaying]);

  function replaceVoiceFile(nextFile: File | null) {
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

  function returnToChoice() {
    setFlow("choose");
    setMessage(null);
  }

  function applyTtsSettings(settings: TtsSettings) {
    setTtsSettings({ ...settings });
    resetTtsValidation();
  }

  function updateTtsSetting(key: TtsSettingKey, value: number) {
    applyTtsSettings({ ...ttsSettings, [key]: value });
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
      if (source === "generated" && ttsResult?.jobId) formData.set("ttsJobId", ttsResult.jobId);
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
    setTtsResult(null);
    setTtsMessage(null);
  }

  async function requestTts(text: string, timeoutMs: number): Promise<TtsResult> {
    const controller = new AbortController();
    const timeoutId = window.setTimeout(() => controller.abort(), timeoutMs);
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/speech/tts`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text, voice: ttsVoice, language: ttsLanguage, settings: ttsSettings }),
        signal: controller.signal,
      });
      const payload = await response.json().catch(() => null) as Partial<TtsResult> & { error?: string } | null;
      if (!response.ok || !payload?.jobId || !payload.audioUrl || !payload.downloadName || !payload.languageLabel || !payload.textAudit || !payload.audioAudit || !Array.isArray(payload.wordCues) || !payload.subtitleUrl || !payload.subtitleDownloadName || !payload.wordTimingAudit) {
        throw new Error(payload?.error || "La génération de la narration a échoué.");
      }
      const expectedCharacterCount = [...text].length;
      const expectedWordCount = text.match(/\S+/gu)?.length || 0;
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

  async function downloadTtsAudio() {
    if (!ttsOutputUrl || !ttsResult) return;
    try {
      await downloadAudioFile(ttsOutputUrl, ttsResult.downloadName);
      setTtsMessage("La narration complète a été exportée sur ton appareil.");
    } catch (reason) {
      setTtsStatus("error");
      setTtsMessage(reason instanceof Error ? reason.message : "L’export de la narration a échoué.");
    }
  }

  async function downloadTtsSubtitles() {
    if (!ttsResult) return;
    try {
      await downloadAudioFile(`${SPEECH_SERVER}${ttsResult.subtitleUrl}`, ttsResult.subtitleDownloadName);
      setTtsMessage("Les sous-titres mot par mot ont été exportés.");
    } catch (reason) {
      setTtsStatus("error");
      setTtsMessage(reason instanceof Error ? reason.message : "L’export des sous-titres a échoué.");
    }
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

  async function generateTts(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault();
    const text = ttsText.trim();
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
    setTtsResult(null);
    setTtsMessage(null);
    const operation = createToolRun(
      "voice",
      { projectId: studioProjectId, draftId: linkedCapcutDraftId },
      [await hashTtsText(text) || `text:${text.length}`],
      { action: "tts", voice: ttsVoice, language: ttsLanguage, settings: JSON.stringify(ttsSettings) },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const payload = await requestTts(text, TTS_GENERATION_TIMEOUT_MS);
      setTtsResult(payload);
      try {
        const artifact = await createToolsArtifact({
          projectId: studioProjectId,
          toolId: "voice",
          name: `${payload.downloadName.replace(/\.[^.]+$/, "") || "narration"}-rapport.json`,
          kind: "report",
          mimeType: "application/json",
          data: payload,
          prompt: text,
          metadata: { action: "tts", jobId: payload.jobId, voice: payload.voiceLabel, language: payload.languageLabel },
          artifactId: operation.operationId + "-result",
        }).unwrap();
        dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { jobId: payload.jobId, persisted: true }, updatedAt: new Date().toISOString() }));
      } catch {
        dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { jobId: payload.jobId, persisted: false }, nextAction: "Télécharger l’audio et les sous-titres avant de fermer.", updatedAt: new Date().toISOString() }));
      }
      setTtsStatus("ready");
      const confidenceNote = payload.languageConfidence === "low" ? " Vérifie la langue proposée pour éviter un accent incorrect." : "";
      setTtsMessage(`${payload.languageSource === "auto" ? "Langue détectée" : "Langue choisie"} : ${payload.languageLabel}.${confidenceNote} Tout le texte a été généré. Écoute la narration complète avant de continuer.`);
    } catch (reason) {
      setTtsStatus("error");
      setTtsMessage(reason instanceof Error ? reason.message : "La génération de la narration a échoué.");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: reason instanceof Error ? reason.message : "La génération de la narration a échoué.", updatedAt: new Date().toISOString() }));
    }
  }

  async function prepareGeneratedVoice() {
    if (!ttsResult || !ttsOutputUrl) return;
    setLoadingGeneratedVoice(true);
    setTtsMessage(null);
    try {
      const response = await fetch(ttsOutputUrl, { cache: "no-store" });
      if (!response.ok) throw new Error("La narration générée est introuvable. Génère-la à nouveau.");
      const blob = await response.blob();
      const generatedFile = new File([blob], ttsResult.downloadName || "narration.mp3", { type: blob.type || "audio/mpeg" });
      replaceVoiceFile(generatedFile);
      setSource("generated");
      setFlow("polish");
      setMessage("Voix générée chargée. Nettoie-la maintenant avant le rendu final.");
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
    <div className="ccs-voice-heading"><div><p className="ccs-eyebrow">MODULE LOCAL · VOIX OFF</p><h1 id="ccs-voice-title">Préparer une voix pour le rendu.</h1><p>Choisis d’abord une seule source : générer une voix à partir d’un texte ou importer une voix existante à nettoyer.</p></div><span className={`ccs-inline-state ${ttsBusy || status === "processing" ? "creating" : ttsStatus === "ready" || status === "ready" ? "ready" : ttsStatus === "error" || status === "error" ? "error" : ""}`}>{flow === "choose" ? "CHOIX À FAIRE" : ttsStatus === "processing" ? "LECTURE COMPLÈTE" : status === "processing" ? "TRAITEMENT" : ttsStatus === "ready" ? "TEXTE INTÉGRAL PRÊT" : status === "ready" ? "PRÊT À ÉCOUTER" : ttsStatus === "error" || status === "error" ? "À VÉRIFIER" : flow === "generate" ? "ÉTAPE 2 · GÉNÉRER" : "ÉTAPE 2 · NETTOYER"}</span></div>
    {flow === "choose" ? <section className="ccs-voice-chooser" aria-labelledby="ccs-voice-choice-title">
      <div className="ccs-voice-chooser-heading"><div><p className="ccs-eyebrow">ÉTAPE 1 · SOURCE</p><h2 id="ccs-voice-choice-title">Comment veux-tu préparer ta voix ?</h2><p>Choisis un parcours pour continuer. L’autre formulaire restera masqué jusqu’à ton choix.</p></div><span className="ccs-voice-chooser-count">1 choix</span></div>
      <div className="ccs-voice-route-grid">
        <button type="button" className="ccs-voice-route-card" onClick={chooseGenerate}><span className="ccs-voice-route-icon">✦</span><span><strong>Générer une voix</strong><small>Voix générée depuis un texte, avec choix de la langue et du timbre.</small></span><span className="ccs-voice-route-arrow">→</span></button>
        <button type="button" className="ccs-voice-route-card" onClick={chooseImport}><span className="ccs-voice-route-icon">↥</span><span><strong>Importer ma voix</strong><small>Ma voix existante à nettoyer localement avant de l’utiliser.</small></span><span className="ccs-voice-route-arrow">→</span></button>
      </div>
      <p className="ccs-voice-chooser-note"><strong>Parcours possible :</strong> générer une voix maintenant, puis la nettoyer à l’étape suivante avant le rendu final.</p>
    </section> : null}
    {flow === "generate" ? <>
    <div className="ccs-voice-step-heading"><div><span>ÉTAPE 2</span><strong>Générer la voix</strong><small>Crée d’abord la narration. Le nettoyage viendra ensuite, si tu le demandes.</small></div><button type="button" className="ccs-secondary-button" onClick={returnToChoice}>Changer de parcours</button></div>
    <section className="ccs-tts-card" aria-labelledby="ccs-tts-title">
      <div className="ccs-tts-heading"><div><p className="ccs-eyebrow">NOUVEAU · TEXTE VERS VOIX</p><h2 id="ccs-tts-title">Colle ton texte puis génère sa lecture complète.</h2><p>Le site lit toute la narration, du début à la fin. Il détecte la langue et choisit la paire locale la plus naturelle.</p></div><span className={`ccs-inline-state ${ttsFlowStatus}`}>{ttsFlowLabel}</span></div>
      <form className="ccs-tts-body" onSubmit={generateTts}>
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
          <button className="ccs-primary-button ccs-tts-full-button" type="submit" disabled={!canGenerateTts}>{ttsStatus === "processing" ? "Lecture complète en cours…" : "Générer et lire tout le texte"}<span>▶</span></button>
          <div className="ccs-tts-engine-status"><small className="ccs-field-note">{ttsEngineState === "checking" ? "Vérification du moteur vocal…" : ttsEngineState === "ready" ? ttsStatus === "ready" ? "Le texte intégral est prêt dans le lecteur ci-dessous." : "Le moteur générera toute la narration en une seule fois avec ces réglages." : ttsEngineState === "outdated" ? "Le serveur vocal est ancien. Redémarre-le puis recharge cette page pour activer l’audit complet et l’export." : "Le moteur vocal est hors ligne. Redémarre le serveur local."}</small>{ttsEngineState !== "ready" && !ttsBusy ? <button className="ccs-inline-retry" type="button" onClick={() => setHealthCheckAttempt((attempt) => attempt + 1)} disabled={ttsEngineState === "checking"}>{ttsEngineState === "checking" ? "Vérification…" : "Réessayer"}</button> : null}</div>
        </div>
        <fieldset className="ccs-tts-settings" disabled={ttsBusy}>
          <legend className="sr-only">Réglages de la voix</legend>
          <div className="ccs-tts-settings-heading">
            <div><span className="ccs-field-label" id="ccs-tts-settings-title">Réglages de la voix</span><small>Choisis un profil rapide ou ajuste chaque paramètre. Les fréquences sont appliquées à l’audio généré.</small></div>
            <button type="button" onClick={() => applyTtsSettings(DEFAULT_TTS_SETTINGS)} disabled={ttsBusy}>Réinitialiser</button>
          </div>
          <div className="ccs-tts-presets" aria-label="Profils de voix">
            {TTS_PRESETS.map((preset) => <button key={preset.value} type="button" className={activeTtsPreset === preset.value ? "selected" : ""} onClick={() => applyTtsSettings(preset.settings)} aria-pressed={activeTtsPreset === preset.value}><strong>{preset.label}</strong><small>{preset.note}</small></button>)}
          </div>
          <div className="ccs-tts-sliders" aria-labelledby="ccs-tts-settings-title">
            {TTS_CONTROLS.map((control) => <label key={control.key} htmlFor={`ccs-tts-${control.key}`}>
              <span><strong>{control.label}</strong><output htmlFor={`ccs-tts-${control.key}`}>{formatTtsSetting(ttsSettings[control.key], control.unit)}</output></span>
              <input id={`ccs-tts-${control.key}`} type="range" min={control.min} max={control.max} step={1} value={ttsSettings[control.key]} onChange={(event) => updateTtsSetting(control.key, Number(event.target.value))} />
              <small>{control.note}</small>
            </label>)}
          </div>
        </fieldset>
      </form>
      {ttsResult && ttsOutputUrl ? <div className="ccs-tts-result"><div><span>LECTURE DE TOUT LE TEXTE · {ttsResult.languageLabel} · {ttsResult.voiceLabel}</span>{ttsResult.settings ? <small>Vitesse {formatTtsSetting(ttsResult.settings.rate, "%")} · hauteur {formatTtsSetting(ttsResult.settings.pitch, "Hz")} · volume {formatTtsSetting(ttsResult.settings.volume, "%")} · graves {formatTtsSetting(ttsResult.settings.bass, "dB")} · présence {formatTtsSetting(ttsResult.settings.presence, "dB")} · brillance {formatTtsSetting(ttsResult.settings.brilliance, "dB")}</small> : null}<audio ref={ttsAudioRef} controls preload="metadata" src={ttsOutputUrl} onTimeUpdate={syncActiveWord} onPlay={() => { setTtsPlaying(true); setTtsMessage("Lecture mot par mot : un seul mot reste visible pendant sa prononciation."); syncActiveWord(); }} onPause={() => { setTtsPlaying(false); setActiveWordIndex(-1); }} onEnded={() => { setTtsPlaying(false); setActiveWordIndex(-1); }}><track kind="captions" srcLang={ttsResult.language} label="Sous-titres mot par mot" src={`${SPEECH_SERVER}${ttsResult.subtitleUrl}`} />Ton navigateur ne peut pas lire cet audio.</audio><div className="ccs-tts-active-word" aria-live="polite">{activeWordIndex >= 0 ? ttsResult.wordCues[activeWordIndex]?.text : " "}</div><div className="ccs-tts-text-audit"><strong>✓ TEXTE INTÉGRAL + MOTS SYNCHRONISÉS</strong><span>{ttsResult.textAudit.characterCount.toLocaleString("fr-FR")} caractères · {ttsResult.textAudit.wordCount.toLocaleString("fr-FR")} mots · {ttsResult.wordTimingAudit.cueCount.toLocaleString("fr-FR")} mots horodatés · {formatAudioDuration(ttsResult.audioAudit.durationSeconds)} · {formatAudioSize(ttsResult.audioAudit.byteCount)}</span><small>Chaque mot possède son intervalle WordBoundary exact ; les pauses restent vides.</small></div></div><div className="ccs-tts-result-actions"><button className="ccs-primary-button ccs-step-submit" type="button" onClick={() => void prepareGeneratedVoice()} disabled={loadingGeneratedVoice}>{loadingGeneratedVoice ? "Préparation…" : "Étape suivante : nettoyer la voix"}<span>→</span></button><button className="ccs-voice-download" type="button" onClick={() => void downloadTtsAudio()} disabled={downloadingAudio}>{downloadingAudio ? "Export en cours…" : "Télécharger l’audio complet"}<span>↓</span></button><button className="ccs-voice-download" type="button" onClick={() => void downloadTtsSubtitles()} disabled={downloadingAudio}>Télécharger les sous-titres <span>↓</span></button></div></div> : null}
       <span className="sr-only">TEXTE INTÉGRAL CONTRÔLÉ</span>
       {ttsMessage ? <p className={`ccs-tts-message ${ttsStatus === "error" ? "is-error" : ""}`} role={ttsStatus === "error" ? "alert" : "status"}>{ttsMessage}</p> : null}
    </section>
    </> : null}
    {flow === "polish" ? <>
    <div className="ccs-voice-step-heading"><div><span>ÉTAPE 2 · AVANT RENDU FINAL</span><strong>Nettoyer la voix</strong><small>{source === "generated" ? "La voix générée est maintenant traitée comme une source audio." : "Importe ta prise, puis contrôle l’avant / après avant le rendu."}</small></div><button type="button" className="ccs-secondary-button" onClick={returnToChoice}>Changer de parcours</button></div>
    <div className="ccs-voice-layout">
      <form className="ccs-voice-controls" onSubmit={processVoice}>
        <label className="ccs-file-picker ccs-voice-file-picker" htmlFor="ccs-voice-file"><span>{file ? "Changer la voix" : "Importer une voix"}</span><small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : "WAV, MP3, M4A, FLAC, OGG ou WEBM · 100 Mo maximum"}</small></label>
        <input id="ccs-voice-file" className="sr-only" type="file" accept="audio/*,.wav,.mp3,.m4a,.flac,.ogg,.opus,.aac,.webm" onChange={selectAudio} />

        <div className="ccs-voice-source-badge"><span>{source === "generated" ? "VOIX GÉNÉRÉE" : "VOIX IMPORTÉE"}</span><strong>{source === "generated" ? "Nettoyage doux du timbre" : "Réduction du bruit et régularisation"}</strong></div>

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
