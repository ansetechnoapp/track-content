"use client";

import { useEffect, useState, type ChangeEvent, type FormEvent } from "react";

const DURATION_OPTIONS = [
  { value: "15", label: "15 s", note: "accroche rapide" },
  { value: "30", label: "30 s", note: "format court" },
  { value: "45", label: "45 s", note: "équilibre recommandé" },
  { value: "60", label: "60 s", note: "visite complète" },
];

export default function VideoComposer() {
  const [file, setFile] = useState<File | null>(null);
  const [sourceUrl, setSourceUrl] = useState<string | null>(null);
  const [outputUrl, setOutputUrl] = useState<string | null>(null);
  const [duration, setDuration] = useState("45");
  const [hook, setHook] = useState("L'intérieur est incroyable !");
  const [rendering, setRendering] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => () => {
    if (sourceUrl) URL.revokeObjectURL(sourceUrl);
  }, [sourceUrl]);

  useEffect(() => () => {
    if (outputUrl) URL.revokeObjectURL(outputUrl);
  }, [outputUrl]);

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    const nextFile = event.target.files?.[0] ?? null;
    setFile(nextFile);
    setOutputUrl(null);
    setError(null);
    setSourceUrl(nextFile ? URL.createObjectURL(nextFile) : null);
  }

  async function renderVideo(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!file) {
      setError("Choisissez d'abord une vidéo à convertir.");
      return;
    }
    setRendering(true);
    setError(null);
    setOutputUrl(null);
    try {
      const formData = new FormData();
      formData.set("video", file);
      formData.set("duration", duration);
      formData.set("hook", hook);
      const response = await fetch("http://127.0.0.1:8788/api/video/render", { method: "POST", body: formData });
      if (!response.ok) {
        const payload = await response.json().catch(() => null) as { error?: string } | null;
        throw new Error(payload?.error || "Le rendu vidéo a échoué.");
      }
      const output = await response.blob();
      setOutputUrl(URL.createObjectURL(output));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Le rendu vidéo a échoué.");
    } finally {
      setRendering(false);
    }
  }

  return <section className="workspace-frame video-composer-space">
    <div className="workspace-heading">
      <div>
        <p className="eyebrow">ÉDITEUR VERTICAL · LOCAL</p>
        <h1>Transformer un 16:9 en vidéo TikTok lisible.</h1>
        <p>Importez votre rush, gardez l’image nette au centre et générez automatiquement un arrière-plan vertical flouté.</p>
      </div>
      <span className="workspace-zero">0 € · Médias traités localement</span>
    </div>

    <div className="video-composer-layout">
      <form className="video-composer-controls" onSubmit={renderVideo}>
        <div className="composer-step"><span>01</span><div><strong>Choisir la vidéo source</strong><p>Le 16:9 est recommandé. La vidéo reste traitée par ce projet local.</p></div></div>
        <label className="composer-file-picker" htmlFor="video-composer-file">
          <span>{file ? "Changer la vidéo" : "Importer une vidéo"}</span>
          <small>{file ? `${file.name} · ${(file.size / 1024 / 1024).toFixed(1)} Mo` : "MP4, MOV ou autre format vidéo · 250 Mo maximum"}</small>
        </label>
        <input id="video-composer-file" className="sr-only" type="file" accept="video/*" onChange={selectFile} />

        <div className="composer-step"><span>02</span><div><strong>Choisir la durée</strong><p>45 secondes est le réglage équilibré pour une visite courte.</p></div></div>
        <div className="composer-duration-grid" aria-label="Durée de la vidéo">
          {DURATION_OPTIONS.map((option) => <button key={option.value} type="button" className={duration === option.value ? "selected" : ""} onClick={() => setDuration(option.value)} aria-pressed={duration === option.value}><strong>{option.label}</strong><small>{option.note}</small></button>)}
        </div>

        <div className="composer-step"><span>03</span><div><strong>Ajouter une accroche</strong><p>Elle apparaît pendant les 3 premières secondes.</p></div></div>
        <label className="composer-input-label" htmlFor="video-composer-hook">Texte à l&apos;écran</label>
        <input id="video-composer-hook" className="composer-text-input" value={hook} onChange={(event) => setHook(event.target.value)} maxLength={120} />
        <button className="primary-button composer-submit" type="submit" disabled={rendering}>{rendering ? "Rendu FFmpeg en cours…" : "Créer le format vertical"}</button>
        {error ? <div className="workspace-error" role="alert">{error}</div> : null}
        <p className="composer-footnote">Le rendu est effectué sur cette machine avec FFmpeg. Aucun compte payant, aucune carte bancaire et aucun service d&apos;IA ne sont nécessaires.</p>
      </form>

      <div className="video-composer-preview-column">
        <div className="composer-preview-heading"><div><p className="eyebrow">APERÇU 9:16</p><strong>{outputUrl ? "Vidéo prête à exporter" : "Résultat attendu"}</strong></div><span>{duration} s</span></div>
        <div className="composer-stage">
          {outputUrl ? <video className="composer-video" src={outputUrl} controls playsInline><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : sourceUrl ? <video className="composer-video composer-source-video" src={sourceUrl} controls playsInline><track kind="captions" srcLang="fr" label="Sous-titres" src="data:text/vtt,WEBVTT%0A" /></video> : <div className="composer-empty"><span>9:16</span><p>Votre aperçu vertical apparaîtra ici.</p></div>}
        </div>
        {outputUrl ? <a className="secondary-button composer-download" href={outputUrl} download={`video-vertical-${duration}s.mp4`}>Télécharger le MP4</a> : <p className="composer-preview-note">Fond flouté en plein écran + vidéo nette au centre + accroche courte.</p>}
      </div>
    </div>
  </section>;
}
