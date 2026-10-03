"use client";

import { useMemo } from "react";
import { selectToolsHydrated, selectToolsRuns, toolRunRemoved } from "../store/tools-slice";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import type { ToolRun } from "../domain/tools-workspace";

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
  const visibleRuns = useMemo(
    () => runs.filter((run) => (run.projectId || "") === (projectId || "")).slice(0, 6),
    [projectId, runs],
  );

  return (
    <section className="tools-dashboard-panel tools-operations-panel" aria-labelledby="tools-operations-title">
      <div className="tools-dashboard-panel-heading">
        <div>
          <span className="tools-dashboard-panel-kicker">JOURNAL INDÉPENDANT</span>
          <h2 id="tools-operations-title">Opérations</h2>
        </div>
        <span className="tools-operations-count">{visibleRuns.length}</span>
      </div>
      {visibleRuns.length ? (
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
        </div>
      ) : (
        <div className="tools-operations-empty" role="status">
          <strong>{hydrated ? "Aucune opération dans ce contexte" : "Chargement du journal"}</strong>
          <span>Chaque outil peut démarrer, échouer ou être supprimé sans casser les autres.</span>
        </div>
      )}
    </section>
  );
}
