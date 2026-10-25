"use client";

import { useState } from "react";
import { resetLocalNavigationState } from "../features/production/local-cache-reset";

/**
 * Panneau de maintenance : reprise de navigation de l’onglet courant et
 * commande séparée pour la base D1 Miniflare locale.
 */
export default function LocalResetPanel() {
  const [busy, setBusy] = useState<"navigation" | "">("");
  const [report, setReport] = useState<string>("");

  async function resetNavigation() {
    setBusy("navigation");
    try {
      const result = await resetLocalNavigationState();
      const removed = result.removedSessionStorageKeys.length
        ? `Clés de reprise supprimées : ${result.removedSessionStorageKeys.map((key) => `sessionStorage « ${key} »`).join(", ")}.`
        : "Aucune clé de reprise connue n’était présente.";
      const failures = result.failures.length
        ? ` Résultats non confirmés : ${result.failures.map(({ key, reason }) => `sessionStorage « ${key} » (${reason})`).join("; ")}.`
        : "";
      setReport(`${removed} Brouillons, presets, préférences localStorage et bases IndexedDB préservés.${failures}`);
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
        <strong>Réinitialisation de la navigation</strong>
      </div>
      <p>Cette action oublie uniquement la reprise de navigation de cet onglet, via les deux clés sessionStorage explicitement reconnues. Les brouillons, projets, presets et préférences localStorage, ainsi que toutes les bases IndexedDB, restent intacts.</p>
      <p>La commande D1 séparée cible la base Miniflare locale du dépôt et nécessite l’arrêt du serveur local.</p>
      <div className="visual-variation-actions">
        <button type="button" className="studio-project-secondary-button" onClick={() => void resetNavigation()} disabled={busy !== ""}>
          {busy === "navigation" ? "Réinitialisation…" : "Réinitialiser la navigation de cet onglet"}
        </button>
        <button type="button" className="studio-project-primary-button" onClick={() => void copyDatabaseResetCommand()} disabled={busy !== ""}>
          Copier la commande de reset D1
        </button>
      </div>
      {report ? <p className="visual-variation-message" role="status">{report}</p> : null}
    </section>
  );
}
