# Classification des médias via RTK Query

- **Contexte** : `/tools`, action d’import des médias du projet CapCut lié dans le classificateur de médias, le 4 octobre 2026.
- **Symptôme observé** : `content-media-classifier.tsx` appelait directement l’API locale de variations visuelles pour importer le rapport CapCut, alors que `app/store/api.ts` exposait déjà la query RTK Query correspondante.
- **Cause confirmée** : ce chemin réseau ignorait le cache, l’état de query et la gestion d’erreur centralisée disponibles dans l’endpoint `capcutVisualVariationProject`.
- **Résolution** : l’import utilise maintenant `useLazyCapcutVisualVariationProjectQuery` avec le `projectId` et le `draftId` exacts, puis `.unwrap()` afin que l’échec passe dans le `catch` déjà présenté à l’utilisateur. La requête reste paresseuse et ne se déclenche qu’au clic d’import.
- **Prévention** : avant d’ajouter un `fetch` métier dans un composant, rechercher un endpoint RTK Query existant. Pour une action explicite, préférer le hook paresseux afin d’éviter une query automatique au montage.
- **Validation** : `pnpm typecheck` et ESLint ciblé sur `app/store/api.ts` et `app/components/content-media-classifier.tsx` passent. Le contrat TypeScript confirme l’export du hook et l’appel avec les identifiants liés au projet.
- **Limites** : le parcours CapCut réel et l’affichage dans le navigateur n’ont pas été essayés; le contrôle vérifie les types et le lint, pas la disponibilité du service local.
