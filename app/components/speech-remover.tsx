"use client";

import { useEffect, useMemo, useState, type ChangeEvent, type FormEvent } from "react";

type RemovalMode = "remove-speech" | "keep-speech";
type Sensitivity = "prudent" | "normal" | "agressif";
type AnalysisState = "idle" | "analyzing" | "ready";

type SpeechSegment = {
  start: number;
  end: number;
  text?: string;
  confidence?: number;
  reason?: string;
};

type SpeechAnalysis = {
  duration: number;
  segments: SpeechSegment[];
  warnings: string[];
  engine: string;
};

const SPEECH_SERVER = "http://127.0.0.1:8789";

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
  const [mode, setMode] = useState<RemovalMode>("remove-speech");
  const [sensitivity, setSensitivity] = useState<Sensitivity>("prudent");
  const [musicPresent, setMusicPresent] = useState(true);
  const [keepAmbiguous, setKeepAmbiguous] = useState(true);
  const [mergeShortGaps, setMergeShortGaps] = useState(true);
  const [analysis, setAnalysis] = useState<SpeechAnalysis | null>(null);
  const [state, setState] = useState<AnalysisState>("idle");
  const [rendering, setRendering] = useState(false);
  const [error, setError] = useState<string | null>(null);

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

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] ?? null;
    setFile(nextFile);
    setAnalysis(null);
    setOutputUrl(null);
    setError(null);
    setState("idle");
    setDuration(null);
    setSourceUrl(nextFile ? URL.createObjectURL(nextFile) : null);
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
    setState("analyzing");
    setAnalysis(null);
    setOutputUrl(null);
    setError(null);
    try {
      const formData = new FormData();
      formData.set("video", file);
      formData.set("sensitivity", sensitivity);
      formData.set("musicPresent", String(musicPresent));
      formData.set("keepAmbiguous", String(keepAmbiguous));
      formData.set("mergeShortGaps", String(mergeShortGaps));
      const response = await fetch(`${SPEECH_SERVER}/api/speech/analyze`, { method: "POST", body: formData });
      const payload = await response.json().catch(() => null) as { error?: string; analysis?: SpeechAnalysis } | null;
      if (!response.ok || !payload?.analysis) throw new Error(payload?.error || "L’analyse locale a échoué.");
      setAnalysis(payload.analysis);
      setState("ready");
    } catch (reason) {
      setState("idle");
      setError(reason instanceof Error ? reason.message : "Le moteur local est indisponible.");
    }
  }

  async function exportVideo() {
    if (!file || !analysis) return;
    setRendering(true);
    setError(null);
    setOutputUrl(null);
    try {
      const formData = new FormData();
      formData.set("video", file);
      formData.set("mode", mode);
      formData.set("segments", JSON.stringify(analysis.segments));
      formData.set("keepAmbiguous", String(keepAmbiguous));
      const response = await fetch(`${SPEECH_SERVER}/api/speech/remove`, { method: "POST", body: formData });
      if (!response.ok) {
        const payload = await response.json().catch(() => null) as { error?: string } | null;
        throw new Error(payload?.error || "La vidéo finale n’a pas pu être créée.");
      }
      setOutputUrl(URL.createObjectURL(await response.blob()));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "L’export local a échoué.");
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
  }

  return <section className="workspace-frame speech-remover-space">
    <div className="workspace-heading speech-remover-heading">
      <div>
        <p className="eyebrow">NETTOYEUR DE PAROLES · LOCAL</p>
        <h1>Retirer les moments parlés, garder le fil de la vidéo.</h1>
        <p>Importez une vidéo, vérifiez les segments détectés, puis exportez une version sans voix. L’analyse reste sur cette machine et les passages incertains sont conservés par défaut.</p>
      </div>
      <span className="workspace-zero">0 € · aucun upload externe</span>
    </div>

    <div className="speech-remover-layout">
      <form className="speech-remover-controls" onSubmit={analyze}>
        <div className="speech-remover-step"><span>01</span><div><strong>Importer une vidéo</strong><p>MP4, MOV ou autre format lisible par FFmpeg · 250 Mo maximum.</p></div></div>
        <label className="speech-file-picker" htmlFor="speech-remover-file">
          <span>{file ? "Changer de vidéo" : "Choisir une vidéo locale"}</span>
          <small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : "La vidéo ne quitte pas ton ordinateur."}</small>
        </label>
        <input id="speech-remover-file" className="sr-only" type="file" accept="video/*" onChange={selectFile} />
        {file ? <button className="text-button speech-reset-button" type="button" onClick={reset}>Retirer la vidéo sélectionnée</button> : null}

        <div className="speech-remover-step"><span>02</span><div><strong>Choisir le résultat</strong><p>Par défaut, seuls les passages avec une parole confirmée seront retirés.</p></div></div>
        <div className="speech-mode-grid" aria-label="Résultat souhaité">
          <button type="button" className={mode === "remove-speech" ? "selected" : ""} onClick={() => setMode("remove-speech")} aria-pressed={mode === "remove-speech"}><strong>Retirer les paroles</strong><small>Conserver musique, gestes et plans silencieux</small></button>
          <button type="button" className={mode === "keep-speech" ? "selected" : ""} onClick={() => setMode("keep-speech")} aria-pressed={mode === "keep-speech"}><strong>Garder les paroles</strong><small>Créer un extrait composé des segments parlés</small></button>
        </div>

        <div className="speech-remover-step"><span>03</span><div><strong>Régler la prudence</strong><p>La prudence agit sur la décision de couper les segments ambigus.</p></div></div>
        <div className="speech-sensitivity-grid" aria-label="Sensibilité de la détection">
          {SENSITIVITY_OPTIONS.map((option) => <button key={option.value} type="button" className={sensitivity === option.value ? "selected" : ""} onClick={() => setSensitivity(option.value)} aria-pressed={sensitivity === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
        </div>

        <div className="speech-remover-step"><span>04</span><div><strong>Protéger le résultat</strong><p>Ces options réduisent les fausses coupures dues à la musique et au bruit.</p></div></div>
        <div className="speech-options">
          <div className="speech-option"><input id="speech-option-music" type="checkbox" checked={musicPresent} onChange={(event) => setMusicPresent(event.target.checked)} /><label htmlFor="speech-option-music"><strong>Musique ou ambiance présente</strong><small>Exiger une confirmation par transcription avant de couper.</small></label></div>
          <div className="speech-option"><input id="speech-option-ambiguous" type="checkbox" checked={keepAmbiguous} onChange={(event) => setKeepAmbiguous(event.target.checked)} /><label htmlFor="speech-option-ambiguous"><strong>Conserver les passages incertains</strong><small>Recommandé pour les voix faibles, les foules et les bruits.</small></label></div>
          <div className="speech-option"><input id="speech-option-gaps" type="checkbox" checked={mergeShortGaps} onChange={(event) => setMergeShortGaps(event.target.checked)} /><label htmlFor="speech-option-gaps"><strong>Fusionner les micro-coupures</strong><small>Évite un montage haché autour des respirations.</small></label></div>
        </div>

        <button className="primary-button speech-analyze-button" type="submit" disabled={!file || state === "analyzing"}>{state === "analyzing" ? "Analyse locale en cours…" : "Analyser les paroles"}</button>
        {analysis ? <button className="secondary-button speech-export-button" type="button" onClick={() => void exportVideo()} disabled={rendering}>{rendering ? "Assemblage FFmpeg en cours…" : "Créer la vidéo finale"}</button> : null}
        {error ? <div className="workspace-error" role="alert">{error}</div> : null}
        <p className="speech-remover-footnote">Le moteur recommandé est whisper.cpp + FFmpeg. Il doit être installé localement pour lancer l’analyse complète. Aucun compte payant n’est nécessaire.</p>
      </form>

      <div className="speech-remover-preview-column">
        <div className="speech-preview-heading"><div><p className="eyebrow">APERÇU ET TIMELINE</p><strong>{outputUrl ? "Vidéo finale prête" : analysis ? "Segments détectés" : "Vidéo source"}</strong></div><span>{formatDuration(timelineDuration)}</span></div>
        <div className="speech-stage">
          {outputUrl ? <video className="speech-video" src={outputUrl} controls playsInline><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : sourceUrl ? <video className="speech-video" src={sourceUrl} controls playsInline onLoadedMetadata={readDuration}><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div className="speech-empty"><span>VOICE / CUT</span><p>La vidéo source et sa timeline apparaîtront ici.</p></div>}
        </div>
        {analysis ? <SpeechTimeline analysis={analysis} duration={timelineDuration} keepSegments={keepSegments} speechDuration={speechDuration} percentage={percentage} mode={mode} /> : <div className="speech-preview-hint"><strong>Ce que l’analyse vérifie</strong><span>voix confirmée · musique distinguée · bruit conservé si ambigu · plusieurs locuteurs regroupés</span></div>}
        {outputUrl ? <a className="secondary-button speech-download" href={outputUrl} download={mode === "remove-speech" ? "video-sans-paroles.mp4" : "video-avec-paroles.mp4"}>Télécharger le MP4</a> : null}
      </div>
    </div>

    <div className="speech-safety-grid" aria-label="Protections de l’analyse">
      <article><span>01</span><strong>Musique</strong><p>Un passage musical seul ne doit pas être supprimé sans parole confirmée.</p></article>
      <article><span>02</span><strong>Bruit</strong><p>Un bruit incertain reste dans la vidéo en mode prudent.</p></article>
      <article><span>03</span><strong>Plusieurs voix</strong><p>Les locuteurs sont regroupés comme « parole » si l’objectif est de tous les retirer.</p></article>
    </div>
  </section>;
}

function SpeechTimeline({ analysis, duration, keepSegments, speechDuration, percentage, mode }: { analysis: SpeechAnalysis; duration: number; keepSegments: SpeechSegment[]; speechDuration: number; percentage: number; mode: RemovalMode }) {
  return <div className="speech-analysis-result">
    <div className="speech-analysis-metrics"><span><strong>{analysis.segments.length}</strong> segment{analysis.segments.length > 1 ? "s" : ""}</span><span><strong>{formatDuration(speechDuration)}</strong> de parole</span><span><strong>{percentage}%</strong> de la vidéo</span></div>
    <div className="speech-timeline" aria-label="Timeline des paroles détectées">
      <div className="speech-timeline-track"><span className="speech-track-label">0:00</span>{analysis.segments.map((segment, index) => <span key={`${segment.start}-${segment.end}-${index}`} className="speech-segment" style={{ left: `${(segment.start / duration) * 100}%`, width: `${Math.max(0.7, ((segment.end - segment.start) / duration) * 100)}%` }} title={`${formatDuration(segment.start)} → ${formatDuration(segment.end)}`} />)}<span className="speech-track-label speech-track-end">{formatDuration(duration)}</span></div>
      <div className="speech-timeline-legend"><span><i className="speech-legend-speech" /> Parole détectée</span><span><i className="speech-legend-kept" /> {mode === "remove-speech" ? "Parties conservées" : "Parties parlées retenues"}</span></div>
    </div>
    <div className="speech-segment-list">{analysis.segments.length ? analysis.segments.slice(0, 8).map((segment, index) => <div key={`${segment.start}-${segment.end}-${index}`}><span className="speech-segment-number">{String(index + 1).padStart(2, "0")}</span><span><strong>{formatDuration(segment.start)} → {formatDuration(segment.end)}</strong><small>{segment.text || "Parole confirmée"}</small></span><b>{segment.confidence ? `${Math.round(segment.confidence * 100)}%` : "confirmé"}</b></div>) : <p className="speech-no-segments">Aucune parole confirmée. La vidéo sera conservée telle quelle.</p>}</div>
    {analysis.warnings.map((warning) => <p className="speech-warning" key={warning}>i&nbsp; {warning}</p>)}
    <p className="speech-result-note">{mode === "remove-speech" ? `${keepSegments.length} partie(s) seront assemblées dans l’ordre d’origine.` : `${analysis.segments.length} partie(s) parlée(s) seront assemblées dans l’ordre d’origine.`}</p>
  </div>;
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
