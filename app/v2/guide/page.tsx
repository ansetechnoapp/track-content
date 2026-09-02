import { requireChatGPTUser } from "../../chatgpt-auth";
export const dynamic = "force-dynamic";
export default async function ProductionGuide() {
  await requireChatGPTUser("/v2/guide");
  return (
    <main className="live-deck">
      <header className="live-deck-header">
        <div>
          <p>MODE D’EMPLOI · 0 €</p>
          <h1>Un dossier, trois espaces.</h1>
        </div>
        <a href="/v2/analyse-cto">Analyse et décisions CTO</a>
      </header>
      <section className="live-card">
        <h2>Le parcours</h2>
        <ol>
          <li>
            <a href="/v3">Arbre de pensée</a> : formule l’idée, conserve les
            sources et choisis une variante. « Préparer dans le Studio » crée
            son projet, ou relie un projet existant sans remplacer son contenu.
          </li>
          <li>
            <a href="/v2">Studio</a> : travaille le brief, les droits, le
            scénario et les étapes. Chaque étape utilise les données réelles du
            dossier.
          </li>
          <li>
            <a href="/v2/dola">Deck</a> : ajoute les scènes, importe les images
            originales et rédige les prompts détaillés. Prépare un essai,
            récupère l’image et le prompt depuis cette interface, puis génère
            manuellement dans le service gratuit choisi.
          </li>
          <li>
            Importe le clip dans son essai. Lis le fichier, compare deux
            résultats et motive une acceptation, un rejet ou un nouvel essai.
            Une image, un nom de fichier ou une génération déclarée ne suffit
            pas à valider un clip.
          </li>
          <li>
            Télécharge le pack des clips acceptés et monte dans CapCut. Le pack
            inclut les fichiers, l’ordre des scènes, les prompts et le manifeste
            ; ce n’est pas un fichier projet CapCut.
          </li>
          <li>
            Importe l’export final de CapCut, confirme les contrôles qualité
            dans le Studio puis renseigne l’URL publiée. Note ce qui a été
            appris dans le Deck : cela revient dans l’idée d’origine.
          </li>
        </ol>
      </section>
      <section className="live-card">
        <h2>Ce qui se met à jour</h2>
        <p>
          Scènes, prompts, essais, fichiers, décisions et apprentissages
          appartiennent au projet. Les trois interfaces les lisent dans le même
          registre ; les onglets s’avertissent lorsqu’une sauvegarde est
          terminée.
        </p>
        <p>
          Le transfert conserve une photographie de la variante à sa révision
          d’origine. Modifier une idée ne remplace jamais automatiquement un
          brief déjà travaillé. Crée une autre variante pour une nouvelle
          production.
        </p>
        <p>
          Chaque essai garde son prompt exact et ses entrées. Modifier une
          image, un prompt, une scène, le script ou le format rend les essais
          concernés anciens. Ils restent visibles ; il faut un nouvel essai pour
          accepter la nouvelle version. Modifier les clips retenus rend aussi le
          montage final ancien.
        </p>
        <p>
          Les liens du graphe organisent le travail visuellement. Ils ne lancent
          aucune tâche, ne changent aucun droit et ne contournent pas les
          conditions de validation.
        </p>
      </section>
      <section className="live-card">
        <h2>Sauvegarder et récupérer</h2>
        <p>
          Le badge « Enregistré dans D1 » signifie que le serveur a confirmé la
          révision. En développement, D1 est une base sur cette machine ; ce
          badge ne signifie pas sauvegarde en ligne. Les brouillons de texte
          sont conservés dans IndexedDB pour le compte reconnu.
        </p>
        <p>
          Si le serveur devient indisponible après ouverture, continue à
          travailler sur les textes sans fermer la page. Les imports,
          validations et exports attendent le serveur. Une réouverture complète
          nécessite que le serveur reconnaisse le compte avant de récupérer les
          brouillons.
        </p>
        <p>
          Deux changements sur des champs différents sont fusionnés. Deux
          changements sur le même champ ouvrent une comparaison : choisis les
          champs à garder ; aucune écriture ne passe silencieusement au-dessus
          de l’autre. Télécharge le JSON des dossiers et brouillons si la
          sauvegarde reste bloquée.
        </p>
        <p>
          Avant une session importante et après les générations, télécharge le
          ZIP complet du Deck et conserve une copie hors de cet ordinateur (un
          support que tu possèdes déjà convient). La restauration crée un
          nouveau projet et une copie de son idée. Le JSON de secours contient
          les textes et références, pas les octets des médias.
        </p>
        <p>
          Limites actuelles : 256 Mo par fichier, 512 Mo par archive et 1,5 Mo
          de métadonnées par projet. Les anciennes tentatives et décisions ne
          sont pas supprimées. Cette borne laisse une marge sous la limite
          technique de ligne de la base (
          <a href="https://developers.cloudflare.com/d1/platform/limits/">
            documentation D1
          </a>
          ). Vingt révisions de sauvegarde sont conservées par le serveur ;
          elles ne remplacent pas les ZIP.
        </p>
      </section>
      <section className="live-card">
        <h2>Confidentialité et limites assumées</h2>
        <p>
          Aucun paiement, carte bancaire, stockage cloud payant, automatisation
          de fournisseur ou publication automatique n’a été ajouté. Les médias
          restent sur cette machine et sont servis par les routes privées du
          projet. Le service de fichiers refuse les appels directs d’une page
          web externe.
        </p>
        <p>
          Les états de connexion et les crédits des fournisseurs ne sont pas
          vérifiables sans intégration autorisée. Le Deck conserve uniquement
          tes déclarations. Arrête immédiatement si un service réclame un
          paiement.
        </p>
        <p>
          Cette livraison ne synchronise pas les fichiers entre plusieurs
          ordinateurs. Les archives transportent un projet ; elles ne fusionnent
          pas deux copies. Les autres modules historiques V1, voix, captures et
          Control Room restent des outils distincts : aucune synchronisation non
          vérifiée n’est annoncée.
        </p>
      </section>
    </main>
  );
}
