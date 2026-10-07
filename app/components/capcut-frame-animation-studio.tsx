"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useEffect, useMemo, useRef, useState } from "react";
import Image from "next/image";
import { FRAME_ANIMATION_TEMPLATES, clampFrameAnimationTemplate, type FrameAnimationTemplate } from "../domain/frame-animation";
import type { CapCutDraftLink } from "../domain/content-production";
import type { StudioRoute } from "../features/studio/studio-session";
import { failureMessage } from "../features/production/failure-message";
import { readableErrorMessage } from "../domain/errors";
import type { createToolRun } from "../domain/tools-workspace";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { frameAnimationTemplatesChanged } from "../store/preferences-slice";
import { toolRunUpserted } from "../store/tools-slice";
import {
  useCapcutFrameAnimationProjectQuery,
  useCapcutProjectsQuery,
  useCreateFrameAnimationSessionMutation,
  useCreateToolsArtifactMutation,
  useFrameAnimationRenderQuery,
  useFrameAnimationSessionQuery,
  useInsertFrameAnimationMutation,
  useRenderFrameAnimationMutation,
  type FrameAnimationMedia,
} from "../store/api";
import ToolsQueryError from "./tools-query-error";

type Mode = "single" | "multi" | "batch";

type Props = {
  embedded?: boolean;
  studioProjectId?: string;
  studioProjectTitle?: string;
  linkedDrafts?: CapCutDraftLink[];
  studioComparisonDraftId?: string;
  initialCapcutDraftId?: string;
  initialCapcutMediaId?: string;
  /** Locks the tool to the active Studio ↔ CapCut link in `/tools`. */
  lockedDraftId?: string;
  onNavigate?: (route: Partial<StudioRoute>, replace?: boolean) => void;
  onLinkDraft?: (draftId: string, label: string, relation: CapCutDraftLink["relation"], explicitProjectId?: string, explicitStudioTitle?: string) => Promise<void>;
  onReplaceCapcutDraft?: (previousDraftId: string, nextDraftId: string, label: string, projectPath?: string) => Promise<void>;
};

function displayDuration(value: number) {
  if (!Number.isFinite(value)) return "0 s";
  return value >= 60 ? `${Math.floor(value / 60)} min ${Math.round(value % 60)} s` : `${value.toFixed(value < 10 ? 1 : 0)} s`;
}

function updateRun(run: ReturnType<typeof createToolRun>, status: "running" | "completed" | "failed", patch: Record<string, string | number | boolean | null> = {}) {
  return { ...run, status, proof: { ...(run.proof || {}), ...patch }, updatedAt: new Date().toISOString() };
}

export default function CapCutFrameAnimationStudio({
  studioProjectId = "", studioProjectTitle = "", linkedDrafts = [], studioComparisonDraftId = "", initialCapcutDraftId = "", initialCapcutMediaId = "", lockedDraftId = "", onNavigate, onLinkDraft, onReplaceCapcutDraft,
}: Props) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const storedTemplates = useAppSelector((state) => state.preferences.frameAnimationTemplates);
  const {
    currentData: inventory,
    error: inventoryError,
    isError: inventoryIsError,
    isFetching: inventoryLoading,
    refetch: refetchInventory,
  } = useCapcutProjectsQuery();
  const linkedDraftId = linkedDrafts[0]?.draftId || studioComparisonDraftId;
  const isDraftLocked = Boolean(lockedDraftId);
  const [draftId, setDraftId] = useState(lockedDraftId || initialCapcutDraftId || linkedDraftId || "");
  const [mediaIds, setMediaIds] = useState<string[]>(initialCapcutMediaId ? [initialCapcutMediaId] : []);
  const [mode, setMode] = useState<Mode>("single");
  const [captureDensity, setCaptureDensity] = useState<"auto" | "manual">("auto");
  const [captureCount, setCaptureCount] = useState(30);
  const [duration, setDuration] = useState(5);
  const [audio, setAudio] = useState(false);
  const [insertAt, setInsertAt] = useState<"end" | "manual">("end");
  const [insertTime, setInsertTime] = useState(0);
  const [outputTitle, setOutputTitle] = useState(studioProjectTitle || "");
  const [templateId, setTemplateId] = useState(FRAME_ANIMATION_TEMPLATES[0].id);
  const [customTemplate, setCustomTemplate] = useState<FrameAnimationTemplate | null>(null);
  const [sessionId, setSessionId] = useState("");
  const [renderId, setRenderId] = useState("");
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const importRef = useRef<HTMLInputElement>(null);
  const captureRunRef = useRef<ReturnType<typeof createToolRun> | null>(null);
  const renderRunRef = useRef<ReturnType<typeof createToolRun> | null>(null);
  const artifactedRenderId = useRef("");

  useEffect(() => {
    if (!customTemplate) return;
    const existing = storedTemplates.find((item) => item.id === customTemplate.id);
    if (existing && JSON.stringify(existing) === JSON.stringify(customTemplate)) return;
    dispatch(frameAnimationTemplatesChanged([...storedTemplates.filter((item) => item.id !== customTemplate.id), customTemplate]));
  }, [customTemplate, dispatch, storedTemplates]);

  useEffect(() => {
    if (isDraftLocked) {
      if (!lockedDraftId) return;
      if (initialCapcutDraftId !== lockedDraftId) onNavigate?.({ capcutDraftId: lockedDraftId, capcutMediaId: "" }, true);
      return;
    }
    if (initialCapcutDraftId || draftId || !linkedDraftId) return;
    onNavigate?.({ capcutDraftId: linkedDraftId, capcutMediaId: "" }, true);
  }, [draftId, initialCapcutDraftId, isDraftLocked, linkedDraftId, lockedDraftId, onNavigate]);

  // Never infer a CapCut project from inventory order. In `/tools`, the locked
  // prop is the persisted Studio link; standalone usage still requires an
  // explicit route selection or user choice.
  const activeDraftId = lockedDraftId || draftId || linkedDraftId;
  const {
    currentData: report,
    error: reportError,
    isError: reportIsError,
    isFetching: reportLoading,
    refetch: refetchReport,
  } = useCapcutFrameAnimationProjectQuery(activeDraftId, { skip: !activeDraftId });
  const {
    currentData: session,
    error: sessionQueryError,
    isError: sessionQueryIsError,
    isFetching: sessionQueryLoading,
    refetch: refetchSession,
  } = useFrameAnimationSessionQuery(sessionId, { skip: !sessionId, pollingInterval: sessionId ? 1500 : 0 });
  const {
    currentData: render,
    error: renderQueryError,
    isError: renderQueryIsError,
    isFetching: renderQueryLoading,
    refetch: refetchRender,
  } = useFrameAnimationRenderQuery(renderId, { skip: !renderId, pollingInterval: renderId ? 1800 : 0 });
  const [createSession, createSessionState] = useCreateFrameAnimationSessionMutation();
  const [renderAnimation, renderState] = useRenderFrameAnimationMutation();
  const [insertAnimation, insertState] = useInsertFrameAnimationMutation();
  const [createArtifact] = useCreateToolsArtifactMutation();

  useEffect(() => {
    const run = captureRunRef.current;
    if (!run || !session) return;
    if (session.status === "capturing") {
      dispatch(toolRunUpserted(updateRun(run, "running", { phase: "capture", sessionId: session.sessionId, progress: session.progress })));
      return;
    }
    const nextStatus = session.status === "ready" ? "completed" : session.status === "failed" ? "failed" : "running";
    const nextRun = nextStatus === "failed"
      ? { ...run, status: "failed" as const, error: session.error || "La capture automatique a échoué.", updatedAt: new Date().toISOString() }
      : updateRun(run, nextStatus, { phase: "capture", sessionId: session.sessionId, captureCount: session.captures.length, progress: session.progress });
    dispatch(toolRunUpserted(nextRun));
    if (nextStatus !== "running") captureRunRef.current = null;
  }, [dispatch, session]);

  const templates = useMemo(() => [...FRAME_ANIMATION_TEMPLATES, ...storedTemplates], [storedTemplates]);
  const template = customTemplate || templates.find((item) => item.id === templateId) || FRAME_ANIMATION_TEMPLATES[0];
  const selectedMedia = useMemo(() => report?.media.filter((item) => mediaIds.includes(item.mediaId)) || [], [mediaIds, report?.media]);
  const estimatedDuration = selectedMedia.reduce((sum, item) => sum + item.occurrences.filter((occurrence) => occurrence.visible && occurrence.targetDuration > 0).reduce((total, occurrence) => total + occurrence.targetDuration, 0), 0);
  const estimatedCaptures = captureDensity === "manual" ? Math.min(150, Math.max(30, captureCount)) : Math.min(150, Math.max(30, Math.ceil(estimatedDuration * 2)));
  useEffect(() => {
    if (!render || (render.status !== "completed" && render.status !== "failed")) return;
    const operation = renderRunRef.current;
    if (render.status === "failed") {
      const failureKey = `failed:${render.renderId}`;
      if (artifactedRenderId.current === failureKey) return;
      artifactedRenderId.current = failureKey;
      const message = render.error || "Le rendu MP4 a échoué.";
      setError(message);
      setNotice("");
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
      if (renderRunRef.current?.operationId === operation?.operationId) renderRunRef.current = null;
      return;
    }
    if (artifactedRenderId.current === render.renderId) return;
    artifactedRenderId.current = render.renderId;
    void createArtifact({
      projectId: studioProjectId,
      toolId: "frame-animation",
      name: render.fileName,
      kind: "video",
      mimeType: "video/mp4",
      data: { previewUrl: render.previewUrl, downloadUrl: render.downloadUrl, renderId: render.renderId, outputs: render.outputs },
      metadata: { sourceName: report?.name || "Projet CapCut", captureCount: session?.captures.length || estimatedCaptures, template: template.name },
    }).unwrap().then((artifact) => {
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true, renderId: render.renderId }, updatedAt: new Date().toISOString() }));
      if (renderRunRef.current?.operationId === operation?.operationId) renderRunRef.current = null;
      setError("");
      setNotice("MP4 prêt et enregistré dans les résultats · vérifiez l’aperçu avant insertion.");
    }).catch((cause) => {
      const message = `MP4 prêt, mais résultat non enregistré : ${failureMessage(cause, "échec de persistance")}`;
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { persisted: false, renderId: render.renderId }, updatedAt: new Date().toISOString() }));
      if (renderRunRef.current?.operationId === operation?.operationId) renderRunRef.current = null;
      setError(message);
      setNotice("");
    });
  }, [createArtifact, dispatch, estimatedCaptures, render, report?.name, session?.captures.length, studioProjectId, template.name]);

  function selectDraft(nextDraftId: string) {
    if (isDraftLocked && nextDraftId !== lockedDraftId) {
      setError("Cet outil est verrouillé sur le projet CapCut lié au Studio actif.");
      return;
    }
    setDraftId(nextDraftId); setMediaIds([]); setSessionId(""); setRenderId(""); captureRunRef.current = null; renderRunRef.current = null; artifactedRenderId.current = ""; setError(""); setNotice("");
    onNavigate?.({ capcutDraftId: nextDraftId, capcutMediaId: "" }, true);
  }

  function invalidateSession() {
    setSessionId(""); setRenderId(""); captureRunRef.current = null; renderRunRef.current = null; artifactedRenderId.current = "";
  }

  function changeMode(nextMode: Mode) {
    if (nextMode !== mode && sessionId) invalidateSession();
    setMode(nextMode);
    // The single mode is deliberately strict: one selected source produces one
    // combined sequence. Never leave a hidden multi-selection behind when the
    // user switches back to that mode.
    if (nextMode === "single") setMediaIds((current) => current.slice(0, 1));
  }

  function toggleMedia(media: FrameAnimationMedia) {
    if (media.blockers.length) return;
    if (sessionId) invalidateSession();
    setMediaIds((current) => {
      if (current.includes(media.mediaId)) return current.filter((id) => id !== media.mediaId);
      return mode === "single" ? [media.mediaId] : [...current, media.mediaId];
    });
  }

  function chooseTemplate(next: FrameAnimationTemplate) { setTemplateId(next.id); setCustomTemplate(null); }

  function exportTemplate() {
    const body = JSON.stringify(clampFrameAnimationTemplate(template), null, 2);
    const url = `data:application/json;charset=utf-8,${encodeURIComponent(body)}`;
    const anchor = document.createElement("a"); anchor.href = url; anchor.download = `${template.id || "template"}.json`; anchor.click();
  }

  async function importTemplate(file: File | undefined) {
    if (!file) return;
    try {
      const parsed = JSON.parse(await file.text()) as FrameAnimationTemplate;
      const next = clampFrameAnimationTemplate({ ...parsed, id: `custom-${crypto.randomUUID()}`, version: 1 });
      setCustomTemplate(next); dispatch(frameAnimationTemplatesChanged([...storedTemplates.filter((item) => item.id !== next.id), next])); setNotice("Template personnalisé importé et sauvegardé localement."); setError("");
    } catch { setError("Le JSON du template est invalide."); }
  }

  async function capture() {
    if (!activeDraftId || !mediaIds.length) { setError("Sélectionnez un projet CapCut et au moins une vidéo."); return; }
    if (!report) { setError("Le rapport du projet CapCut n’est pas encore disponible. Réessayez sa lecture avant de lancer la capture."); return; }
    if (session?.status === "capturing") { setError("Une capture est déjà en cours. Attendez sa fin avant de relancer."); return; }
    setError(""); setNotice("Capture automatique en cours…");
    if (customTemplate) dispatch(frameAnimationTemplatesChanged([...storedTemplates.filter((item) => item.id !== customTemplate.id), customTemplate]));
    const run = createScopedToolRun("frame-animation", { projectId: studioProjectId, draftId: activeDraftId }, mediaIds, { mode, duration, captureCount: estimatedCaptures, audio, template: template.id });
    dispatch(toolRunUpserted(updateRun(run, "running", { phase: "capture", captureCount: estimatedCaptures })));
    try {
      const result = await createSession({ draftId: activeDraftId, mediaIds, mode, captureDensity, captureCount, duration, audio, template }).unwrap();
      setSessionId(result.sessionId); setRenderId(""); captureRunRef.current = run;
      dispatch(toolRunUpserted(updateRun(run, "running", { phase: "capture", captureCount: result.captureCount, sessionId: result.sessionId, progress: result.progress })));
      setNotice("Capture automatique lancée. Vous pourrez générer le MP4 quand les images seront prêtes.");
    } catch (cause) {
      const message = failureMessage(cause, "La capture automatique a échoué."); setError(message); setNotice(""); dispatch(toolRunUpserted({ ...run, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    }
  }

  async function generate() {
    if (!sessionId) { setError("Lancez d'abord la capture automatique."); return; }
    if (session?.status !== "ready") { setError("Attendez que toutes les captures soient prêtes avant de générer le MP4."); return; }
    setError(""); setNotice("Génération du MP4 en cours…");
    try {
      const requestedTitle = outputTitle || studioProjectTitle || report?.name || "animation-captures";
      artifactedRenderId.current = "";
      setRenderId("");
      const run = createScopedToolRun("frame-animation", { projectId: studioProjectId, draftId: activeDraftId }, mediaIds, { action: "render-animation", mode, duration, captureCount: estimatedCaptures, audio, template: template.id, insertAt, insertTime });
      renderRunRef.current = run;
      dispatch(toolRunUpserted(updateRun(run, "running", { phase: "render", captureCount: estimatedCaptures })));
      const result = await renderAnimation({ sessionId, outputTitle: requestedTitle, insertAt: insertAt === "manual" ? insertTime : undefined, template }).unwrap();
      setRenderId(result.renderId); setNotice(result.status === "completed" ? "MP4 prêt : vérifiez l’aperçu avant insertion." : "Le rendu est en cours…");
    } catch (cause) {
      const message = failureMessage(cause, "Le rendu MP4 a échoué.");
      setError(message); setNotice("");
      if (renderRunRef.current) dispatch(toolRunUpserted({ ...renderRunRef.current, status: "failed", error: message, updatedAt: new Date().toISOString() }));
      renderRunRef.current = null;
    }
  }

  async function insert() {
    if (!renderId || render?.status !== "completed") { setError("Prévisualisez un MP4 terminé avant l’insertion."); return; }
    setError(""); setNotice("Création d’une copie CapCut et insertion…");
    try {
      const requestedTitle = outputTitle || studioProjectTitle || report?.name || "animation-captures";
      const result = await insertAnimation({ renderId, outputTitle: requestedTitle, insertAt: insertAt === "manual" ? insertTime : undefined }).unwrap();
      setNotice(`Copie créée : ${result.copy.name}. Le projet original reste intact.`);
      let routeDraftId = activeDraftId;
      if (studioProjectId && onReplaceCapcutDraft && linkedDraftId) {
        const confirmed = window.confirm("Une liaison CapCut existe déjà. Remplacer cette liaison par la copie qui vient d’être créée ?");
        if (confirmed) {
          await onReplaceCapcutDraft(linkedDraftId, result.copy.draftId, result.copy.name, result.copy.projectPath);
          routeDraftId = result.copy.draftId;
        }
      } else if (studioProjectId && onLinkDraft) {
        await onLinkDraft(result.copy.draftId, result.copy.name, "created", studioProjectId, studioProjectTitle || result.copy.name);
        routeDraftId = result.copy.draftId;
      }
      onNavigate?.({ capcutDraftId: routeDraftId, capcutMediaId: "" }, true);
    } catch (cause) { setError(failureMessage(cause, "L’insertion dans la copie CapCut a échoué.")); setNotice(""); }
  }

  return <section className="frame-animation-studio" aria-label="Animation des captures CapCut">
    <header className="frame-animation-header"><div><span className="studio-eyebrow">CAPCUT · FRAME ANIMATION · LOCAL · 0 €</span><h2>Transformer les plans de la timeline en animation</h2><p>Les portions visibles, la vitesse, le cadrage et les positions sont lus depuis le projet CapCut lié au Studio actif. Le MP4 est relu avant toute copie.</p></div><button type="button" className="tools-dashboard-quiet-button" onClick={() => void refetchReport()} disabled={!activeDraftId || reportLoading}>Actualiser</button></header>
    {inventoryLoading && !inventory ? <p className="workspace-hint" role="status">Lecture de la bibliothèque CapCut…</p> : null}
    {inventoryIsError ? <ToolsQueryError
      title={inventory ? "Actualisation de la bibliothèque CapCut impossible" : "Bibliothèque CapCut indisponible"}
      message={inventory
        ? `La dernière bibliothèque chargée reste affichée. ${readableErrorMessage(inventoryError, "Le service CapCut local n’a pas répondu.")}`
        : readableErrorMessage(inventoryError, "Le service CapCut local n’a pas répondu.")}
      isRetrying={inventoryLoading}
      onRetry={() => void refetchInventory()}
    /> : null}
    {reportLoading && !report ? <p className="workspace-hint" role="status">Lecture du projet CapCut lié…</p> : null}
    {reportIsError ? <ToolsQueryError
      title={report ? "Actualisation du rapport CapCut impossible" : "Rapport du projet CapCut indisponible"}
      message={report
        ? `Le dernier rapport de ce même projet reste affiché. ${readableErrorMessage(reportError, "Le service CapCut local n’a pas répondu.")}`
        : readableErrorMessage(reportError, "Le service CapCut local n’a pas répondu.")}
      isRetrying={reportLoading}
      onRetry={() => void refetchReport()}
    /> : null}
    <div className="frame-animation-grid">
      <section className="frame-animation-panel"><div className="frame-animation-panel-title"><span>01 · PROJET ET PLANS</span><strong>{isDraftLocked ? "Projet CapCut lié au Studio actif" : "Choisir le projet CapCut réel"}</strong></div>
        {isDraftLocked ? <div className="frame-animation-field" aria-label="Projet CapCut lié au Studio actif"><span>Projet CapCut lié au Studio actif</span><output>{inventory?.projects.find((project) => project.draftId === activeDraftId)?.name || studioProjectTitle || activeDraftId || "Liaison CapCut indisponible"}</output><small>{activeDraftId}</small></div> : <label className="frame-animation-field"><span>Projet CapCut</span><select value={activeDraftId} onChange={(event) => selectDraft(event.target.value)} disabled={inventoryLoading}><option value="">Sélectionner…</option>{inventory?.projects.map((project) => <option key={project.draftId} value={project.draftId}>{project.name} · {project.draftId.slice(0, 8)}</option>)}</select></label>}
        {report ? <div className="frame-animation-project-meta"><strong>{report.name}</strong><span>{displayDuration(report.duration)} · {report.width}×{report.height} · {report.fps} fps</span><small>{report.media.length} vidéo(s) avec portions visibles</small></div> : null}
        {report?.blockers.length ? <div className="frame-animation-warning is-error">{report.blockers.join(" ")}</div> : null}
        <div className="frame-animation-media-list">{report?.media.map((media) => <article key={media.mediaId} className={`frame-animation-media-card ${mediaIds.includes(media.mediaId) ? "is-selected" : ""}`}><label htmlFor={`frame-animation-media-${media.mediaId}`}><input id={`frame-animation-media-${media.mediaId}`} aria-label={media.name} type="checkbox" checked={mediaIds.includes(media.mediaId)} onChange={() => toggleMedia(media)} disabled={Boolean(media.blockers.length)} /><span><strong>{media.name}</strong><small>{media.occurrenceCount} occurrence(s) · {displayDuration(media.duration)}</small></span></label><div className="frame-animation-media-details"><span>{media.width}×{media.height}</span><span>{media.occurrences.map((item) => `${item.targetStart.toFixed(1)}–${(item.targetStart + item.targetDuration).toFixed(1)} s`).join(" · ") || "aucune portion"}</span></div>{media.blockers.length ? <small className="frame-animation-warning is-error">{media.blockers.join(" · ")}</small> : null}{media.warnings.length ? <small className="frame-animation-warning">{media.warnings.join(" · ")}</small> : null}</article>)}</div>
      </section>
      <section className="frame-animation-panel"><div className="frame-animation-panel-title"><span>02 · CAPTURES AUTOMATIQUES</span><strong>Cadence et montage</strong></div>
        <div className="frame-animation-choice-row"><label><span>Mode</span><select value={mode} onChange={(event) => changeMode(event.target.value as Mode)}><option value="single">Une vidéo</option><option value="multi">Multi-sélection · sortie combinée</option><option value="batch">Batch · une sortie par vidéo</option></select></label><label><span>Durée de sortie</span><input type="number" min={1} max={5} step={1} value={duration} onChange={(event) => { if (sessionId) invalidateSession(); setDuration(Math.min(5, Math.max(1, Number(event.target.value) || 5))); }} /><small>1 à 5 secondes</small></label></div>
        <div className="frame-animation-choice-row"><label><span>Densité</span><select value={captureDensity} onChange={(event) => { if (sessionId) invalidateSession(); setCaptureDensity(event.target.value as "auto" | "manual"); }}><option value="auto">Automatique · 2 images/s</option><option value="manual">Manuelle · 30 à 150</option></select></label>{captureDensity === "manual" ? <label><span>Nombre d’images</span><input type="number" min={30} max={150} step={1} value={captureCount} onChange={(event) => { if (sessionId) invalidateSession(); setCaptureCount(Math.min(150, Math.max(30, Number(event.target.value) || 30))); }} /></label> : null}</div>
        <div className="frame-animation-summary"><strong>{estimatedCaptures} captures prévues</strong><span>{displayDuration(estimatedDuration)} de portions timeline · {selectedMedia.length} source(s)</span></div>
        <label className="frame-animation-check"><input type="checkbox" checked={audio} onChange={(event) => { if (sessionId) invalidateSession(); setAudio(event.target.checked); }} /><span>Ajouter des extraits audio centrés sur les temps capturés</span></label>
        <div className="frame-animation-actions"><button type="button" className="studio-primary-button" onClick={() => void capture()} disabled={createSessionState.isLoading || session?.status === "capturing" || !mediaIds.length || !report}>{createSessionState.isLoading || session?.status === "capturing" ? "Capture…" : "Capturer automatiquement"}</button>{session ? <span className="frame-animation-status">{session.status === "capturing" ? `Capture… ${Math.round(session.progress * 100)}% (${session.captures.length}/${session.captureCount})` : session.status === "ready" ? `${session.captures.length} images prêtes` : session.status === "failed" ? "Capture échouée" : "Préparation…"}</span> : null}</div>
        {sessionQueryLoading && !session ? <p className="workspace-hint" role="status">Lecture de l’état de la capture…</p> : null}
        {sessionQueryIsError ? <ToolsQueryError
          title={session ? "Actualisation de l’état de capture impossible" : "État de capture indisponible"}
          message={session
            ? `Le dernier état connu de cette capture reste affiché. ${readableErrorMessage(sessionQueryError, "Le service CapCut local n’a pas répondu.")}`
            : readableErrorMessage(sessionQueryError, "Le service CapCut local n’a pas répondu.")}
          isRetrying={sessionQueryLoading}
          onRetry={() => void refetchSession()}
        /> : null}
        {session?.status === "failed" && session.error ? <p className="frame-animation-error" role="alert">{session.error}</p> : null}
        {session?.captures.length ? <div className="frame-animation-gallery" aria-label="Aperçu des captures">{session.captures.slice(0, 24).map((capture) => <figure key={capture.frameId}><a href={capture.url} download={capture.fileName}><Image src={capture.url} alt={`Capture ${capture.index + 1} · ${capture.sourceTimestamp.toFixed(2)} s`} width={160} height={284} loading="lazy" unoptimized /></a><figcaption>{capture.index + 1} · {capture.sourceTimestamp.toFixed(1)} s</figcaption></figure>)}{session.captures.length > 24 ? <small>+ {session.captures.length - 24} captures dans la séquence.</small> : null}</div> : null}
      </section>
    </div>
        <section className="frame-animation-panel frame-animation-template-panel"><div className="frame-animation-panel-title"><span>03 · TEMPLATE D’ANIMATION</span><strong>Choisir, personnaliser ou importer</strong></div><div className="frame-animation-template-list">{templates.map((item) => <button type="button" key={item.id} className={`frame-animation-template-card ${template.id === item.id ? "is-selected" : ""}`} onClick={() => chooseTemplate(item)}><span className={`frame-animation-template-thumb layout-${item.layout}`} aria-hidden="true"><i /><i /><i /></span><strong>{item.name}</strong><small>{item.layout} · {item.transition}</small></button>)}</div><div className="frame-animation-custom-editor"><label><span>Nom</span><input value={template.name} onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : `custom-${crypto.randomUUID()}`, name: event.target.value }))} /></label><label><span>Mise en page</span><select value={template.layout} onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : `custom-${crypto.randomUUID()}`, layout: event.target.value as FrameAnimationTemplate["layout"] }))}><option value="flipbook">Plein écran</option><option value="grid">Grille</option><option value="filmstrip">Pellicule</option><option value="collage">Collage</option><option value="photo-montage">Montage photo</option><option value="cards">Cartes</option></select></label><label><span>Intensité</span><input type="range" min={0} max={1} step={0.05} value={template.intensity} onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : `custom-${crypto.randomUUID()}`, intensity: Number(event.target.value) }))} /></label><label><span>Mouvement</span><select value={template.motion} onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : `custom-${crypto.randomUUID()}`, motion: event.target.value as FrameAnimationTemplate["motion"] }))}><option value="none">Aucun</option><option value="zoom-in">Zoom avant</option><option value="zoom-out">Zoom arrière</option><option value="pan">Panoramique</option></select></label><label><span>Transition</span><select value={template.transition} onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : `custom-${crypto.randomUUID()}`, transition: event.target.value as FrameAnimationTemplate["transition"] }))}><option value="cut">Cut</option><option value="crossfade">Fondu</option><option value="flash">Flash</option><option value="slide">Glissement</option></select></label><label><span>Fond</span><input type="color" value={template.background} aria-label="Couleur de fond" onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : `custom-${crypto.randomUUID()}`, background: event.target.value }))} /></label><label><span>Accent</span><input type="color" value={template.accent} aria-label="Couleur d’accent" onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : `custom-${crypto.randomUUID()}`, accent: event.target.value }))} /></label><label><span>Espacement</span><input type="range" min={0} max={80} step={1} value={template.gap} aria-label="Espacement du template" onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : "custom-" + crypto.randomUUID(), gap: Number(event.target.value) }))} /></label><label><span>Images fortes</span><input type="number" min={4} max={30} step={1} value={template.heroCount} aria-label="Nombre d’images fortes" onChange={(event) => setCustomTemplate(clampFrameAnimationTemplate({ ...template, id: template.id.startsWith("custom-") ? template.id : "custom-" + crypto.randomUUID(), heroCount: Number(event.target.value) }))} /></label><button type="button" className="tools-dashboard-quiet-button" onClick={exportTemplate}>Exporter JSON</button><button type="button" className="tools-dashboard-quiet-button" onClick={() => importRef.current?.click()}>Importer JSON</button><input ref={importRef} type="file" accept="application/json" hidden onChange={(event) => void importTemplate(event.target.files?.[0])} /></div></section>
    <section className="frame-animation-panel"><div className="frame-animation-panel-title"><span>04 · MP4 ET INSERTION</span><strong>Relire puis insérer dans une copie CapCut</strong></div><div className="frame-animation-choice-row"><label><span>Nom de la copie</span><input value={outputTitle} placeholder={studioProjectTitle || report?.name || "Animation captures"} onChange={(event) => setOutputTitle(event.target.value)} /></label><label><span>Position</span><select value={insertAt} onChange={(event) => setInsertAt(event.target.value as "end" | "manual")}><option value="end">Fin du montage</option><option value="manual">Timecode manuel</option></select></label>{insertAt === "manual" ? <label><span>Début (s)</span><input type="number" min={0} step={0.1} value={insertTime} onChange={(event) => setInsertTime(Math.max(0, Number(event.target.value) || 0))} /></label> : null}</div><div className="frame-animation-actions"><button type="button" className="studio-primary-button" onClick={() => void generate()} disabled={renderState.isLoading || session?.status !== "ready"}>{renderState.isLoading ? "Rendu…" : "Générer le MP4"}</button>{render?.status === "completed" ? <button type="button" className="studio-secondary-button" onClick={() => void insert()} disabled={insertState.isLoading}>{insertState.isLoading ? "Insertion…" : "Insérer après validation"}</button> : null}</div>
      {renderQueryLoading && !render ? <p className="workspace-hint" role="status">Lecture de l’état du rendu…</p> : null}
      {renderQueryIsError ? <ToolsQueryError
        title={render ? "Actualisation du rendu impossible" : "État du rendu indisponible"}
        message={render
          ? `Le dernier état connu de ce rendu reste affiché. ${readableErrorMessage(renderQueryError, "Le service CapCut local n’a pas répondu.")}`
          : readableErrorMessage(renderQueryError, "Le service CapCut local n’a pas répondu.")}
        isRetrying={renderQueryLoading}
        onRetry={() => void refetchRender()}
      /> : null}
      {render?.status === "completed" ? <div className="frame-animation-video-review"><video controls preload="metadata" src={render.previewUrl}><track kind="captions" srcLang="fr" label="Pas de dialogue" src="data:text/vtt,WEBVTT%0A" /></video><div><strong>{render.outputs.length > 1 ? `${render.outputs.length} MP4 prêts` : `Aperçu prêt · ${displayDuration(render.duration)}`}</strong>{render.outputs.map((output) => <a key={output.fileName} href={output.downloadUrl} download={output.fileName}>Télécharger {output.fileName}</a>)}</div></div> : render?.status === "rendering" ? <p className="frame-animation-progress">Rendu en cours… {Math.round(render.progress * 100)}%</p> : render?.status === "failed" ? <p className="frame-animation-error" role="alert">{render.error || "Le rendu MP4 a échoué."}</p> : null}</section>
    {notice ? <p className="frame-animation-notice" role="status">{notice}</p> : null}{error ? <p className="frame-animation-error" role="alert">{error}</p> : null}
  </section>;
}
