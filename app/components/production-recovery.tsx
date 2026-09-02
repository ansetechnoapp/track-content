"use client";
import { useState } from "react";
import {
  productionWorkspace,
  downloadTextFile,
} from "../features/production/workspace-store";
export default function ProductionRecovery({
  projectId,
}: {
  projectId: string;
}) {
  const [file, setFile] = useState<File | null>(null),
    [busy, setBusy] = useState(false),
    [notice, setNotice] = useState(""),
    [revisions, setRevisions] = useState<
      Array<{ revision: number; createdAt: string }>
    >([]);
  async function run(fn: () => Promise<void>) {
    setBusy(true);
    setNotice("");
    try {
      await fn();
    } catch (e) {
      setNotice(e instanceof Error ? e.message : "Récupération impossible.");
    } finally {
      setBusy(false);
    }
  }
  async function restore() {
    if (!file) return;
    const text = await file.text();
    JSON.parse(text);
    const r = await fetch("/api/content-production/restore-text", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: text,
    });
    const b = (await r.json()) as {
      error?: string;
      projects: unknown[];
      trees: unknown[];
    };
    if (!r.ok) throw new Error(b.error);
    await productionWorkspace.refresh();
    setNotice(
      `${b.projects.length} projet(s), ${b.trees.length} idée(s) restaurés dans de nouvelles copies. Les fichiers restent à réimporter ; aucune validation n’a été inventée.`,
    );
  }
  async function history() {
    const r = await fetch(
      `/api/content-production/projects/${projectId}/history`,
    );
    const b = (await r.json()) as {
      revisions: typeof revisions;
      error?: string;
    };
    if (!r.ok) throw new Error(b.error);
    setRevisions(b.revisions);
  }
  async function snapshot(revision: number) {
    const r = await fetch(
      `/api/content-production/projects/${projectId}/history?revision=${revision}`,
    );
    const b = (await r.json()) as { project: unknown; error?: string };
    if (!r.ok) throw new Error(b.error);
    downloadTextFile(
      `${projectId}-revision-${revision}.json`,
      JSON.stringify(b, null, 2),
    );
  }
  return (
    <details className="live-card">
      <summary>Secours : textes, brouillons et révisions précédentes</summary>
      <p>
        Le ZIP complet reste le choix recommandé. Cette récupération JSON crée
        des copies de textes, sans restaurer les fichiers ni activer les
        anciennes validations. Les références aux images peuvent manquer sur un
        autre ordinateur.
      </p>
      <label>
        JSON de secours
        <input
          type="file"
          accept=".json"
          onChange={(e) => setFile(e.target.files?.[0] ?? null)}
        />
      </label>
      <button disabled={busy || !file} onClick={() => void run(restore)}>
        Restaurer les textes dans de nouvelles copies
      </button>
      <h3>Révisions de ce projet</h3>
      <button disabled={busy} onClick={() => void run(history)}>
        Afficher les révisions conservées
      </button>
      <ul>
        {revisions.map((r) => (
          <li key={r.revision}>
            <button
              disabled={busy}
              onClick={() => void run(() => snapshot(r.revision))}
            >
              Télécharger la révision {r.revision}
            </button>{" "}
            · {new Date(r.createdAt).toLocaleString("fr-FR")}
          </li>
        ))}
      </ul>
      <p role="status">{notice}</p>
    </details>
  );
}
