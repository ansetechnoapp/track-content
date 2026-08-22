"use client";

import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type FormEvent } from "react";

type Sensitivity = "prudent" | "normal" | "agressif";
type AnalysisState = "idle" | "analyzing" | "ready";
type SpeechServerState = "checking" | "ready" | "offline";
type ProcessingProfile = "rapide" | "renforce";
type AssistantKey = "mediaInfo" | "sceneDetection" | "subtitleSync" | "visualCheck" | "losslessCut";

type SpeechSegment = {
  start: number;
  end: number;
  text?: string;
  confidence?: number;
  confidenceEstimated?: boolean;
  reason?: string;
};

type SpeechAnalysis = {
  duration: number;
  segments: SpeechSegment[];
  warnings: string[];
  assistants?: ToolReport[];
  engine: string;
};

type SpeechServerHealth = {
  ffmpeg?: boolean;
  ready?: boolean;
  vadReady?: boolean;
  whisperModel?: string | null;
  optionalTools?: Omit<AssistantAvailability, "losslessCut">;
  message?: string;
};

type SpeechServerCapabilities = {
  ffmpeg: boolean;
  vad: boolean;
  model: string | null;
};

type ResearchTool = {
  name: string;
  category: string;
  description: string;
  value: string;
  status: "déjà utilisé" | "à ajouter" | "option";
  url: string;
};

type AssistantSelection = Record<AssistantKey, boolean>;
type AssistantAvailability = { mediaInfo: boolean; sceneDetection: boolean; subtitleSync: boolean; visualCheck: boolean; losslessCut: boolean };
type ToolReport = { key: string; name: string; status: "used" | "unavailable" | "not-selected" | "manual"; detail: string };

const SPEECH_SERVER = "http://127.0.0.1:8789";
const SPEECH_SERVER_UNAVAILABLE = "Le serveur local est indisponible. Lancez « npm run dev » (pas « npm run dev:app »), puis vérifiez la connexion.";
const MAX_INPUT_BYTES = 250 * 1024 * 1024;
const DEFAULT_ASSISTANTS: AssistantSelection = { mediaInfo: true, sceneDetection: true, subtitleSync: false, visualCheck: false, losslessCut: false };

const RESEARCH_TOOLS: ResearchTool[] = [
  { name: "whisper.cpp", category: "Transcription locale", description: "Confirme les mots prononcés et fournit des timecodes exploitables.", value: "Déjà utilisé pour l’analyse CPU", status: "déjà utilisé", url: "https://github.com/ggml-org/whisper.cpp" },
  { name: "Silero VAD", category: "Limites de parole", description: "Resserre le début et la fin des voix avant la transcription.", value: "Déjà utilisé si le modèle est présent", status: "déjà utilisé", url: "https://github.com/snakers4/silero-vad" },
  { name: "PySceneDetect", category: "Changements de plan", description: "Repère les coupes de scène pour éviter de créer des raccords maladroits.", value: "Choix du contrôle renforcé · ponctuel sur CPU", status: "option", url: "https://www.scenedetect.com/docs/latest/" },
  { name: "MediaInfo", category: "Contrôle média", description: "Vérifie codec, résolution, débit, durée et pistes avant le traitement.", value: "Choix du contrôle renforcé · FFmpeg reste le secours", status: "option", url: "https://mediaarea.net/MediaInfo" },
  { name: "FFsubsync", category: "Vérification des timings", description: "Recale un SRT/VTT sur l’audio pour comparer la parole détectée.", value: "Choix du contrôle renforcé · fichier de référence requis", status: "option", url: "https://github.com/smacke/ffsubsync" },
  { name: "OpenCV", category: "Contrôle visuel", description: "Échantillonne quelques images pour repérer des frames très sombres ou illisibles.", value: "Choix du contrôle renforcé · vérification légère", status: "option", url: "https://opencv.org/" },
  { name: "Subtitle Edit", category: "Relecture", description: "Permet de corriger une transcription et d’inspecter la waveform localement.", value: "Contrôle manuel avant publication", status: "à ajouter", url: "https://github.com/SubtitleEdit/subtitleedit" },
  { name: "LosslessCut", category: "Pré-découpe", description: "Retire les longues parties inutiles sans réencodage quand le format le permet.", value: "Gagne du temps et de l’espace disque", status: "option", url: "https://github.com/mifi/lossless-cut" },
  { name: "RNNoise", category: "Bruit audio", description: "Réduit le bruit de fond avant une nouvelle analyse de voix.", value: "À réserver aux prises très bruyantes", status: "option", url: "https://github.com/xiph/rnnoise" },
];

const SENSITIVITY_OPTIONS: Array<{ value: Sensitivity; label: string; note: string }> = [
  { value: "prudent", label: "Prudent", note: "Conserve les passages ambigus" },
  { value: "normal", label: "Normal", note: "Équilibre recommandé" },
  { value: "agressif", label: "Agressif", note: "Retire davantage de voix" },
];

export default function SpeechRemover() {
  const [file, setFile] = useState<File | null>(null);
  const [sourceUrl, setSourceUrl] = useState<string | null>(null);
  const [outputUrl, setOutputUrl] = useState<string | null>(null);
  const [duration, setDuration] = useState<number | null>(null);
  const [sensitivity, setSensitivity] = useState<Sensitivity>("prudent");
  const [keepAmbiguous, setKeepAmbiguous] = useState(true);
  const [mergeShortGaps, setMergeShortGaps] = useState(true);
  const [processingProfile, setProcessingProfile] = useState<ProcessingProfile>("rapide");
  const [assistants, setAssistants] = useState<AssistantSelection>(DEFAULT_ASSISTANTS);
  const [referenceSubtitle, setReferenceSubtitle] = useState<File | null>(null);
  const [analysis, setAnalysis] = useState<SpeechAnalysis | null>(null);
  const [state, setState] = useState<AnalysisState>("idle");
  const [rendering, setRendering] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [serverState, setServerState] = useState<SpeechServerState>("checking");
  const [serverMessage, setServerMessage] = useState("Vérification du moteur local…");
  const [serverCapabilities, setServerCapabilities] = useState<SpeechServerCapabilities>({ ffmpeg: false, vad: false, model: null });
  const [toolAvailability, setToolAvailability] = useState<AssistantAvailability>({ mediaInfo: false, sceneDetection: false, subtitleSync: false, visualCheck: false, losslessCut: true });
  const videoRef = useRef<HTMLVideoElement | null>(null);

  const checkSpeechServer = useCallback(async () => {
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 2500);
    setServerState("checking");
    setServerMessage("Vérification du moteur local…");
    try {
      const response = await fetch(`${SPEECH_SERVER}/health`, { signal: controller.signal, cache: "no-store" });
      const payload = await response.json().catch(() => null) as SpeechServerHealth | null;
      setServerCapabilities({ ffmpeg: Boolean(payload?.ffmpeg), vad: Boolean(payload?.vadReady), model: payload?.whisperModel || null });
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
    } catch {
      setServerCapabilities({ ffmpeg: false, vad: false, model: null });
      setToolAvailability({ mediaInfo: false, sceneDetection: false, subtitleSync: false, visualCheck: false, losslessCut: true });
      setServerState("offline");
      setServerMessage(SPEECH_SERVER_UNAVAILABLE);
    } finally {
      window.clearTimeout(timeout);
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => void checkSpeechServer(), 0);
    return () => window.clearTimeout(timer);
  }, [checkSpeechServer]);

  useEffect(() => () => {
    if (sourceUrl) URL.revokeObjectURL(sourceUrl);
  }, [sourceUrl]);

  useEffect(() => () => {
    if (outputUrl) URL.revokeObjectURL(outputUrl);
  }, [outputUrl]);

  const timelineDuration = analysis?.duration || duration || 1;
  const speechDuration = useMemo(
    () => analysis?.segments.reduce((total, segment) => total + Math.max(0, segment.end - segment.start), 0) || 0,
    [analysis],
  );
  const keepSegments = useMemo(() => buildKeepSegments(timelineDuration, analysis?.segments || []), [analysis, timelineDuration]);
  const percentage = Math.min(100, Math.round((speechDuration / timelineDuration) * 100));
  const keptDuration = useMemo(() => keepSegments.reduce((total, segment) => total + Math.max(0, segment.end - segment.start), 0), [keepSegments]);

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] ?? null;
    if (nextFile && nextFile.size > MAX_INPUT_BYTES) {
      setError("Cette vidéo dépasse la limite locale de 250 Mo.");
      event.target.value = "";
      return;
    }
    setFile(nextFile);
    setAnalysis(null);
    setOutputUrl(null);
    setError(null);
    setState("idle");
    setDuration(null);
    setSourceUrl(nextFile ? URL.createObjectURL(nextFile) : null);
  }

  function seekToSegment(start: number) {
    if (!videoRef.current || outputUrl) return;
    videoRef.current.currentTime = start;
    void videoRef.current.play().catch(() => undefined);
  }

  function updateAssistant(key: AssistantKey, value: boolean) {
    setAssistants((current) => ({ ...current, [key]: value }));
    setAnalysis(null);
    setOutputUrl(null);
    setState("idle");
  }

  function selectReferenceSubtitle(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] ?? null;
    if (nextFile && nextFile.size > 10 * 1024 * 1024) {
      setError("Le fichier SRT/VTT dépasse la limite locale de 10 Mo.");
      event.target.value = "";
      return;
    }
    setReferenceSubtitle(nextFile);
    setAnalysis(null);
    setOutputUrl(null);
    setError(null);
  }

  function readDuration(event: ChangeEvent<HTMLVideoElement>) {
    const nextDuration = Number.isFinite(event.currentTarget.duration) ? event.currentTarget.duration : null;
    setDuration(nextDuration && nextDuration > 0 ? nextDuration : null);
  }

  async function analyze(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!file) {
      setError("Choisissez d’abord une vidéo locale.");
      return;
    }
    if (serverState !== "ready") {
      setError(serverState === "checking" ? "Vérification du moteur local en cours…" : SPEECH_SERVER_UNAVAILABLE);
      return;
    }
    setState("analyzing");
    setAnalysis(null);
    setOutputUrl(null);
    setError(null);
    try {
      const formData = new FormData();
      formData.set("video", file);
      formData.set("sensitivity", sensitivity);
      formData.set("keepAmbiguous", String(keepAmbiguous));
      formData.set("mergeShortGaps", String(mergeShortGaps));
      const selectedAssistants = processingProfile === "renforce" ? assistants : { mediaInfo: false, sceneDetection: false, subtitleSync: false, visualCheck: false, losslessCut: false };
      formData.set("assistants", JSON.stringify(selectedAssistants));
      if (referenceSubtitle) formData.set("referenceSubtitle", referenceSubtitle);
      const response = await fetch(`${SPEECH_SERVER}/api/speech/analyze`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as { error?: string; analysis?: SpeechAnalysis } | null;
      if (!response.ok || !payload?.analysis) throw new Error(payload?.error || "L’analyse locale a échoué.");
      setAnalysis(payload.analysis);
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
    if (!file || !analysis) return;
    if (serverState !== "ready") {
      setError(SPEECH_SERVER_UNAVAILABLE);
      return;
    }
    setRendering(true);
    setError(null);
    setOutputUrl(null);
    try {
      const formData = new FormData();
      formData.set("video", file);
      formData.set("mode", "remove-speech");
      formData.set("segments", JSON.stringify(analysis.segments));
      formData.set("keepAmbiguous", String(keepAmbiguous));
      const response = await fetch(`${SPEECH_SERVER}/api/speech/remove`, { method: "POST", body: formData });
      if (!response.ok) {
        const payload = await response.json().catch(() => null) as { error?: string } | null;
        throw new Error(payload?.error || "La vidéo finale n’a pas pu être créée.");
      }
      setOutputUrl(URL.createObjectURL(await response.blob()));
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

  function reset() {
    setFile(null);
    setAnalysis(null);
    setOutputUrl(null);
    setError(null);
    setState("idle");
    setDuration(null);
    setSourceUrl(null);
    setReferenceSubtitle(null);
    setProcessingProfile("rapide");
    setAssistants(DEFAULT_ASSISTANTS);
  }

  return <section className="workspace-frame speech-remover-space">
    <div className="workspace-heading speech-remover-heading">
      <div>
        <p className="eyebrow">NETTOYEUR DE PAROLES · LOCAL</p>
        <h1>Retirer uniquement les moments parlés.</h1>
        <p>La musique, l’ambiance et les bruits restent dans la vidéo. Seuls les passages où une voix humaine est confirmée par le VAD et la transcription sont retirés ; les cas douteux sont conservés.</p>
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
          <span>{file ? "Changer de vidéo" : "Choisir une vidéo locale"}</span>
          <small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo · fichier local prêt` : "La vidéo ne quitte pas ton ordinateur · 250 Mo maximum"}</small>
        </label>
        <input id="speech-remover-file" className="sr-only" type="file" accept="video/*" onChange={selectFile} />
        {file ? <button className="text-button speech-reset-button" type="button" onClick={reset}>Retirer la vidéo sélectionnée</button> : null}

        <div className="speech-remover-step"><span>02</span><div><strong>Résultat attendu</strong><p>Les passages parlés seront supprimés entièrement, puis les passages non parlés seront rassemblés.</p></div></div>
        <div className="speech-goal" aria-label="Résultat sélectionné"><strong>Supprimer les moments parlés</strong><small>Couper l’image et le son pendant les paroles · garder les plans non parlés</small></div>

        <div className="speech-remover-step"><span>03</span><div><strong>Régler la prudence</strong><p>La prudence agit sur la décision de couper les segments ambigus.</p></div></div>
        <div className="speech-sensitivity-grid" aria-label="Sensibilité de la détection">
          {SENSITIVITY_OPTIONS.map((option) => <button key={option.value} type="button" className={sensitivity === option.value ? "selected" : ""} onClick={() => setSensitivity(option.value)} aria-pressed={sensitivity === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
        </div>

        <div className="speech-remover-step"><span>04</span><div><strong>Protéger le résultat</strong><p>La protection parole uniquement est toujours active : musique, ambiance et bruit ne suffisent jamais pour couper.</p></div></div>
        <div className="speech-options">
          <div className="speech-option"><input id="speech-option-music" type="checkbox" checked readOnly disabled /><label htmlFor="speech-option-music"><strong>Musique ou ambiance protégée</strong><small>VAD + transcription + confiance sont exigés avant toute suppression.</small></label></div>
          <div className="speech-option"><input id="speech-option-ambiguous" type="checkbox" checked={keepAmbiguous} onChange={(event) => setKeepAmbiguous(event.target.checked)} /><label htmlFor="speech-option-ambiguous"><strong>Conserver les passages incertains</strong><small>Recommandé pour les voix faibles, les foules et les bruits.</small></label></div>
          <div className="speech-option"><input id="speech-option-gaps" type="checkbox" checked={mergeShortGaps} onChange={(event) => setMergeShortGaps(event.target.checked)} /><label htmlFor="speech-option-gaps"><strong>Fusionner les micro-coupures</strong><small>Évite un montage haché autour des respirations.</small></label></div>
        </div>

        <div className="speech-remover-step"><span>05</span><div><strong>Choisir la vitesse de contrôle</strong><p>Rapide conserve l’automatisation actuelle. Le contrôle renforcé lance uniquement les assistants cochés.</p></div></div>
        <div className="speech-profile-grid" aria-label="Vitesse de contrôle">
          <button type="button" className={processingProfile === "rapide" ? "selected" : ""} onClick={() => setProcessingProfile("rapide")} aria-pressed={processingProfile === "rapide"}><strong>Rapide</strong><small>FFmpeg + whisper.cpp + Silero VAD · recommandé</small></button>
          <button type="button" className={processingProfile === "renforce" ? "selected" : ""} onClick={() => setProcessingProfile("renforce")} aria-pressed={processingProfile === "renforce"}><strong>Contrôle renforcé</strong><small>Assistants facultatifs · plus de vérifications, donc plus lent</small></button>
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
            <div className="speech-subtitle-picker"><label htmlFor="speech-reference-subtitle">{referenceSubtitle ? `Référence : ${referenceSubtitle.name}` : "Ajouter un SRT/VTT de référence (facultatif)"}</label><input id="speech-reference-subtitle" type="file" accept=".srt,.vtt,text/vtt,application/x-subrip" onChange={selectReferenceSubtitle} /></div>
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
            <li className={serverState === "ready" ? "is-ready" : ""}><i aria-hidden="true" />{serverState === "ready" ? `Moteur prêt · ${serverCapabilities.vad ? "VAD Silero actif" : "VAD Silero à configurer"}` : "Moteur local à vérifier"}</li>
            <li className={file ? "is-ready" : ""}><i aria-hidden="true" />{file ? "Vidéo locale contrôlée · aucun upload externe" : "Ajoutez une vidéo pour lancer le contrôle"}</li>
            <li className={keepAmbiguous && mergeShortGaps ? "is-ready" : ""}><i aria-hidden="true" />{keepAmbiguous && mergeShortGaps ? "Protection recommandée contre les faux positifs" : "Protection personnalisée : vérifiez la timeline"}</li>
            <li className={processingProfile === "rapide" ? "is-ready" : ""}><i aria-hidden="true" />{processingProfile === "rapide" ? "Mode rapide · assistants désactivés" : "Mode renforcé · assistants cochés à vérifier"}</li>
          </ul>
        </div>

        <button className="primary-button speech-analyze-button" type="submit" disabled={!file || state === "analyzing" || serverState !== "ready"}>{state === "analyzing" ? "Analyse locale en cours…" : "Analyser les paroles"}</button>
        {analysis ? <button className="secondary-button speech-export-button" type="button" onClick={() => void exportVideo()} disabled={rendering || serverState !== "ready"}>{rendering ? "Assemblage FFmpeg en cours…" : "Créer la vidéo finale"}</button> : null}
        {error ? <div className="workspace-error" role="alert">{error}</div> : null}
        <p className="speech-remover-footnote">L’export coupe l’image et le son des passages parlés confirmés, puis concatène les passages restants avec FFmpeg. Tout reste local et aucun compte payant n’est nécessaire.</p>
      </form>

      <div className="speech-remover-preview-column">
        <div className="speech-preview-heading"><div><p className="eyebrow">APERÇU ET TIMELINE</p><strong>{outputUrl ? "Vidéo finale sans moments parlés" : analysis ? "Moments parlés à supprimer" : "Vidéo source"}</strong></div><span>{formatDuration(timelineDuration)}</span></div>
        <div className="speech-stage">
          {outputUrl ? <video className="speech-video" src={outputUrl} controls playsInline><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : sourceUrl ? <video ref={videoRef} className="speech-video" src={sourceUrl} controls playsInline onLoadedMetadata={readDuration}><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div className="speech-empty"><span>VOICE / CUT</span><p>La vidéo source et sa timeline apparaîtront ici.</p></div>}
        </div>
        {analysis ? <SpeechTimeline analysis={analysis} duration={timelineDuration} keepSegments={keepSegments} keptDuration={keptDuration} speechDuration={speechDuration} percentage={percentage} canSeek={!outputUrl} onSeek={seekToSegment} /> : <div className="speech-preview-hint"><strong>Ce que l’analyse vérifie</strong><span>voix confirmée · musique distinguée · bruit conservé si ambigu · plusieurs locuteurs regroupés</span></div>}
        {outputUrl ? <a className="secondary-button speech-download" href={outputUrl} download="video-sans-moments-parles.mp4">Télécharger le MP4 sans moments parlés</a> : null}
      </div>
    </div>

    <div className="speech-safety-grid" aria-label="Protections de l’analyse">
      <article><span>01</span><strong>Musique</strong><p>La musique seule est conservée : elle ne déclenche pas une coupure sans parole confirmée.</p></article>
      <article><span>02</span><strong>Bruit</strong><p>Un bruit ou un silence incertain reste dans la vidéo en mode prudent.</p></article>
      <article><span>03</span><strong>Plusieurs voix</strong><p>Les locuteurs sont regroupés comme « parole » si l’objectif est de tous les retirer.</p></article>
    </div>

    <SpeechToolbox />
  </section>;
}

function SpeechTimeline({ analysis, duration, keepSegments, keptDuration, speechDuration, percentage, canSeek, onSeek }: { analysis: SpeechAnalysis; duration: number; keepSegments: SpeechSegment[]; keptDuration: number; speechDuration: number; percentage: number; canSeek: boolean; onSeek: (start: number) => void }) {
  return <div className="speech-analysis-result">
    <div className="speech-analysis-metrics"><span><strong>{analysis.segments.length}</strong> moment{analysis.segments.length > 1 ? "s" : ""} parlé{analysis.segments.length > 1 ? "s" : ""}</span><span><strong>{formatDuration(speechDuration)}</strong> à supprimer</span><span><strong>{percentage}%</strong> de parole détectée</span></div>
    <div className="speech-review-summary"><span>Durée finale estimée <strong>{formatDuration(keptDuration)}</strong></span><span>{canSeek ? "Cliquez sur un segment pour le revoir avant export" : "Vidéo finale prête à écouter"}</span></div>
    <div className="speech-timeline" aria-label="Timeline des paroles détectées">
      <div className="speech-timeline-track"><span className="speech-track-label">0:00</span>{analysis.segments.map((segment, index) => <span key={`${segment.start}-${segment.end}-${index}`} className="speech-segment" style={{ left: `${(segment.start / duration) * 100}%`, width: `${Math.max(0.7, ((segment.end - segment.start) / duration) * 100)}%` }} title={`${formatDuration(segment.start)} → ${formatDuration(segment.end)}`} />)}<span className="speech-track-label speech-track-end">{formatDuration(duration)}</span></div>
      <div className="speech-timeline-legend"><span><i className="speech-legend-speech" /> Moments parlés supprimés</span><span><i className="speech-legend-kept" /> Moments non parlés rassemblés</span></div>
    </div>
    <div className="speech-segment-list">{analysis.segments.length ? analysis.segments.slice(0, 8).map((segment, index) => <button className="speech-segment-row" key={`${segment.start}-${segment.end}-${index}`} type="button" onClick={() => onSeek(segment.start)} disabled={!canSeek}><span className="speech-segment-number">{String(index + 1).padStart(2, "0")}</span><span><strong>{formatDuration(segment.start)} → {formatDuration(segment.end)}</strong><small>{segment.text || "Parole confirmée"}</small></span><b>{segment.confidence ? `${segment.confidenceEstimated ? "≈" : ""}${Math.round(segment.confidence * 100)}%` : "confirmé"}</b><em>{canSeek ? "Revoir" : ""}</em></button>) : <p className="speech-no-segments">Aucune parole confirmée. La vidéo sera conservée telle quelle.</p>}</div>
    {analysis.segments.length > 8 ? <p className="speech-list-more">8 premiers segments affichés · vérifiez aussi la timeline complète ci-dessus.</p> : null}
    {analysis.warnings.map((warning) => <p className="speech-warning" key={warning}>i&nbsp; {warning}</p>)}
    {analysis.assistants?.length ? <div className="speech-assistant-reports" aria-label="Rapport des assistants">
      <strong>Rapport des assistants</strong>
      {analysis.assistants.map((report) => <div className={`speech-assistant-report ${report.status}`} key={report.key}><span><i aria-hidden="true" />{report.name}</span><small>{report.detail}</small></div>)}
    </div> : null}
    <p className="speech-result-note">{keepSegments.length} partie(s) non parlée(s) seront assemblées dans l’ordre d’origine. La vidéo finale sera donc plus courte dès qu’un moment parlé est détecté.</p>
  </div>;
}

function SpeechToolbox() {
  return <section className="speech-toolbox" aria-labelledby="speech-toolbox-title">
    <div className="speech-toolbox-heading"><div><p className="eyebrow">OUTILS GRATUITS · PLAN D’AMÉLIORATION</p><h2 id="speech-toolbox-title">Une chaîne locale pour de meilleurs résultats</h2><p>Les outils ci-dessous sont sans abonnement. Les liens ouvrent leurs pages officielles : rien ne s’installe automatiquement et les vidéos restent sur l’ordinateur.</p></div><span>0 € · local d’abord</span></div>
    <div className="speech-tool-grid">{RESEARCH_TOOLS.map((tool) => <article className={`speech-tool-card ${tool.status === "déjà utilisé" ? "is-active" : ""}`} key={tool.name}><div className="speech-tool-card-top"><span>{tool.category}</span><b className={`speech-tool-status ${tool.status === "déjà utilisé" ? "active" : tool.status === "à ajouter" ? "next" : "later"}`}>{tool.status}</b></div><h3>{tool.name}</h3><p>{tool.description}</p><small>{tool.value}</small><a href={tool.url} target="_blank" rel="noreferrer">Voir la source officielle <span aria-hidden="true">↗</span></a></article>)}</div>
    <div className="speech-toolbox-note"><strong>Automatisation conservée</strong><span>Le mode Rapide utilise whisper.cpp + Silero VAD + FFmpeg. Passez en Contrôle renforcé seulement pour activer MediaInfo, PySceneDetect, FFsubsync, OpenCV ou déclarer une pré-découpe LosslessCut.</span></div>
  </section>;
}

function buildKeepSegments(duration: number, speechSegments: SpeechSegment[]): SpeechSegment[] {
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
