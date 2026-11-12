"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useEffect, useMemo, useState, type ChangeEvent, type FormEvent } from "react";
import { readableErrorMessage } from "../domain/errors";
import { AUDIO_PIPELINE_STATE_LABELS } from "../domain/audacity-pipeline";
import { useAudioPipelineStatusQuery, useCreateToolsArtifactMutation } from "../store/api";
import { useAppDispatch } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";
import { StudioContextBarSurface } from "./studio-context-bar";
import ToolsQueryError from "./tools-query-error";

type VoicePace = "normal" | "calm" | "fast";
type VoiceHum = "auto" | "off" | "50" | "60";
type VoiceStatus = "idle" | "processing" | "ready" | "error";
type VoiceFlow = "choose" | "polish" | "audacity";

type VolumeAnalysis = {
  maxVolumeDb: number | null;
  meanVolumeDb: number | null;
  clippingLikely?: boolean;
};

type VoiceReport = {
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
  sync?: { audioDurationSeconds?: number };
};

type WordCue = { index: number; text: string; startUs: number; durationUs: number };

type VoicePolishPanelProps = {
  embedded?: boolean;
  studioProjectId?: string;
  studioProjectTitle?: string;
  linkedCapcutDraftId?: string;
  onReplaceCapcutDraft?: (previousDraftId: string, nextDraftId: string, label: string, projectPath?: string) => Promise<void>;
  onOpenAudioCockpit?: () => void;
};

const SPEECH_API_ROOT = "/api/speech";
const CAPCUT_API_ROOT = "/api/capcut";
const MAX_INPUT_BYTES = 100 * 1024 * 1024;
const LOCAL_HEALTH_TIMEOUT_MS = 8000;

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

export default function VoicePolishPanel({ embedded = false, studioProjectId = "", studioProjectTitle = "", linkedCapcutDraftId = "", onReplaceCapcutDraft, onOpenAudioCockpit }: VoicePolishPanelProps = {}) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const [flow, setFlow] = useState<VoiceFlow>("choose");
  const [file, setFile] = useState<File | null>(null);
  const [pace, setPace] = useState<VoicePace>("normal");
  const [hum, setHum] = useState<VoiceHum>("auto");
  const [declip, setDeclip] = useState(false);
  const [inputUrl, setInputUrl] = useState<string | null>(null);
  const [status, setStatus] = useState<VoiceStatus>("idle");
  const [result, setResult] = useState<VoiceResult | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [voiceServerState, setVoiceServerState] = useState<"checking" | "ready" | "offline">("checking");
  const [downloadingAudio, setDownloadingAudio] = useState(false);
  const [capcutSyncStatus, setCapcutSyncStatus] = useState<"idle" | "processing" | "ready" | "error">("idle");
  const [capcutSyncMessage, setCapcutSyncMessage] = useState<string | null>(null);
  const [capcutSyncResult, setCapcutSyncResult] = useState<{ draftId: string; projectPath: string; timelineCount: number; textSegmentCount: number } | null>(null);
  const [capcutOperationId, setCapcutOperationId] = useState("");
  const [capcutOffsetSeconds, setCapcutOffsetSeconds] = useState(0);
  useEffect(() => {
    let cancelled = false;
    fetchLocalHealth<{ ready?: boolean }>(`${SPEECH_API_ROOT}/voice-polish/health`)
      .then(({ ok, payload }) => { if (!cancelled) setVoiceServerState(ok && payload?.ready ? "ready" : "offline"); })
      .catch(() => { if (!cancelled) setVoiceServerState("offline"); });
    return () => { cancelled = true; };
  }, []);

  useEffect(() => () => {
    if (inputUrl?.startsWith("blob:")) URL.revokeObjectURL(inputUrl);
  }, [inputUrl]);

  const outputUrl = result?.audioUrl || null;
  const downloadName = useMemo(() => `${file?.name.replace(/\.[^.]+$/, "") || "voix"}-propre.wav`, [file]);
  const canProcess = Boolean(file) && voiceServerState === "ready" && status !== "processing";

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

  function chooseImport() {
    replaceVoiceFile(null);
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
    const operation = createScopedToolRun(
      "voice",
      { projectId: studioProjectId, draftId: linkedCapcutDraftId },
      [`${file.name}:${file.size}:${file.lastModified}`],
      { action: "polish", source: "recorded", pace, hum, declip },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const formData = new FormData();
      formData.set("audio", file);
      formData.set("source", "recorded");
      formData.set("pace", pace);
      formData.set("hum", hum);
      formData.set("declip", String(declip));
      const response = await fetch(`${SPEECH_API_ROOT}/voice-polish`, { method: "POST", body: formData });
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

  async function downloadAudioFile(url: string, name: string) {
    if (downloadingAudio) return;
    setDownloadingAudio(true);
    try {
      const response = await fetch(url, { cache: "no-store" });
      if (!response.ok) throw new Error("Le fichier audio est introuvable.");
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

  async function downloadPolishedSubtitles() {
    if (!result?.subtitleUrl) return;
    try {
      await downloadAudioFile(result.subtitleUrl, result.subtitleDownloadName || "narration-mot-par-mot.srt");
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
      const preflightResponse = await fetch(`${CAPCUT_API_ROOT}/control/projects/${encodeURIComponent(linkedCapcutDraftId)}/voice-sync/preflight`, { method: "POST", headers: { "Content-Type": "application/json" }, body });
      const preflight = await preflightResponse.json().catch(() => null) as { operationId?: string; error?: string } | null;
      if (!preflightResponse.ok || !preflight?.operationId) throw new Error(preflight?.error || "La préparation CapCut a échoué.");
      setCapcutOperationId(preflight.operationId);
      const applyResponse = await fetch(`${CAPCUT_API_ROOT}/control/projects/${encodeURIComponent(linkedCapcutDraftId)}/voice-sync/apply`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ title: studioProjectTitle, voiceJobId: result.jobId, offsetSeconds: capcutOffsetSeconds, audioDurationSeconds: result.sync?.audioDurationSeconds || 0, operationId: preflight.operationId }) });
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

  return <section className={`ccs-voice-panel ${embedded ? "ccs-voice-embedded" : ""}`} aria-labelledby="ccs-voice-title">
    {embedded ? <StudioContextBarSurface surface="tool:voice">
      <span className="studio-contextbar-label"><small>PARCOURS VOIX OFF</small><strong>{flow === "choose" ? "Choisir une source" : flow === "audacity" ? "Prise Audacity" : "Nettoyer avant le rendu"}</strong></span>
      <div className="studio-contextbar-linear studio-contextbar-grow">
        <span className="studio-contextbar-step">1</span><button type="button" className={`studio-contextbar-action ${flow === "choose" ? "studio-contextbar-primary" : ""}`} onClick={returnToChoice}>Choisir</button>
        <span className="studio-contextbar-arrow" aria-hidden="true">→</span>
        <span className="studio-contextbar-step">2</span><span className="studio-contextbar-action studio-contextbar-quiet">{flow === "polish" ? "Nettoyer" : "Importer / Audacity"}</span>
      </div>
      <span className="studio-contextbar-spacer" />
      <span className="studio-contextbar-note">{flow === "polish" && file ? file.name : "Une seule étape à la fois"}</span>
    </StudioContextBarSurface> : null}
    <div className="ccs-voice-heading"><div><p className="ccs-eyebrow">MODULE LOCAL · VOIX OFF</p><h1 id="ccs-voice-title">Préparer une voix pour le rendu.</h1><p>Choisis une source : importe une voix existante à nettoyer ou charge une prise du projet Audacity lié.</p></div><span className={`ccs-inline-state ${status === "processing" ? "creating" : status === "ready" ? "ready" : status === "error" ? "error" : ""}`}>{flow === "choose" ? "CHOIX À FAIRE" : status === "processing" ? "TRAITEMENT" : status === "ready" ? "PRÊT À ÉCOUTER" : status === "error" ? "À VÉRIFIER" : flow === "audacity" ? "SOURCE AUDACITY" : "ÉTAPE 2 · NETTOYER"}</span></div>
    {flow === "choose" ? <section className="ccs-voice-chooser" aria-labelledby="ccs-voice-choice-title">
      <div className="ccs-voice-chooser-heading"><div><p className="ccs-eyebrow">ÉTAPE 1 · SOURCE</p><h2 id="ccs-voice-choice-title">Comment veux-tu charger ta voix ?</h2><p>Importe une source existante ou charge la dernière prise du projet Audacity lié.</p></div><span className="ccs-voice-chooser-count">2 parcours</span></div>
      <div className="ccs-voice-route-grid">
        <button type="button" className="ccs-voice-route-card" onClick={chooseImport}><span className="ccs-voice-route-icon">↥</span><span><strong>Importer ma voix</strong><small>Ma voix existante à nettoyer localement avant de l’utiliser.</small></span><span className="ccs-voice-route-arrow">→</span></button>
        <button type="button" className="ccs-voice-route-card" onClick={chooseAudacity}><span className="ccs-voice-route-icon">◉</span><span><strong>Utiliser un projet Audacity</strong><small>Charger une prise déjà traitée par le pipeline, ou rejoindre le cockpit audio.</small></span><span className="ccs-voice-route-arrow">→</span></button>
      </div>
      <p className="ccs-voice-chooser-note"><strong>Source disponible :</strong> importe un fichier audio ou sélectionne une prise du projet Audacity lié.</p>
    </section> : null}
    {flow === "audacity" ? <AudacitySourcePanel
      studioProjectId={studioProjectId}
      studioProjectTitle={studioProjectTitle}
      linkedCapcutDraftId={linkedCapcutDraftId}
      onBack={returnToChoice}
      onOpenAudioCockpit={onOpenAudioCockpit}
      onFileReady={(nextFile) => { replaceVoiceFile(nextFile); setFlow("polish"); setMessage("Variante Audacity chargée : poursuis le nettoyage ci-dessous ou retourne au cockpit audio pour la validation."); }}
    /> : null}
    {flow === "polish" ? <>
    <div className="ccs-voice-step-heading"><div><span>ÉTAPE 2 · AVANT RENDU FINAL</span><strong>Nettoyer la voix</strong><small>Contrôle ta prise et compare l’avant / après avant de l’utiliser.</small></div><button type="button" className="ccs-secondary-button" onClick={returnToChoice}>Changer de parcours</button></div>
    <div className="ccs-voice-layout">
      <form className="ccs-voice-controls" onSubmit={processVoice}>
        <label className="ccs-file-picker ccs-voice-file-picker" htmlFor="ccs-voice-file"><span>{file ? "Changer la voix" : "Importer une voix"}</span><small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : "WAV, MP3, M4A, FLAC, OGG ou WEBM · 100 Mo maximum"}</small></label>
        <input id="ccs-voice-file" className="sr-only" type="file" accept="audio/*,.wav,.mp3,.m4a,.flac,.ogg,.opus,.aac,.webm" onChange={selectAudio} />

        <div className="ccs-voice-source-badge"><span>VOIX IMPORTÉE</span><strong>Réduction du bruit et régularisation</strong></div>

        <span className="ccs-field-label">Cadence</span>
        <div className="ccs-choice-grid ccs-voice-pace-grid" aria-label="Cadence de la voix">
          {([{ value: "normal", label: "Normale", note: "sans changement" }, { value: "calm", label: "Posée", note: "−4 %" }, { value: "fast", label: "Rapide", note: "+4 %" }] as Array<{ value: VoicePace; label: string; note: string }>).map((option) => <button key={option.value} type="button" className={pace === option.value ? "selected" : ""} onClick={() => setPace(option.value)} aria-pressed={pace === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
        </div>

        <label className="ccs-field-label" htmlFor="ccs-voice-hum">Ronflette secteur</label>
        <select id="ccs-voice-hum" className="ccs-text-input" value={hum} onChange={(event) => setHum(event.target.value as VoiceHum)}><option value="auto">Détection automatique</option><option value="off">Désactivée</option><option value="50">Forcer 50 Hz</option><option value="60">Forcer 60 Hz</option></select>
        <div className="ccs-check-list"><label aria-label="Réparer le clipping"><input type="checkbox" checked={declip} onChange={(event) => setDeclip(event.target.checked)} /><span><strong>Réparer une saturation éventuelle</strong><small>À activer seulement si la prise atteint 0 dB et produit de la distorsion.</small></span></label></div>

        <button className="ccs-primary-button ccs-step-submit" type="submit" disabled={!canProcess}>{status === "processing" ? "Nettoyage local en cours…" : "Nettoyer la voix avant le rendu"}<span>→</span></button>
        {voiceServerState !== "ready" ? <small className="ccs-field-note">{voiceServerState === "checking" ? "Vérification du moteur voix…" : "Le serveur local voix doit être démarré pour traiter un fichier."}</small> : null}
      </form>

      <div className="ccs-voice-result" aria-live="polite">
        <div className="ccs-voice-result-heading"><div><span className="ccs-card-kicker">AVANT / APRÈS</span><h3>{result ? "Résultat à contrôler" : "Nettoyage avant rendu final"}</h3></div><span>{result?.report.hum?.applied && result.report.hum.applied !== "off" ? `hum ${result.report.hum.applied} Hz` : "local"}</span></div>
            {result && inputUrl && outputUrl ? <div className="ccs-voice-players"><label htmlFor="ccs-voice-source-preview"><span>Source</span><audio id="ccs-voice-source-preview" controls src={inputUrl}><track kind="captions" srcLang="fr" label="Pas de sous-titres audio" src="data:text/vtt,WEBVTT%0A" />Ton navigateur ne peut pas lire cet audio.</audio></label><label htmlFor="ccs-voice-result-preview"><span>Voix traitée</span><audio id="ccs-voice-result-preview" controls src={outputUrl}><track kind="captions" srcLang="fr" label={result.subtitleUrl ? "Sous-titres mot par mot" : "Pas de sous-titres audio"} src={result.subtitleUrl || "data:text/vtt,WEBVTT%0A"} />Ton navigateur ne peut pas lire cet audio.</audio></label><button className="ccs-voice-download" type="button" onClick={() => void downloadPolishedAudio()} disabled={downloadingAudio}>{downloadingAudio ? "Export en cours…" : "Télécharger la voix propre"}<span>↓</span></button>{result.subtitleUrl ? <button className="ccs-voice-download" type="button" onClick={() => void downloadPolishedSubtitles()} disabled={downloadingAudio}>Télécharger les sous-titres <span>↓</span></button> : null}</div> : <div className="ccs-voice-empty"><strong>Étape de nettoyage à faire · Écoute obligatoire</strong><p>{file ? "Lance le nettoyage puis compare la source et la version propre avant de l’ajouter au rendu final." : "Sélectionne une voix pour lancer le nettoyage local avant le rendu final."}</p></div>}
        {result ? <div className="ccs-voice-report"><div><strong>{formatDb(result.report.analysis?.before?.meanVolumeDb)}</strong><small>niveau moyen avant</small></div><div><strong>{formatDb(result.report.analysis?.after?.meanVolumeDb)}</strong><small>niveau moyen après</small></div><div><strong>{result.report.hum?.applied === "off" ? "—" : `${result.report.hum?.applied} Hz`}</strong><small>ronflette traitée</small></div></div> : null}
        {result?.report.notes?.length ? <p className="ccs-voice-note">{result.report.notes[0]}</p> : null}
        {result?.report.coverage?.deReverb ? <p className="ccs-voice-note muted">Limite actuelle : la dés-réverbération avancée n’est pas activée dans ce profil.</p> : null}
      </div>
    </div>
    {result ? <div className="ccs-voice-ready"><strong>Voix prête pour le rendu final</strong><span>Écoute l’avant / après, puis télécharge la version propre pour ton montage.</span>{result.wordCues && result.wordCues.length > 0 && linkedCapcutDraftId ? <><label className="ccs-field-label" htmlFor="ccs-voice-offset">Décalage dans CapCut (secondes)</label><input id="ccs-voice-offset" className="ccs-text-input" type="number" min="0" step="0.01" value={capcutOffsetSeconds} onChange={(event) => setCapcutOffsetSeconds(Math.max(0, Number(event.target.value) || 0))} /><button className="ccs-primary-button ccs-step-submit" type="button" onClick={() => void addVoiceToCapcut()} disabled={capcutSyncStatus === "processing"}>{capcutSyncStatus === "processing" ? "Copie CapCut en cours…" : capcutSyncStatus === "ready" ? "Copie CapCut créée" : "Ajouter voix + mots dans une copie CapCut"}<span>→</span></button>{capcutSyncResult ? <small>Nouvelle copie : {capcutSyncResult.draftId} · audit validé : {capcutSyncResult.timelineCount} miroir(s), {capcutSyncResult.textSegmentCount} mot(s).</small> : null}</> : <small>La synchronisation mot par mot nécessite des timecodes disponibles pour la prise importée.</small>}</div> : null}
    {capcutSyncMessage ? <div className={`ccs-${capcutSyncStatus === "error" ? "error" : "message"}`} role={capcutSyncStatus === "error" ? "alert" : "status"}>{capcutSyncMessage}</div> : null}
    {message ? <div className={`ccs-${status === "error" ? "error" : "message"}`} role={status === "error" ? "alert" : "status"}>{message}</div> : null}
    </> : null}
  </section>;
}

function formatDb(value: number | null | undefined): string {
  return typeof value === "number" && Number.isFinite(value) ? `${value.toFixed(1)} dB` : "—";
}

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
