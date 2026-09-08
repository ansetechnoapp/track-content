# Isolation du canvas Atlas par projet — 8 septembre 2026

## Contexte

- Projet Track Content Studio, environnement Atlas, projet de comparaison A/B `montage-a-b-1788819226234`.
- Correction appliquée après l’observation d’un canvas de rénovation affiché sous le projet « montage 2 video A/B ».

## Symptôme observé

- Le titre de l’idée centrale correspondait au projet actif, mais le canvas affichait des cartes, images, liens et historique issus du modèle « La maison oubliée reprend vie ».
- Le nouveau projet A/B possédait une comparaison et ses sources, mais aucun asset Atlas, aucune scène et aucun snapshot Atlas utilisateur.

## Cause confirmée

- `app/v4/content-atlas-v4.tsx` construisait automatiquement un canvas de démonstration lorsqu’aucun snapshot n’existait.
- `assetAt()` remplaçait les assets absents par ceux du projet de démonstration.
- Les données A/B résident dans `comparison.sourceA`, `comparison.sourceB` et `comparison.timeline`, mais Atlas ne les utilisait pas pour initialiser son canvas.

## Résolution

- Un projet sans snapshot Atlas commence maintenant avec zéro carte, zéro lien et zéro historique.
- Les assets sont lus uniquement dans `project.assets` ; aucun fallback vers un autre projet n’est utilisé.
- Le canvas est hydraté uniquement avec le snapshot identifié par le `projectId` actif.
- Les anciens snapshots vierges issus du fallback sont supprimés automatiquement seulement s’ils correspondent exactement au modèle legacy et ne contiennent ni modification, ni carte personnalisée, ni historique, ni undo/redo.
- La réinitialisation des liens supprime désormais les liens du canvas au lieu de restaurer des liens de démonstration.

## Prévention

- Ne jamais initialiser Atlas avec un template global ou les assets d’un autre projet.
- Toute action Atlas doit passer par le `projectId` courant et sa clé de stockage dédiée.
- Les données A/B pourront être ajoutées plus tard comme cartes explicites, mais leur présence dans `comparison` ne doit pas remplir automatiquement un canvas jamais utilisé.

## Validation

- `pnpm typecheck` : réussi.
- ESLint ciblé Atlas et navigation : réussi, sans avertissement.
- Build Vinext : réussi.
- Tests ciblés Redux/navigation : 23 réussis.

## Limites / risques

- Les canvases Atlas réellement modifiés sont conservés ; seul l’ancien seed exact et vierge est nettoyé.
- Les snapshots Atlas restent persistés localement par projet, conformément au fonctionnement hors ligne actuel.
