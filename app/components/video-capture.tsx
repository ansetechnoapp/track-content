"use client";

import type { ChangeEvent, FormEvent } from "react";
import { useState } from "react";
import { createToolRun, type ToolRun } from "../domain/tools-workspace";
import { useAppDispatch } from "../store/hooks";
import { mediaAssetUpserted, toolRunUpserted } from "../store/tools-slice";
import { useCreateToolsArtifactMutation, useToolsArtifactsQuery } from "../store/api";
import { StudioContextBarSurface } from "./studio-context-bar";

type CaptureMode = "interval" | "scene";
type CapturesPerSheet = 4 | 6 | 9;

type Capture = {
  id: string;
  index: number;
  timestamp: number;
  timecode: string;
  selectionReason: string;
};

type ContactSheet = {
  index: number;
  filename: string;
  captureCount: number;
  captures: Capture[];
  dataUrl: string;
};

type ContactSheetResult = {
  mode: CaptureMode;
  intervalSeconds: number | null;
  durationSeconds: number;
  source: { width: number; height: number; orientation: "portrait" | "landscape" };
  capturesPerSheet: CapturesPerSheet;
  captureCount: number;
  captureLimitApplied: boolean;
  sheetCount: number;
  aiBatchLimit: number;
  aiBatchCount: number;
  timelineText: string;
  aiPrompt: string;
  sheets: ContactSheet[];
};

type VideoCaptureProps = {
  sourceFile?: File | null;
  sourceUrl?: string | null;
  sourceName?: string | null;
  projectId?: string;
  embedded?: boolean;
};

const MAX_FILE_SIZE = 250 * 1024 * 1024;
const AI_BATCH_LIMIT = 9;

export default function VideoCapture({ sourceFile = null, sourceUrl = null, sourceName = null, projectId = "", embedded = false }: VideoCaptureProps = {}) {
  const dispatch = useAppDispatch();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const { data: storedArtifacts = [] } = useToolsArtifactsQuery({ projectId: projectId || undefined });
  const [localFile, setLocalFile] = useState<File | null>(null);
  const [mode, setMode] = useState<CaptureMode>("interval");
  const [intervalSeconds, setIntervalSeconds] = useState("2");
  const [capturesPerSheet, setCapturesPerSheet] = useState<CapturesPerSheet>(6);
  const [result, setResult] = useState<ContactSheetResult | null>(null);
  const [processing, setProcessing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [artifactSaveError, setArtifactSaveError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const activeFile = localFile || sourceFile;
  const activeSourceName = localFile?.name || sourceFile?.name || sourceName || null;

  function selectFile(event: ChangeEvent<HTMLInputElement>) {
    setLocalFile(event.target.files?.[0] ?? null);
    setResult(null);
    setError(null);
    setArtifactSaveError(null);
  }

  async function resolveSourceFile(): Promise<File> {
    if (activeFile) return activeFile;
    if (!sourceUrl) throw new Error("Choisissez d’abord un rush vidéo.");
    const response = await fetch(sourceUrl, { cache: "no-store" });
    if (!response.ok) throw new Error("Le rush actif ne peut pas être relu par le moteur local.");
    const blob = await response.blob();
    if (blob.size > MAX_FILE_SIZE) throw new Error("La vidéo doit faire moins de 250 Mo.");
    return new File([blob], activeSourceName || "rush-video.mp4", { type: blob.type || "video/mp4" });
  }

  async function createCaptures(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault();
    setProcessing(true);
    setError(null);
    setArtifactSaveError(null);
    setResult(null);
    let operation: ToolRun | null = null;
    try {
      const file = await resolveSourceFile();
      if (file.size > MAX_FILE_SIZE) throw new Error("La vidéo doit faire moins de 250 Mo.");
      const interval = Number(intervalSeconds);
      if (mode === "interval" && (!Number.isFinite(interval) || interval < 0.1 || interval > 300)) {
        throw new Error("L’intervalle doit être compris entre 0,1 et 300 secondes.");
      }
      const fingerprint = sourceFingerprint(file);
      operation = createToolRun(
        "captures",
        { projectId: projectId || undefined, mode: projectId ? "project" : "quick" },
        [fingerprint],
        { mode, intervalSeconds: interval, capturesPerSheet },
      );
      const assetId = "asset-" + operation.operationId;
      const now = new Date().toISOString();
      const asset = {
        assetId,
        projectId: projectId || undefined,
        name: file.name,
        kind: "video" as const,
        fingerprint,
        metadata: { size: file.size, lastModified: file.lastModified, source: "browser-upload" },
        storageRef: "browser-upload",
        derivedAssetIds: [],
        createdAt: now,
        updatedAt: now,
      };
      operation = { ...operation, inputAssetIds: [assetId], status: "running", updatedAt: now };
      dispatch(mediaAssetUpserted(asset));
      dispatch(toolRunUpserted(operation));

      const cachedArtifact = storedArtifacts.find((artifact) => artifact.toolId === "captures"
        && artifact.metadata.sourceFingerprint === fingerprint
        && artifact.metadata.mode === mode
        && Number(artifact.metadata.intervalSeconds || 0) === interval
        && Number(artifact.metadata.capturesPerSheet || 0) === capturesPerSheet);
      const cachedResult = cachedArtifact?.data && typeof cachedArtifact.data === "object" && !Array.isArray(cachedArtifact.data)
        && Array.isArray((cachedArtifact.data as { sheets?: unknown }).sheets)
        ? cachedArtifact.data as ContactSheetResult
        : null;
      if (cachedResult && cachedArtifact) {
        setResult(cachedResult);
        dispatch(toolRunUpserted({
          ...operation,
          status: "completed",
          outputIds: [cachedArtifact.artifactId],
          proof: { captureCount: cachedResult.captureCount, sheetCount: cachedResult.sheetCount, cached: true, persisted: true },
          nextAction: "Résultat repris depuis le cache local.",
          updatedAt: new Date().toISOString(),
        }));
        return;
      }

      const formData = new FormData();
      formData.set("video", file);
      formData.set("mode", mode);
      formData.set("intervalSeconds", String(interval));
      formData.set("capturesPerSheet", String(capturesPerSheet));
      formData.set("sourceName", file.name);
      const response = await fetch("/api/video/contact-sheet", { method: "POST", body: formData });
      const payload = await response.json() as ContactSheetResult & { error?: string };
      if (!response.ok) throw new Error(payload.error || "La création des captures a échoué.");
      setResult(payload);
      try {
        const artifact = await createToolsArtifact({
          projectId: projectId || undefined,
          toolId: "captures",
          name: "captures-" + safeFileStem(file.name) + ".json",
          kind: "report",
          mimeType: "application/json",
          data: payload,
          prompt: payload.aiPrompt,
          metadata: {
            sourceName: file.name,
            sourceFingerprint: fingerprint,
            mode,
            intervalSeconds: interval,
            capturesPerSheet,
            captureCount: payload.captureCount,
            sheetCount: payload.sheetCount,
            durationSeconds: payload.durationSeconds,
          },
          artifactId: operation.operationId + "-result",
        }).unwrap();
        dispatch(toolRunUpserted({
          ...operation,
          status: "completed",
          outputIds: [artifact.artifactId],
          proof: { captureCount: payload.captureCount, sheetCount: payload.sheetCount, persisted: true },
          updatedAt: new Date().toISOString(),
        }));
      } catch {
        setArtifactSaveError("Les planches sont prêtes, mais leur enregistrement local a échoué. Télécharge-les avant de fermer cette page.");
        dispatch(toolRunUpserted({
          ...operation,
          status: "completed",
          proof: { captureCount: payload.captureCount, sheetCount: payload.sheetCount, persisted: false },
          nextAction: "Télécharger les planches et relancer l’enregistrement local.",
          updatedAt: new Date().toISOString(),
        }));
      }
    } catch (reason) {
      const message = reason instanceof Error ? reason.message : "La création des captures a échoué.";
      setError(message);
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    } finally {
      setProcessing(false);
    }
  }

  async function copyPrompt() {
    if (!result) return;
    try {
      await navigator.clipboard.writeText(result.aiPrompt);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setError("La copie automatique n’est pas disponible dans ce navigateur.");
    }
  }

  return <section className={`workspace-frame video-capture-space ${embedded ? "video-capture-embedded" : ""}`} aria-labelledby="video-capture-title">
    {embedded ? <StudioContextBarSurface surface="tool:captures">
      <span className="studio-contextbar-label"><small>OUTIL ACTIF</small><strong>Capture vidéo source</strong></span>
      <div className="studio-contextbar-linear studio-contextbar-grow">
        <span className="studio-contextbar-step">1</span>
        <label className="studio-contextbar-action studio-contextbar-primary studio-contextbar-file" htmlFor="video-capture-file">{activeSourceName ? "Changer le rush" : "Importer une vidéo"}</label>
        <span className="studio-contextbar-arrow" aria-hidden="true">→</span>
        <span className="studio-contextbar-step">2</span>
        <button type="button" className="studio-contextbar-action" onClick={() => void createCaptures()} disabled={processing || (!activeFile && !sourceUrl)}>{processing ? "Analyse…" : "Créer les planches IA"}</button>
      </div>
      <span className="studio-contextbar-note">{activeSourceName || "En attente du rush"}</span>
    </StudioContextBarSurface> : null}
    <div className="workspace-heading">
      <div>
        <p className="eyebrow">CAPTURES VISUELLES · IA · LOCAL</p>
        <h1 id="video-capture-title">Trouver l’idée forte du rush.</h1>
        <p>Regroupe les instants clés dans de grandes planches lisibles pour aider l’IA à trouver un angle, un rythme et une expérience à faire vivre — pas à décrire chaque détail.</p>
      </div>
      <span className="workspace-zero">0 € · Médias traités localement</span>
    </div>

    <div className="video-capture-layout">
      <form className="video-capture-controls" onSubmit={createCaptures}>
        <div className="composer-step"><span>01</span><div><strong>Choisir le rush source</strong><p>{activeSourceName ? "Le rush actif sera traité localement ; tu peux le remplacer ci-dessous." : "Le fichier sera traité localement dans le studio."}</p></div></div>
        <label className="composer-file-picker" htmlFor="video-capture-file">
          <span>{activeFile ? "Changer le rush" : activeSourceName ? "Utiliser le rush actif" : "Importer une vidéo"}</span>
          <small>{activeSourceName ? `${activeSourceName} · ${activeFile ? `${(activeFile.size / 1024 / 1024).toFixed(1)} Mo` : "projet local"}` : "MP4, MOV, WebM · 250 Mo maximum"}</small>
        </label>
        <input id="video-capture-file" className="sr-only" type="file" accept="video/*,.mkv,.avi,.webm" onChange={selectFile} />

        <div className="composer-step"><span>02</span><div><strong>Choisir la densité de lecture</strong><p>Une planche est un seul fichier image envoyé à l’IA. Plus il y a de vignettes, plus elles deviennent petites.</p></div></div>
        <fieldset className="video-capture-density">
          <legend className="sr-only">Nombre de captures par planche</legend>
          {([4, 6, 9] as CapturesPerSheet[]).map((value) => <label className={capturesPerSheet === value ? "selected" : ""} htmlFor={`capture-density-${value}`} key={value}>
            <span className="sr-only">{value} images par planche</span>
            <input id={`capture-density-${value}`} type="radio" name="capture-density" value={value} checked={capturesPerSheet === value} onChange={() => setCapturesPerSheet(value)} />
            <span><strong>{value} images</strong><small>{value === 4 ? "détails maximum" : value === 6 ? "recommandé pour la clarté" : "aperçu dense"}</small></span>
          </label>)}
        </fieldset>
        <div className="video-capture-upload-note"><strong>{AI_BATCH_LIMIT} planches maximum par lot</strong><span>La limite d’envoi est respectée sans sacrifier la taille des captures.</span></div>

        <div className="composer-step"><span>03</span><div><strong>Choisir la règle de capture</strong><p>Les images restent numérotées et classées dans l’ordre chronologique.</p></div></div>
        <fieldset className="video-capture-mode">
          <legend className="sr-only">Mode de capture</legend>
          <label className={mode === "interval" ? "selected" : ""} htmlFor="capture-mode-interval"><span className="sr-only">Mode toutes les X secondes</span><input id="capture-mode-interval" type="radio" name="capture-mode" value="interval" checked={mode === "interval"} onChange={() => setMode("interval")} /><span><strong>Repères réguliers</strong><small>Idéal pour suivre une visite, une progression ou une narration.</small></span></label>
          <label className={mode === "scene" ? "selected" : ""} htmlFor="capture-mode-scene"><span className="sr-only">Mode changement de scène</span><input id="capture-mode-scene" type="radio" name="capture-mode" value="scene" checked={mode === "scene"} onChange={() => setMode("scene")} /><span><strong>Changements de scène</strong><small>Repère les coupes et garde les débuts de scènes détectés.</small></span></label>
        </fieldset>
        {mode === "interval" ? <label className="video-capture-interval" htmlFor="video-capture-interval-input"><span>Intervalle en secondes</span><input id="video-capture-interval-input" type="number" min="0.1" max="300" step="0.5" value={intervalSeconds} onChange={(event) => setIntervalSeconds(event.target.value)} /><small>2 secondes est un bon point de départ pour une vidéo courte.</small></label> : null}

        <button className="primary-button video-capture-submit" type="submit" disabled={processing || (!activeFile && !sourceUrl)}>{processing ? "Analyse locale en cours…" : "Créer les planches IA"}</button>
        {error ? <div className="workspace-error" role="alert">{error}</div> : null}
        <p className="video-capture-footnote">Le rush est traité localement. Les planches et le brief sont enregistrés dans le centre de résultats de ce dossier.</p>
        {artifactSaveError ? <p className="workspace-error" role="alert">{artifactSaveError}</p> : null}
      </form>

      <div className="video-capture-preview-column">
        <div className="capture-preview-heading"><div><p className="eyebrow">BRIEF ÉDITORIAL POUR IA</p><strong>{result ? `${result.sheetCount} planche${result.sheetCount > 1 ? "s" : ""} prête${result.sheetCount > 1 ? "s" : ""}` : "Les planches apparaîtront ici"}</strong></div><span>{result ? `${result.capturesPerSheet} / planche · ${result.aiBatchCount} lot${result.aiBatchCount > 1 ? "s" : ""}` : "6 / planche recommandé"}</span></div>
        {result ? <CaptureResult result={result} copied={copied} onCopyPrompt={() => void copyPrompt()} /> : <div className="video-capture-empty"><span>6 → 1</span><p>Une planche claire regroupera six captures chronologiques. Tu pourras envoyer jusqu’à neuf planches dans un même lot.</p></div>}
      </div>
    </div>
  </section>;
}

function CaptureResult({ result, copied, onCopyPrompt }: { result: ContactSheetResult; copied: boolean; onCopyPrompt: () => void }) {
  const duration = `${Math.floor(result.durationSeconds / 60)} min ${Math.round(result.durationSeconds % 60)} s`;
  return <div className="video-capture-result">
    <div className="video-capture-summary"><span><strong>{result.captureCount}</strong> captures</span><span><strong>{result.sheetCount}</strong> planche{result.sheetCount > 1 ? "s" : ""}</span><span><strong>{duration}</strong> vidéo</span></div>
    <p className="video-capture-result-note">{result.mode === "interval" ? `Une capture toutes les ${result.intervalSeconds} secondes.` : "Changements de scène détectés."} · {result.source.width} × {result.source.height} · {result.capturesPerSheet} images par planche · ordre et timecodes conservés.</p>
    {result.captureLimitApplied ? <p className="video-capture-quality-warning">La limite locale de 200 captures a été appliquée ; augmente l’intervalle pour garder plus de détails dans chaque passage.</p> : null}
    <div className="video-capture-downloads"><a className="secondary-button" href={textDataUrl(result.timelineText)} download="timeline-captures.txt">Télécharger la timeline</a><a className="secondary-button" href={textDataUrl(result.aiPrompt)} download="brief-editorial-ia.txt">Télécharger le brief IA</a><button className="secondary-button" type="button" onClick={onCopyPrompt}>{copied ? "Brief copié" : "Copier le brief IA"}</button></div>
    <div className="video-capture-sheets">{result.sheets.map((sheet) => <article className="video-capture-sheet" key={sheet.index}>
      <div className="video-capture-sheet-heading"><div><strong>Planche {sheet.index} / {result.sheetCount}</strong><span>{sheet.captureCount} capture{sheet.captureCount > 1 ? "s" : ""} · fichier unique pour l’IA</span></div><a className="secondary-button" href={sheet.dataUrl} download={sheet.filename}>Télécharger</a></div>
      <a className="video-capture-sheet-preview" href={sheet.dataUrl} target="_blank" rel="noreferrer">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={sheet.dataUrl} alt={`Planche ${sheet.index} avec ${sheet.captureCount} captures chronologiques et timecodes`} />
      </a>
      <p>{sheet.captures.map((capture) => `${capture.id} · ${capture.timecode}`).join("  /  ")}</p>
    </article>)}</div>
    <details className="video-capture-prompt-preview"><summary>Voir les consignes éditoriales envoyées à l’IA</summary><pre>{result.aiPrompt}</pre></details>
  </div>;
}

function sourceFingerprint(file: File): string {
  return "file:" + file.name + ":" + file.size + ":" + file.lastModified;
}

function safeFileStem(name: string): string {
  return (name.replace(/\.[^.]+$/, "").replace(/[^a-zA-Z0-9._-]+/g, "-").replace(/^-+|-+$/g, "") || "rush").slice(0, 80);
}

function textDataUrl(value: string): string {
  return `data:text/plain;charset=utf-8,${encodeURIComponent(value)}`;
}
