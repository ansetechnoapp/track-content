"use client";

import { useMemo, useState } from "react";
import { createToolRun } from "../domain/tools-workspace";
import {
  type CapCutCaptionConversionResult,
  type CapCutReuseReport,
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

function defaultCopyTitle(name: string): string {
  return `${name.trim() || "Projet CapCut"} — textes standards`;
}

function statusLabel(report: CapCutReuseReport): string {
  if (report.counts.automaticCaptions > 0) return "Légendes prêtes à convertir";
  return "Aucune légende automatique détectée";
}

export default function CapCutReuseStudio({ embedded = false, projectId = "", initialDraftId = "", linkedDraftId = "", lockedDraftId = "", onDraftChange }: CapCutReuseStudioProps) {
  const dispatch = useAppDispatch();
  const [draftId, setDraftId] = useState(initialDraftId || linkedDraftId);
  const [outputTitle, setOutputTitle] = useState("");
  const [conversionResult, setConversionResult] = useState<CapCutCaptionConversionResult | null>(null);
  const [copiedDraftId, setCopiedDraftId] = useState(false);
  const { data: inventory, isFetching: inventoryLoading, error: inventoryError, refetch: refreshInventory } = useCapcutProjectsQuery();
  const isDraftLocked = Boolean(lockedDraftId);
  // A CapCut tool must never silently target the first local draft. In the
  // tools cockpit the persisted Studio link is the only valid target.
  const activeDraftId = lockedDraftId || draftId || linkedDraftId;
  const { data: report, isFetching: reportLoading, error: reportError, refetch: refreshReport } = useCapcutReuseReportQuery(activeDraftId, {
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
  const suggestedTitle = selectedProject ? defaultCopyTitle(selectedProject.name) : "";
  const effectiveOutputTitle = outputTitle || suggestedTitle;

  function chooseProject(nextDraftId: string) {
    if (isDraftLocked && nextDraftId !== lockedDraftId) return;
    const nextProject = inventory?.projects.find((project) => project.draftId === nextDraftId);
    setDraftId(nextDraftId);
    setOutputTitle(nextProject ? defaultCopyTitle(nextProject.name) : "");
    setConversionResult(null);
    setCopiedDraftId(false);
    if (!isDraftLocked) onDraftChange?.(nextDraftId);
  }

  async function convertCaptions() {
    if (!activeDraftId || !automaticCaptions.length || !effectiveOutputTitle.trim()) return;
    setConversionResult(null);
    setCopiedDraftId(false);
    const operation = createToolRun(
      "reuse",
      { projectId, draftId: activeDraftId },
      [activeDraftId, String(automaticCaptions.length)],
      { action: "caption-conversion", outputTitle: effectiveOutputTitle.trim() },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const result = await convertCapcutCaptions({
        draftId: activeDraftId,
        outputTitle: effectiveOutputTitle.trim(),
      }).unwrap();
      setConversionResult(result);
      try {
        const artifact = await createToolsArtifact({
          projectId,
          toolId: "reuse",
          name: `${effectiveOutputTitle.trim().replace(/[^a-zA-Z0-9À-ÿ._-]+/g, "-")}-rapport.json`,
          kind: "report",
          mimeType: "application/json",
          data: result,
          metadata: { action: "caption-conversion", draftId: activeDraftId, captionSegmentCount: result.conversion.captionSegmentCount },
          artifactId: operation.operationId + "-result",
        }).unwrap();
        dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { draftId: activeDraftId, persisted: true }, updatedAt: new Date().toISOString() }));
      } catch {
        dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { draftId: activeDraftId, persisted: false }, nextAction: "Télécharger ou noter le résultat avant de fermer.", updatedAt: new Date().toISOString() }));
      }
      await refreshInventory();
    } catch {
      // The mutation error is rendered below with the exact local-service message.
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: "La conversion des légendes CapCut a échoué.", updatedAt: new Date().toISOString() }));
    }
  }

  async function copyCreatedDraftId() {
    if (!conversionResult?.copy.draftId || typeof navigator === "undefined" || !navigator.clipboard) return;
    try {
      await navigator.clipboard.writeText(conversionResult.copy.draftId);
      setCopiedDraftId(true);
      window.setTimeout(() => setCopiedDraftId(false), 1800);
    } catch {
      setCopiedDraftId(false);
    }
  }

  const visibleError = inventoryError
    ? requestError(inventoryError, "La bibliothèque CapCut locale est indisponible.")
    : reportError
      ? requestError(reportError, "Le pré-contrôle des légendes a échoué.")
      : conversionError
        ? requestError(conversionError, "La conversion des légendes CapCut a échoué.")
        : "";
  const content = (
    <div className="capcut-reuse-studio">
      <header className="capcut-reuse-hero">
        <div>
          <p className="capcut-reuse-eyebrow">CONVERSION CAPCUT · LOCAL · 0 €</p>
          <h1>Transformer les légendes automatiques en textes standards.</h1>
          <p>{isDraftLocked ? "Vérifie les légendes du projet CapCut lié, puis crée une copie locale où elles deviennent des textes ordinaires." : "Choisis un brouillon CapCut, vérifie les légendes issues de la reconnaissance, puis crée une copie locale où elles deviennent des textes ordinaires."}</p>
        </div>
        <div className="capcut-reuse-safety">
          <span>COPIE PROTÉGÉE</span>
          <strong>Original inchangé</strong>
          <small>Aucun export MP4. La source est copiée avant toute écriture et les minutages, positions et styles sont conservés.</small>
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
          <label className="capcut-reuse-field capcut-reuse-output-field">
            <span>Nom de la copie</span>
            <input value={outputTitle} onChange={(event) => setOutputTitle(event.target.value)} placeholder={suggestedTitle || "Projet — textes standards"} disabled={!selectedProject || conversionLoading} />
          </label>
          <p className="capcut-reuse-helper">{isDraftLocked ? "La copie part toujours du projet CapCut lié au Studio actif. Aucun autre brouillon ne peut être choisi ici." : "Cette copie sera ajoutée à la bibliothèque CapCut sans remplacer la source."}</p>
        </div>

        <div className={`capcut-reuse-card capcut-reuse-report-card is-${report ? "ready" : "empty"}`}>
          <div className="capcut-reuse-heading">
            <div><span>02</span><h2>Pré-contrôle</h2></div>
            <button type="button" onClick={() => void refreshReport()} disabled={!activeDraftId || reportLoading}>↻ Vérifier</button>
          </div>
          {reportLoading ? <div className="capcut-reuse-loading" role="status"><i /><span>Lecture des légendes et de la timeline…</span></div> : report ? <>
            <div className={`capcut-reuse-verdict ${automaticCaptions.length ? "is-ready" : "is-empty"}`}>
              <span aria-hidden="true">{automaticCaptions.length ? "✓" : "!"}</span>
              <div><strong>{statusLabel(report)}</strong><small>{report.project.width}×{report.project.height} · {report.project.fps} fps · {secondsLabel(report.project.duration)} · {report.counts.textSegments} textes détectés</small></div>
            </div>
            <div className="capcut-reuse-stats">
              <span><strong>{report.counts.automaticCaptions}</strong> légendes automatiques</span>
              <span><strong>{automaticCaptions.length}</strong> éléments à convertir</span>
              <span><strong>{report.project.duration ? secondsLabel(report.project.duration) : "—"}</strong> durée</span>
              <span><strong>{report.counts.videoSegments + report.counts.audioSegments}</strong> médias conservés</span>
            </div>
            <div className="capcut-reuse-conversion-note">
              <span>RÉSULTAT ATTENDU</span>
              <strong>{automaticCaptions.length ? "Une copie avec des textes standards" : "Aucune conversion possible"}</strong>
              <small>Les autres éléments du montage restent dans la copie, sans être réécrits. Ferme CapCut avant de lancer la copie ; l’opération est refusée s’il est ouvert.</small>
            </div>
            <button className="capcut-reuse-primary-action" type="button" onClick={() => void convertCaptions()} disabled={!automaticCaptions.length || conversionLoading || !effectiveOutputTitle.trim()}>
              {conversionLoading ? "Création de la copie…" : "Créer la copie avec textes standards"}
            </button>
          </> : <p className="capcut-reuse-empty">Sélectionne un projet pour lancer le pré-contrôle local.</p>}
        </div>
      </section>

      {conversionResult ? <section className="capcut-reuse-card capcut-reuse-result-card" role="status">
        <div className="capcut-reuse-result-header">
          <div><span>CONVERSION TERMINÉE</span><h2>La copie est prête dans CapCut.</h2><p>{conversionResult.conversion.captionSegmentCount} légende(s) ont été converties en textes standards. La source reste intacte. Ouvre la copie dans CapCut, vérifie rapidement le rendu, puis lance l’export depuis CapCut.</p></div>
          <strong aria-hidden="true">✓</strong>
        </div>
        <div className="capcut-reuse-result-grid">
          <div><span>SOURCE PROTÉGÉE</span><strong>{conversionResult.source.name}</strong><small>{conversionResult.source.draftId}</small></div>
          <div><span>NOUVELLE COPIE</span><strong>{conversionResult.copy.name}</strong><small>{conversionResult.copy.draftId}</small></div>
        </div>
        <div className="capcut-reuse-result-actions">
          <button type="button" onClick={() => void copyCreatedDraftId()}>{copiedDraftId ? "Identifiant copié ✓" : "Copier l’identifiant de la copie"}</button>
          <button type="button" onClick={() => void refreshInventory()}>Actualiser la bibliothèque</button>
        </div>
        <p className="capcut-reuse-result-audit">Contrôle terminé · {conversionResult.conversion.timelineCount} miroir(s) contrôlé(s) · aucune légende automatique restante · champs modifiés : <code>{conversionResult.conversion.audit.changedFields.join(", ")}</code>.</p>
      </section> : null}

      {visibleError ? <p className="capcut-reuse-error" role="alert">{visibleError}</p> : null}
    </div>
  );
  return embedded ? content : <main className="capcut-reuse-page">{content}</main>;
}
