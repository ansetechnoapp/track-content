"use client";

import { readableErrorMessage } from "../domain/errors";
import { useToolsHealthQuery } from "../store/api";
import ToolsQueryError from "./tools-query-error";

export default function ToolsHealthPanel() {
  const { currentData: data, error, isError, isFetching, isLoading, refetch } = useToolsHealthQuery(undefined, {
    pollingInterval: 30_000,
    refetchOnFocus: true,
  });
  const services = data?.services || [];
  const queryError = readableErrorMessage(error, "Le contrôle des services locaux a échoué.");
  return (
    <section className="tools-dashboard-panel tools-health-panel" aria-labelledby="tools-health-title">
      <div className="tools-dashboard-panel-heading">
        <div>
          <span className="tools-dashboard-panel-kicker">PRÉPARATION LOCALE</span>
          <h2 id="tools-health-title">État des services</h2>
        </div>
        <button type="button" className="tools-dashboard-quiet-button" onClick={() => void refetch()} disabled={isFetching}>
          {isFetching ? "Contrôle…" : "Actualiser"}
        </button>
      </div>
      {isError && data ? <ToolsQueryError
        title="Actualisation du statut impossible"
        message={`Les derniers états connus restent affichés. ${queryError}`}
        isRetrying={isFetching}
        onRetry={() => void refetch()}
      /> : null}
      <div className="tools-health-grid">
        {services.length ? services.map((service) => (
          <div className={"tools-health-item " + (service.ready ? "is-ready" : "is-warning")} key={service.id}>
            <span className="tools-health-dot" aria-hidden="true" />
            <div><strong>{service.label}</strong><small>{service.detail}{service.activeJobs ? " · " + service.activeJobs + " opération en cours" : ""}</small></div>
          </div>
        )) : isError ? (
          <ToolsQueryError
            title="Contrôle des services indisponible"
            message={queryError}
            isRetrying={isFetching}
            onRetry={() => void refetch()}
          />
        ) : (
          <div className="tools-health-empty" role="status">
            <strong>{data ? "Aucun service prêt" : isLoading || isFetching ? "Contrôle en cours" : "État en attente"}</strong>
            <span>{data ? "Lance le projet avec pnpm run dev pour activer les traitements locaux." : "Les services FFmpeg et voix sont vérifiés localement."}</span>
          </div>
        )}
      </div>
      <p className={"tools-health-summary " + (data?.ready ? "is-ready" : "")}>
        <span aria-hidden="true">{data?.ready ? "✓" : "!"}</span>
        {data?.ready
          ? "Les traitements locaux sont disponibles."
          : isError && !data
            ? "Le contrôle a échoué; actualise-le pour obtenir un état fiable."
            : "Les résultats déjà enregistrés restent accessibles même si un service est arrêté."}
      </p>
    </section>
  );
}
