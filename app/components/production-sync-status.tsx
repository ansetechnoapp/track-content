"use client";
import {
  productionWorkspace,
  useProductionWorkspace,
  downloadTextFile,
} from "../features/production/workspace-store";
import type { StudioRoute } from "../features/studio/studio-session";

export default function ProductionSyncStatus({ onNavigate, compact = false }: { onNavigate?: (next: Partial<StudioRoute>) => void; compact?: boolean } = {}) {
  const state = useProductionWorkspace();
  const labels = {
    loading: "Ouverture de la base…",
    synced: "Enregistré dans D1",
    saving: "Modifications en cours de sauvegarde…",
    offline: "Sauvegarde en attente",
    conflict: "Versions à comparer",
  };
  const content = (
    <>
      <div>
        <strong role="status">{labels[state.phase]}</strong>
        <span>
          {state.pending
            ? ` · ${state.pending} dossier(s) en attente`
            : " · données communes aux trois espaces"}
        </span>{" "}
        · {onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "tools", tool: "guide" })}>Guide et sauvegardes</button> : <a href="/v2/guide">Guide et sauvegardes</a>}
      </div>
      {state.error ? <p role="alert">{state.error}</p> : null}
      {state.cacheError ? <p role="alert">{state.cacheError}</p> : null}
      {state.migrationNote ? <p>{state.migrationNote}</p> : null}
      <div className="production-sync-actions">
        <button type="button" onClick={() => void productionWorkspace.retry()}>
          Actualiser / réessayer
        </button>
        <button
          type="button"
          onClick={() =>
            downloadTextFile(
              "sauvegarde-dossiers-et-brouillons.json",
              productionWorkspace.recovery(),
            )
          }
        >
          Sauvegarder les dossiers et brouillons
        </button>
        <small>
          Ce JSON conserve les textes et liens. Le pack complet avec médias se
          télécharge depuis le Deck.
        </small>
      </div>
      {Object.entries(state.conflicts).map(([k, conflict]) => (
        <details key={k} open>
          <summary>Conflit · {conflict.draft.id}</summary>
          {conflict.fields.map((f) => (
            <div className="production-conflict-field" key={f.path}>
              <strong>{f.path}</strong>
              <pre>
                Mon changement : {JSON.stringify(f.local)}
                {"\n"}Autre version : {JSON.stringify(f.remote)}
              </pre>
            </div>
          ))}
          <p>
            Les champs sans conflit sont fusionnés automatiquement. Ce choix ne
            concerne que les champs affichés.
          </p>
          <button
            type="button"
            onClick={() => void productionWorkspace.resolveConflict(k, "local")}
          >
            Garder mes champs en conflit
          </button>
          <button
            type="button"
            onClick={() =>
              void productionWorkspace.resolveConflict(k, "remote")
            }
          >
            Garder les champs de l’autre version
          </button>
        </details>
      ))}
    </>
  );
  if (compact) {
    return (
      <details className="studio-sync-center" open={Boolean(state.error || state.cacheError || Object.keys(state.conflicts).length)}>
        <summary aria-label="Ouvrir le centre de sauvegarde">
          <span className={`studio-sync-dot studio-sync-${state.phase}`} aria-hidden="true" />
          <strong>{labels[state.phase]}</strong>
          <small>{state.pending ? `${state.pending} en attente` : "Données communes"}</small>
          <span aria-hidden="true">⌄</span>
        </summary>
        <section className="production-sync-panel studio-sync-panel-content" aria-label="Sauvegarde du dossier">
          {content}
        </section>
      </details>
    );
  }
  return <section className="production-sync-panel" aria-label="Sauvegarde du dossier">{content}</section>;
}
