"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useCallback, useEffect, useRef, useState } from "react";
import { failureMessage } from "../features/production/failure-message";
import { readableErrorMessage } from "../domain/errors";
import type { createToolRun } from "../domain/tools-workspace";
import { useAppDispatch } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";
import {
  useCreateToolsArtifactMutation,
  useCreateVectorizeJobMutation,
  useCreateVectorizeSourceFromCapcutMutation,
  useExportVectorizeTrackMutation,
  useVectorizeDraftImagesQuery,
  useVectorizeJobQuery,
} from "../store/api";
import ToolsQueryError from "./tools-query-error";

const PROFILES = [
  { id: "illustration-couleur", label: "Illustration couleur", detail: "Décor + personnage, couleurs plates" },
  { id: "personnage-plat", label: "Personnage plat", detail: "Personnage simple à animer" },
  { id: "logo", label: "Logo", detail: "Peu de couleurs, contours nets" },
  { id: "noir-et-blanc", label: "Noir et blanc", detail: "Deux tons, traits" },
] as const;

const STATUS_LABELS: Record<string, string> = {
  queued: "En file d'attente",
  running: "Vectorisation",
  cleaning: "Nettoyage des groupes",
  optimizing: "Optimisation SVGO",
  rendering: "Animation 5 s",
  completed: "Terminé",
  failed: "Échec",
};

type VectorizeWorkspaceProps = {
  projectId: string;
  projectTitle: string;
  linkedDraftId?: string;
};

export default function VectorizeWorkspace({ projectId, projectTitle, linkedDraftId = "" }: VectorizeWorkspaceProps) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const [createSourceFromCapcut, createSourceState] = useCreateVectorizeSourceFromCapcutMutation();
  const [createJob, { isLoading: creating }] = useCreateVectorizeJobMutation();
  const [createArtifact, createArtifactState] = useCreateToolsArtifactMutation();
  const [exportTrack] = useExportVectorizeTrackMutation();

  const [sourceInfo, setSourceInfo] = useState<{ sourceId: string; fileName: string; bytes: number; projectId: string; draftId: string } | null>(null);
  const [previewUrl, setPreviewUrl] = useState("");
  const [profile, setProfile] = useState<string>("illustration-couleur");
  const [prompt, setPrompt] = useState("");
  const [copied, setCopied] = useState(false);
  const [jobId, setJobId] = useState("");
  const [jobContextKey, setJobContextKey] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [exportState, setExportState] = useState<{ status: "idle" | "busy" | "done" | "error"; message: string }>({ status: "idle", message: "" });
  const runRef = useRef<ReturnType<typeof createToolRun> | null>(null);
  const artifactedRef = useRef("");
  const jobStartInFlight = useRef(false);

  const jobQuery = useVectorizeJobQuery(jobId, { skip: !jobId, pollingInterval: 1_500 });
  const job = jobQuery.currentData;
  const currentContextKey = `${projectId}:${linkedDraftId}`;
  const jobMatchesCurrentContext = jobContextKey === currentContextKey && job?.projectId === projectId;
  const currentJob = jobMatchesCurrentContext ? job : undefined;
  const sourceMatchesContext = sourceInfo?.projectId === projectId && sourceInfo.draftId === linkedDraftId;
  const jobStatusUnknown = Boolean(jobId && (jobQuery.isError || !job));
  const busy = createSourceState.isLoading || creating || createArtifactState.isLoading || jobStatusUnknown
    || Boolean(job && job.status !== "completed" && job.status !== "failed");
  const draftImages = useVectorizeDraftImagesQuery(
    { draftId: linkedDraftId },
    {
      skip: !linkedDraftId,
      pollingInterval: 300_000,
      refetchOnFocus: true,
      refetchOnReconnect: true,
    },
  );
  const currentDraftImages = draftImages.currentData;
  const draftPhotoImages = (currentDraftImages?.images || []).filter((image) => image.kind === "photo");
  const lastCapcutCheck = currentDraftImages?.checkedAt
    ? new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit", second: "2-digit" }).format(new Date(currentDraftImages.checkedAt))
    : "";

  const importFromCapcut = useCallback(async (mediaId: string) => {
    if (!projectId || !linkedDraftId || !mediaId || busy || createSourceState.isLoading) return;
    setError("");
    setNotice("");
    setJobId("");
    setSourceInfo(null);
    try {
      const created = await createSourceFromCapcut({ projectId, mediaId }).unwrap();
      setSourceInfo({ sourceId: created.source.sourceId, fileName: created.source.fileName, bytes: created.source.bytes, projectId: created.source.projectId, draftId: linkedDraftId });
      setPreviewUrl("");
      setExportState({ status: "idle", message: "" });
      setNotice(`Image « ${created.source.fileName} » chargée depuis le projet CapCut. Choisis un profil puis lance la vectorisation.`);
    } catch (cause) {
      setError(failureMessage(cause, "L'import depuis le projet CapCut a échoué."));
    }
  }, [busy, createSourceFromCapcut, createSourceState.isLoading, linkedDraftId, projectId]);

  const startJob = useCallback(async () => {
    if (!sourceInfo || !sourceMatchesContext || busy || jobStartInFlight.current) return;
    if (!projectId.trim()) {
      setError("Sélectionne un projet Studio actif avant de lancer la vectorisation.");
      return;
    }
    jobStartInFlight.current = true;
    setJobId("");
    setJobContextKey(currentContextKey);
    setError("");
    setNotice("Vectorisation lancée. Sur cette machine, compte 30 à 60 s avec animation.");
    let operation: ReturnType<typeof createToolRun> | null = null;
    try {
      operation = createScopedToolRun("vectorize", { projectId, draftId: linkedDraftId }, [], { profile });
      runRef.current = operation;
      dispatch(toolRunUpserted({ ...operation, status: "running", proof: { phase: "Démarrage", progress: 0 }, updatedAt: new Date().toISOString() }));
      const created = await createJob({ projectId, sourceId: sourceInfo.sourceId, profile, animate: true, prompt: prompt.trim().slice(0, 600) }).unwrap();
      setJobId(created.jobId);
    } catch (cause) {
      runRef.current = null;
      const message = failureMessage(cause, "La vectorisation n’a pas pu démarrer.");
      setError(message);
      setNotice("");
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    } finally {
      jobStartInFlight.current = false;
    }
  }, [busy, createJob, createScopedToolRun, currentContextKey, dispatch, linkedDraftId, profile, projectId, prompt, sourceInfo, sourceMatchesContext]);

  const exportToCapcut = useCallback(async () => {
    if (!currentJob || !linkedDraftId || currentJob.status !== "completed" || exportState.status === "busy") return;
    setExportState({ status: "busy", message: "" });
    try {
      const result = await exportTrack({ draftId: linkedDraftId, jobId: currentJob.jobId, projectId }).unwrap();
      setExportState({
        status: "done",
        message: result.created
          ? `Nouvelle piste « ${result.track.name} » ajoutée à « ${result.name} » à ${result.inserted ? result.inserted.start.toFixed(1) : "0"} s. Les pistes existantes sont intactes.`
          : `La piste « ${result.track.name} » existe déjà dans « ${result.name} » : rien n'a été modifié (idempotent).`,
      });
    } catch (cause) {
      setExportState({ status: "error", message: failureMessage(cause, "L'export vers le projet CapCut a échoué.") });
    }
  }, [currentJob, exportTrack, exportState.status, linkedDraftId, projectId]);


  const copyPrompt = useCallback(async () => {
    if (!currentJob?.prompt) return;
    try {
      await navigator.clipboard.writeText(currentJob.prompt);
      setCopied(true);
      setError("");
      window.setTimeout(() => setCopied(false), 2000);
    } catch (cause) {
      setCopied(false);
      setError(failureMessage(cause, "La copie du prompt a échoué. Sélectionne le texte affiché pour le copier manuellement."));
    }
  }, [currentJob]);

  // enregistrement de l'artefact dans le centre de résultats du projet
  useEffect(() => {
    if (job?.status === "failed" && runRef.current) {
      const message = job.error || "La vectorisation a échoué.";
      const operation = runRef.current;
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
      runRef.current = null;
      if (operation.projectId === projectId && operation.draftId === linkedDraftId) { setError(message); setNotice(""); }
      return;
    }
    if (job?.status !== "completed" || artifactedRef.current === job.jobId || !job.downloadUrls) return;
    artifactedRef.current = job.jobId;
    const operation = runRef.current;
    const operationMatchesCurrentContext = operation?.projectId === projectId && operation?.draftId === linkedDraftId;
    void createArtifact({
      projectId: operation?.projectId || job.projectId,
      toolId: "vectorize",
      name: `vectorize-${job.jobId.slice(0, 8)}.mp4`,
      kind: "video",
      mimeType: "video/mp4",
      data: { downloadUrl: job.downloadUrls.mp4Url, svgUrl: job.downloadUrls.svgUrl, reportUrl: job.downloadUrls.reportUrl, jobId: job.jobId },
      metadata: { profile: job.profile, paths: job.optimized?.paths ?? 0, width: 1080, height: 1920 },
    }).unwrap().then((artifact) => {
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { phase: "Terminé", progress: 1, jobId: job.jobId, persisted: true }, updatedAt: new Date().toISOString() }));
      if (runRef.current?.operationId === operation?.operationId) runRef.current = null;
      if (operationMatchesCurrentContext) { setError(""); setNotice("Vectorisation terminée et résultat enregistré."); }
    }).catch((cause) => {
      const message = `Vectorisation terminée, mais résultat non enregistré : ${failureMessage(cause, "échec de persistance")}`;
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { phase: "Terminé", progress: 1, jobId: job.jobId, persisted: false }, updatedAt: new Date().toISOString() }));
      if (runRef.current?.operationId === operation?.operationId) runRef.current = null;
      if (operationMatchesCurrentContext) { setError(message); setNotice(""); }
    });
  }, [createArtifact, dispatch, job, linkedDraftId, projectId]);

  const statusLabel = currentJob ? STATUS_LABELS[currentJob.status] || currentJob.phase : "";
  const colors = currentJob?.colors;
  const optimized = currentJob?.optimized;

  return (
    <section className="vectorize-workspace" aria-labelledby="vectorize-title">
      <header className="vectorize-header">
        <div>
          <span className="studio-eyebrow">VECTORISATION · IMAGE → SVG → ANIMATION · LOCAL · 0 €</span>
          <h2 id="vectorize-title">Vectoriser une illustration et l’animer</h2>
          <p>Une illustration plate devient un SVG groupé animable, puis une vidéo de 5 secondes en 1080×1920 avec ses 9 images de référence. L’image originale n’est jamais modifiée.</p>
        </div>
        <span className="vectorize-status">SVG + MP4 · 5 s · 1080×1920</span>
      </header>

      <div className="vectorize-context" role="status">
        <span>PROJET ACTIF</span>
        <strong>{projectTitle}</strong>
        <small>Projet Studio : {projectId || "non renseigné"}</small>
      </div>

      <div className="vectorize-grid">
        <section className="vectorize-card" aria-labelledby="vectorize-import-title">
          <div className="vectorize-card-heading">
            <div><span>ÉTAPE 1 · SOURCE CAPCUT</span><h3 id="vectorize-import-title">Choisir une ressource CapCut</h3></div>
          </div>
          {linkedDraftId ? (
            <div className="vectorize-capcut-sources">
              <span className="vectorize-capcut-label">Ressources internes du projet CapCut lié</span>
              <small>Sélectionne une image déjà présente dans ce brouillon. Aucun fichier externe n’est accepté.</small>
              <div className="vectorize-capcut-sync" role="status" aria-live="polite">
                <small>
                  {draftImages.isFetching ? "Synchronisation avec CapCut…" : lastCapcutCheck ? `Dernière lecture confirmée à ${lastCapcutCheck}.` : "En attente de la première lecture CapCut…"}
                </small>
                <button type="button" onClick={() => void draftImages.refetch()} disabled={draftImages.isFetching}>
                  {draftImages.isFetching ? "Actualisation…" : "Actualiser maintenant"}
                </button>
              </div>
              {draftImages.isLoading ? (
                <small>Lecture du brouillon CapCut…</small>
              ) : draftImages.isError ? (
                <ToolsQueryError title="Lecture du brouillon CapCut impossible" message={readableErrorMessage(draftImages.error, "Relance le service local ou vérifie la liaison du projet.")} isRetrying={draftImages.isFetching} onRetry={() => void draftImages.refetch()} />
              ) : draftPhotoImages.length ? (
                <div className="vectorize-capcut-list" role="listbox" aria-label="Images du brouillon CapCut">
                  {draftPhotoImages.map((image) => (
                    <button
                      key={image.mediaId}
                      type="button"
                      role="option"
                      aria-selected={sourceInfo?.fileName === image.fileName}
                      disabled={!image.available || busy}
                      title={image.available ? image.fileName : "Fichier introuvable sur le disque"}
                      onClick={() => void importFromCapcut(image.mediaId)}
                    >
                      <strong>{image.fileName}</strong>
                      <small>{image.available ? `${image.width || "?"}×${image.height || "?"}` : "indisponible"}</small>
                    </button>
                  ))}
                </div>
              ) : (
                <small className="vectorize-warning">Aucune image exploitable n’a été détectée lors de la dernière lecture du brouillon CapCut{lastCapcutCheck ? ` à ${lastCapcutCheck}` : ""}. La vérification automatique continue toutes les 5 minutes ; si l’image vient d’être ajoutée, utilise « Actualiser maintenant ».</small>
              )}
            </div>
          ) : (
            <div className="vectorize-warning" role="alert">Aucun brouillon CapCut lié. La vectorisation est désactivée tant qu’un projet CapCut courant n’est pas lié.</div>
          )}
          {previewUrl && sourceMatchesContext ? (
            <div className="vectorize-preview">
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={previewUrl} alt="Illustration importée" />
            </div>
          ) : null}
        </section>

        <section className="vectorize-card" aria-labelledby="vectorize-profile-title">
          <div className="vectorize-card-heading">
            <div><span>ÉTAPE 2 · PROFIL</span><h3 id="vectorize-profile-title">Profil de vectorisation</h3></div>
          </div>
          <div className="vectorize-profiles" role="radiogroup" aria-label="Profil de vectorisation">
            {PROFILES.map((option) => (
              <label key={option.id} className={`vectorize-profile ${profile === option.id ? "is-active" : ""}`}>
                <input type="radio" name="vectorize-profile" value={option.id} checked={profile === option.id} onChange={() => setProfile(option.id)} disabled={busy} />
                <span className="vectorize-sr-only">{option.label}</span>
                <div><strong>{option.label}</strong><small>{option.detail}</small></div>
              </label>
            ))}
          </div>
          <label className="vectorize-prompt">
            <span>Prompt associé (facultatif)</span>
            <textarea
              value={prompt}
              onChange={(event) => setPrompt(event.target.value.slice(0, 600))}
              placeholder="Décrit l'illustration, son usage prévu et l'étape de production…"
              rows={3}
              disabled={busy}
            />
            <small>{prompt.length} / 600</small>
          </label>
          {!sourceMatchesContext && sourceInfo ? <p className="vectorize-warning" role="status">Cette image vient d’un autre projet ou brouillon CapCut. Sélectionne à nouveau une image du projet courant.</p> : null}
          <button type="button" className="studio-primary-button" onClick={() => void startJob()} disabled={!sourceMatchesContext || busy || creating}>
            {jobQuery.isError ? "Statut indisponible…" : createArtifactState.isLoading ? "Enregistrement du résultat…" : creating ? "Démarrage…" : busy ? `${statusLabel || "Traitement"} · ${Math.round((currentJob?.progress || 0) * 100)} %` : "Vectoriser"}
          </button>
          {jobId && jobQuery.isError ? <ToolsQueryError title="Lecture du job Vectorize impossible" message={readableErrorMessage(jobQuery.error, "Le statut du job n’a pas pu être chargé. Réessaie avant de démarrer une autre vectorisation.")} isRetrying={jobQuery.isFetching} onRetry={() => void jobQuery.refetch()} /> : null}
          {jobId && jobQuery.isFetching && !job ? <p className="vectorize-notice" role="status">Lecture du statut de la vectorisation…</p> : null}
          {job && !jobMatchesCurrentContext && busy ? <p className="vectorize-warning" role="status">Un job lancé pour un autre projet est toujours suivi; attends sa fin avant d’en démarrer un autre.</p> : null}
          {notice ? <p className="vectorize-notice" role="status">{notice}</p> : null}
          {error ? <p className="vectorize-error" role="alert">{error}</p> : null}
          {currentJob?.error ? <p className="vectorize-error" role="alert">{currentJob.error}</p> : null}
          {currentJob?.warning ? <p className="vectorize-warning" role="status">{currentJob.warning}</p> : null}
          {currentJob?.downloadUrls?.mp4Url ? (
            <div className="vectorize-capcut-export">
              {linkedDraftId ? (
                <>
                  <button type="button" className="studio-primary-button" onClick={() => void exportToCapcut()} disabled={exportState.status === "busy"}>
                    {exportState.status === "busy" ? "Ajout dans CapCut…" : "Exporter dans une nouvelle piste CapCut"}
                  </button>
                  {exportState.message ? <p className={exportState.status === "error" ? "vectorize-error" : "vectorize-notice"} role={exportState.status === "error" ? "alert" : "status"}>{exportState.message}</p> : null}
                  <small>Le MP4 est copié dans le dossier du brouillon CapCut et ajouté en fin de timeline sur une piste dédiée « Track Content · Vectorisation ». Ferme CapCut avant l’export ; les pistes existantes ne sont jamais modifiées.</small>
                </>
              ) : (
                <small>Lie ce projet Studio à un brouillon CapCut pour exporter le résultat dans une nouvelle piste de la timeline.</small>
              )}
            </div>
          ) : null}
        </section>
      </div>

      {currentJob?.downloadUrls ? (
        <section className="vectorize-card vectorize-compare" aria-labelledby="vectorize-compare-title">
          <div className="vectorize-card-heading">
            <div><span>COMPARAISON</span><h3 id="vectorize-compare-title">Original et SVG vectorisé</h3></div>
            <small>{sourceMatchesContext ? sourceInfo?.fileName || "Illustration importée" : "Illustration du projet précédent"}</small>
          </div>
          {currentJob.prompt ? (
            <div className="vectorize-prompt-view">
              <span>PROMPT</span>
              <p>{currentJob.prompt}</p>
              <button type="button" onClick={() => void copyPrompt()}>{copied ? "Copié ✓" : "Copier le prompt"}</button>
            </div>
          ) : null}
          <div className="vectorize-compare-grid">
            <figure>
              <figcaption>Original (PNG source)</figcaption>
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={previewUrl || currentJob.downloadUrls.sourceUrl} alt="Illustration originale" />
            </figure>
            <figure>
              <figcaption>SVG vectorisé ({optimized ? optimized.paths : "—"} chemins)</figcaption>
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={currentJob.downloadUrls.svgUrl} alt="SVG vectorisé" />
            </figure>
          </div>
        </section>
      ) : null}

      {currentJob ? (
        <div className="vectorize-grid">
          <section className="vectorize-card" aria-labelledby="vectorize-metrics-title">
            <div className="vectorize-card-heading">
              <div><span>MESURES</span><h3 id="vectorize-metrics-title">Résultat de la chaîne</h3></div>
              <small>{colors ? `${colors.distinctColors} couleurs détectées` : "analyse…"}</small>
            </div>
            <dl className="vectorize-metrics">
              <div><dt>Étape</dt><dd>{statusLabel}</dd></div>
              <div><dt>Couleurs distinctes</dt><dd>{colors ? colors.distinctColors : "—"}</dd></div>
              <div><dt>Chemins (tracé)</dt><dd>{currentJob.traced ? currentJob.traced.paths : "—"}</dd></div>
              <div><dt>Chemins (optimisé)</dt><dd>{optimized ? optimized.paths : "—"}</dd></div>
              <div><dt>Points</dt><dd>{optimized ? optimized.points : "—"}</dd></div>
              <div><dt>Taille du SVG</dt><dd>{optimized ? `${Math.round(optimized.bytes / 102.4) / 10} Ko` : "—"}</dd></div>
              <div><dt>Groupes animables</dt><dd>{optimized ? optimized.groups.length : "—"}</dd></div>
              <div><dt>MP4</dt><dd>{currentJob.mp4 ? `${currentJob.mp4.width}×${currentJob.mp4.height} · ${currentJob.mp4.durationSeconds.toFixed(2)} s · ${Math.round(currentJob.mp4.bytes / 102.4) / 10} Ko` : currentJob.downloadUrls ? "non produit" : "—"}</dd></div>
            </dl>
          </section>

          <section className="vectorize-card" aria-labelledby="vectorize-downloads-title">
            <div className="vectorize-card-heading">
              <div><span>ÉTAPE 3 · RÉCUPÉRER</span><h3 id="vectorize-downloads-title">Téléchargements</h3></div>
            </div>
            {currentJob.downloadUrls ? (
              <div className="vectorize-downloads">
                <a href={currentJob.downloadUrls.svgUrl} download="illustration-vectorisee.svg">Télécharger le SVG optimisé</a>
                <a href={currentJob.downloadUrls.cleanedSvgUrl} download="illustration-groupes.svg">SVG groupes (nettoyé)</a>
                <a href={currentJob.downloadUrls.tracedSvgUrl} download="illustration-brute.svg">SVG brut (tracé)</a>
                {currentJob.downloadUrls.mp4Url ? <a href={currentJob.downloadUrls.mp4Url} download="animation-5s-1080x1920.mp4">Télécharger le MP4 1080×1920</a> : null}
                <a href={currentJob.downloadUrls.reportUrl} download="rapport-vectorisation.json">Rapport JSON</a>
                {currentJob.downloadUrls.poseUrlTemplate ? (
                  <div className="vectorize-poses">
                    <span>9 images de référence :</span>
                    {[1, 2, 3, 4, 5, 6, 7, 8, 9].map((index) => (
                      <a key={index} href={currentJob.downloadUrls?.poseUrlTemplate.replace("{n}", String(index))} download={`pose-${index}-1080x1920.png`}>{index}</a>
                    ))}
                  </div>
                ) : null}
              </div>
            ) : (
              <p className="vectorize-notice">Les liens apparaissent à la fin du traitement.</p>
            )}
          </section>
        </div>
      ) : null}

      {currentJob?.downloadUrls?.mp4Url ? (
        <section className="vectorize-card vectorize-video" aria-labelledby="vectorize-video-title">
          <div className="vectorize-card-heading">
            <div><span>ANIMATION 5 S</span><h3 id="vectorize-video-title">Aperçu de la vidéo produite</h3></div>
            <small>1080×1920 · 30 fps · h264 local</small>
          </div>
          <video controls playsInline preload="metadata" className="vectorize-video-player" src={currentJob.downloadUrls.mp4Url}>
            <track kind="captions" srcLang="fr" label="Aucune légende" />
          </video>
        </section>
      ) : null}
    </section>
  );
}
