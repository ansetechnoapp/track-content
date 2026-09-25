"use client";

import { useState } from "react";
import { resetLocalAppCaches, knownTrackContentStorageKeys } from "../features/production/local-cache-reset";

/**
 * Panneau de réinitialisation locale : D1 Miniflare via le script garde-fou
 * et caches applicatifs navigateur (IndexedDB, localStorage, sessionStorage
 * Track Content uniquement).
 */
export default function LocalResetPanel() {
  const [busy, setBusy] = useState<"caches" | "">("");
  const [report, setReport] = useState<string>("");

  async function resetCaches() {
    setBusy("caches");
    try {
      const known = knownTrackContentStorageKeys();
      const result = await resetLocalAppCaches();
      setReport(
        `Caches effacés : ${result.indexedDbDeleted.length} base(s) IndexedDB · ${known.local.length} clé(s) localStorage · ${known.session.length} clé(s) sessionStorage.`
        + (result.skipped.length ? ` Ignorés : ${result.skipped.join(", ")}.` : " Recharge la page pour repartir de zéro."),
      );
    } finally {
      setBusy("");
    }
  }

  async function copyDatabaseResetCommand() {
    try {
      await navigator.clipboard.writeText("pnpm db:reset:local");
      setReport("Commande copiée. Arrête le serveur local, exécute `pnpm db:reset:local`, puis relance `pnpm dev`.");
    } catch {
      setReport("Exécute `pnpm db:reset:local` depuis la racine du projet après avoir arrêté le serveur local.");
    }
  }

  return (
    <section className="local-reset-panel" aria-label="Réinitialisation locale">
      <div className="visual-variation-panel-title">
        <span>MAINTENANCE · LOCAL</span>
        <strong>Réinitialisation locale</strong>
      </div>
      <p>Le reset D1 cible uniquement la base Miniflare locale du dépôt, avec garde-fou de chemin. Les caches navigateur effacent uniquement les clés Track Content.</p>
      <div className="visual-variation-actions">
        <button type="button" className="studio-project-secondary-button" onClick={() => void resetCaches()} disabled={busy !== ""}>
          {busy === "caches" ? "Effacement…" : "Réinitialiser les caches locaux"}
        </button>
        <button type="button" className="studio-project-primary-button" onClick={() => void copyDatabaseResetCommand()} disabled={busy !== ""}>
          Copier la commande de reset D1
        </button>
      </div>
      {report ? <p className="visual-variation-message" role="status">{report}</p> : null}
    </section>
  );
}
