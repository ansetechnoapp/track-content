"use client";

import { useMemo } from "react";
import { selectToolsHydrated, selectToolsRuns, toolRunInterruptionAcknowledged, toolRunRemoved } from "../store/tools-slice";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import type { ToolRun } from "../domain/tools-workspace";
import type { AgentScriptRun } from "../domain/agent-scripts";
import { useAgentScriptsQuery, useCancelAgentScriptMutation } from "../store/api";
import { readableErrorMessage } from "../domain/errors";
import { useToolsOwnerScope } from "../features/studio/use-tools-owner-scope";
import type { ContentProductionProject } from "../domain/content-production";
import type { StudioRoute } from "../features/studio/studio-session";
import ToolsQueryError from "./tools-query-error";

const LABELS: Record<ToolRun["toolId"], string> = {
  speech: "Paroles",
  captures: "Captures",
  voice: "Voix",
  audio: "Pipeline audio",
  capcut: "CapCut",
  reuse: "Réutilisation",
  comparison: "Comparaison",
  motion: "Motion",
  "dynamic-text": "Texte dynamique",
  "quiz-video": "Quiz vidéo",
  compilation: "Compilation",
  "frame-animation": "Animation captures",
  "visual-variation": "Variations visuelles",
  hyperframes: "HyperFrames",
  "motion-hyperframes": "Motion HyperFrames",
  vectorize: "Vectoriser",
  scripts: "Scripts agents",
  dossiers: "Dossiers et prompts",
  media: "Classification des médias",
};

function statusLabel(status: ToolRun["status"]): string {
  const labels: Record<ToolRun["status"], string> = {
    queued: "En attente",
    running: "En cours",
    completed: "Terminé",
    failed: "Échec",
    cancelled: "Annulé",
    interrupted: "Suivi interrompu · état externe inconnu",
  };
  return labels[status] || "État inconnu";
}

type Props = {
  projectId?: string;
  projects: readonly ContentProductionProject[];
  projectsReady: boolean;
  onNavigate: (patch: Partial<StudioRoute>, replace?: boolean) => void;
  onOpenProjectManager: () => void;
  projectSelectionControlled?: boolean;
};

export default function ToolsOperationsPanel({ projectId = "", projects, projectsReady, onNavigate, onOpenProjectManager, projectSelectionControlled = false }: Props) {
  const ownerScope = useToolsOwnerScope();
  const dispatch = useAppDispatch();
  const hydrated = useAppSelector(selectToolsHydrated);
  const runs = useAppSelector(selectToolsRuns);
  const { currentData: scriptsData, error: scriptsError, isError: scriptsFailed, isFetching, refetch } = useAgentScriptsQuery(
    { projectId },
    { pollingInterval: 2500, refetchOnFocus: true, refetchOnReconnect: true, skip: !projectId },
  );
  const [cancelRun, cancelState] = useCancelAgentScriptMutation();
  const ownerRuns = useMemo(
    () => runs.filter((run) => run.ownerKey === ownerScope.ownerKey && run.ownerGeneration === ownerScope.ownerGeneration),
    [ownerScope.ownerGeneration, ownerScope.ownerKey, runs],
  );
  const blockingRuns = useMemo(() => ownerRuns
    .filter((run) => !["completed", "failed", "cancelled", "interrupted"].includes(run.status))
    .sort((left, right) => Date.parse(right.updatedAt) - Date.parse(left.updatedAt)), [ownerRuns]);
  const recentRuns = useMemo(() => ownerRuns
    .filter((run) => ["completed", "failed", "cancelled", "interrupted"].includes(run.status)
      && (!projectId || (run.projectId || "") === projectId))
    .sort((left, right) => Date.parse(right.updatedAt) - Date.parse(left.updatedAt))
    .slice(0, 6), [ownerRuns, projectId]);
  const visibleRuns = projectSelectionControlled
    ? [...blockingRuns, ...recentRuns].filter((run) => Boolean(projectId) && (run.projectId || "") === projectId)
    : [...blockingRuns, ...recentRuns];
  const visibleScriptRuns = useMemo(() => (scriptsData?.runs || []).slice(0, 6), [scriptsData?.runs]);
  const totalRuns = visibleRuns.length + visibleScriptRuns.length;

  function acknowledgeOrphanRun(run: ToolRun) {
    const confirmed = window.confirm(
      `Track Content ne peut pas vérifier ni arrêter ce traitement. Cette action marque seulement le suivi local comme interrompu; le service externe peut encore travailler et son résultat reste inconnu. Vérifie les processus associés avant de continuer.\n\nAccepter cet état inconnu et retirer l’opération du blocage de fermeture ?`,
    );
    if (!confirmed) return;
    dispatch(toolRunInterruptionAcknowledged({
      operationId: run.operationId,
      ...ownerScope,
      acknowledgedAt: new Date().toISOString(),
      projectMissing: true,
    }));
  }

  async function cancelScriptRun(run: AgentScriptRun) {
    try {
      await cancelRun({ projectId, runId: run.runId }).unwrap();
    } catch {
      // The live query reports the saved status; a failed cancel is not treated as cancelled.
    }
  }

  return (
    <section className="tools-dashboard-panel tools-operations-panel" aria-labelledby="tools-operations-title">
      <div className="tools-dashboard-panel-heading">
        <div>
          <span className="tools-dashboard-panel-kicker">SUIVI PARTAGÉ · OUTILS ET CLI</span>
          <h2 id="tools-operations-title">Opérations</h2>
        </div>
        <div className="tools-operations-heading-actions">
          <span className="tools-operations-count">{totalRuns}</span>
          <button type="button" className="tools-dashboard-quiet-button" onClick={() => void refetch()} disabled={isFetching || !projectId}>Actualiser</button>
        </div>
      </div>
      {scriptsFailed ? <ToolsQueryError title="Suivi CLI indisponible" message={readableErrorMessage(scriptsError, "Le gestionnaire de scripts ne répond pas.")} isRetrying={isFetching} onRetry={() => void refetch()} /> : null}
      {totalRuns ? (
        <div className="tools-operations-list">
          {visibleRuns.map((run) => (
            (() => {
              const project = projects.find((item) => item.projectId === run.projectId);
              const projectMissing = projectsReady && !project;
              const projectArchived = Boolean(project?.archivedAt);
              const isBlocking = !["completed", "failed", "cancelled", "interrupted"].includes(run.status);
              const projectDescription = project
                ? `${project.title}${projectArchived ? " · archivé" : ""}`
                : projectsReady
                  ? `Projet introuvable · ${run.projectId || "identifiant absent"}`
                  : `Projet ${run.projectId || "sans identifiant"} · vérification en cours`;
              return <article className={"tools-operation-item is-" + run.status} key={run.operationId}>
                <span className="tools-operation-status" aria-hidden="true" />
                <div>
                  <strong>{LABELS[run.toolId] || run.toolId}</strong>
                  <small>{statusLabel(run.status)} · {projectDescription} · projet {run.projectId || "identifiant absent"} · brouillon {run.draftId || "non précisé"} · opération {run.operationId} · {new Date(run.updatedAt).toLocaleString("fr-FR")}</small>
                  {run.nextAction ? <em>{run.nextAction}</em> : null}
                  {run.error ? <em role="alert">{run.error}</em> : null}
                  {run.proof?.persisted === false && !run.error ? <em role="alert">Le résultat n’a pas été enregistré.</em> : null}
                </div>
                {isBlocking && project && !projectArchived ? <button type="button" onClick={() => onNavigate({ environment: "tools", projectId: run.projectId, tool: run.toolId as StudioRoute["tool"] })}>Ouvrir le projet</button> : null}
                {isBlocking && projectArchived && !projectSelectionControlled ? <button type="button" onClick={onOpenProjectManager}>Ouvrir les archives</button> : null}
                {isBlocking && projectMissing ? <button type="button" onClick={() => acknowledgeOrphanRun(run)}>Accepter l’état inconnu…</button> : null}
                {!isBlocking ? <button type="button" aria-label={"Supprimer l’opération " + run.operationId} onClick={() => dispatch(toolRunRemoved({ operationId: run.operationId, ...ownerScope }))}>×</button> : null}
              </article>;
            })()
          ))}
          {visibleScriptRuns.map((run) => {
            const active = run.status === "queued" || run.status === "running";
            const latestOutput = [...run.logs].reverse().find((entry) => entry.stream === "stderr" || entry.stream === "stdout")?.message;
            const status = { queued: "En attente", running: "En cours", completed: "Terminé", failed: "Échec", cancelled: "Annulé" }[run.status];
            return (
              <article className={`tools-operation-item is-${run.status}`} key={run.runId}>
                <span className="tools-operation-status" aria-hidden="true" />
                <div>
                  <strong>{run.scriptId}</strong>
                  <small>CLI · {status} · {new Date(run.completedAt || run.startedAt || run.createdAt).toLocaleString("fr-FR")}</small>
                  {run.error ? <em role="alert">{run.error}</em> : latestOutput ? <em>{latestOutput.slice(0, 180)}</em> : null}
                </div>
                {active ? <button type="button" aria-label={`Annuler l’exécution ${run.scriptId}`} onClick={() => void cancelScriptRun(run)} disabled={cancelState.isLoading}>×</button> : <span aria-hidden="true" />}
              </article>
            );
          })}
        </div>
      ) : (
        <div className="tools-operations-empty" role="status">
          <strong>{hydrated && !isFetching ? "Aucune opération dans ce contexte" : "Chargement du suivi"}</strong>
          <span>Les opérations lancées dans les outils ou par le CLI partagé apparaissent ici et se mettent à jour automatiquement.</span>
        </div>
      )}
    </section>
  );
}
