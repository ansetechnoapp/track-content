# Réponse HTTP ignorée pendant le nettoyage des prompts Motion

## Contexte

Le 4 octobre 2026, revue qualité de l’effet de nettoyage des anciens artefacts Motion dans `MotionTemplateWorkspace`.

## Symptôme observé

La revue statique a trouvé un appel `POST` qui n’examinait que le rejet réseau de `fetch`. Une réponse HTTP 4xx/5xx résout normalement la promesse : l’échec du nettoyage restait donc silencieux, et la référence du projet empêchait un nouvel essai tant que le composant conservait le même projet. Aucun échec réel n’a été injecté.

## Cause confirmée

`app/components/motion-template-workspace.tsx` lançait `fetch(...).catch(...)` sans vérifier `response.ok`. La route proxy `app/api/tools/artifacts/purge-motion-prompts/route.ts` transmet le statut HTTP du service local; elle peut donc signaler l’échec par une réponse résolue plutôt qu’un rejet de transport.

## Résolution

Le composant contrôle maintenant `response.ok`, lit le message d’erreur structuré en cas d’échec et l’affiche dans l’état visible de l’espace Motion. Il libère la garde de nouvelle tentative uniquement si elle correspond toujours au même projet et ne remplace pas le statut d’un autre projet devenu actif. La requête utilise `cache: "no-store"`.

## Prévention

Pour les mutations `fetch`, traiter les réponses HTTP négatives séparément des rejets réseau, associer l’erreur au projet demandé et ne conserver une garde anti-doublon qu’après un résultat confirmé.

## Validation

- `pnpm exec eslint app/components/motion-template-workspace.tsx` : réussi.
- `pnpm run typecheck` : réussi.
- `git diff --check` : réussi.
- Aucun test automatisé, échec HTTP injecté ou essai visuel n’a été exécuté.

## Limites / risques

Le parcours d’erreur HTTP et la présentation du message restent à observer dans `/tools`. Une reprise peut être déclenchée lors d’un nouveau cycle de l’effet après libération de la garde; aucun bouton de reprise dédié n’a été ajouté.
