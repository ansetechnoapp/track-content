"use client";

import type { ChangeEvent, FormEvent } from "react";
import { useState } from "react";

type CaptureMode = "interval" | "scene";

type ContactSheet = {
  index: number;
  filename: string;
  captureCount: number;
  captures: Array<{ index: number; timestamp: number; timecode: string }>;
  dataUrl: string;
};

type ContactSheetResult = {
  mode: CaptureMode;
  intervalSeconds: number | null;
  durationSeconds: number;
  source: { width: number; height: number; orientation: "portrait" | "landscape" };
  capturesPerSheet: number;
  captureCount: number;
  sheetCount: number;
  sheets: ContactSheet[];
};

const MAX_FILE_SIZE = 250 * 1024 * 1024;

export default function VideoCapture() {
  const [file, setFile] = useState<File | null>(null);
  const [mode, setMode] = useState<CaptureMode>("interval");
  const [intervalSeconds, setIntervalSeconds] = useState("2");
  const [result, setResult] = useState<ContactSheetResult | null>(null);
  const [processing, setProcessing] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    setFile(event.target.files?.[0] ?? null);
    setResult(null);
    setError(null);
  }

  async function createCaptures(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!file) {
      setError("Choisissez d’abord une vidéo à analyser.");
      return;
    }
    if (file.size > MAX_FILE_SIZE) {
      setError("La vidéo doit faire moins de 250 Mo.");
      return;
    }
    const interval = Number(intervalSeconds);
    if (mode === "interval" && (!Number.isFinite(interval) || interval < 0.1 || interval > 300)) {
      setError("L’intervalle doit être compris entre 0,1 et 300 secondes.");
      return;
    }

    setProcessing(true);
    setError(null);
    setResult(null);
    try {
      const formData = new FormData();
      formData.set("video", file);
      formData.set("mode", mode);
      formData.set("intervalSeconds", String(interval));
      const response = await fetch("/api/video/contact-sheet", { method: "POST", body: formData });
      const payload = await response.json() as ContactSheetResult & { error?: string };
      if (!response.ok) throw new Error(payload.error || "La création des captures a échoué.");
      setResult(payload);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "La création des captures a échoué.");
    } finally {
      setProcessing(false);
    }
  }

  return <section className="workspace-frame video-capture-space">
    <div className="workspace-heading">
      <div>
        <p className="eyebrow">CAPTURES VIDÉO · LOCAL</p>
        <h1>Voir la vidéo, image par image.</h1>
        <p>Capturez le début, la fin et les moments importants d’un rush, puis rassemblez automatiquement 10 images par planche dans l’ordre chronologique.</p>
      </div>
      <span className="workspace-zero">0 € · aucun upload externe</span>
    </div>

    <div className="video-capture-layout">
      <form className="video-capture-controls" onSubmit={createCaptures}>
        <div className="composer-step"><span>01</span><div><strong>Choisir la vidéo source</strong><p>Le traitement reste local sur cette machine. MP4, MOV, WebM et formats pris en charge par FFmpeg.</p></div></div>
        <label className="composer-file-picker" htmlFor="video-capture-file">
          <span>{file ? "Changer la vidéo" : "Importer une vidéo"}</span>
          <small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : "250 Mo maximum"}</small>
        </label>
        <input id="video-capture-file" className="sr-only" type="file" accept="video/*,.mkv,.avi,.webm" onChange={selectFile} />

        <div className="composer-step"><span>02</span><div><strong>Choisir la règle de capture</strong><p>Les captures sont ensuite regroupées par séries de 10.</p></div></div>
        <fieldset className="video-capture-mode">
          <legend className="sr-only">Mode de capture</legend>
          <label className={mode === "interval" ? "selected" : ""} htmlFor="capture-mode-interval"><span className="sr-only">Mode toutes les X secondes</span><input id="capture-mode-interval" type="radio" name="capture-mode" value="interval" checked={mode === "interval"} onChange={() => setMode("interval")} /><span><strong>Toutes les X secondes</strong><small>Idéal pour suivre régulièrement une visite ou un tutoriel.</small></span></label>
          <label className={mode === "scene" ? "selected" : ""} htmlFor="capture-mode-scene"><span className="sr-only">Mode changement de scène</span><input id="capture-mode-scene" type="radio" name="capture-mode" value="scene" checked={mode === "scene"} onChange={() => setMode("scene")} /><span><strong>À chaque changement de scène</strong><small>FFmpeg repère les coupes et garde une image par scène, avec le début et la fin.</small></span></label>
        </fieldset>
        {mode === "interval" ? <label className="video-capture-interval" htmlFor="video-capture-interval-input"><span>Intervalle en secondes</span><input id="video-capture-interval-input" type="number" min="0.1" max="300" step="0.5" value={intervalSeconds} onChange={(event) => setIntervalSeconds(event.target.value)} /><small>2 secondes est un bon point de départ pour une vidéo courte.</small></label> : null}

        <button className="primary-button video-capture-submit" type="submit" disabled={processing}>{processing ? "Captures FFmpeg en cours…" : "Créer les planches"}</button>
        {error ? <div className="workspace-error" role="alert">{error}</div> : null}
        <p className="video-capture-footnote">Les fichiers temporaires sont supprimés après génération. Les captures restent dans le navigateur jusqu’à ce que vous fermiez la page.</p>
      </form>

      <div className="video-capture-preview-column">
        <div className="capture-preview-heading"><div><p className="eyebrow">RÉSULTAT</p><strong>{result ? `${result.sheetCount} planche${result.sheetCount > 1 ? "s" : ""} prête${result.sheetCount > 1 ? "s" : ""}` : "Les planches apparaîtront ici"}</strong></div><span>{result ? `${result.captureCount} captures` : "10 par planche"}</span></div>
        {result ? <CaptureResult result={result} /> : <div className="video-capture-empty"><span>10 → 1</span><p>Une image composée de 10 captures chronologiques sera générée pour chaque série.</p></div>}
      </div>
    </div>
  </section>;
}

function CaptureResult({ result }: { result: ContactSheetResult }) {
  const duration = `${Math.floor(result.durationSeconds / 60)} min ${Math.round(result.durationSeconds % 60)} s`;
  return <div className="video-capture-result">
    <div className="video-capture-summary"><span><strong>{result.captureCount}</strong> captures</span><span><strong>{result.sheetCount}</strong> planche{result.sheetCount > 1 ? "s" : ""}</span><span><strong>{duration}</strong> vidéo</span></div>
    <p className="video-capture-result-note">{result.mode === "interval" ? `Une capture toutes les ${result.intervalSeconds} secondes.` : "Une capture au début de chaque scène détectée, avec le début et la fin."} · {result.source.width} × {result.source.height} · ordre conservé.</p>
    <div className="video-capture-sheets">{result.sheets.map((sheet) => <article className="video-capture-sheet" key={sheet.index}>
      <div className="video-capture-sheet-heading"><div><strong>Planche {sheet.index}</strong><span>{sheet.captureCount} capture{sheet.captureCount > 1 ? "s" : ""}</span></div><a className="secondary-button" href={sheet.dataUrl} download={sheet.filename}>Télécharger</a></div>
      <a href={sheet.dataUrl} target="_blank" rel="noreferrer">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={sheet.dataUrl} alt={`Planche ${sheet.index} avec ${sheet.captureCount} captures chronologiques`} />
      </a>
      <p>{sheet.captures.map((capture) => capture.timecode).join(" · ")}</p>
    </article>)}</div>
  </div>;
}
