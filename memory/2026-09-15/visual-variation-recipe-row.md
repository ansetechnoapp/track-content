# Rangée desktop des filtres image-only — 15 septembre 2026

## Contexte

Dans l'outil Variations visuelles (`/tools?tool=visual-variation`), la section `03 · VARIANTES MP4 / Filtres image-only` affichait ses quatre recettes (`Recadrage doux`, `Chaleur`, `Froideur`, `Contraste doux`) empilées verticalement sur toute la largeur, même sur écran bureau.

## Faits observés

- Les quatre options proviennent de `RECIPE_OPTIONS` (4 entrées fixes) dans `app/components/visual-variation-studio.tsx`, rendues dans `.visual-variation-recipe-list`.
- Ce conteneur partageait une règle de grille mono-colonne avec `.visual-variation-media-list`, d'où l'empilement.
- Le sélecteur `.visual-variation-recipe-list` n'est utilisé par aucune autre surface : un ciblage CSS pur est sûr.

## Cause confirmée

`.visual-variation-recipe-list` héritait de `display:grid` sans `grid-template-columns` propre : une seule colonne, quel que soit l'écran.

## Résolution appliquée

Dans `app/globals.css` :

- Règle de base ajoutée : `.visual-variation-recipe-list { grid-template-columns: repeat(4, minmax(0, 1fr)); align-items: stretch; }` et `.visual-variation-recipe-list label { min-width: 0; }` — les quatre filtres sont sur la même ligne sur écran bureau, sans débordement possible.
- Palier `max-width: 1050px` : 2 colonnes.
- Palier `max-width: 760px` (bloc existant complété) : 1 colonne, empilement identique à l'ancien rendu.

## Prévention à conserver

- Si une cinquième recette est ajoutée à `RECIPE_OPTIONS`, revoir le nombre de colonnes de `.visual-variation-recipe-list` (ou passer à `auto-fit`).
- Ne pas réutiliser `.visual-variation-recipe-list` pour une autre liste : la règle suppose exactement ce groupe d'options radio.

## Validation réalisée

- Aucune modification TSX : changement purement CSS.
- Parse PostCSS de `app/globals.css` : OK ; les règles attendues sont présentes (base 4 colonnes, 2 colonnes à 1050 px, 1 colonne à 760 px) et placées après la règle de base dans le fichier, donc la cascade est correcte.
- Contrôle navigateur non finalisé : le serveur dev local (port 3101) s'est arrêté pendant la vérification, sans rapport avec ce changement. Le rendu reste à confirmer visuellement après redémarrage du serveur.
