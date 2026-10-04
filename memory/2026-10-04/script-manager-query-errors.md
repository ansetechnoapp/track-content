# États d’erreur du gestionnaire de scripts — 4 octobre 2026

## Faits observés

- `useAgentScriptsQuery` exposait `data`, `isFetching` et `refetch`, mais l’interface ne lisait ni le résultat d’erreur ni l’état du premier chargement.
- En cas d’échec initial, `data` restait absent et `scripts` devenait `[]`. Le catalogue restait vide, tandis que l’inspecteur pouvait annoncer qu’aucun script ne correspondait au filtre, sans distinguer une panne réseau d’un résultat réellement vide.
- Les erreurs de lancement et d’annulation étaient annoncées avec `role="status"`, qui ne signale pas correctement une erreur aux technologies d’assistance.
- `data` pouvait aussi conserver les données de l’argument précédent pendant le changement de `projectId`; `currentData` est la donnée RTK Query correspondant à l’argument courant.

## Cause confirmée

Le composant utilisait les valeurs par défaut (`data?.scripts || []`) pour représenter à la fois l’absence de réponse et une réponse vide. Il ignorait les discriminants d’état fournis par RTK Query et avait une seule région d’inspecteur pour signaler l’absence de sélection. Enfin, le succès des mutations lançait une seconde actualisation manuelle malgré l’invalidation `AgentScripts` déjà déclarée dans l’API.

## Résolution

- L’interface distingue le chargement, l’échec initial, l’échec d’actualisation avec données conservées, le registre réellement vide et un filtre sans résultat.
- Les erreurs réseau affichent leur détail disponible et une action de nouvelle tentative. Les compteurs montrent un tiret tant qu’aucune réponse pour le projet courant n’est disponible.
- La query utilise `currentData` afin d’éviter de présenter les données de l’ancien `projectId` pendant un changement de projet.
- Les messages de mutation distinguent succès et échec avec des rôles ARIA adaptés (`status`/`alert`). Les mutations s’appuient sur l’invalidation RTK Query existante; l’actualisation manuelle redondante a été retirée.
- Le contrat du gestionnaire couvre la distinction des états, l’invalidation par `projectId` et l’absence de refetch redondant.

## Prévention

- Pour une query RTK Query, traiter explicitement `isLoading`, `isError`, `error`, `currentData` et le résultat vide; ne jamais assimiler l’absence de données à une liste vide confirmée.
- Pour les données isolées par argument, préférer `currentData` lors d’un changement de clé afin de ne pas afficher brièvement l’ancien projet.
- Laisser l’invalidation des tags commander le rafraîchissement après mutation, sauf si le flux a un besoin précis non couvert par l’invalidation.
- Rendre les erreurs perceptibles visuellement et accessibles, sans présenter une actualisation échouée comme l’échec de la mutation déjà réussie.

## Validation

- `pnpm exec node --test tests/agent-script-manager-contract.test.mjs` : 15/15 réussis.
- `pnpm run typecheck` : réussi.
- `pnpm exec eslint app/components/agent-script-manager.tsx` : réussi sans diagnostic.
- `git diff --check` : réussi.

## Limites / risques

- La vérification porte sur le contrat source, TypeScript, ESLint et le diff; l’interface n’a pas été ouverte ni testée visuellement dans une fenêtre.
- Le nouveau test est un test de contrat textuel. Il ne remplace pas un test de rendu React couvrant les transitions de query.
