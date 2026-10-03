"use client";

import { useMemo, useState } from "react";
import { createToolRun } from "../domain/tools-workspace";
import {
  type CapCutCaptionConversionResult,
  type CapCutReuseReport,
  useCapcutCaptionConversionPreflightQuery,
  useCapcutProjectsQuery,
  useCapcutReuseReportQuery,
  useConvertCapcutCaptionsMutation,
  useCreateToolsArtifactMutation,
} from "../store/api";
import { useAppDispatch } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";

type CapCutReuseStudioProps = {
  embedded?: boolean;
  projectId?: string;
  initialDraftId?: string;
  linkedDraftId?: string;
  /** When embedded in `/tools`, only the persisted Studio link is in scope. */
  lockedDraftId?: string;
  onDraftChange?: (draftId: string) => void;
};

function secondsLabel(value: number): string {
  const total = Math.max(0, Math.round(value));
  const minutes = Math.floor(total / 60);
  return `${minutes}:${String(total % 60).padStart(2, "0")}`;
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

function statusLabel(report: CapCutReuseReport): string {
  if (report.counts.automaticCaptions > 0) return "Légendes prêtes à convertir";
  return "Aucune légende automatique détectée";
}

export default function CapCutReuseStudio({ embedded = false, projectId = "", initialDraftId = "", linkedDraftId = "", lockedDraftId = "", onDraftChange }: CapCutReuseStudioProps) {
  const dispatch = useAppDispatch();
  const [draftId, setDraftId] = useState(initialDraftId || linkedDraftId);
  const [conversionResult, setConversionResult] = useState<CapCutCaptionConversionResult | null>(null);
  const [copiedTrackId, setCopiedTrackId] = useState(false);
  const [copiedReport, setCopiedReport] = useState(false);
  const [downloadedReport, setDownloadedReport] = useState(false);
  const [persistenceError, setPersistenceError] = useState("");
  const [recoveryError, setRecoveryError] = useState("");
  const { data: inventory, isFetching: inventoryLoading, error: inventoryError, refetch: refreshInventory } = useCapcutProjectsQuery();
  const isDraftLocked = Boolean(lockedDraftId);
  // A CapCut tool must never silently target the first local draft. In the
  // tools cockpit the persisted Studio link is the only valid target.
  const activeDraftId = lockedDraftId || draftId || linkedDraftId;
  const { data: report, isFetching: reportLoading, error: reportError, refetch: refreshReport } = useCapcutReuseReportQuery(activeDraftId, {
    skip: !activeDraftId,
    refetchOnMountOrArgChange: true,
  });
  const { data: conversionPreflight, refetch: refreshConversionPreflight } = useCapcutCaptionConversionPreflightQuery(activeDraftId, {
    skip: !activeDraftId,
    refetchOnMountOrArgChange: true,
  });
  const [convertCapcutCaptions, { isLoading: conversionLoading, error: conversionError }] = useConvertCapcutCaptionsMutation();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const selectedProject = inventory?.projects.find((project) => project.draftId === activeDraftId);
  const automaticCaptions = useMemo(
    () => report?.portable.filter((entry) => entry.kind === "automatic-caption") || [],
    [report],
  );
  const standardTrackNeedsRepair = Boolean(conversionPreflight?.existingTrackId && conversionPreflight.needsSimpleTextRepair);
  const standardTrackAlreadyPresent = Boolean(conversionPreflight?.existingTrackId && !standardTrackNeedsRepair);

  function chooseProject(nextDraftId: string) {
    if (isDraftLocked && nextDraftId !== lockedDraftId) return;
    setDraftId(nextDraftId);
    setConversionResult(null);
    setCopiedTrackId(false);
    setCopiedReport(false);
    setDownloadedReport(false);
    setPersistenceError("");
    setRecoveryError("");
    if (!isDraftLocked) onDraftChange?.(nextDraftId);
  }

  async function convertCaptions() {
    if (!activeDraftId || (!automaticCaptions.length && !standardTrackNeedsRepair)) return;
    setConversionResult(null);
    setCopiedTrackId(false);
    setCopiedReport(false);
    setDownloadedReport(false);
    setPersistenceError("");
    setRecoveryError("");
    const operation = createToolRun(
      "reuse",
      { projectId, draftId: activeDraftId },
      [activeDraftId, String(automaticCaptions.length), standardTrackNeedsRepair ? "repair-simple-text" : "append-simple-text"],
      { action: "caption-track-append" },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const result = await convertCapcutCaptions({
        draftId: activeDraftId,
      }).unwrap();
      setConversionResult(result);
      try {
        const artifact = await createToolsArtifact({
          projectId,
          toolId: "reuse",
          name: `${result.target.name.replace(/[^a-zA-Z0-9À-ÿ._-]+/g, "-")}-piste-textes-standards-rapport.json`,
          kind: "report",
          mimeType: "application/json",
          data: result,
          metadata: { action: "caption-track-append", draftId: activeDraftId, trackId: result.track.id, captionSegmentCount: result.conversion.captionSegmentCount },
          artifactId: operation.operationId + "-result",
        }).unwrap();
        dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { draftId: activeDraftId, persisted: true }, updatedAt: new Date().toISOString() }));
      } catch (error) {
        const persistenceError = `La conversion CapCut a réussi, mais l’enregistrement du rapport a échoué : ${requestError(error, "le registre local des résultats est indisponible.")}`;
        setPersistenceError(persistenceError);
        dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { draftId: activeDraftId, persisted: false }, error: persistenceError, nextAction: "Copie ou télécharge le rapport JSON affiché avant de quitter, puis conserve-le jusqu’au rétablissement du registre local.", updatedAt: new Date().toISOString() }));
      }
      await Promise.all([refreshReport(), refreshConversionPreflight()]);
    } catch (error) {
      // The mutation error is rendered below with the exact local-service message.
      const conversionFailure = requestError(error, "La conversion des légendes CapCut a échoué.");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: conversionFailure, updatedAt: new Date().toISOString() }));
    }
  }

  async function copyCreatedTrackId() {
    if (!conversionResult?.track.id) return;
    if (typeof navigator === "undefined" || !navigator.clipboard) {
      setRecoveryError("Le presse-papiers n’est pas accessible. Copie l’identifiant affiché dans le résultat ou télécharge le rapport JSON.");
      return;
    }
    try {
      await navigator.clipboard.writeText(conversionResult.track.id);
      setCopiedTrackId(true);
      setRecoveryError("");
      window.setTimeout(() => setCopiedTrackId(false), 1800);
    } catch {
      setCopiedTrackId(false);
      setRecoveryError("La copie de l’identifiant a échoué. Tu peux le sélectionner dans le résultat ou télécharger le rapport JSON.");
    }
  }

  async function copyConversionReport() {
    if (!conversionResult) return;
    if (typeof navigator === "undefined" || !navigator.clipboard) {
      setRecoveryError("Le presse-papiers n’est pas accessible. Télécharge le rapport JSON depuis le bouton voisin.");
      return;
    }
    try {
      await navigator.clipboard.writeText(JSON.stringify(conversionResult, null, 2));
      setCopiedReport(true);
      setRecoveryError("");
      window.setTimeout(() => setCopiedReport(false), 1800);
    } catch {
      setCopiedReport(false);
      setRecoveryError("La copie du rapport JSON a échoué. Télécharge le rapport JSON depuis le bouton voisin.");
    }
  }

  function downloadConversionReport() {
    if (!conversionResult) return;
    if (typeof document === "undefined" || typeof URL === "undefined" || typeof window === "undefined") {
      setRecoveryError("Le téléchargement n’est pas disponible dans cet environnement.");
      return;
    }
    let blobUrl = "";
    try {
      const contents = JSON.stringify(conversionResult, null, 2);
      blobUrl = URL.createObjectURL(new Blob([contents], { type: "application/json" }));
      const link = document.createElement("a");
      link.href = blobUrl;
      link.download = `conversion-legendes-${conversionResult.target.draftId}.json`;
      link.click();
      window.setTimeout(() => URL.revokeObjectURL(blobUrl), 0);
      setDownloadedReport(true);
      setRecoveryError("");
      window.setTimeout(() => setDownloadedReport(false), 1800);
    } catch {
      if (blobUrl) URL.revokeObjectURL(blobUrl);
      setDownloadedReport(false);
      setRecoveryError("Le téléchargement du rapport JSON a échoué. Réessaie ou utilise la copie du rapport.");
    }
  }

  const visibleErrors = [
    inventoryError ? requestError(inventoryError, "La bibliothèque CapCut locale est indisponible.") : "",
    reportError ? requestError(reportError, "Le pré-contrôle des légendes a échoué.") : "",
    conversionError ? requestError(conversionError, "La conversion des légendes CapCut a échoué.") : "",
    persistenceError,
    recoveryError,
  ].filter(Boolean);
  const content = (
    <div className="capcut-reuse-studio">
      <header className="capcut-reuse-hero">
        <div>
          <p className="capcut-reuse-eyebrow">CONVERSION CAPCUT · LOCAL · 0 €</p>
          <h1>Transformer les légendes automatiques en textes standards.</h1>
          <p>{isDraftLocked ? "Vérifie les légendes du projet CapCut lié, puis ajoute une piste où elles deviennent des textes ordinaires." : "Choisis un brouillon CapCut, vérifie les légendes, puis ajoute une piste de textes ordinaires dans ce même projet."}</p>
        </div>
        <div className="capcut-reuse-safety">
          <span>COPIE PROTÉGÉE</span>
          <strong>Projet lié conservé</strong>
          <small>Aucun nouveau projet CapCut. Une piste standard est ajoutée et les anciennes légendes sont masquées pour éviter la superposition.</small>
        </div>
      </header>

      <section className="capcut-reuse-grid">
        <div className="capcut-reuse-card capcut-reuse-setup">
          <div className="capcut-reuse-heading">
            <div><span>01</span><h2>Projet source</h2></div>
            <button type="button" onClick={() => void refreshInventory()} disabled={inventoryLoading}>↻ Actualiser</button>
          </div>
          {isDraftLocked ? (
            <div className="capcut-reuse-field" aria-label="Projet CapCut lié au Studio actif">
              <span>Projet CapCut lié au Studio actif</span>
              <output>{selectedProject?.name || activeDraftId || "Liaison CapCut indisponible"}</output>
              <small>{activeDraftId}</small>
            </div>
          ) : (
            <label className="capcut-reuse-field">
              <span>Projet CapCut local</span>
              <select value={activeDraftId} onChange={(event) => chooseProject(event.target.value)} disabled={inventoryLoading}>
                <option value="" disabled>{inventory?.projects.length ? "Choisir un brouillon CapCut" : "Aucun projet détecté"}</option>
                {inventory?.projects.map((project) => <option key={project.draftId} value={project.draftId}>{project.name}</option>)}
              </select>
            </label>
          )}
          <div className="capcut-reuse-selection">
            <span>{isDraftLocked ? "CIBLE LIÉE AU STUDIO" : "SOURCE SÉLECTIONNÉE"}</span>
            <strong>{selectedProject?.name || "En attente d’un projet CapCut"}</strong>
            <small>{activeDraftId || "Démarre le service local puis actualise la bibliothèque."}</small>
          </div>
          <p className="capcut-reuse-helper">{isDraftLocked ? "La piste sera ajoutée directement au projet CapCut lié au Studio actif. Aucun autre brouillon ne peut être choisi ici." : "La piste sera ajoutée directement au projet CapCut sélectionné, sans créer de nouveau brouillon."}</p>
        </div>

        <div className={`capcut-reuse-card capcut-reuse-report-card is-${report ? "ready" : "empty"}`}>
          <div className="capcut-reuse-heading">
            <div><span>02</span><h2>Pré-contrôle</h2></div>
            <button type="button" onClick={() => void refreshReport()} disabled={!activeDraftId || reportLoading}>↻ Vérifier</button>
          </div>
          {reportLoading ? <div className="capcut-reuse-loading" role="status"><i /><span>Lecture des légendes et de la timeline…</span></div> : report ? <>
            <div className={`capcut-reuse-verdict ${automaticCaptions.length || standardTrackAlreadyPresent || standardTrackNeedsRepair ? "is-ready" : "is-empty"}`}>
              <span aria-hidden="true">{automaticCaptions.length || standardTrackAlreadyPresent || standardTrackNeedsRepair ? "✓" : "!"}</span>
              <div><strong>{standardTrackNeedsRepair ? "Piste standard à nettoyer" : standardTrackAlreadyPresent ? "Piste standard déjà présente" : statusLabel(report)}</strong><small>{report.project.width}×{report.project.height} · {report.project.fps} fps · {secondsLabel(report.project.duration)} · {report.counts.textSegments} textes détectés</small></div>
            </div>
            <div className="capcut-reuse-stats">
              <span><strong>{report.counts.automaticCaptions}</strong> légendes automatiques</span>
              <span><strong>{automaticCaptions.length}</strong> éléments à convertir</span>
              <span><strong>{report.project.duration ? secondsLabel(report.project.duration) : "—"}</strong> durée</span>
              <span><strong>{report.counts.videoSegments + report.counts.audioSegments}</strong> médias conservés</span>
            </div>
            <div className="capcut-reuse-conversion-note">
              <span>RÉSULTAT ATTENDU</span>
              <strong>{standardTrackNeedsRepair ? "Retirer les marqueurs de sous-titres Pro" : standardTrackAlreadyPresent ? "La piste est déjà ajoutée" : automaticCaptions.length ? "Ajouter une piste de textes simples CapCut" : "Aucune insertion possible"}</strong>
              <small>Les textes générés sont de vrais textes simples, sans métadonnées de sous-titres bilingues/Pro. Les pistes et matériaux sources sont conservés ; ferme CapCut avant l’opération.</small>
            </div>
            <button className="capcut-reuse-primary-action" type="button" onClick={() => void convertCaptions()} disabled={(!automaticCaptions.length && !standardTrackNeedsRepair) || standardTrackAlreadyPresent || conversionLoading}>
              {conversionLoading ? (standardTrackNeedsRepair ? "Nettoyage des marqueurs Pro…" : "Ajout de la piste…") : standardTrackNeedsRepair ? "Nettoyer les marqueurs Pro" : standardTrackAlreadyPresent ? "Piste déjà ajoutée" : "Ajouter la piste de textes standards simples"}
            </button>
          </> : <p className="capcut-reuse-empty">Sélectionne un projet pour lancer le pré-contrôle local.</p>}
        </div>
      </section>

      {conversionResult ? <section className="capcut-reuse-card capcut-reuse-result-card" role="status">
        <div className="capcut-reuse-result-header">
          <div><span>INSERTION TERMINÉE</span><h2>La piste est ajoutée au projet CapCut.</h2><p>{conversionResult.conversion.captionSegmentCount} légende(s) ont été recopiées en textes standards dans le même projet. Les légendes de l’ancienne piste sont masquées pour éviter la superposition, sans supprimer les données sources.</p></div>
          <strong aria-hidden="true">✓</strong>
        </div>
        <div className="capcut-reuse-result-grid">
          <div><span>PROJET CAPCUT CIBLE</span><strong>{conversionResult.target.name}</strong><small>{conversionResult.target.draftId}</small></div>
          <div><span>NOUVELLE PISTE</span><strong>{conversionResult.track.name}</strong><small>{conversionResult.track.id}</small></div>
        </div>
        <div className="capcut-reuse-result-actions">
          <button type="button" onClick={() => void copyCreatedTrackId()}>{copiedTrackId ? "Identifiant copié ✓" : "Copier l’identifiant de la piste"}</button>
          <button type="button" onClick={() => void copyConversionReport()}>{copiedReport ? "Rapport JSON copié ✓" : "Copier le rapport JSON"}</button>
          <button type="button" onClick={downloadConversionReport}>{downloadedReport ? "Téléchargement lancé ✓" : "Télécharger le rapport JSON"}</button>
          <button type="button" onClick={() => void Promise.all([refreshReport(), refreshConversionPreflight()])}>{conversionPreflight?.existingTrackId === conversionResult.track.id ? "Piste vérifiée ✓" : "Vérifier la piste"}</button>
        </div>
        <p className="capcut-reuse-result-audit">Contrôle terminé · {conversionResult.conversion.timelineCount} miroir(s) contrôlé(s) · pistes existantes conservées · nouvelle piste : {conversionResult.track.segmentCount} segment(s) · vérification de piste : {conversionPreflight?.existingTrackId === conversionResult.track.id ? "confirmée" : "à relancer"} · champs ajoutés/modifiés : <code>{conversionResult.conversion.audit.changedFields.join(", ")}</code>.</p>
      </section> : null}

      {visibleErrors.map((error, index) => <p className="capcut-reuse-error" role="alert" key={`reuse-error-${index}`}>{error}</p>)}
    </div>
  );
  return embedded ? content : <main className="capcut-reuse-page">{content}</main>;
}
