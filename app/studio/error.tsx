"use client";

import { useEffect } from "react";

export default function StudioError({
  error,
  reset,
}: {
  error: Error & { digest?: string };
  reset: () => void;
}) {
  useEffect(() => {
    console.error("Studio environment error", error);
  }, [error]);

  return (
    <main className="studio-error">
      <section className="studio-error-card" role="alert">
        <span className="studio-error-kicker">STUDIO · RÉCUPÉRATION</span>
        <h1>Un environnement n’a pas pu s’ouvrir.</h1>
        <p>Le projet et ses sauvegardes sont conservés. Tu peux relancer l’interface sans perdre les données enregistrées.</p>
        <button type="button" onClick={reset}>Réessayer</button>
        {error.digest ? <small>Référence : {error.digest}</small> : null}
      </section>
    </main>
  );
}
