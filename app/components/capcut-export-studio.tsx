"use client";

import { useEffect, useMemo, useState } from "react";
import {
  type CapCutExportJob,
  type CapCutExportQuality,
  type CapCutExportResolution,
  useCancelCapcutExportMutation,
  useCapcutExportJobQuery,
  useCapcutExportPreflightQuery,
  useCapcutProjectsQuery,
  useStartCapcutExportMutation,
} from "../store/api";

const TERMINAL_STATUSES = new Set<CapCutExportJob["status"]>(["completed", "failed", "cancelled"]);

function secondsLabel(value: number): string {
  const total = Math.max(0, Math.round(value));
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

function bytesLabel(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "—";
  if (value >= 1024 ** 3) return `${(value / 1024 ** 3).toFixed(2)} Go`;
  if (value >= 1024 ** 2) return `${(value / 1024 ** 2).toFixed(1)} Mo`;
  return `${Math.round(value / 1024)} Ko`;
}

function requestError(value: unknown, fallback: string): string {
  if (!value || typeof value !== "object") return fallback;
  const candidate = value as { data?: unknown; error?: unknown };
  if (candidate.data && typeof candidate.data === "object") {
    const message = (candidate.data as { error?: unknown }).error;
    if (typeof message === "string" && message.trim()) return message;
  }
  if (typeof candidate.error === "string" && candidate.error.trim()) return candidate.error;
  return fallback;
}

type CapCutExportStudioProps = {
  embedded?: boolean;
  initialDraftId?: string;
  linkedDraftId?: string;
  onDraftChange?: (draftId: string) => void;
};

export default function CapCutExportStudio({ embedded = false, initialDraftId = "", linkedDraftId = "", onDraftChange }: CapCutExportStudioProps) {
  const [draftId, setDraftId] = useState(initialDraftId || linkedDraftId);
  const [resolution, setResolution] = useState<CapCutExportResolution>("1080p");
  const [quality, setQuality] = useState<CapCutExportQuality>("standard");
  const [rightsConfirmed, setRightsConfirmed] = useState(false);
  const [jobId, setJobId] = useState("");
  const [jobPollingComplete, setJobPollingComplete] = useState(false);
  const [startedJob, setStartedJob] = useState<CapCutExportJob | null>(null);
  const { data: inventory, isFetching: inventoryLoading, error: inventoryError, refetch: refreshInventory } = useCapcutProjectsQuery();
  const activeDraftId = draftId || inventory?.projects[0]?.draftId || "";
  const preflightArgs = useMemo(() => ({ draftId: activeDraftId, resolution, quality }), [activeDraftId, quality, resolution]);
  const {
    data: preflight,
    isFetching: preflightLoading,
    error: preflightError,
    refetch: refreshPreflight,
  } = useCapcutExportPreflightQuery(preflightArgs, {
    skip: !activeDraftId,
    refetchOnMountOrArgChange: true,
  });
  const [startExport, { isLoading: starting, error: startError }] = useStartCapcutExportMutation();
  const [cancelExport, { isLoading: cancelling, error: cancelError }] = useCancelCapcutExportMutation();
  const { data: currentJob, error: jobError, refetch: refreshJob } = useCapcutExportJobQuery(jobId, {
    skip: !jobId,
    pollingInterval: jobId && !jobPollingComplete ? 1200 : 0,
    refetchOnFocus: true,
  });
  const job = currentJob || startedJob;
  const jobActive = Boolean(job && !TERMINAL_STATUSES.has(job.status));
  const selectedProject = inventory?.projects.find((project) => project.draftId === activeDraftId);

  useEffect(() => {
    if (!currentJob || !TERMINAL_STATUSES.has(currentJob.status)) return;
    const timer = window.setTimeout(() => setJobPollingComplete(true), 0);
    return () => window.clearTimeout(timer);
  }, [currentJob]);

  function chooseProject(nextDraftId: string) {
    setDraftId(nextDraftId);
    setRightsConfirmed(false);
    setJobId("");
    setJobPollingComplete(false);
    setStartedJob(null);
    onDraftChange?.(nextDraftId);
  }

  async function launchExport() {
    if (!activeDraftId || !preflight?.ready || !rightsConfirmed) return;
    try {
      const next = await startExport({ draftId: activeDraftId, resolution, quality, rightsConfirmed: true }).unwrap();
      setStartedJob(next);
      setJobId(next.jobId);
      setJobPollingComplete(false);
    } catch {
      // RTK Query exposes the exact local service response below.
    }
  }

  async function stopExport() {
    if (!jobId) return;
    try {
      const next = await cancelExport(jobId).unwrap();
      setStartedJob(next);
      await refreshJob();
    } catch {
      // The visible error keeps the action recoverable.
    }
  }

  const visibleError = inventoryError
    ? requestError(inventoryError, "Le service local CapCut est indisponible.")
    : preflightError
      ? requestError(preflightError, "Le pré-contrôle de l’export a échoué.")
      : startError
        ? requestError(startError, "L’export n’a pas pu démarrer.")
        : cancelError
          ? requestError(cancelError, "L’export n’a pas pu être annulé.")
          : jobError
            ? requestError(jobError, "Le suivi de l’export est indisponible.")
            : job?.error || "";

  const content = (
    <div className="capcut-export-studio">
      <header className="capcut-export-hero">
        <div>
          <p className="ccs-eyebrow">EXPORT CAPCUT · LOCAL · 0 €</p>
          <h1>Exporter un projet CapCut depuis le navigateur.</h1>
          <p>La timeline est lue sans être modifiée, puis ses éléments compatibles sont reconstruits localement en MP4 avec FFmpeg. Aucun abonnement, aucune carte bancaire et aucun envoi vers un serveur distant.</p>
        </div>
        <div className="capcut-export-safety">
          <span>GARDE-FOU</span>
          <strong>Pas de contournement Pro</strong>
          <small>Un effet ou modèle propriétaire bloque l’export. Les marques déjà incrustées dans une vidéo restent visibles.</small>
        </div>
      </header>

      <section className="capcut-export-grid">
        <div className="capcut-export-card capcut-export-setup">
          <div className="capcut-export-card-heading">
            <div><span>01</span><h2>Projet et qualité</h2></div>
            <button type="button" onClick={() => void refreshInventory()} disabled={inventoryLoading}>↻ Actualiser</button>
          </div>
          <label className="capcut-export-field">
            <span>Projet CapCut local</span>
            <select value={activeDraftId} onChange={(event) => chooseProject(event.target.value)} disabled={jobActive || inventoryLoading}>
              {!inventory?.projects.length ? <option value="">Aucun projet détecté</option> : null}
              {inventory?.projects.map((project) => <option key={project.draftId} value={project.draftId}>{project.name}</option>)}
            </select>
          </label>
          <div className="capcut-export-inline-fields">
            <label className="capcut-export-field">
              <span>Résolution</span>
              <select value={resolution} onChange={(event) => setResolution(event.target.value as CapCutExportResolution)} disabled={jobActive}>
                <option value="1080p">1080p · vertical original</option>
                <option value="720p">720p · rendu plus rapide</option>
              </select>
            </label>
            <label className="capcut-export-field">
              <span>Qualité</span>
              <select value={quality} onChange={(event) => setQuality(event.target.value as CapCutExportQuality)} disabled={jobActive}>
                <option value="standard">Standard · recommandé</option>
                <option value="high">Haute · encodage plus long</option>
              </select>
            </label>
          </div>
          <div className="capcut-export-selection" aria-live="polite">
            <span>{linkedDraftId && linkedDraftId === draftId ? "PROJET CAPCUT LIÉ" : "PROJET CAPCUT SÉLECTIONNÉ"}</span>
            <strong>{selectedProject?.name || "En attente d’un projet"}</strong>
            <small>{activeDraftId || "Le service local doit être démarré avec l’application."}</small>
          </div>
        </div>

        <div className={`capcut-export-card capcut-export-audit ${preflight?.ready ? "is-ready" : preflight?.blockers.length || (preflight?.audit.status === "failed" && !preflight.audit.autoRepairable) ? "is-blocked" : ""}`}>
          <div className="capcut-export-card-heading">
            <div><span>02</span><h2>Pré-contrôle automatique</h2></div>
            <button type="button" onClick={() => void refreshPreflight()} disabled={!activeDraftId || preflightLoading}>↻ Vérifier</button>
          </div>
          {preflightLoading ? <div className="capcut-export-loading" role="status"><i /><span>Lecture de la timeline et des médias…</span></div> : preflight ? <>
            <div className="capcut-export-verdict">
              <span aria-hidden="true">{preflight.ready ? "✓" : "!"}</span>
              <div><strong>{preflight.ready ? "Timeline compatible" : "Export bloqué honnêtement"}</strong><small>{preflight.width}×{preflight.height} · {preflight.fps} fps · {secondsLabel(preflight.duration)}</small></div>
            </div>
            <div className="capcut-export-stats">
              <span><strong>{preflight.counts.videoSegments}</strong> plans</span>
              <span><strong>{preflight.counts.textSegments}</strong> textes</span>
              <span><strong>{preflight.counts.audioSegments}</strong> audio</span>
              <span><strong>{preflight.counts.sourceFiles}</strong> fichiers</span>
            </div>
            <div className={`capcut-export-audit-report is-${preflight.audit.status}`}>
              <strong>{preflight.audit.status === "passed" ? "Audit senior : plan cohérent" : "Audit senior : correction nécessaire"}</strong>
              <span>{preflight.audit.checks?.filter((check) => check.status === "passed").length || 0}/{preflight.audit.checks?.length || 0} contrôles structurels validés{preflight.audit.autoRepairable ? " · réparation technique automatique disponible" : ""}</span>
              {preflight.audit.errors?.length ? <small>{preflight.audit.errors[0]}</small> : null}
            </div>
            {preflight.audit.correctionsAvailable?.length ? <p className="capcut-export-audit-note"><strong>Corrections autorisées :</strong> {preflight.audit.correctionsAvailable.join(" ")}</p> : null}
            {preflight.audit.checks?.length ? <details className="capcut-export-check-details">
              <summary>Détail des contrôles techniques</summary>
              <ul>{preflight.audit.checks.map((check) => <li key={check.name} className={`is-${check.status}`}><strong>{check.status === "passed" ? "✓" : "!"} {check.name}</strong><span>{check.message}</span>{check.status === "failed" && check.repairable ? <em>réparable</em> : null}</li>)}</ul>
            </details> : null}
            {preflight.blockers.length ? <ul className="capcut-export-blockers">{preflight.blockers.map((item) => <li key={item}>{item}</li>)}</ul> : null}
            <details className="capcut-export-details">
              <summary>Voir les fonctions reproduites et les avertissements</summary>
              <div><strong>Pris en charge</strong><ul>{preflight.supportedFeatures.map((item) => <li key={item}>{item}</li>)}</ul></div>
              <div><strong>Médias contrôlés</strong><ul>{preflight.sources.map((source) => <li key={source.name}><b>{source.available && source.readable ? "✓" : "!"} {source.name}</b> · {source.width && source.height ? `${source.width}×${source.height}` : "géométrie inconnue"} · {source.duration ? `${secondsLabel(source.duration)} · ${source.fps || "?"} fps` : "durée inconnue"} · audio {source.hasAudio ? "présent" : "absent"}</li>)}</ul></div>
              <div><strong>À savoir</strong><ul>{preflight.warnings.map((item) => <li key={item}>{item}</li>)}</ul></div>
            </details>
          </> : <p className="capcut-export-empty">Sélectionne un projet pour analyser automatiquement sa compatibilité.</p>}
        </div>
      </section>

      <section className="capcut-export-card capcut-export-action-card">
        <div className="capcut-export-card-heading">
          <div><span>03</span><h2>Lancer et récupérer le MP4</h2></div>
          <small>Le rendu continue localement tant que le service Track Content reste ouvert.</small>
        </div>
        <div className="capcut-export-rights">
          <input id="capcut-export-rights-confirmation" type="checkbox" aria-labelledby="capcut-export-rights-label" checked={rightsConfirmed} onChange={(event) => setRightsConfirmed(event.target.checked)} disabled={jobActive} />
          <span id="capcut-export-rights-label"><strong>Je confirme avoir le droit d’utiliser tous les médias de ce projet.</strong><small>L’outil ne modifie pas les licences et ne retire aucun filigrane déjà présent dans les images.</small></span>
        </div>
        {!job ? <button type="button" className="capcut-export-launch" onClick={() => void launchExport()} disabled={!preflight?.ready || !rightsConfirmed || starting || preflightLoading}>
          <span>{starting ? "Préparation…" : "Exporter localement en MP4"}</span><b aria-hidden="true">→</b>
        </button> : <div className={`capcut-export-job is-${job.status}`} aria-live="polite">
          <div className="capcut-export-job-heading">
            <div><span>{job.status === "completed" ? "EXPORT TERMINÉ" : job.status === "failed" ? "EXPORT ÉCHOUÉ" : job.status === "cancelled" ? "EXPORT ANNULÉ" : "EXPORT EN COURS"}</span><strong>{job.phase}</strong></div>
            <b>{Math.round(job.progress * 100)}%</b>
          </div>
          <div className="capcut-export-progress" aria-label={`Progression ${Math.round(job.progress * 100)} %`}><i style={{ width: `${Math.round(job.progress * 100)}%` }} /></div>
          <div className="capcut-export-job-meta"><span>{job.fileName}</span><span>{job.width}×{job.height}</span><span>{secondsLabel(job.duration)}</span><span>{bytesLabel(job.fileSizeBytes)}</span></div>
          {job.audit ? <details className="capcut-export-audit-details">
            <summary>Audit senior · {job.audit.status === "passed" ? "validé" : job.audit.status === "failed" ? "échec" : "en attente"}{job.attemptCount > 1 ? ` · ${job.attemptCount} tentatives` : ""}</summary>
            {job.correctionsApplied.length ? <p><strong>Correction automatique appliquée :</strong> {job.correctionsApplied.join(" ")}</p> : null}
            {job.audit.plan?.checks?.length ? <div><strong>Plan</strong><ul>{job.audit.plan.checks.map((check) => <li key={`plan-${check.name}`} className={`is-${check.status}`}><strong>{check.status === "passed" ? "✓" : "!"} {check.name}</strong> {check.message}{check.status === "failed" && check.repairable ? " · réparable" : ""}</li>)}</ul></div> : null}
            {job.audit.output?.checks?.length ? <div><strong>Fichier produit</strong><ul>{job.audit.output.checks.map((check) => <li key={`output-${check.name}`} className={`is-${check.status}`}><strong>{check.status === "passed" ? "✓" : "!"} {check.name}</strong> {check.message}</li>)}</ul></div> : null}
            {job.audit.output?.errors?.length ? <ul>{job.audit.output.errors.map((item) => <li key={item}>{item}</li>)}</ul> : null}
            {job.audit.attempts?.length ? <ul>{job.audit.attempts.map((attempt) => <li key={`${attempt.number}-${attempt.mode}`}>Tentative {attempt.number} · {attempt.mode}{attempt.error ? ` · ${attempt.error}` : " · contrôlée"}</li>)}</ul> : null}
          </details> : null}
          {jobActive ? <button type="button" className="capcut-export-cancel" onClick={() => void stopExport()} disabled={cancelling}>Annuler l’export</button> : null}
          {job.status === "completed" && job.downloadUrl ? <div className="capcut-export-result">
            <video controls preload="metadata" src={job.downloadUrl} aria-label={`Aperçu de ${job.fileName}`}><track kind="captions" /></video>
            <a href={`${job.downloadUrl}?download=1`} download={job.fileName}>Télécharger le MP4 vérifié</a>
          </div> : null}
          {TERMINAL_STATUSES.has(job.status) ? <button type="button" className="capcut-export-restart" onClick={() => { setJobId(""); setJobPollingComplete(false); setStartedJob(null); setRightsConfirmed(false); }}>Préparer un autre export</button> : null}
        </div>}
        {visibleError ? <p className="capcut-export-error" role="alert">{visibleError}</p> : null}
      </section>
    </div>
  );

  return embedded ? content : <main className="capcut-export-page">{content}</main>;
}
