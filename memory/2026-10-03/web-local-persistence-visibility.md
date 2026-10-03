# Visibilité des erreurs de persistance et protection des brouillons

## Contexte

Le 3 octobre 2026, revue QA du client web pendant la migration des outils vers Track Content Desktop. L’UI enregistrait certains échecs localStorage/IndexedDB dans Redux sans les afficher, et le flux Idea Draft acceptait des réponses asynchrones devenues obsolètes.

## Faits observés et causes confirmées

- Les erreurs de persistance Redux n’avaient pas de consommateur UI. Les erreurs de lecture, écriture ou suppression pouvaient donc rester invisibles.
- Les réponses PATCH/POST Idea Draft pouvaient remplacer l’édition la plus récente; un 409 retardé construisait le conflit depuis un document antérieur. La phase finale de `flush` pouvait également afficher `synced` avec des requêtes toujours en attente.
- Le repli hors ligne avalait les erreurs de lecture IndexedDB et ne distinguait pas une copie absente d’une copie illisible. Un parseur de cache non protégé pouvait faire traiter une erreur locale comme une panne D1.
- `enqueue()` avalait l’échec d’écriture des snapshots sans l’exposer.
- Le premier test d’intégration est resté actif, car son faux `fetch` répondait avec `{ ownerKey, drafts }` aussi aux requêtes PATCH qu’aux GET. `flushOne` recevait alors une réponse sans `draft`, gardait la requête en attente et activait la nouvelle tentative périodique. Le test ne vidait pas la file avant la fin. Le faux serveur distingue désormais GET/PATCH, le test attend le flush et termine sans timer résiduel.
- Le premier ESLint direct a dépassé le délai local de 60 secondes sans diagnostic; la commande canonique `pnpm exec eslint` a ensuite terminé avec le code 0.

## Résolution

- Ajout d’un panneau accessible `LocalPersistenceStatus` dans le shell. Il affiche clé, opération, erreur et conséquence probable : une lecture peut laisser des données persistées non chargées; une suppression non confirmée peut réapparaître au prochain chargement; une écriture reste non confirmée.
- Ajout de relances idempotentes fondées sur l’état Redux courant pour les préférences, thèmes, templates, Tools non vides et snapshots projet. Les lectures relancent uniquement leur hydrateur si aucun write échoué/en attente ne serait remplacé; les suppressions projet sont rejouées comme resets idempotents. Les opérations sans action sûre, notamment la réécriture de Tools vide et les clés inconnues, restent sans bouton.
- Le rejet `syncToolMediaCatalog` est visible par projet et offre un retry explicite. L’erreur reste locale à l’interface; le store Redux existant ne contient pas le statut de cette commande.
- Idea Draft ignore les réponses dont le `requestId` n’est plus courant. Après un succès D1 obsolète, la requête actuelle conserve son document et reprend la révision acceptée comme base. Les 409 n’installent un conflit que pour l’édition encore courante. La phase dépend des conflits et de la file restante.
- Le fallback conserve séparément erreur réseau et erreur cache; une absence réelle de valeur n’est pas traitée comme une erreur. Les entrées locales sont validées une à une pour préserver les cartes lisibles. En mode hors ligne, la réparation automatique est planifiée après avoir rétabli le propriétaire connu.
- L’échec de `saveSnapshot` remonte maintenant via `cacheError`. Les réparations temporisées ne démarrent pas hors navigateur.

## Prévention

- Pour les effets asynchrones d’édition, vérifier l’identité de la requête avant d’appliquer une réponse, une suppression ou un conflit. Un retour D1 accepté peut servir de nouvelle base sans remplacer une édition locale plus récente.
- Les tests d’un flux réseau simulé doivent distinguer les méthodes GET et PATCH/POST, répondre avec les schémas réels et vider les files avant la sortie afin d’éviter un timer de retry actif.
- Une relance de persistance doit réécrire la valeur Redux courante seulement quand sa fraîcheur est démontrable; une relecture ne doit pas masquer un write non sauvegardé.

## Validation

- `pnpm exec node --experimental-strip-types --test tests/local-persistence-status-contract.test.mjs tests/idea-draft-store-resilience.test.mjs tests/local-persistence.test.ts tests/browser-drafts.test.mjs` : 26/26 réussis.
- `pnpm exec eslint app/components/local-persistence-status.tsx app/components/local-persistence-status-model.ts app/components/unified-studio-shell.tsx app/features/ideas/idea-draft-store.ts tests/local-persistence-status-contract.test.mjs tests/idea-draft-store-resilience.test.mjs tests/browser-drafts.test.mjs` : code 0.
- `pnpm exec tsc --noEmit` : code 0.
- Toutes les validations ont été exécutées séquentiellement avec les baux `tools/resource-scheduler.mjs`; dernier état observé : aucun bail actif.

## Limites

Les clés de persistance non reconnues et l’écriture Tools vide n’ont pas de retry sûr sans ajouter une commande dédiée au store (hors ownership de cette tranche). Elles restent visibles avec l’opération et l’état non confirmé. L’audit de ces changements ne rend pas la migration native complète; le vrai profil navigateur contient toujours aucune base/export Track Content identifiée et son import utilisateur n’est pas exécuté.
