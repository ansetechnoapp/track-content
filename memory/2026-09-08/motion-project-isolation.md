# Isolation Motion par projet

## Contexte

Le 8 septembre 2026, vérification de la page Motion intégrée au Studio sur l’URL de la capture, avec le projet actif `montage-a-b-1788819226234`.

## Symptôme observé

La page affichait automatiquement « Maison · 5 s pro », un montage et un visuel de maison alors que le projet actif n’avait pas encore utilisé Motion.

## Cause confirmée

Le snapshot Motion était bien indexé par `projectId`, mais l’état local initial du composant était toujours rempli avec le preset maison. En l’absence de snapshot, aucun état vide ne remplaçait ces valeurs ; la normalisation pouvait également injecter un montage générique.

## Résolution

- `app/components/motion-studio.tsx` démarre avec une séquence active vide, un montage vide et des valeurs sans contenu.
- Le changement de projet réinitialise l’état local avant l’hydratation du snapshot correspondant.
- Un snapshot existant est restauré uniquement pour le `projectId` actif ; un état vide n’est pas persisté sans séquence choisie.
- La bibliothèque reste visible et le preset maison n’est activé qu’après un choix explicite.
- Les actions de prévisualisation et d’export refusent maintenant de fonctionner tant qu’aucune séquence n’est sélectionnée.
- `app/globals.css` rend l’état vide lisible en thème clair.
- Un contrat de non-régression a été ajouté dans `tests/studio-navigation-contract.test.mjs`.

## Prévention

Tout environnement Studio doit initialiser ses données depuis le snapshot du projet actif, avec un état vide déterministe quand ce snapshot n’existe pas. Aucun preset de démonstration ne doit servir de fallback de rendu ou de persistance.

## Validation

- Page locale vérifiée sur `http://localhost:3100/studio?environment=motion&projectId=montage-a-b-1788819226234` : projet actif correct, « Aucune séquence », « Montage · 0 », bibliothèque disponible et état vide visible.
- Logs navigateur : aucune erreur.
- Contrat Studio : 20 tests réussis.
- `pnpm typecheck` : réussi.
- ESLint ciblé Motion et contrat : réussi.
- `pnpm run build` : réussi.

## Limites / risques

Les séquences restent choisies et exportées manuellement pour CapCut. Les snapshots Motion existants sont conservés ; la correction ne supprime pas des données déjà enregistrées par un utilisateur.
