"use client";

import { useEffect } from "react";
import Link from "next/link";

export default function ApplicationError({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  useEffect(() => {
    console.error("Track Content route error", error.digest ?? "No error digest available");
  }, [error]);

  return (
    <main className="application-error">
      <section className="application-error-card" role="alert" aria-live="assertive">
        <span className="application-error-kicker">TRACK CONTENT · RÉCUPÉRATION</span>
        <h1>Cette page a rencontré un problème.</h1>
        <p>
          Les données déjà enregistrées restent conservées. Les changements uniquement en mémoire
          peuvent devoir être saisis à nouveau.
        </p>
        <div className="application-error-actions">
          <button type="button" onClick={reset}>
            Réessayer
          </button>
          <Link href="/tools">Retourner aux outils</Link>
        </div>
        {error.digest ? <small>Référence : {error.digest}</small> : null}
      </section>
    </main>
  );
}
