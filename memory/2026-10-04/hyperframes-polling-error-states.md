# État d’erreur et reprise du polling HyperFrames

## Faits observés

- **Date** : 4 octobre 2026.
- **Surface** : module de rendu local HyperFrames dans `/tools`.
- Le composant affichait les erreurs du lancement et les jobs terminés en échec, mais ignorait une panne de la query de polling. Une erreur de lecture pouvait laisser le job courant sans statut, et la lecture via `data` pouvait conserver l’ancien rendu après changement d’identifiant.
- Si le statut n’était pas encore revenu, le bouton pouvait rester disponible alors que l’ancien job pouvait toujours être actif.

## Cause confirmée

`useHyperFramesRenderQuery` ne consommait ni `isError` ni `error` et utilisait `data`, sans distinguer un job en cours, une lecture initiale ou une panne réseau.

## Résolution appliquée

- La query utilise `currentData`, affiche une attente initiale, conserve un état connu du même job en cas d’échec ultérieur et présente l’erreur avec une action de reprise.
- Tant que le statut d’un job courant reste inconnu après erreur ou chargement initial, un second rendu ne peut pas être lancé. L’interface demande de relire l’état avant toute nouvelle opération.
- Les erreurs de query restent séparées des états métier `failed` émis par le service de rendu.

## Prévention à conserver

- Pour chaque query asynchrone par identifiant de job, employer `currentData`, traiter l’erreur du polling et préserver la distinction entre indisponibilité du statut et échec réel du job.
- Bloquer une seconde opération qui pourrait dupliquer un job tant que le statut du premier n’a pas été récupéré.

## Validation réalisée

- `pnpm exec eslint app/components/hyperframes-workspace.tsx` : succès, aucun diagnostic.
- `pnpm typecheck` : succès.
- Aucun test automatisé ni rendu HyperFrames n’a été exécuté pour cette correction.
