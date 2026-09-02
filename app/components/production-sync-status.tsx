"use client";
import {
  productionWorkspace,
  useProductionWorkspace,
  downloadTextFile,
} from "../features/production/workspace-store";

export default function ProductionSyncStatus() {
  const state = useProductionWorkspace();
  const labels = {
    loading: "Ouverture de la base…",
    synced: "Enregistré dans D1",
    saving: "Modifications en cours de sauvegarde…",
    offline: "Sauvegarde en attente",
    conflict: "Versions à comparer",
  };
  return (
    <section
      className="production-sync-panel"
      aria-label="Sauvegarde du dossier"
    >
      <div>
        <strong role="status">{labels[state.phase]}</strong>
        <span>
          {state.pending
            ? ` · ${state.pending} dossier(s) en attente`
            : " · données communes aux trois espaces"}
        </span>{" "}
        · <a href="/v2/guide">Guide et sauvegardes</a>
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
    </section>
  );
}
