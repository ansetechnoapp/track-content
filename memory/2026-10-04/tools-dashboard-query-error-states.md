# États d’erreur du tableau de bord `/tools`

Date : 4 octobre 2026.

## Contexte

Audit des requêtes RTK Query du centre de résultats et du panneau de santé de `/tools`.

## Symptômes observés

- Le centre de résultats remplaçait une réponse absente par `[]`, puis affichait « Aucun résultat enregistré » même si la requête avait échoué.
- Il lisait `data` au lieu de `currentData`, qui peut encore contenir les résultats de l’argument précédent quand `projectId` change.
- Le endpoint RTK Query convertissait une enveloppe sans tableau `artifacts` en liste vide, masquant une réponse de succès mal formée.
- Le panneau de santé ignorait `isError`; sans données, une panne réseau restait affichée comme un contrôle en cours.

## Cause confirmée

Les composants se fiaient aux valeurs par défaut, sans distinguer l’échec, le chargement et une réponse vide confirmée. Le transformateur des résultats traitait un contrat invalide comme un résultat vide. Le panneau de santé n’exploitait pas l’état d’erreur fourni par RTK Query.

## Résolution

- Le centre de résultats utilise `currentData`, présente un état de chargement, un état vide uniquement après une réponse valide et une erreur avec reprise.
- Une erreur de rafraîchissement laisse les derniers résultats du même `projectId` visibles et les accompagne d’un avertissement.
- Le transformateur refuse maintenant une réponse dont `artifacts` n’est pas un tableau.
- Le panneau de santé expose un échec initial et conserve le dernier état connu après un échec de rafraîchissement.
- Un composant partagé `ToolsQueryError` rend l’erreur accessible avec `role="alert"` et une action de reprise. Le formateur pur `readableErrorMessage` est partagé avec le gestionnaire de scripts.

## Prévention

- Pour une query isolée par clé, utiliser `currentData` afin de ne jamais présenter l’ancien projet sous la nouvelle sélection.
- Ne pas transformer une erreur ou une réponse de contrat invalide en résultat vide; valider l’enveloppe avant de rendre un état vide.
- Distinguer chargement, erreur initiale, échec de rafraîchissement avec données retenues et résultat vide; fournir une reprise visible et accessible.

## Validation

- `pnpm exec eslint app/domain/errors.ts app/components/agent-script-manager.tsx app/components/tools-query-error.tsx app/components/tools-result-center.tsx app/components/tools-health-panel.tsx app/store/api.ts` : réussi sans diagnostic.
- `pnpm typecheck` : réussi.
- `git diff --check` ciblé : réussi.
- Aucun test automatisé ni contrôle visuel de la fenêtre n’a été exécuté.

## Erreurs d’inspection sans mutation

- PowerShell a transmis le motif `tools-*.tsx` tel quel à `rg`, qui l’a interprété comme un chemin invalide; la recherche a été reprise en énumérant les fichiers avec `Get-ChildItem`.
- Une lecture `Get-Content app/domain` a ciblé un dossier au lieu d’un fichier; l’inventaire a été repris avec `rg --files app/domain`.
- Ces deux commandes n’ont modifié aucun fichier.
