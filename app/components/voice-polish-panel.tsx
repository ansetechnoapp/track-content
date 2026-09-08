"use client";

import { useEffect, useMemo, useState, type ChangeEvent, type FormEvent } from "react";
import { StudioContextBarSurface } from "./studio-context-bar";

type VoiceSource = "generated" | "recorded";
type VoicePace = "normal" | "calm" | "fast";
type VoiceHum = "auto" | "off" | "50" | "60";
type VoiceStatus = "idle" | "processing" | "ready" | "error";
type TtsVoice = "male" | "female";
type TtsStatus = "idle" | "processing" | "ready" | "error";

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
};

type TtsResult = {
  jobId: string;
  audioUrl: string;
  downloadName: string;
  voice: TtsVoice;
  voiceLabel: string;
  characterCount: number;
};

const SPEECH_SERVER = "http://127.0.0.1:8789";
const MAX_INPUT_BYTES = 100 * 1024 * 1024;
const MAX_TTS_CHARACTERS = 20000;
const TTS_VOICES: Array<{ value: TtsVoice; label: string; note: string }> = [
  { value: "male", label: "Rémy", note: "voix masculine" },
  { value: "female", label: "Vivienne", note: "voix féminine" },
];

export default function VoicePolishPanel({ embedded = false }: { embedded?: boolean } = {}) {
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
  const [ttsStatus, setTtsStatus] = useState<TtsStatus>("idle");
  const [ttsResult, setTtsResult] = useState<TtsResult | null>(null);
  const [ttsMessage, setTtsMessage] = useState<string | null>(null);
  const [ttsEngineState, setTtsEngineState] = useState<"checking" | "ready" | "offline">("checking");

  useEffect(() => {
    let cancelled = false;
    fetch(`${SPEECH_SERVER}/api/speech/voice-polish/health`, { cache: "no-store" })
      .then(async (response) => ({ ok: response.ok, payload: await response.json().catch(() => null) as { ready?: boolean } | null }))
      .then(({ ok, payload }) => { if (!cancelled) setVoiceServerState(ok && payload?.ready ? "ready" : "offline"); })
      .catch(() => { if (!cancelled) setVoiceServerState("offline"); });
    return () => { cancelled = true; };
  }, []);

  useEffect(() => {
    let cancelled = false;
    fetch(`${SPEECH_SERVER}/api/speech/tts/health`, { cache: "no-store" })
      .then(async (response) => ({ ok: response.ok, payload: await response.json().catch(() => null) as { ready?: boolean } | null }))
      .then(({ ok, payload }) => { if (!cancelled) setTtsEngineState(ok && payload?.ready ? "ready" : "offline"); })
      .catch(() => { if (!cancelled) setTtsEngineState("offline"); });
    return () => { cancelled = true; };
  }, []);

  useEffect(() => () => {
    if (inputUrl?.startsWith("blob:")) URL.revokeObjectURL(inputUrl);
  }, [inputUrl]);

  const outputUrl = result ? `${SPEECH_SERVER}${result.audioUrl}` : null;
  const ttsOutputUrl = ttsResult ? `${SPEECH_SERVER}${ttsResult.audioUrl}` : null;
  const ttsCharacterCount = [...ttsText].length;
  const downloadName = useMemo(() => `${file?.name.replace(/\.[^.]+$/, "") || "voix"}-propre.wav`, [file]);
  const canProcess = Boolean(file) && voiceServerState === "ready" && status !== "processing";
  const canGenerateTts = Boolean(ttsText.trim()) && ttsCharacterCount <= MAX_TTS_CHARACTERS && ttsEngineState === "ready" && ttsStatus !== "processing";

  function selectAudio(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] || null;
    setMessage(null);
    setResult(null);
    setStatus("idle");
    if (inputUrl?.startsWith("blob:")) URL.revokeObjectURL(inputUrl);
    if (!nextFile) {
      setFile(null);
      setInputUrl(null);
      return;
    }
    if (nextFile.size > MAX_INPUT_BYTES) {
      setFile(null);
      setInputUrl(null);
      setStatus("error");
      setMessage("La voix doit faire moins de 100 Mo.");
      event.target.value = "";
      return;
    }
    setFile(nextFile);
    setInputUrl(URL.createObjectURL(nextFile));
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
    try {
      const formData = new FormData();
      formData.set("audio", file);
      formData.set("source", source);
      formData.set("pace", pace);
      formData.set("hum", source === "recorded" ? hum : "off");
      formData.set("declip", String(declip));
      const response = await fetch(`${SPEECH_SERVER}/api/speech/voice-polish`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as Partial<VoiceResult> & { error?: string } | null;
      if (!response.ok || !payload?.jobId || !payload.audioUrl || !payload.reportUrl || !payload.report) throw new Error(payload?.error || "Le traitement vocal a échoué.");
      setResult(payload as VoiceResult);
      setStatus("ready");
      setMessage("Voix nettoyée localement. Écoute l’avant / après avant de l’utiliser dans la vidéo.");
    } catch (reason) {
      setStatus("error");
      setMessage(reason instanceof Error ? reason.message : "Le traitement vocal a échoué.");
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
    try {
      const response = await fetch(`${SPEECH_SERVER}/api/speech/tts`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text, voice: ttsVoice }),
      });
      const payload = await response.json().catch(() => null) as Partial<TtsResult> & { error?: string } | null;
      if (!response.ok || !payload?.jobId || !payload.audioUrl || !payload.downloadName) throw new Error(payload?.error || "La génération de la narration a échoué.");
      setTtsResult(payload as TtsResult);
      setTtsStatus("ready");
      setTtsMessage("Narration générée. Écoute-la avant de l’ajouter à ton montage.");
    } catch (reason) {
      setTtsStatus("error");
      setTtsMessage(reason instanceof Error ? reason.message : "La génération de la narration a échoué.");
    }
  }

  return <section className={`ccs-voice-panel ${embedded ? "ccs-voice-embedded" : ""}`} aria-labelledby="ccs-voice-title">
    {embedded ? <StudioContextBarSurface surface="tool:voice">
      <span className="studio-contextbar-label"><small>OUTIL ACTIF</small><strong>Nettoyage voix off</strong></span>
      <div className="studio-contextbar-linear studio-contextbar-grow">
        <span className="studio-contextbar-step">1</span>
        <label className="studio-contextbar-action studio-contextbar-primary studio-contextbar-file" htmlFor="ccs-voice-file">{file ? "Changer la voix" : "Importer une voix"}</label>
        <span className="studio-contextbar-arrow" aria-hidden="true">→</span>
        <span className="studio-contextbar-step">2</span>
        <button type="button" className="studio-contextbar-action" onClick={() => void processVoice()} disabled={!canProcess}>{status === "processing" ? "Nettoyage…" : "Nettoyer la voix"}</button>
      </div>
      <span className="studio-contextbar-spacer" />
      <span className="studio-contextbar-note">{voiceServerState === "ready" ? file?.name || "Aucun fichier sélectionné" : voiceServerState === "checking" ? "Moteur local en vérification" : "Moteur local hors ligne"}</span>
    </StudioContextBarSurface> : null}
    <div className="ccs-voice-heading"><div><p className="ccs-eyebrow">MODULE LOCAL · VOIX OFF</p><h1 id="ccs-voice-title">Créer ou nettoyer une narration.</h1><p>Colle ton texte pour générer une voix masculine ou féminine, ou importe une prise existante à nettoyer avant CapCut.</p></div><span className={`ccs-inline-state ${ttsStatus === "processing" || status === "processing" ? "creating" : ttsStatus === "ready" || status === "ready" ? "ready" : ttsStatus === "error" || status === "error" ? "error" : ""}`}>{ttsStatus === "processing" ? "GÉNÉRATION" : status === "processing" ? "TRAITEMENT" : ttsStatus === "ready" || status === "ready" ? "PRÊT À ÉCOUTER" : ttsStatus === "error" || status === "error" ? "À VÉRIFIER" : "TEXTE OU FICHIER À CHOISIR"}</span></div>
    <section className="ccs-tts-card" aria-labelledby="ccs-tts-title">
      <div className="ccs-tts-heading"><div><p className="ccs-eyebrow">NOUVEAU · TEXTE VERS VOIX</p><h2 id="ccs-tts-title">Colle un texte, choisis une voix.</h2><p>Génère une narration MP3 avec les deux voix françaises disponibles, puis écoute-la ou télécharge-la.</p></div><span className={`ccs-inline-state ${ttsStatus === "processing" ? "creating" : ttsStatus}`}>{ttsStatus === "processing" ? "GÉNÉRATION" : ttsStatus === "ready" ? "PRÊT À ÉCOUTER" : ttsStatus === "error" ? "À VÉRIFIER" : "EN ATTENTE"}</span></div>
      <form className="ccs-tts-body" onSubmit={generateTts}>
        <div className="ccs-tts-text-column">
          <label className="ccs-field-label" htmlFor="ccs-tts-text">Texte de la narration</label>
          <textarea id="ccs-tts-text" className="ccs-tts-textarea" rows={7} value={ttsText} maxLength={MAX_TTS_CHARACTERS + 200} onChange={(event) => { setTtsText(event.target.value); setTtsResult(null); setTtsMessage(null); if (ttsStatus !== "processing") setTtsStatus("idle"); }} placeholder="Colle ici le texte que la voix doit lire…" aria-describedby="ccs-tts-text-note" />
          <div className="ccs-tts-text-meta" id="ccs-tts-text-note"><small>Les retours à la ligne créent des pauses naturelles.</small><span className={ttsCharacterCount > MAX_TTS_CHARACTERS ? "is-over" : ""}>{ttsCharacterCount.toLocaleString("fr-FR")} / {MAX_TTS_CHARACTERS.toLocaleString("fr-FR")}</span></div>
        </div>
        <div className="ccs-tts-options">
          <span className="ccs-field-label">Voix</span>
          <div className="ccs-choice-grid ccs-tts-voice-grid" aria-label="Voix de narration">
            {TTS_VOICES.map((option) => <button key={option.value} type="button" className={ttsVoice === option.value ? "selected" : ""} onClick={() => { setTtsVoice(option.value); setTtsResult(null); setTtsMessage(null); }} aria-pressed={ttsVoice === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
          </div>
          <button className="ccs-primary-button ccs-full-button" type="submit" disabled={!canGenerateTts}>{ttsStatus === "processing" ? "Génération en cours…" : "Générer la narration"}<span>→</span></button>
          <small className="ccs-field-note">{ttsEngineState === "checking" ? "Vérification du moteur vocal…" : ttsEngineState === "ready" ? "Moteur vocal prêt · texte envoyé pour synthèse." : "Le moteur vocal est hors ligne. Redémarre le serveur local."}</small>
        </div>
      </form>
      {ttsResult && ttsOutputUrl ? <div className="ccs-tts-result"><div><span>APERÇU · {ttsResult.voiceLabel}</span><audio controls src={ttsOutputUrl}><track kind="captions" srcLang="fr" label="Pas de sous-titres audio" src="data:text/vtt,WEBVTT%0A" />Ton navigateur ne peut pas lire cet audio.</audio></div><a className="ccs-voice-download" href={ttsOutputUrl} download={ttsResult.downloadName}>Télécharger la narration <span>↓</span></a></div> : null}
      {ttsMessage ? <p className={`ccs-tts-message ${ttsStatus === "error" ? "is-error" : ""}`} role={ttsStatus === "error" ? "alert" : "status"}>{ttsMessage}</p> : null}
    </section>
    <div className="ccs-voice-layout">
      <form className="ccs-voice-controls" onSubmit={processVoice}>
        <label className="ccs-file-picker ccs-voice-file-picker" htmlFor="ccs-voice-file"><span>{file ? "Changer la voix" : "Importer une voix"}</span><small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : "WAV, MP3, M4A, FLAC, OGG ou WEBM · 100 Mo maximum"}</small></label>
        <input id="ccs-voice-file" className="sr-only" type="file" accept="audio/*,.wav,.mp3,.m4a,.flac,.ogg,.opus,.aac,.webm" onChange={selectAudio} />

        <span className="ccs-field-label">Type de voix</span>
        <div className="ccs-choice-grid ccs-voice-choice-grid" aria-label="Type de voix">
          <button type="button" className={source === "generated" ? "selected" : ""} onClick={() => setSource("generated")} aria-pressed={source === "generated"}><strong>Voix générée</strong><small>traitement doux, timbre préservé</small></button>
          <button type="button" className={source === "recorded" ? "selected" : ""} onClick={() => setSource("recorded")} aria-pressed={source === "recorded"}><strong>Ma voix</strong><small>bruit, clics et niveau régularisés</small></button>
        </div>

        <span className="ccs-field-label">Cadence</span>
        <div className="ccs-choice-grid ccs-voice-pace-grid" aria-label="Cadence de la voix">
          {([{ value: "normal", label: "Normale", note: "sans changement" }, { value: "calm", label: "Posée", note: "−4 %" }, { value: "fast", label: "Rapide", note: "+4 %" }] as Array<{ value: VoicePace; label: string; note: string }>).map((option) => <button key={option.value} type="button" className={pace === option.value ? "selected" : ""} onClick={() => setPace(option.value)} aria-pressed={pace === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
        </div>

        {source === "recorded" ? <>
          <label className="ccs-field-label" htmlFor="ccs-voice-hum">Ronflette secteur</label>
          <select id="ccs-voice-hum" className="ccs-text-input" value={hum} onChange={(event) => setHum(event.target.value as VoiceHum)}><option value="auto">Détection automatique</option><option value="off">Désactivée</option><option value="50">Forcer 50 Hz</option><option value="60">Forcer 60 Hz</option></select>
          <div className="ccs-check-list"><label aria-label="Réparer le clipping"><input type="checkbox" checked={declip} onChange={(event) => setDeclip(event.target.checked)} /><span><strong>Réparer une saturation éventuelle</strong><small>À activer seulement si la prise atteint 0 dB et produit de la distorsion.</small></span></label></div>
        </> : <small className="ccs-field-note">Le profil généré évite les nettoyages agressifs pour ne pas donner un son artificiel.</small>}

        <button className="ccs-primary-button ccs-full-button" type="submit" disabled={!canProcess}>{status === "processing" ? "Nettoyage local en cours…" : "Nettoyer la voix automatiquement"}<span>→</span></button>
        {voiceServerState !== "ready" ? <small className="ccs-field-note">{voiceServerState === "checking" ? "Vérification du moteur voix…" : "Le serveur local voix doit être démarré pour traiter un fichier."}</small> : null}
      </form>

      <div className="ccs-voice-result" aria-live="polite">
        <div className="ccs-voice-result-heading"><div><span className="ccs-card-kicker">AVANT / APRÈS</span><h3>{result ? "Résultat à contrôler" : "Le résultat apparaîtra ici"}</h3></div><span>{result?.report.hum?.applied && result.report.hum.applied !== "off" ? `hum ${result.report.hum.applied} Hz` : "local"}</span></div>
        {result && inputUrl && outputUrl ? <div className="ccs-voice-players"><label htmlFor="ccs-voice-source-preview"><span>Source</span><audio id="ccs-voice-source-preview" controls src={inputUrl}><track kind="captions" srcLang="fr" label="Pas de sous-titres audio" src="data:text/vtt,WEBVTT%0A" />Ton navigateur ne peut pas lire cet audio.</audio></label><label htmlFor="ccs-voice-result-preview"><span>Voix traitée</span><audio id="ccs-voice-result-preview" controls src={outputUrl}><track kind="captions" srcLang="fr" label="Pas de sous-titres audio" src="data:text/vtt,WEBVTT%0A" />Ton navigateur ne peut pas lire cet audio.</audio></label><a className="ccs-voice-download" href={outputUrl} download={downloadName}>Télécharger la voix propre <span>↓</span></a></div> : <div className="ccs-voice-empty"><strong>Écoute obligatoire</strong><p>Le traitement reste local et réversible : compare toujours la source avec la version propre avant de la placer dans ton montage.</p></div>}
        {result ? <div className="ccs-voice-report"><div><strong>{formatDb(result.report.analysis?.before?.meanVolumeDb)}</strong><small>niveau moyen avant</small></div><div><strong>{formatDb(result.report.analysis?.after?.meanVolumeDb)}</strong><small>niveau moyen après</small></div><div><strong>{result.report.hum?.applied === "off" ? "—" : `${result.report.hum?.applied} Hz`}</strong><small>ronflette traitée</small></div></div> : null}
        {result?.report.notes?.length ? <p className="ccs-voice-note">{result.report.notes[0]}</p> : null}
        {result?.report.coverage?.deReverb ? <p className="ccs-voice-note muted">Limite actuelle : la dés-réverbération avancée n’est pas activée dans ce profil.</p> : null}
      </div>
    </div>
    {message ? <div className={`ccs-${status === "error" ? "error" : "message"}`} role={status === "error" ? "alert" : "status"}>{message}</div> : null}
  </section>;
}

function formatDb(value: number | null | undefined): string {
  return typeof value === "number" && Number.isFinite(value) ? `${value.toFixed(1)} dB` : "—";
}
