# Liaison CapCut via RTK Query et avertissement d’import média

- **Contexte** : audit de structure et de gestion des erreurs sur les parcours de liaison/remplacement CapCut partagés par `/tools`, le 4 octobre 2026.
- **Symptômes observés** : `unified-studio-shell.tsx` relisait directement l’inventaire CapCut malgré le hook RTK Query utilisé ailleurs dans le même shell. L’import du rapport média était également direct et son échec optionnel était silencieusement ignoré.
- **Cause confirmée** : ces appels contournaient l’état d’erreur et le cache RTK Query. La liaison et l’enrichissement du catalogue média étaient traités dans un seul parcours, sans signaler que l’enrichissement avait échoué.
- **Résolution** : les vérifications avant liaison/remplacement actualisent l’inventaire via `refetch().unwrap()`, refusent l’opération tant que le workspace ou la bibliothèque CapCut ne sont pas prêts, puis conservent les contrôles de titre exact et d’unicité. L’import média utilise la query RTK paresseuse existante. Son échec ne bloque pas la liaison, mais un état accessible signale à l’utilisateur que l’import reste à relancer depuis le classificateur.
- **Prévention** : dans un composant React, vérifier d’abord le registre RTK Query avant d’ajouter une lecture réseau. Pour un enrichissement facultatif, garder la mutation principale disponible, mais rendre l’échec de l’enrichissement visible et indiquer le parcours de reprise.
- **Validation** : `pnpm typecheck`, ESLint ciblé sur `unified-studio-shell.tsx`, `git diff --check` et recherche confirmant l’absence de `fetch` dans ce shell passent.
- **Limites** : aucun service CapCut réel ni rendu de l’interface n’a été essayé. L’affichage du statut et la disponibilité locale restent à vérifier dans le parcours utilisateur.
