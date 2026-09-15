# Sélecteur de destination CapCut compact — 12 septembre 2026

## Contexte

Le gestionnaire de projets de `/tools` affiche la destination CapCut avant la liaison d’un projet Studio.

## Symptôme observé

Le champ « Projet CapCut disponible » occupait toute la hauteur de la colonne, avec un grand espace vide autour de l’identifiant technique du brouillon. La hiérarchie visuelle rendait le sélecteur plus important que les deux modes de création.

## Cause confirmée

La règle CSS `.studio-project-create-form > label { align-self: stretch; }` étirait la carte du champ sur la hauteur du groupe de radios voisin. Le `select` n’avait pas de hauteur, de bordure ni d’état de focus propres à cette surface.

## Résolution appliquée

- La carte du champ est centrée verticalement au lieu de s’étirer.
- Le `select` possède une hauteur minimale, une bordure, un rayon, une typographie et un focus visibles.
- Le contenu métier reste inchangé : les brouillons déjà liés restent exclus et le titre exact Studio/CapCut reste obligatoire.

## Prévention

Dans un formulaire en grille, ne pas utiliser `align-self: stretch` sur un champ dont la colonne voisine contient plusieurs options. Chaque champ doit conserver une hauteur correspondant à son contenu et un état de focus identifiable.

## Validation

La page locale `/tools` a été contrôlée dans le navigateur : le champ ne forme plus un grand rectangle vide et le formulaire reste utilisable sur une largeur étroite.
