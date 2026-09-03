"use client";

export default function ProductionGuideContent() {
  return (
    <section className="live-deck studio-guide-content" aria-label="Mode d’emploi du parcours de production">
      <header className="live-deck-header">
        <div>
          <p>MODE D’EMPLOI · 0 €</p>
          <h1>Un dossier, cinq environnements.</h1>
          <span>Un même projet traverse l’idée, la production, la vérification, le motion et l’atlas.</span>
        </div>
      </header>
      <section className="live-card">
        <h2>Le parcours</h2>
        <ol>
          <li>Formule l’idée, conserve les sources et choisis une variante dans l’environnement Idée.</li>
          <li>Travaille le brief, les droits, le scénario et les étapes dans Production.</li>
          <li>Prépare les scènes, récupère les images et prompts depuis l’interface, puis génère manuellement dans le service gratuit choisi.</li>
          <li>Importe les clips, compare les résultats et motive chaque validation humaine dans Opérations.</li>
          <li>Télécharge le pack des clips acceptés et réalise le montage final uniquement dans CapCut.</li>
          <li>Renseigne le résultat publié et note ce qui a été appris afin de le renvoyer vers l’idée d’origine.</li>
        </ol>
      </section>
      <section className="live-card">
        <h2>Ce qui est partagé</h2>
        <p>Scènes, prompts, essais, fichiers, décisions et apprentissages appartiennent au projet actif. Idée, Production et Opérations les lisent dans le même registre D1 ; Motion et Atlas conservent leurs réglages dans un stockage local séparé par projet.</p>
        <p>Le transfert conserve la variante à sa révision d’origine. Modifier une idée ne remplace jamais automatiquement un brief déjà travaillé ; une nouvelle variante crée une nouvelle production.</p>
      </section>
      <section className="live-card">
        <h2>Sauvegarder et récupérer</h2>
        <p>Le badge « Enregistré dans D1 » signifie que le serveur a confirmé la révision. Les ZIP complets, les exports JSON/Markdown et la restauration restent disponibles depuis l’environnement Opérations.</p>
        <p>Deux modifications sur des champs différents peuvent être fusionnées. Un conflit sur le même champ reste visible et doit être arbitré explicitement.</p>
      </section>
      <section className="live-card">
        <h2>Limites assumées</h2>
        <p>Aucun paiement, carte bancaire, stockage cloud payant, automatisation de fournisseur ou publication automatique n’est ajouté. Les médias restent sur cette machine et le montage reste manuel dans CapCut.</p>
      </section>
    </section>
  );
}
