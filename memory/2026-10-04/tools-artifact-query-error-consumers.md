# États d’erreur des requêtes de résultats dans les modules `/tools`

## Faits observés

- **Date** : 4 octobre 2026.
- **Surfaces concernées** : centre de résultats `/tools`, l’outil Captures et le classificateur de médias.
- Les deux consommateurs de `useToolsArtifactsQuery` dans Captures et Classificateur lisaient `data` sans exposer l’échec de la requête. Dans Captures, l’absence de résultats précédents pouvait aussi déclencher un nouveau traitement sans signaler que le cache n’avait pas pu être consulté.
- Une lecture via `data` pouvait conserver la réponse du `projectId` précédent lors du changement d’argument RTK Query. Le classificateur pouvait alors fusionner ces anciens résultats dans le catalogue média courant.

## Cause confirmée

Les composants traitaient les résultats enregistrés comme une liste facultative et ne distinguaient pas une liste vide d’une réponse indisponible. Ils n’utilisaient pas `currentData`, l’état `isError` ni une action de reprise pour ces lectures par projet.

## Résolution appliquée

- Le composant d’erreur partagé accepte maintenant une action secondaire explicite.
- Captures utilise `currentData` afin de ne consulter que les résultats du projet courant. Pendant la lecture initiale, le traitement reste désactivé. Si la lecture échoue sans résultat en cache, l’interface propose une reprise ou une décision explicite de continuer une seule fois sans vérification; cette décision est consommée au démarrage du traitement. Une erreur de rafraîchissement avec une réponse précédente conserve les données connues et reste visible.
- Le classificateur utilise `currentData`, présente le chargement initial, distingue l’échec de l’import des résultats de l’absence de média, et permet de relancer la query. Ses médias déjà présents restent utilisables pendant cette panne secondaire.
- Captures récupère les causes RTK Query et de persistance via le formateur d’erreurs partagé lorsque le service fournit un détail exploitable.

## Prévention à conserver

- Pour une query RTK Query par `projectId`, préférer `currentData` à `data` quand une donnée d’un ancien argument pourrait être attribuée au projet actif.
- Ne jamais traduire une query en échec en liste vide. Montrer son état, préserver les données sûres du même projet et proposer une reprise.
- Si la panne empêche de vérifier un cache avant un traitement coûteux, exiger un choix visible pour continuer sans cache et limiter ce contournement au prochain traitement.

## Validation réalisée

- `pnpm exec eslint app/components/tools-query-error.tsx app/components/video-capture.tsx app/components/content-media-classifier.tsx` : succès, aucun diagnostic.
- `pnpm typecheck` : succès.
- `git diff --check` sur les composants modifiés : succès.
- Aucun test automatisé ni contrôle visuel de l’interface n’a été exécuté.

## Incidents d’inspection

- Une première application du patch n’a trouvé aucun contexte correspondant aux imports du classificateur et s’est arrêtée sans modifier les fichiers. Après lecture de l’en-tête réel, le patch a été repris avec les imports exacts.
- Une recherche PowerShell de motifs avec parenthèses n’a rien renvoyé; elle a été remplacée par une recherche littérale plus simple qui a identifié les emplacements. Ces deux erreurs étaient limitées à l’inspection et n’ont touché aucune donnée utilisateur.
- Le premier patch d’index n’a pas trouvé l’ancien résumé Desktop parce qu’une tâche parallèle venait de le mettre à jour; il n’a rien modifié. Après relecture de l’index partagé, les deux nouvelles entrées ont été insérées sans remplacer celles de l’autre tâche.
