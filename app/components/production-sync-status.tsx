"use client";

import { useEffect, useRef, useState } from "react";
import { downloadTextFile } from "../features/production/workspace-store";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { createWorkspaceRecovery, resolveWorkspaceConflict, retryWorkspace } from "../store/workspace-thunks";

type SyncTone =
  | "loading"
  | "synced"
  | "saving"
  | "warning"
  | "offline"
  | "conflict";

export default function ProductionSyncStatus({
  compact = false,
  inline = false,
}: {
  compact?: boolean;
  inline?: boolean;
} = {}) {
  const dispatch = useAppDispatch();
  const state = useAppSelector((root) => root.workspace);
  const conflictCount = Object.keys(state.conflicts).length;
  const hasRemoteIssue = Boolean(state.error) || state.phase === "offline";
  const hasCacheIssue = Boolean(state.cacheError);
  const [expanded, setExpanded] = useState(false);
  const [recoveryNotice, setRecoveryNotice] = useState("");
  const [downloadingRecovery, setDownloadingRecovery] = useState(false);
  const previousCacheError = useRef(state.cacheError);
  const panelOpen = expanded || conflictCount > 0;

  async function downloadRecovery() {
    setDownloadingRecovery(true);
    try {
      const recovery = await dispatch(createWorkspaceRecovery()).unwrap();
      downloadTextFile("sauvegarde-dossiers-et-brouillons.json", recovery);
    } finally {
      setDownloadingRecovery(false);
    }
  }

  useEffect(() => {
    const cacheWasUnavailable = Boolean(previousCacheError.current);
    previousCacheError.current = state.cacheError;
    if (!cacheWasUnavailable || state.cacheError) return;
    const showTimer = window.setTimeout(
      () => setRecoveryNotice("Copie locale rétablie automatiquement."),
      0,
    );
    const hideTimer = window.setTimeout(() => setRecoveryNotice(""), 4500);
    return () => {
      window.clearTimeout(showTimer);
      window.clearTimeout(hideTimer);
    };
  }, [state.cacheError]);

  let tone: SyncTone = state.phase;
  let title = "Données D1 synchronisées";
  let summaryDetail = state.pending
    ? `${state.pending} en attente`
    : "Aucune action";
  let explanation =
    "Tes données sont synchronisées. Tu peux continuer à travailler normalement.";

  if (conflictCount) {
    tone = "conflict";
    title = "Conflit à résoudre";
    summaryDetail = `${conflictCount} choix requis`;
    explanation =
      "Deux versions ont modifié les mêmes champs. Choisis celle à conserver ci-dessous.";
  } else if (hasRemoteIssue) {
    tone = "offline";
    title = "Synchronisation à rétablir";
    summaryDetail = state.pending
      ? `${state.pending} en attente`
      : "Nouvel essai automatique";
    explanation =
      "Tes modifications locales sont conservées. L’application réessaiera au retour de la connexion.";
  } else if (hasCacheIssue && state.cacheRepairing) {
    tone = "warning";
    title = "Copie locale en réparation";
    summaryDetail = "D1 déjà synchronisée";
    explanation =
      "Tu peux continuer à travailler. Une nouvelle tentative de sauvegarde dans ce navigateur est en cours.";
  } else if (hasCacheIssue) {
    tone = "warning";
    title = "Copie locale limitée";
    summaryDetail = "D1 déjà synchronisée";
    explanation = state.cacheError.includes("autre onglet")
      ? "Ferme l’ancien onglet Track Content Studio, puis relance la réparation. Tes données D1 restent disponibles."
      : "Le navigateur refuse la copie locale. Tes données D1 restent disponibles et tu peux télécharger une copie de secours.";
  } else if (state.phase === "loading") {
    tone = "loading";
    title = "Ouverture des données…";
    summaryDetail = "Connexion à D1";
    explanation = "Le studio récupère les données communes aux trois espaces.";
  } else if (state.phase === "saving") {
    tone = "saving";
    title = "Sauvegarde en cours…";
    summaryDetail = state.pending
      ? `${state.pending} en attente`
      : "Envoi à D1";
    explanation = "Tes changements sont enregistrés automatiquement.";
  }

  const technicalMessages = [state.error, state.cacheError].filter(Boolean);
  const content = (
    <>
      <div
        className={`production-sync-overview production-sync-overview-${tone}`}
      >
        <span className="production-sync-overview-icon" aria-hidden="true">
          {tone === "synced"
            ? "✓"
            : tone === "conflict"
              ? "!"
              : tone === "warning"
                ? "↻"
                : "•"}
        </span>
        <div>
          <strong role="status">{title}</strong>
          <p>{explanation}</p>
        </div>
      </div>

      {state.migrationNote ? (
        <p className="production-sync-note">{state.migrationNote}</p>
      ) : null}

      {technicalMessages.length ? (
        <details className="production-sync-technical">
          <summary>Détail technique</summary>
          {technicalMessages.map((message) => (
            <p key={message}>{message}</p>
          ))}
        </details>
      ) : null}

      <div className="production-sync-actions">
        {hasRemoteIssue || hasCacheIssue ? (
          <button
            className="production-sync-primary"
            type="button"
            onClick={() => void dispatch(retryWorkspace())}
          >
            Réessayer maintenant
          </button>
        ) : null}
        <button
          type="button"
          onClick={() => void downloadRecovery()}
          disabled={downloadingRecovery}
        >
          {downloadingRecovery ? "Préparation…" : "Télécharger une copie de secours"}
        </button>
        <small>
          La copie JSON contient les textes et les liens. Les médias restent
          dans le studio.
        </small>
      </div>

      {Object.entries(state.conflicts).map(([key, conflict]) => (
        <details className="production-sync-conflict" key={key} open>
          <summary>Conflit · {conflict.draft.id}</summary>
          {conflict.fields.map((field) => (
            <div className="production-conflict-field" key={field.path}>
              <strong>{field.path}</strong>
              <pre>
                Mon changement : {JSON.stringify(field.local)}
                {"\n"}Autre version : {JSON.stringify(field.remote)}
              </pre>
            </div>
          ))}
          <p>
            Les champs sans conflit sont fusionnés automatiquement. Ce choix ne
            concerne que les champs affichés.
          </p>
          <button
            type="button"
            onClick={() =>
              void dispatch(resolveWorkspaceConflict({ key, preference: "local" }))
            }
          >
            Garder mes champs en conflit
          </button>
          <button
            type="button"
            onClick={() =>
              void dispatch(resolveWorkspaceConflict({ key, preference: "remote" }))
            }
          >
            Garder les champs de l’autre version
          </button>
        </details>
      ))}

      {recoveryNotice ? (
        <div className="studio-sync-toast" role="status">
          ✓ {recoveryNotice}
        </div>
      ) : null}
    </>
  );

  if (compact) {
    return (
      <details
        className={`studio-sync-center studio-sync-state-${tone} ${
          inline ? "studio-sync-inline" : ""
        }`}
        open={panelOpen}
        onToggle={(event) => setExpanded(event.currentTarget.open)}
      >
        <summary aria-label={`${title}. Ouvrir le centre de sauvegarde`}>
          <span
            className={`studio-sync-dot studio-sync-${tone}`}
            aria-hidden="true"
          />
          <strong>{title}</strong>
          <small>{summaryDetail}</small>
          <span aria-hidden="true">⌄</span>
        </summary>
        <section
          className="production-sync-panel studio-sync-panel-content"
          aria-label="État des sauvegardes"
        >
          {content}
        </section>
      </details>
    );
  }

  return (
    <section className="production-sync-panel" aria-label="État des sauvegardes">
      {content}
    </section>
  );
}
