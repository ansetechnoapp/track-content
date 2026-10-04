# Avertissement sur l’enregistrement du rapport Control Room CapCut

Date : 4 octobre 2026.

## Contexte

Audit de la gestion des erreurs dans la salle de contrôle CapCut accessible depuis `/tools`.

## Symptôme observé

Une application, une suppression ou une restauration de transitions pouvait réussir et être vérifiée, puis l’enregistrement du rapport dans le registre d’artefacts pouvait échouer. L’opération métier restait marquée comme terminée avec `persisted: false` et une action de reprise, mais l’écran affichait quand même son message vert de réussite et ne présentait pas clairement l’échec du rapport.

## Cause confirmée

`persistAuditArtifact` interceptait l’erreur, enregistrait correctement l’état de persistance dans le run, puis retournait sans résultat. Les appelants ne pouvaient donc pas distinguer la réussite de l’écriture CapCut de celle de l’enregistrement de l’artefact. Le chemin d’audit initial duplicatait également cette logique.

## Résolution

- Centraliser l’enregistrement du rapport dans un callback réutilisable, dépendant explicitement du projet, du draft et de la mutation RTK Query.
- Faire retourner un booléen indiquant si l’artefact a été enregistré.
- Afficher un avertissement accessible et explicite quand l’audit reste visible mais que son rapport n’a pas été enregistré; appliquer le même état après une écriture, une restauration ou un retrait vérifiés.
- Conserver le statut « terminé » pour l’écriture CapCut réellement réussie, tout en gardant `persisted: false` et l’action de reprise dans le run. La panne d’artefact ne requalifie donc pas à tort le montage en échec.

## Prévention

Séparer le résultat de l’action métier de celui des opérations secondaires comme l’archivage d’un rapport. Rendre les échecs secondaires visibles dans l’interface et dans l’historique, sans masquer une action principale réussie ni la déclarer échouée à tort.

## Validation

- `pnpm exec eslint app/components/capcut-control-room.tsx` : réussi.
- `pnpm typecheck` : réussi.
- `git diff --check -- app/components/capcut-control-room.tsx` : réussi.
- Aucun test ni essai sur un brouillon CapCut réel n’a été exécuté.
