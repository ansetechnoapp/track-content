# Preuve d'exécution — pistes de timeline automatiques

## Exécution observée

Le bundle diagnostique `7a46bc670cc2f34647e16fdbbc209990b39d1e185b4c2d980a8c339c7cafb034` a été lancé dans Track Content Desktop. Son exécutable et son manifeste correspondent aux SHA-256 publiés dans `latest.json`; `diagnostics` vaut `true`. La capture native mesure 1280 × 820 points.

Dans le projet de référence, la timeline comptait quatre pistes (`Piste 1` à `Piste 4`), révision 41. J'ai glissé la vidéo depuis la carte Médias vers le bas de la timeline. Avant le relâchement, la capture `drag-preview.png` montre la rangée `Piste 5` et son clip fantôme. Après le relâchement, `after-drop.png` montre le clip vidéo sur `Piste 5`; la révision passe à 42 et le clip sélectionné porte l'ID `22ade73d-3026-476f-b25a-44f86b11bb82`.

J'ai ensuite utilisé Ctrl+Z. La capture `after-undo.png` montre le retour aux quatre pistes, sans clip sélectionné; la révision est 43, `dirty` vaut `false` et le zoom est revenu à 1. Le projet est donc resté dans son état de contenu initial après la vérification.

## Fichiers

- `drag-preview.png` : prévisualisation pendant le glissé, avant modification.
- `after-drop.png` : piste et clip créés après relâchement.
- `after-undo.png` : composition restaurée après annulation.
- `evidence.json` : IDs de build, état, séquence et empreintes des captures.

## Audit

La limite configurée est 32 pistes, pas trois. La destination de création accepte vidéo, image et audio; le chemin de dépôt ajoute la piste et le clip dans la même étape d'historique. L'essai interactif a couvert la vidéo, la création de la cinquième piste et l'annulation. L'audit statique n'a relevé aucun défaut concret. Il n'existe pas encore de test unitaire ciblé couvrant la création automatique, la limite, l'annulation ou les types image/audio; aucune suite de tests unitaires n'a été exécutée pendant cet audit.
