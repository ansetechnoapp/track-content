"use client";

import { useScopedToolRun, useToolsOwnerScope } from "../features/studio/use-tools-owner-scope";

import type { FormEvent } from "react";
import { useEffect, useRef, useState } from "react";
import type { ToolRun } from "../domain/tools-workspace";
import { readableErrorMessage } from "../domain/errors";
import { useAppDispatch } from "../store/hooks";
import { mediaAssetUpserted, toolRunUpserted } from "../store/tools-slice";
import { useCreateToolsArtifactMutation, useToolsArtifactsQuery } from "../store/api";
import { StudioContextBarSurface } from "./studio-context-bar";
import ToolsQueryError from "./tools-query-error";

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

type CapCutMedia = {
  mediaId: string;
  path: string;
  fileName: string;
  name: string;
  duration: number;
  width: number;
  height: number;
  materialIds: string[];
  occurrenceCount: number;
  trackIndexes: number[];
  occurrences: CapCutOccurrence[];
  sourceEncoding: string;
};

type CapCutOccurrence = {
  materialId: string;
  trackId: string;
  segmentId: string;
  trackIndex: number;
  segmentIndex: number;
  sourceStart: number;
  sourceDuration: number;
  targetStart: number;
  targetDuration: number;
};

type VideoCaptureProps = {
  sourceFile?: File | null;
  sourceUrl?: string | null;
  sourceName?: string | null;
  projectId?: string;
  linkedDraftId?: string;
  initialCapcutMediaId?: string;
  embedded?: boolean;
  onNavigateCapcutMedia?: (draftId: string, capcutMediaId: string) => void;
};

const MAX_FILE_SIZE = 250 * 1024 * 1024;
const AI_BATCH_LIMIT = 9;

export default function VideoCapture({ sourceFile = null, sourceUrl = null, sourceName = null, projectId = "", linkedDraftId = "", initialCapcutMediaId = "", embedded = false, onNavigateCapcutMedia }: VideoCaptureProps = {}) {
  const createScopedToolRun = useScopedToolRun();
  const toolOwnerScope = useToolsOwnerScope();

  const dispatch = useAppDispatch();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const {
    currentData: storedArtifactsForProject,
    error: storedArtifactsError,
    isError: storedArtifactsIsError,
    isFetching: storedArtifactsFetching,
    refetch: refetchStoredArtifacts,
  } = useToolsArtifactsQuery({ projectId }, { skip: !projectId });
  const [cacheBypassProjectId, setCacheBypassProjectId] = useState("");
  const storedArtifacts = storedArtifactsForProject ?? [];
  const [mode, setMode] = useState<CaptureMode>("interval");
  const [intervalSeconds, setIntervalSeconds] = useState("2");
  const [capturesPerSheet, setCapturesPerSheet] = useState<CapturesPerSheet>(6);
  const [result, setResult] = useState<ContactSheetResult | null>(null);
  const [processing, setProcessing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [artifactSaveError, setArtifactSaveError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [capcutMedia, setCapcutMedia] = useState<CapCutMedia[]>([]);
  const [capcutMediaLoading, setCapcutMediaLoading] = useState(false);
  const [capcutMediaError, setCapcutMediaError] = useState<string | null>(null);
  const [selectedMediaId, setSelectedMediaId] = useState(initialCapcutMediaId);
  const [expandedMediaId, setExpandedMediaId] = useState<string | null>(null);
  const mediaListRequestIdRef = useRef(0);

  const activeFile = sourceFile;
  const activeSourceName = sourceFile?.name || sourceName || null;
  const selectedMedia = capcutMedia.find((media) => media.mediaId === selectedMediaId) || null;
  const capcutMode = Boolean(linkedDraftId);

  async function refreshCapcutMedia() {
    if (!linkedDraftId) return;
    const requestId = mediaListRequestIdRef.current + 1;
    mediaListRequestIdRef.current = requestId;
    setCapcutMediaLoading(true);
    setCapcutMediaError(null);
    try {
      const response = await fetch(`/api/capcut/control/projects/${encodeURIComponent(linkedDraftId)}/captures/media`, { cache: "no-store" });
      const payload = await response.json().catch(() => null) as { media?: CapCutMedia[]; error?: string } | null;
      if (!response.ok) throw new Error(payload?.error || "La liste des médias CapCut n’a pas pu être lue.");
      const media = Array.isArray(payload?.media) ? payload.media : [];
      if (requestId !== mediaListRequestIdRef.current) return;
      setCapcutMedia(media);
      setSelectedMediaId((current) => (current && media.some((item) => item.mediaId === current) ? current : ""));
    } catch (reason) {
      if (requestId !== mediaListRequestIdRef.current) return;
      setCapcutMediaError(reason instanceof Error ? reason.message : "La liste des médias CapCut n’a pas pu être lue.");
    } finally {
      if (requestId === mediaListRequestIdRef.current) setCapcutMediaLoading(false);
    }
  }

  function selectCapcutMedia(mediaId: string) {
    setSelectedMediaId(mediaId);
    setResult(null);
    setError(null);
    setArtifactSaveError(null);
    const media = capcutMedia.find((item) => item.mediaId === mediaId);
    if (linkedDraftId && media && onNavigateCapcutMedia) onNavigateCapcutMedia(linkedDraftId, mediaId);
  }

  async function resolveSourceFile(): Promise<File> {
    if (linkedDraftId && selectedMediaId) {
      const response = await fetch(`/api/capcut/control/projects/${encodeURIComponent(linkedDraftId)}/captures/source?mediaId=${encodeURIComponent(selectedMediaId)}`, { cache: "no-store" });
      if (!response.ok) {
        const payload = await response.json().catch(() => null) as { error?: string } | null;
        throw new Error(payload?.error || "La vidéo CapCut choisie ne peut pas être lue par le moteur local.");
      }
      const blob = await response.blob();
      if (blob.size > MAX_FILE_SIZE) throw new Error("La vidéo doit faire moins de 250 Mo.");
      const fileName = selectedMedia?.fileName || "rush-capcut.mp4";
      return new File([blob], fileName, { type: blob.type || "video/mp4" });
    }
    if (activeFile) return activeFile;
    if (!sourceUrl) throw new Error("Choisis d’abord une vidéo dans le projet CapCut.");
    const response = await fetch(sourceUrl, { cache: "no-store" });
    if (!response.ok) throw new Error("Le rush actif ne peut pas être relu par le moteur local.");
    const blob = await response.blob();
    if (blob.size > MAX_FILE_SIZE) throw new Error("La vidéo doit faire moins de 250 Mo.");
    return new File([blob], activeSourceName || "rush-video.mp4", { type: blob.type || "video/mp4" });
  }

  async function createCaptures(event?: FormEvent<HTMLFormElement>) {
    event?.preventDefault();
    if (cacheLookupPending || (cacheLookupFailed && cacheBypassProjectId !== projectId)) {
      setError("Les résultats enregistrés de ce projet doivent être vérifiés avant le traitement. Réessaie la lecture ou choisis explicitement de continuer sans cache.");
      return;
    }
    if (cacheLookupFailed) setCacheBypassProjectId("");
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
      const fingerprint = capcutMode && selectedMediaId
        ? `capcut:${linkedDraftId}:${selectedMediaId}:${selectedMedia ? selectedMedia.duration : "unknown"}`
        : sourceFingerprint(file);
      operation = createScopedToolRun(
        "captures",
        { projectId, draftId: linkedDraftId },
        [fingerprint],
        { mode, intervalSeconds: interval, capturesPerSheet },
      );
      const assetId = "asset-" + operation.operationId;
      const now = new Date().toISOString();
      const asset = {
        assetId,
        ...toolOwnerScope,
        projectId,
        name: file.name,
        kind: "video" as const,
        fingerprint,
        metadata: capcutMode && selectedMediaId
          ? ({ capcutMediaId: selectedMediaId, draftId: linkedDraftId, size: file.size, durationSeconds: selectedMedia?.duration || 0, width: selectedMedia?.width || 0, height: selectedMedia?.height || 0, source: "capcut-project" } as Record<string, string | number | boolean | null>)
          : { size: file.size, lastModified: file.lastModified, source: "browser-upload" },
        storageRef: capcutMode && selectedMediaId ? "capcut-project" : "browser-upload",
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
          projectId,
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
      } catch (cause) {
        const saveError = readableErrorMessage(cause, "la cause du refus n’a pas été fournie");
        setArtifactSaveError(`Les planches sont prêtes, mais leur enregistrement local a échoué (${saveError}). Télécharge-les avant de fermer cette page.`);
        dispatch(toolRunUpserted({
          ...operation,
          status: "completed",
          proof: { captureCount: payload.captureCount, sheetCount: payload.sheetCount, persisted: false },
          nextAction: "Télécharger les planches et relancer l’enregistrement local.",
          updatedAt: new Date().toISOString(),
        }));
      }
    } catch (reason) {
      const message = readableErrorMessage(reason, "La création des captures a échoué.");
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

  const cacheLookupPending = Boolean(projectId) && !storedArtifactsForProject && storedArtifactsFetching;
  const cacheLookupFailed = Boolean(projectId) && !storedArtifactsForProject && storedArtifactsIsError;
  const canSubmit = !processing
    && !cacheLookupPending
    && (!cacheLookupFailed || cacheBypassProjectId === projectId)
    && (Boolean(linkedDraftId && selectedMediaId) || Boolean(sourceUrl));

  useEffect(() => {
    if (!linkedDraftId) {
      // A draft change must not keep the previous project's media selection.
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setCapcutMedia([]);
      setCapcutMediaError(null);
      setSelectedMediaId("");
      setExpandedMediaId(null);
      return;
    }
    void refreshCapcutMedia();
    return () => { mediaListRequestIdRef.current += 1; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [linkedDraftId]);

  return <section className={`workspace-frame video-capture-space ${embedded ? "video-capture-embedded" : ""}`} aria-labelledby="video-capture-title">
    {embedded ? <StudioContextBarSurface surface="tool:captures">
      <span className="studio-contextbar-label"><small>OUTIL ACTIF</small><strong>Capture vidéo source</strong></span>
      <div className="studio-contextbar-linear studio-contextbar-grow">
        <span className="studio-contextbar-step">1</span>
        <span className={`studio-contextbar-action ${selectedMedia || activeSourceName ? "studio-contextbar-primary" : ""}`}>{selectedMedia ? selectedMedia.fileName || selectedMedia.name : activeSourceName ? activeSourceName : "Média CapCut requis"}</span>
        <span className="studio-contextbar-arrow" aria-hidden="true">→</span>
        <span className="studio-contextbar-step">2</span>
        <button type="button" className="studio-contextbar-action" onClick={() => void createCaptures()} disabled={processing || !canSubmit}>{processing ? "Analyse…" : "Créer les planches IA"}</button>
      </div>
      <span className="studio-contextbar-note">{selectedMedia ? "Média du projet CapCut" : activeSourceName || "En attente du rush"}</span>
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
        {cacheLookupPending ? <p className="workspace-hint" role="status">Vérification des résultats déjà enregistrés pour ce projet…</p> : null}
        {storedArtifactsIsError ? <ToolsQueryError
          title={storedArtifactsForProject ? "Actualisation des résultats impossible" : "Résultats enregistrés indisponibles"}
          message={storedArtifactsForProject
            ? `Les résultats précédemment chargés pour ce projet restent utilisables. ${readableErrorMessage(storedArtifactsError, "Le registre local n’a pas répondu.")}`
            : `${readableErrorMessage(storedArtifactsError, "Le registre local n’a pas répondu.")} Réessaie la lecture avant le traitement, ou continue explicitement sans vérifier si un résultat réutilisable existe déjà.`}
          isRetrying={storedArtifactsFetching}
          onRetry={() => void refetchStoredArtifacts()}
          secondaryAction={!storedArtifactsForProject && cacheBypassProjectId !== projectId ? {
            label: "Continuer sans vérifier le cache",
            onClick: () => setCacheBypassProjectId(projectId),
          } : undefined}
        /> : null}
        {cacheLookupFailed && cacheBypassProjectId === projectId ? <p className="workspace-hint" role="status">Le prochain traitement ignorera le cache de résultats pour ce projet.</p> : null}
        {capcutMode ? <>
          <div className="composer-step"><span>01</span><div><strong>Choisir la vidéo du projet CapCut</strong><p>Les vidéos du projet CapCut lié au Studio actif sont traitées localement, sans import externe.</p></div></div>
          {capcutMedia.length ? <>
            <div className="video-capture-capcut-toolbar"><span>{capcutMedia.length} vidéo{capcutMedia.length === 1 ? "" : "s"} dans le projet CapCut</span><button type="button" onClick={() => void refreshCapcutMedia()} disabled={capcutMediaLoading}>{capcutMediaLoading ? "Actualisation…" : "Actualiser"}</button></div>
            <div className="video-capture-capcut-grid" role="list" aria-label="Vidéos du projet CapCut">
            {capcutMedia.map((media) => {
              const expanded = expandedMediaId === media.mediaId;
              const displayFileName = media.fileName || media.name || "Média sans nom";
              const trackLabel = media.trackIndexes.length
                ? media.trackIndexes.map((trackIndex) => `Piste vidéo ${trackIndex + 1}`).join(" · ")
                : "Piste vidéo non identifiée";
              return <article key={media.mediaId} role="listitem" className={`video-capture-capcut-card ${selectedMediaId === media.mediaId ? "selected" : ""}`}>
                <div className="video-capture-capcut-copy">
                  <strong title={`${displayFileName}${media.name && media.name !== displayFileName ? ` · ${media.name}` : ""}`}>{displayFileName}</strong>
                  {media.name && media.name !== displayFileName ? <small title={media.name}>Nom CapCut : {media.name}</small> : null}
                  <small>{formatClock(media.duration)} · {media.width || "?"}×{media.height || "?"}</small>
                  <small>{media.occurrenceCount || 0} occurrence{(media.occurrenceCount || 0) === 1 ? "" : "s"} · {trackLabel}</small>
                  <small className="video-capture-capcut-path" title={media.path}>{abbreviatePath(media.path)}</small>
                  {media.sourceEncoding === "capcut-xor-encrypted" || media.sourceEncoding === "capcut-online-material" ? <small className="video-capture-capcut-stock-note">Stock CapCut · décodage automatique au traitement</small> : null}
                </div>
                <div className="video-capture-capcut-actions">
                  <button type="button" className="video-capture-capcut-details" aria-expanded={expanded} aria-controls={`video-capture-occurrences-${media.mediaId}`} onClick={() => setExpandedMediaId(expanded ? null : media.mediaId)}>{expanded ? "Masquer les segments" : "Voir les segments"}<span aria-hidden="true">{expanded ? "↑" : "↓"}</span></button>
                  <button type="button" className="video-capture-capcut-select" onClick={() => selectCapcutMedia(media.mediaId)}>{selectedMediaId === media.mediaId ? "Vidéo sélectionnée" : "Sélectionner cette vidéo"}<span aria-hidden="true">→</span></button>
                </div>
                {expanded ? <div id={`video-capture-occurrences-${media.mediaId}`} className="video-capture-capcut-occurrences">
                  <strong>{media.occurrenceCount || 0} segment{(media.occurrenceCount || 0) === 1 ? "" : "s"} sur la timeline</strong>
                  {media.occurrences?.length ? <ol>{media.occurrences.map((occurrence, occurrenceIndex) => <li key={`${occurrence.materialId}-${occurrence.trackId}-${occurrence.segmentId}-${occurrenceIndex}`}>
                    <strong>Piste vidéo {occurrence.trackIndex + 1} · segment {occurrence.segmentIndex + 1}</strong>
                    <span>Timeline {formatClock(occurrence.targetStart)} → {formatClock(occurrence.targetStart + occurrence.targetDuration)} · source {formatClock(occurrence.sourceStart)} → {formatClock(occurrence.sourceStart + occurrence.sourceDuration)}</span>
                  </li>)}</ol> : <p>La position de ce média n’est pas disponible dans la timeline.</p>}
                </div> : null}
              </article>;
            })}
            </div>
          </> : <div className="video-capture-capcut-empty" role="status">
            <strong>{capcutMediaLoading ? "Lecture des médias CapCut…" : capcutMediaError ? "Liste CapCut indisponible" : "Ce projet CapCut ne contient aucun média vidéo exploitable."}</strong>
            <p>{capcutMediaError ? capcutMediaError : "Ajoute d’abord une vidéo dans la timeline CapCut, puis actualise la liste ici."}</p>
            <button type="button" onClick={() => void refreshCapcutMedia()} disabled={capcutMediaLoading}>{capcutMediaLoading ? "Actualisation…" : "Actualiser la liste"}</button>
          </div>}
          {capcutMediaError ? <div className="workspace-error" role="alert">{capcutMediaError}</div> : null}
        </> : <>
          <div className="composer-step"><span>01</span><div><strong>Choisir le rush source</strong><p>Cet outil lit uniquement la vidéo du projet CapCut lié au Studio actif.</p></div></div>
          <div className="ccs-file-picker ccs-file-picker-locked" role="status">
            <span>Import externe désactivé dans cet outil</span>
            <small>Lie un projet CapCut au Studio actif, puis choisis la vidéo à traiter dans la liste du projet.</small>
          </div>
        </>}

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

        <button className="primary-button video-capture-submit" type="submit" disabled={processing || !canSubmit}>{processing ? "Analyse locale en cours…" : "Créer les planches IA"}</button>
        {error ? <div className="workspace-error" role="alert">{error}</div> : null}
        <p className="video-capture-footnote">{capcutMode ? "La vidéo choisie reste dans son projet CapCut : aucune copie d’import n’est créée. Les planches et le brief sont enregistrés dans le centre de résultats de ce dossier." : "Le rush est traité localement. Les planches et le brief sont enregistrés dans le centre de résultats de ce dossier."}</p>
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

function formatClock(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return "--:--";
  const safe = Math.max(0, Math.round(seconds));
  return `${String(Math.floor(safe / 60)).padStart(2, "0")}:${String(safe % 60).padStart(2, "0")}`;
}

function abbreviatePath(value: string): string {
  const normalized = String(value || "").replace(/\\/g, "/");
  if (!normalized) return "Chemin local indisponible";
  if (normalized.length <= 72) return normalized;
  return `…/${normalized.split("/").slice(-2).join("/")}`;
}
