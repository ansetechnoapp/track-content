"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CapCutDraftLink } from "../domain/content-production";
import type { MediaOriginSummary } from "../domain/content-media";
import { readableErrorMessage } from "../domain/errors";
import type { createToolRun } from "../domain/tools-workspace";
import { failureMessage } from "../features/production/failure-message";
import { useAppDispatch } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";
import {
  useAcknowledgeVisualVariationWatcherMutation,
  useApplyVisualVariationMirrorMutation,
  useCapcutVisualVariationProjectQuery,
  useConfigureVisualVariationWatcherMutation,
  useCreateToolsArtifactMutation,
  useCreateVisualVariationRenderMutation,
  useVisualVariationRenderQuery,
  useVisualVariationWatcherQuery,
  type VisualVariationMedia,
  type VisualVariationRenderJob,
} from "../store/api";
import ToolsQueryError from "./tools-query-error";

/* The inputs use generated ids because CapCut media ids are dynamic. */
/* eslint-disable jsx-a11y/label-has-associated-control */

type Props = {
  embedded?: boolean;
  studioProjectId: string;
  studioProjectTitle: string;
  linkedDrafts?: CapCutDraftLink[];
  studioComparisonDraftId?: string;
  initialCapcutDraftId?: string;
  lockedDraftId?: string;
  /** Résumé calculé v4 depuis les médias du projet (plus de champ global manuel). */
  classification: MediaOriginSummary;
  /** Médias du projet classés réutilisés ou hybrides : cibles du miroir. */
  reusedMediaIds: string[];
  onReplaceCapcutDraft?: (previousDraftId: string, nextDraftId: string, label: string, projectPath?: string) => Promise<void>;
};

const RECIPE_OPTIONS = [
  { id: "reframe-soft", label: "Recadrage doux", detail: "Recadrage vertical discret" },
  { id: "warm", label: "Chaleur", detail: "Teinte chaude légère" },
  { id: "cool", label: "Froideur", detail: "Teinte froide légère" },
  { id: "soft-contrast", label: "Contraste doux", detail: "Contraste et saturation mesurés" },
] as const;
const EMPTY_MEDIA_IDS: string[] = [];

function displayDuration(value: number) {
  if (!Number.isFinite(value)) return "0 s";
  return value >= 60 ? `${Math.floor(value / 60)} min ${Math.round(value % 60)} s` : `${value.toFixed(value < 10 ? 1 : 0)} s`;
}

function mediaIsSelected(media: VisualVariationMedia, reusedIds: Set<string>) {
  // La classification v4 est par média : un média est ciblé s'il appartient
  // à la liste classée réutilisée/hybride du projet.
  return reusedIds.has(media.mediaId);
}

function runPatch(run: ReturnType<typeof createToolRun>, status: "running" | "completed" | "failed", proof: Record<string, string | number | boolean | null> = {}) {
  return { ...run, status, proof: { ...(run.proof || {}), ...proof }, updatedAt: new Date().toISOString() };
}

function renderStatusLabel(render: VisualVariationRenderJob | undefined) {
  if (!render) return "Aucun rendu";
  if (render.status === "completed") return "MP4 prêt";
  if (render.status === "failed") return "Échec";
  return `${render.phase} · ${Math.round(render.progress * 100)} %`;
}

export default function VisualVariationStudio({
  studioProjectId, studioProjectTitle, linkedDrafts = [], studioComparisonDraftId = "", initialCapcutDraftId = "", lockedDraftId = "", classification, reusedMediaIds = [], onReplaceCapcutDraft,
}: Props) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const linkedDraftId = linkedDrafts[0]?.draftId || studioComparisonDraftId;
  const activeDraftId = lockedDraftId || initialCapcutDraftId || linkedDraftId;
  // Classification v4 calculée par média : le miroir n'est possible que si
  // au moins un média est classé réutilisé ou hybride.
  const mirrorEligible = reusedMediaIds.length > 0 && classification !== "unclassified";
  const [selectedMediaIds, setSelectedMediaIds] = useState<string[]>([]);
  const [hasCustomMediaSelection, setHasCustomMediaSelection] = useState(false);
  const [autoOverride, setAutoOverride] = useState<boolean | null>(null);
  const [recipeId, setRecipeId] = useState<(typeof RECIPE_OPTIONS)[number]["id"]>("reframe-soft");
  const [renderId, setRenderId] = useState("");
  const [renderContextKey, setRenderContextKey] = useState("");
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const [watcherConfigurationError, setWatcherConfigurationError] = useState("");
  const configuredKey = useRef("");
  const failedConfigurationKey = useRef("");
  const configurationInFlightKey = useRef("");
  const handledWatcherOperation = useRef("");
  const artifactedRenderId = useRef("");
  const renderOperation = useRef<ReturnType<typeof createToolRun> | null>(null);
  const {
    currentData: report,
    error: reportQueryError,
    isError: reportQueryIsError,
    isFetching: reportLoading,
    refetch: refetchReport,
  } = useCapcutVisualVariationProjectQuery({ projectId: studioProjectId, draftId: activeDraftId }, { skip: !activeDraftId || !studioProjectId });
  const {
    currentData: watcher,
    error: watcherQueryError,
    isError: watcherQueryIsError,
    isFetching: watcherFetching,
    isLoading: watcherLoading,
    refetch: refetchWatcher,
  } = useVisualVariationWatcherQuery(studioProjectId, { skip: !studioProjectId || !mirrorEligible, pollingInterval: studioProjectId && mirrorEligible ? 3000 : 0 });
  const {
    currentData: render,
    error: renderQueryError,
    isError: renderQueryIsError,
    isFetching: renderLoading,
    refetch: refetchRender,
  } = useVisualVariationRenderQuery(renderId, { skip: !renderId, pollingInterval: renderId ? 1800 : 0 });
  const [configureWatcher, configureWatcherState] = useConfigureVisualVariationWatcherMutation();
  const [acknowledgeWatcher] = useAcknowledgeVisualVariationWatcherMutation();
  const [applyMirror, mirrorState] = useApplyVisualVariationMirrorMutation();
  const [createRender, renderState] = useCreateVisualVariationRenderMutation();
  const [createArtifact, createArtifactState] = useCreateToolsArtifactMutation();

  const autoEnabled = autoOverride ?? watcher?.enabled ?? mirrorEligible;
  const selectedMixedMediaIds = hasCustomMediaSelection ? selectedMediaIds : (reusedMediaIds.length ? reusedMediaIds : EMPTY_MEDIA_IDS);
  const selectedIds = useMemo(() => new Set(selectedMixedMediaIds), [selectedMixedMediaIds]);
  const selectedMedia = useMemo(() => report?.media.filter((media) => mediaIsSelected(media, selectedIds)) || [], [report?.media, selectedIds]);
  const effectiveMediaIds = useMemo(() => selectedMedia.map((media) => media.mediaId), [selectedMedia]);
  const effectiveMediaKey = effectiveMediaIds.join(",");
  const currentRenderContextKey = `${studioProjectId}:${activeDraftId}`;
  const renderMatchesCurrentContext = Boolean(renderId && renderContextKey === currentRenderContextKey);

  const configureWatcherNow = useCallback(async (forceRetry = false) => {
    if (!studioProjectId || !activeDraftId || !mirrorEligible || !report || reportLoading || reportQueryIsError
      || watcher === undefined || watcherLoading || watcherFetching || watcherQueryIsError || watcher?.pendingLink
      || configureWatcherState.isLoading || configurationInFlightKey.current) return;
    const key = `${studioProjectId}:${activeDraftId}:${classification}:${effectiveMediaKey}:${autoEnabled}`;
    if (!forceRetry && (configuredKey.current === key || failedConfigurationKey.current === key)) return;
    if (forceRetry) failedConfigurationKey.current = "";
    configurationInFlightKey.current = key;
    configuredKey.current = key;
    try {
      await configureWatcher({ projectId: studioProjectId, draftId: activeDraftId, title: studioProjectTitle, contentOrigin: classification, reusedMediaIds: effectiveMediaIds, enabled: autoEnabled }).unwrap();
      failedConfigurationKey.current = "";
      setWatcherConfigurationError("");
    } catch (cause) {
      configuredKey.current = "";
      failedConfigurationKey.current = key;
      setWatcherConfigurationError(failureMessage(cause, "La configuration de la surveillance automatique a échoué."));
    } finally {
      if (configurationInFlightKey.current === key) configurationInFlightKey.current = "";
    }
  }, [activeDraftId, autoEnabled, classification, configureWatcher, configureWatcherState.isLoading, effectiveMediaIds, effectiveMediaKey, mirrorEligible, report, reportLoading, reportQueryIsError, studioProjectId, studioProjectTitle, watcher, watcherFetching, watcherLoading, watcherQueryIsError]);

  useEffect(() => {
    let isCurrent = true;
    queueMicrotask(() => {
      if (isCurrent) void configureWatcherNow();
    });
    return () => { isCurrent = false; };
  }, [configureWatcherNow]);

  useEffect(() => {
    const pending = watcher?.pendingLink;
    if (!pending || handledWatcherOperation.current === pending.operationId || !activeDraftId || (pending.draftId !== activeDraftId && !onReplaceCapcutDraft)) return;
    handledWatcherOperation.current = pending.operationId;
    void (async () => {
      try {
        setError(""); setNotice("Copie miroir prête : mise à jour de la liaison Studio…");
        if (pending.draftId !== activeDraftId) await onReplaceCapcutDraft!(activeDraftId, pending.draftId, pending.name, pending.projectPath);
        await acknowledgeWatcher({ projectId: studioProjectId, draftId: pending.draftId }).unwrap();
        setNotice("Miroir horizontal appliqué sur la copie protégée et liaison Studio mise à jour.");
      } catch (cause) {
        setError(failureMessage(cause, "La liaison vers la copie miroir a échoué."));
        handledWatcherOperation.current = "";
      }
    })();
  }, [acknowledgeWatcher, activeDraftId, onReplaceCapcutDraft, studioProjectId, watcher?.pendingLink]);

  useEffect(() => {
    if (!render || (render.status !== "completed" && render.status !== "failed")) return;
    const operation = renderOperation.current;
    const operationMatchesContext = operation?.projectId === studioProjectId && operation?.draftId === activeDraftId;
    if (render.status === "failed") {
      const failureKey = `failed:${render.jobId}`;
      if (artifactedRenderId.current === failureKey) return;
      artifactedRenderId.current = failureKey;
      const message = render.error || "Le rendu de la variante a échoué.";
      if (operationMatchesContext) { setError(message); setNotice(""); }
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
      return;
    }
    if (artifactedRenderId.current === render.jobId) return;
    artifactedRenderId.current = render.jobId;
    void createArtifact({ projectId: operation?.projectId || studioProjectId, toolId: "visual-variation", name: `${render.name} · ${render.recipeId}`, kind: "video", mimeType: "video/mp4", data: { previewUrl: render.outputs[0]?.previewUrl || "", downloadUrl: render.outputs[0]?.downloadUrl || "", outputs: render.outputs, renderId: render.jobId }, metadata: { recipe: render.recipeId, outputCount: render.outputs.length } }).unwrap().then((artifact) => {
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true, renderId: render.jobId }, updatedAt: new Date().toISOString() }));
      if (operationMatchesContext) { setError(""); setNotice("Variante terminée et enregistrée dans les résultats."); }
    }).catch((cause) => {
      const message = `Rendu terminé, mais le résultat n’a pas été enregistré : ${failureMessage(cause, "échec de persistance")}`;
      if (operationMatchesContext) { setError(message); setNotice(""); }
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { persisted: false, renderId: render.jobId }, updatedAt: new Date().toISOString() }));
    });
  }, [activeDraftId, createArtifact, dispatch, render, studioProjectId]);

  function toggleMedia(media: VisualVariationMedia) {
    const current = hasCustomMediaSelection ? selectedMediaIds : selectedMixedMediaIds;
    setHasCustomMediaSelection(true);
    setSelectedMediaIds(current.includes(media.mediaId) ? current.filter((id) => id !== media.mediaId) : [...current, media.mediaId]);
  }

  async function mirror(desiredHorizontal: boolean) {
    if (!activeDraftId || !effectiveMediaIds.length) { setError("Aucun média vidéo sélectionné pour le miroir."); return; }
    setError(""); setNotice(desiredHorizontal ? "Préparation de la copie miroir…" : "Préparation de la copie sans miroir…");
    const operation = createScopedToolRun("visual-variation", { projectId: studioProjectId, draftId: activeDraftId }, effectiveMediaIds, { action: desiredHorizontal ? "mirror-horizontal" : "remove-horizontal-mirror", classification });
    dispatch(toolRunUpserted(runPatch(operation, "running", { phase: "preflight", mediaCount: effectiveMediaIds.length })));
    try {
      const result = await applyMirror({ projectId: studioProjectId, draftId: activeDraftId, title: studioProjectTitle, contentOrigin: classification, reusedMediaIds: effectiveMediaIds, desiredHorizontal }).unwrap();
      if (result.copy && onReplaceCapcutDraft) {
        await onReplaceCapcutDraft(activeDraftId, result.copy.draftId, result.copy.name, result.copy.projectPath);
        await refetchReport();
      }
      const completed = runPatch(operation, "completed", { phase: result.status, changedSegments: result.mirror.changedSegmentCount, targetedSegments: result.mirror.targetedSegmentCount, originalUnchanged: result.audit.originalUnchanged, safeCopy: result.safeCopy });
      if (result.copy) {
        const artifact = await createArtifact({ projectId: studioProjectId, toolId: "visual-variation", name: `Miroir · ${result.copy.name}`, kind: "json", mimeType: "application/json", data: result, metadata: { operationId: result.operationId, safeCopy: true, desiredHorizontal } }).unwrap();
        dispatch(toolRunUpserted({ ...completed, outputIds: [artifact.artifactId] }));
        setNotice(desiredHorizontal ? `Miroir appliqué sur ${result.mirror.changedSegmentCount} plan(s). Copie liée : ${result.copy.name}.` : `Miroir retiré sur ${result.mirror.changedSegmentCount} plan(s), dans une copie séparée.`);
      } else {
        dispatch(toolRunUpserted(completed));
        setNotice(result.alreadyApplied ? "Le miroir demandé était déjà appliqué : aucune nouvelle copie n’a été créée." : "Aucun plan éligible dans ce projet.");
      }
    } catch (cause) {
      const message = failureMessage(cause, "L’opération de miroir a échoué.");
      setError(message); setNotice(""); dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    }
  }

  async function startRender() {
    if (renderBusy) return;
    if (!activeDraftId || !effectiveMediaIds.length) { setError("Sélectionne au moins une vidéo avant de créer une variante."); return; }
    setError(""); setNotice("Rendu de la variante MP4 en cours…");
    setRenderId("");
    setRenderContextKey(currentRenderContextKey);
    const operation = createScopedToolRun("visual-variation", { projectId: studioProjectId, draftId: activeDraftId }, effectiveMediaIds, { action: "render-video-variation", recipeId, classification });
    renderOperation.current = operation;
    dispatch(toolRunUpserted(runPatch(operation, "running", { phase: "preflight", mediaCount: effectiveMediaIds.length })));
    try {
      const result = await createRender({ projectId: studioProjectId, draftId: activeDraftId, contentOrigin: classification, reusedMediaIds: effectiveMediaIds, mediaIds: effectiveMediaIds, recipeId }).unwrap();
      setRenderId(result.jobId);
      setNotice("Rendu lancé. Le fichier apparaîtra ici et dans le centre de résultats.");
    } catch (cause) {
      const message = failureMessage(cause, "La variante vidéo n’a pas pu être lancée.");
      setError(message); setNotice("");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    }
  }

  const renderStatusUnknown = renderMatchesCurrentContext && Boolean(renderId) && (renderQueryIsError || !render);
  const currentRender = renderMatchesCurrentContext ? render : undefined;
  const renderBusy = renderState.isLoading || createArtifactState.isLoading || renderStatusUnknown
    || currentRender?.status === "queued" || currentRender?.status === "running";

  const originLabel = classification === "reused" ? "Contenu réutilisé" : classification === "hybrid" ? "Projet hybride" : classification === "original" ? "Contenu original" : "Origine à classer";
  const originDetail = classification === "unclassified"
    ? "Classe au moins un média dans l'outil « Classification des médias » pour activer la surveillance."
    : "La cible du miroir est la liste des médias classés réutilisés ou hybrides dans le catalogue.";
  const watcherLabel = classification === "unclassified" ? "Indisponible · origine à classer" : !reusedMediaIds.length ? "Désactivée · aucun média réutilisé classé" : watcherQueryIsError && !watcher ? "État indisponible" : !watcher && (watcherLoading || watcherFetching) ? "Lecture de l’état…" : !autoEnabled ? "Désactivée manuellement" : watcher?.status === "awaiting-link" ? "Copie prête · liaison en attente" : watcher?.status === "waiting-capcut-close" ? "En attente de fermeture de CapCut" : watcher?.status === "waiting-stability" ? "Vérification de stabilité" : watcher?.status === "error" ? "Erreur" : watcher?.status === "up-to-date" ? "À jour" : "Active · vérification continue";

  return <section className="visual-variation-studio" aria-label="Variations visuelles CapCut">
    <header className="visual-variation-header"><div><span className="studio-eyebrow">CAPCUT · VARIATIONS VISUELLES · LOCAL · 0 €</span><h2>Différencier les contenus réutilisés</h2><p>Le miroir horizontal est appliqué de façon déterministe aux médias vidéo marqués. Les filtres produisent des MP4 séparés à contrôler puis importer manuellement dans CapCut.</p></div><button type="button" className="tools-dashboard-quiet-button" onClick={() => void refetchReport()} disabled={!activeDraftId || reportLoading}>Actualiser</button></header>
    <div className="visual-variation-origin-banner"><span>CLASSIFICATION CALCULÉE · V4</span><strong>{originLabel}</strong><small>{originDetail}</small></div>
    {error ? <p className="visual-variation-message is-error" role="alert">{error}</p> : null}{notice ? <p className="visual-variation-message" role="status">{notice}</p> : null}
    {reportQueryIsError ? <ToolsQueryError title="Lecture du projet CapCut impossible" message={readableErrorMessage(reportQueryError, "Le rapport du projet n’a pas pu être chargé.")} isRetrying={reportLoading} onRetry={() => void refetchReport()} /> : null}
    {watcherQueryIsError ? <ToolsQueryError title="Lecture de la surveillance impossible" message={readableErrorMessage(watcherQueryError, watcher ? "La dernière valeur connue reste affichée." : "L’état de la surveillance n’a pas pu être chargé.")} isRetrying={watcherFetching} onRetry={() => void refetchWatcher()} /> : null}
    {watcherConfigurationError ? <ToolsQueryError title="Configuration automatique échouée" message={watcherConfigurationError} isRetrying={configureWatcherState.isLoading} onRetry={() => { setWatcherConfigurationError(""); failedConfigurationKey.current = ""; if (reportQueryIsError) void refetchReport(); if (watcherQueryIsError) void refetchWatcher(); else void configureWatcherNow(true); }} /> : null}
    <div className="visual-variation-grid">
      <section className="visual-variation-panel"><div className="visual-variation-panel-title"><span>01 · MÉDIAS VISIBLES</span><strong>{report ? `${report.media.length} vidéo(s) détectée(s)` : "Lecture du projet CapCut"}</strong></div>
        {report ? report.media.length ? <div className="visual-variation-media-list">{report.media.map((media) => <article className={`visual-variation-media-card ${mediaIsSelected(media, selectedIds) ? "is-selected" : ""}`} key={media.mediaId}><label htmlFor={`visual-media-${media.mediaId}`}><input id={`visual-media-${media.mediaId}`} type="checkbox" checked={mediaIsSelected(media, selectedIds)} onChange={() => toggleMedia(media)} disabled={!mirrorEligible} /><span><strong>{media.name}</strong><small>{media.occurrenceCount} occurrence(s) · {displayDuration(media.duration)}</small></span></label><div><span>{media.width || "?"}×{media.height || "?"}</span><span className={media.mirrored ? "is-mirrored" : ""}>{media.mirrored ? "Miroir déjà appliqué" : "Miroir absent ou partiel"}</span></div></article>)}</div> : <div className="visual-variation-empty">Aucune vidéo détectée dans le projet CapCut sélectionné.</div> : <div className="visual-variation-empty">{!activeDraftId ? "Aucun projet CapCut lié au projet Studio actif." : reportQueryIsError ? "La lecture a échoué; consulte le message de reprise ci-dessus." : reportLoading ? "Lecture du projet CapCut…" : "Aucun rapport disponible pour ce projet."}</div>}
      </section>
      <section className="visual-variation-panel"><div className="visual-variation-panel-title"><span>02 · SURVEILLANCE CONTINUE</span><strong>État du miroir horizontal</strong></div><div className={`visual-variation-watcher-status ${autoEnabled && mirrorEligible ? "is-on" : "is-off"}`}><i aria-hidden="true" /><strong>{watcherLabel}</strong><small>{watcher?.error || (watcherQueryIsError ? "La valeur affichée peut être périmée. Réessaie la lecture avant de te fier à cet état." : "Deux lectures identiques sont exigées avant toute copie. CapCut doit être fermé pour écrire.")}</small></div><label className="visual-variation-toggle"><input type="checkbox" checked={autoEnabled && mirrorEligible} disabled={!mirrorEligible} onChange={(event) => setAutoOverride(event.target.checked)} /><span>Surveiller et appliquer automatiquement</span></label><div className="visual-variation-actions"><button type="button" className="studio-project-primary-button" onClick={() => void mirror(true)} disabled={!mirrorEligible || mirrorState.isLoading || !effectiveMediaIds.length}>Appliquer le miroir maintenant</button><button type="button" className="studio-project-secondary-button" onClick={() => void mirror(false)} disabled={!mirrorEligible || mirrorState.isLoading || !effectiveMediaIds.length}>Retirer sur une copie</button></div>{watcher?.lastResult?.copy ? <div className="visual-variation-proof"><strong>Dernière copie vérifiée</strong><span>{watcher.lastResult.copy.name} · {watcher.lastResult.mirror.changedSegmentCount} plan(s) modifié(s)</span><small>Original inchangé : {watcher.lastResult.audit.originalUnchanged ? "oui" : "non"} · Timelines synchronisées : {watcher.lastResult.audit.timelinesInSync ? "oui" : "non"}</small></div> : null}</section>
      <section className="visual-variation-panel"><div className="visual-variation-panel-title"><span>03 · VARIANTES MP4</span><strong>Filtres image-only</strong></div><div className="visual-variation-recipe-list">{RECIPE_OPTIONS.map((recipe) => <label key={recipe.id} htmlFor={`visual-recipe-${recipe.id}`} className={recipeId === recipe.id ? "is-selected" : ""}><input id={`visual-recipe-${recipe.id}`} type="radio" name="visual-variation-recipe" checked={recipeId === recipe.id} onChange={() => setRecipeId(recipe.id)} disabled={!mirrorEligible || renderBusy} /><span><strong>{recipe.label}</strong><small>{recipe.detail}</small></span></label>)}</div><button type="button" className="studio-project-primary-button" onClick={() => void startRender()} disabled={!mirrorEligible || renderBusy || !effectiveMediaIds.length}>Créer la variante MP4</button>{renderMatchesCurrentContext && renderQueryIsError ? <ToolsQueryError title="Lecture du rendu impossible" message={readableErrorMessage(renderQueryError, "Le statut du rendu n’a pas pu être chargé. Réessaie avant de lancer une autre variante.")} isRetrying={renderLoading} onRetry={() => void refetchRender()} /> : null}{renderMatchesCurrentContext && renderLoading && !render ? <p className="visual-variation-message" role="status">Lecture du statut du rendu…</p> : null}{renderMatchesCurrentContext && !render && !renderLoading && !renderQueryIsError && renderId ? <p className="visual-variation-message" role="status">Le statut du rendu n’est pas encore disponible.</p> : null}{currentRender ? <div className="visual-variation-render-status"><strong>{renderStatusLabel(currentRender)}</strong><small>{currentRender.outputs.length} fichier(s) · {currentRender.recipeId}</small>{currentRender.error ? <span className="is-error">{currentRender.error}</span> : null}{currentRender.outputs.map((output) => <div className="visual-variation-output" key={output.fileName}><video controls preload="metadata" src={output.previewUrl}><track kind="captions" label="Pas de transcription" srcLang="fr" src="data:text/vtt,WEBVTT" /></video><a href={output.downloadUrl} download>Télécharger {output.fileName}</a></div>)}</div> : null}</section>
    </div>
  </section>;
}
