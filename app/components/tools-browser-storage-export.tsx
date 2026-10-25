"use client";

import { useState } from "react";
import { createBrowserStorageExport } from "../features/production/browser-storage-export";

export default function ToolsBrowserStorageExport() {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  async function exportStorage() {
    setBusy(true);
    setMessage("");
    setError("");
    try {
      const result = await createBrowserStorageExport();
      const url = URL.createObjectURL(result.blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = `track-content-browser-export-${new Date().toISOString().replaceAll(":", "-")}.json`;
      link.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      setMessage(`Export téléchargé · ${result.keyCount} clés localStorage · ${result.databaseCount} base(s) IndexedDB · ${result.recordCount} enregistrements.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "L’export local a échoué.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <section aria-label="Export unique du stockage navigateur" style={{ margin: "12px 0", padding: 14, border: "1px solid rgba(120, 136, 170, .35)", borderRadius: 12 }}>
      <strong>Préparer l’import vers Track Content Desktop</strong>
      <p style={{ margin: "6px 0 10px" }}>Depuis l’ancien poste, télécharge une copie des clés localStorage Track Content et des bases IndexedDB, jusqu’à 512 Mio. Les données source restent intactes.</p>
      <button type="button" onClick={() => void exportStorage()} disabled={busy}>
        {busy ? "Lecture du stockage local…" : "Exporter les données locales pour Desktop"}
      </button>
      {message ? <p role="status">{message}</p> : null}
      {error ? <p role="alert">{error}</p> : null}
    </section>
  );
}
