# Titre avant création d’un nouveau montage

## Contexte

Le 7 septembre 2026, le parcours « Assembler Vidéo A + Vidéo B » devait créer un nouveau projet Studio actif pour chaque nouveau montage.

## Symptôme observé

Le bouton « Nouveau montage » créait immédiatement un projet nommé « Nouveau montage A/B », sans laisser l’utilisateur choisir son titre avant que le nouveau projet devienne actif.

## Cause confirmée

Le gestionnaire `createNewComparison` appelait directement `makeBlankProductionProject` avec un identifiant horodaté et un titre fixe. Aucun état local ni dialogue ne précédait cette création.

## Résolution

Le bouton ouvre maintenant un dialogue de nommage. Le titre est contrôlé, limité à 120 caractères, puis utilisé lors de l’appel à `makeBlankProductionProject`. Après validation, le nouveau projet est enregistré et la navigation bascule vers son `projectId`, qui devient le projet Studio actif. Les sources initiales restent génériques : « Vidéo A » et « Vidéo B ».

## Prévention

Ne jamais créer un projet Studio depuis ce parcours avec un titre automatique lorsque l’utilisateur peut donner son propre titre. Le bouton doit demander le titre avant toute écriture et expliquer que le nouveau projet deviendra actif. La création du brouillon CapCut reste une étape séparée et conserve le titre exact du projet Studio.

## Validation

`pnpm typecheck`, lint ciblé, build vinext et 24 tests ciblés réussis. Le contrat d’interface vérifie la présence du dialogue, du champ de titre, de la validation et de la navigation vers le nouveau projet.

## Limites / risques

Le projet déjà créé avant cette correction sous « Nouveau montage A/B » reste dans la bibliothèque ; aucune suppression ni renommage automatique n’est effectué.
