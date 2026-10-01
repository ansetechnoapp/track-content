"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import type { CapCutDraftLink } from "../domain/content-production";
import { COMPILATION_TEMPLATES, clampCompilationTemplate, type CompilationTemplate } from "../domain/compilation";
import type { StudioRoute } from "../features/studio/studio-session";
import { failureMessage } from "../features/production/failure-message";
import { createToolRun } from "../domain/tools-workspace";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { compilationTemplatesChanged } from "../store/preferences-slice";
import { toolRunUpserted } from "../store/tools-slice";
import {
  useCapcutFrameAnimationProjectQuery,
  useCompilationJobQuery,
  useCreateCompilationJobMutation,
  useCreateToolsArtifactMutation,
  type FrameAnimationMedia,
} from "../store/api";

type Props = {
  embedded?: boolean;
  studioProjectId?: string;
  studioProjectTitle?: string;
  linkedDrafts?: CapCutDraftLink[];
  initialCapcutDraftId?: string;
  lockedDraftId?: string;
  onNavigate?: (route: Partial<StudioRoute>, replace?: boolean) => void;
};

function displayDuration(value: number) {
  if (!Number.isFinite(value)) return "0 s";
  return value >= 60 ? `${Math.floor(value / 60)} min ${Math.round(value % 60)} s` : `${value.toFixed(value < 10 ? 1 : 0)} s`;
}

function updateRun(run: ReturnType<typeof createToolRun>, status: "running" | "completed" | "failed", patch: Record<string, string | number | boolean | null> = {}) {
  return { ...run, status, proof: { ...(run.proof || {}), ...patch }, updatedAt: new Date().toISOString() };
}

function usableMedia(media: FrameAnimationMedia) {
  return media.available && media.readable && media.occurrences.some((occurrence) => occurrence.visible && occurrence.sourceDuration > 0);
}

export default function CapCutCompilationBuilder({
  studioProjectId = "", studioProjectTitle = "", linkedDrafts = [], initialCapcutDraftId = "", lockedDraftId = "",
}: Props) {
  const dispatch = useAppDispatch();
  const storedTemplates = useAppSelector((state) => state.preferences.compilationTemplates);
  const linkedDraftId = lockedDraftId || linkedDrafts[0]?.draftId || initialCapcutDraftId;
  const [mediaIds, setMediaIds] = useState<string[]>([]);
  const [templateId, setTemplateId] = useState(storedTemplates[0]?.id || COMPILATION_TEMPLATES[0].id);
  const [customTemplate, setCustomTemplate] = useState<CompilationTemplate | null>(null);
  const [duration, setDuration] = useState(30);
  const [outputTitle, setOutputTitle] = useState(studioProjectTitle || "Compilation rapide");
  const [jobId, setJobId] = useState("");
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const runRef = useRef<ReturnType<typeof createToolRun> | null>(null);
  const artifactedJobId = useRef("");

  const activeDraftId = lockedDraftId || linkedDraftId;
  const { data: report, error: reportError, isFetching: reportLoading, refetch: refetchReport } = useCapcutFrameAnimationProjectQuery(activeDraftId, { skip: !activeDraftId });
  const { data: job } = useCompilationJobQuery(jobId, { skip: !jobId, pollingInterval: jobId ? 1600 : 0 });
  const [createCompilation, createCompilationState] = useCreateCompilationJobMutation();
  const [createArtifact] = useCreateToolsArtifactMutation();

  const templates = useMemo(() => [...COMPILATION_TEMPLATES, ...storedTemplates], [storedTemplates]);
  const template = customTemplate || templates.find((item) => item.id === templateId) || COMPILATION_TEMPLATES[0];
  const availableMedia = useMemo(() => (report?.media || []).filter(usableMedia), [report?.media]);
  const selectedMedia = useMemo(() => availableMedia.filter((media) => mediaIds.includes(media.mediaId)), [availableMedia, mediaIds]);
  const reportFailure = reportError ? failureMessage(reportError, "La lecture du projet CapCut a échoué.") : "";
  const jobBusy = createCompilationState.isLoading || Boolean(jobId && (!job || job.status === "queued" || job.status === "running"));

  useEffect(() => {
    if (!report) return;
    // The media inventory arrives asynchronously; hydrate the editable selection once it is available.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setMediaIds((current) => {
      const valid = current.filter((id) => availableMedia.some((media) => media.mediaId === id));
      return valid.length ? valid : availableMedia.map((media) => media.mediaId);
    });
  }, [availableMedia, report]);

  useEffect(() => {
    if (!job || !runRef.current) return;
    if (job.status === "running" || job.status === "queued") {
      dispatch(toolRunUpserted(updateRun(runRef.current, "running", { phase: job.phase, progress: job.progress, jobId: job.jobId })));
      return;
    }
    if (job.status === "completed") {
      return;
    } else if (job.status === "failed") {
      dispatch(toolRunUpserted({ ...runRef.current, status: "failed", error: job.error || "La compilation a échoué.", updatedAt: new Date().toISOString() }));
      runRef.current = null;
      // Do not leave the previous preparation message beside the failure.
      // eslint-disable-next-line react-hooks/set-state-in-effect -- This mirrors the external RTK Query job failure.
      setNotice("");
      setError(job.error || "La compilation a échoué.");
    }
  }, [dispatch, job]);

  useEffect(() => {
    if (job?.status !== "completed" || artifactedJobId.current === job.jobId || !studioProjectId) return;
    artifactedJobId.current = job.jobId;
    const operation = runRef.current;
    void createArtifact({
      projectId: studioProjectId,
      toolId: "compilation",
      name: job.fileName,
      kind: "json",
      mimeType: "application/json",
      data: { jobId: job.jobId, copy: job.copy, template: job.template, duration: job.duration, segments: job.segments },
      metadata: { sourceName: report?.name || "Projet CapCut", copyDraftId: job.copy?.draftId || "", template: job.template.name, duration: job.duration, mediaCount: job.mediaIds.length },
    }).unwrap().then((artifact) => {
      if (operation) dispatch(toolRunUpserted(updateRun(operation, "completed", { phase: job.phase, progress: 1, jobId: job.jobId, duration: job.duration, segments: job.segments.length, persisted: true, artifactId: artifact.artifactId })));
      if (runRef.current?.operationId === operation?.operationId) runRef.current = null;
      setError("");
      setNotice("Compilation prête et enregistrée. Ouvre la copie CapCut pour vérifier le montage.");
    }).catch((cause) => {
      const message = `Copie CapCut prête, mais résultat non enregistré : ${failureMessage(cause, "échec de persistance")}`;
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { ...(operation.proof || {}), phase: job.phase, progress: 1, jobId: job.jobId, persisted: false }, updatedAt: new Date().toISOString() }));
      if (runRef.current?.operationId === operation?.operationId) runRef.current = null;
      setError(message);
      setNotice("");
    });
  }, [createArtifact, dispatch, job, report?.name, studioProjectId]);

  function chooseTemplate(next: CompilationTemplate) {
    setTemplateId(next.id);
    setCustomTemplate(null);
    setNotice("");
  }

  function saveAsMyTemplate() {
    const saved = clampCompilationTemplate({ ...template, id: "my-compilation", name: "Mon modèle compilation", kind: "custom" });
    dispatch(compilationTemplatesChanged([...storedTemplates.filter((item) => item.id !== saved.id), saved]));
    setTemplateId(saved.id);
    setCustomTemplate(null);
    setNotice("Mon modèle a été enregistré et sera proposé automatiquement.");
  }

  function toggleMedia(media: FrameAnimationMedia) {
    if (!usableMedia(media)) return;
    setMediaIds((current) => current.includes(media.mediaId) ? current.filter((id) => id !== media.mediaId) : [...current, media.mediaId]);
    setJobId("");
    setNotice("");
    setError("");
  }

  async function compile() {
    if (jobBusy) return;
    if (reportLoading || reportFailure) {
      setError(reportFailure || "Attends la fin de la lecture du projet CapCut.");
      return;
    }
    if (!activeDraftId || !selectedMedia.length) {
      setError("Sélectionne au moins une vidéo.");
      return;
    }
    const run = createToolRun("compilation", { projectId: studioProjectId, draftId: activeDraftId }, selectedMedia.map((media) => media.mediaId), { template: template.id, duration, mediaCount: selectedMedia.length });
    runRef.current = run;
    dispatch(toolRunUpserted(updateRun(run, "running", { phase: "Préparation", progress: 0 })));
    setError("");
    setNotice("La compilation se prépare automatiquement…");
    setJobId("");
    try {
      const created = await createCompilation({ projectId: studioProjectId, draftId: activeDraftId, mediaIds: selectedMedia.map((media) => media.mediaId), duration, outputTitle, template }).unwrap();
      setJobId(created.jobId);
    } catch (cause) {
      runRef.current = null;
      const message = failureMessage(cause, "La compilation n’a pas pu démarrer.");
      setError(message);
      setNotice("");
      dispatch(toolRunUpserted({ ...run, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    }
  }

  return (
    <section className="frame-animation-studio compilation-studio" aria-label="Compilation rapide CapCut">
      <header className="frame-animation-header">
        <div>
          <span className="studio-eyebrow">CAPCUT · COMPILATION · AUTOMATIQUE</span>
          <h2>Créer une compilation en un clic</h2>
          <p>Choisis un modèle, garde les vidéos voulues, puis crée une copie CapCut déjà organisée.</p>
        </div>
        <button type="button" className="tools-dashboard-quiet-button" onClick={() => void refetchReport()} disabled={!activeDraftId || reportLoading}>Actualiser</button>
      </header>

      {!activeDraftId ? <section className="frame-animation-panel frame-animation-error" role="status">Sélectionne d’abord un projet CapCut lié dans la barre supérieure.</section> : <>
        <section className="frame-animation-panel">
          <div className="frame-animation-panel-title"><span>01 · MODÈLE</span><strong>Choisis le rythme de base</strong></div>
          <div className="frame-animation-template-list compilation-template-list">
            {templates.map((item) => <button type="button" key={item.id} className={`frame-animation-template-card ${template.id === item.id ? "is-selected" : ""}`} onClick={() => chooseTemplate(item)} disabled={jobBusy}>
              <span className={`frame-animation-template-thumb compilation-template-thumb ${item.transition}`}><i /><i /><i /></span>
              <strong>{item.name}</strong>
              <small>{item.clipSeconds.toFixed(1)} s par plan · {item.rhythm === "alternating" ? "rythme alterné" : item.rhythm === "build" ? "rythme progressif" : "rythme régulier"}</small>
            </button>)}
          </div>
          <div className="frame-animation-actions compilation-template-actions">
            <span className="frame-animation-status">Actif : {template.name}</span>
            <button type="button" className="tools-dashboard-quiet-button" onClick={saveAsMyTemplate} disabled={jobBusy}>Enregistrer mon modèle</button>
          </div>
        </section>

        <section className="frame-animation-panel">
          <div className="frame-animation-panel-title"><span>02 · PLANS</span><strong>{selectedMedia.length} vidéo(s) sélectionnée(s)</strong></div>
          <div className="frame-animation-actions compilation-selection-actions">
            <button type="button" className="tools-dashboard-quiet-button" onClick={() => setMediaIds(availableMedia.map((media) => media.mediaId))} disabled={jobBusy}>Tout sélectionner</button>
            <button type="button" className="tools-dashboard-quiet-button" onClick={() => setMediaIds([])} disabled={jobBusy}>Vider</button>
          </div>
          {reportLoading ? <p className="frame-animation-progress">Lecture automatique du projet CapCut…</p> : null}
          {reportFailure ? <p className="frame-animation-error" role="alert">{reportFailure} Utilise « Actualiser » pour réessayer.</p> : null}
          {!reportLoading && !reportFailure && !availableMedia.length ? <p className="frame-animation-warning">Aucune vidéo exploitable n’a été trouvée dans ce projet.</p> : null}
          <div className="frame-animation-media-list compilation-media-list">
            {availableMedia.map((media) => <article className={`frame-animation-media-card ${mediaIds.includes(media.mediaId) ? "is-selected" : ""}`} key={media.mediaId}>
              <div className="frame-animation-media-label"><input id={`compilation-media-${media.mediaId}`} type="checkbox" aria-label={`Sélectionner ${media.name}`} checked={mediaIds.includes(media.mediaId)} onChange={() => toggleMedia(media)} disabled={jobBusy} /><span><strong>{media.name}</strong><small>{displayDuration(media.duration)} · {media.width}×{media.height} · {media.occurrenceCount} portion(s)</small></span></div>
            </article>)}
          </div>
        </section>

        <section className="frame-animation-panel">
          <div className="frame-animation-panel-title"><span>03 · LANCER</span><strong>Une action, puis aperçu</strong></div>
          <div className="frame-animation-choice-row">
            <label><span>Durée</span><select value={duration} onChange={(event) => setDuration(Number(event.target.value))} disabled={jobBusy}><option value={15}>15 secondes</option><option value={30}>30 secondes</option><option value={45}>45 secondes</option><option value={60}>60 secondes</option></select></label>
            <label><span>Nom de la copie CapCut</span><input value={outputTitle} onChange={(event) => setOutputTitle(event.target.value)} disabled={jobBusy} /></label>
          </div>
          <div className="frame-animation-summary"><strong>{selectedMedia.length} sources · {duration} s demandées</strong><span>Timeline CapCut · rythme automatique · copie protégée</span></div>
          <div className="frame-animation-actions"><button type="button" className="studio-primary-button" onClick={() => void compile()} disabled={jobBusy || reportLoading || Boolean(reportFailure) || !selectedMedia.length}>{jobBusy ? "Compilation…" : "Créer la compilation"}</button>{notice ? <span className="frame-animation-notice">{notice}</span> : null}</div>
          {error ? <p className="frame-animation-error" role="alert">{error}</p> : null}
          {job?.status === "queued" || job?.status === "running" ? <p className="frame-animation-progress">{job.phase} · {Math.round(job.progress * 100)} %</p> : null}
          {job?.status === "completed" ? <div className="frame-animation-video-review"><div><strong>Copie CapCut prête · {displayDuration(job.duration)}</strong><span>{job.segments.length} plans assemblés avec « {job.template.name} ».</span><span>{job.copy?.name || "Copie CapCut"} · {job.copy?.draftId || "identifiant indisponible"}</span><small>Le plan détaillé est disponible dans « Derniers résultats ».</small></div></div> : null}
        </section>
      </>}
    </section>
  );
}
