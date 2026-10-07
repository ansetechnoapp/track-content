"use client";

import { useMemo } from "react";
import { selectToolsHydrated, selectToolsRuns, toolRunRemoved } from "../store/tools-slice";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import type { ToolRun } from "../domain/tools-workspace";
import type { AgentScriptRun } from "../domain/agent-scripts";
import { useAgentScriptsQuery, useCancelAgentScriptMutation } from "../store/api";
import { readableErrorMessage } from "../domain/errors";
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
  vectorize: "Vectoriser",
  scripts: "Scripts agents",
  dossiers: "Dossiers et prompts",
  media: "Classification des médias",
};

function statusLabel(status: ToolRun["status"]): string {
  return {
    queued: "En attente",
    running: "En cours",
    completed: "Terminé",
    failed: "Échec",
    cancelled: "Annulé",
  }[status];
}

export default function ToolsOperationsPanel({ projectId = "" }: { projectId?: string }) {
  const dispatch = useAppDispatch();
  const hydrated = useAppSelector(selectToolsHydrated);
  const runs = useAppSelector(selectToolsRuns);
  const { currentData: scriptsData, error: scriptsError, isError: scriptsFailed, isFetching, refetch } = useAgentScriptsQuery(
    { projectId },
    { pollingInterval: 2500, refetchOnFocus: true, refetchOnReconnect: true, skip: !projectId },
  );
  const [cancelRun, cancelState] = useCancelAgentScriptMutation();
  const visibleRuns = useMemo(
    () => runs.filter((run) => (run.projectId || "") === (projectId || "")).slice(0, 6),
    [projectId, runs],
  );
  const visibleScriptRuns = useMemo(() => (scriptsData?.runs || []).slice(0, 6), [scriptsData?.runs]);
  const totalRuns = visibleRuns.length + visibleScriptRuns.length;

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
            <article className={"tools-operation-item is-" + run.status} key={run.operationId}>
              <span className="tools-operation-status" aria-hidden="true" />
              <div>
                <strong>{LABELS[run.toolId]}</strong>
                <small>{statusLabel(run.status)} · {new Date(run.updatedAt).toLocaleString("fr-FR")}</small>
                {run.nextAction ? <em>{run.nextAction}</em> : null}
                {run.error ? <em role="alert">{run.error}</em> : null}
                {run.proof?.persisted === false && !run.error ? <em role="alert">Le résultat n’a pas été enregistré.</em> : null}
              </div>
              <button type="button" aria-label={"Supprimer l’opération " + run.operationId} onClick={() => dispatch(toolRunRemoved(run.operationId))}>×</button>
            </article>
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
