# Gestionnaire de projets plein écran — 5 septembre 2026

## Contexte

- Ajustement du gestionnaire global « Gérer tes projets vidéo » dans le studio unifié.
- Périmètre limité à la largeur de la fenêtre, au défilement interne et à la disposition responsive des cartes projet.
- Ajout d’une préférence d’affichage locale au modal pour basculer entre grille et liste.

## Symptôme observé

- Sur grand écran, la fenêtre restait limitée à 820 px et n’utilisait qu’une colonne, laissant une grande partie du viewport inutilisée.
- Les projets formaient une longue pile verticale alors que plusieurs cartes pouvaient être consultées simultanément.
- Après le passage en plein écran, la barre de défilement de la page restait visible derrière le modal alors que la liste courte ne nécessitait aucun défilement interne.

## Cause confirmée

- `.studio-project-manager` utilisait `width:min(820px,100%)`.
- `.studio-project-manager-list` était une grille sans colonnes explicites et chaque carte utilisait une structure horizontale pensée pour la largeur étroite de l’ancienne fenêtre.
- Le verrouillage à l’ouverture appliquait `overflow:hidden` uniquement à `body`, tandis que le document défilait encore par son élément racine `html` dans le navigateur observé.

## Résolution

- Le gestionnaire occupe maintenant 100 % de la largeur et toute la hauteur dynamique du viewport.
- L’en-tête et le pied restent fixes dans la fenêtre ; seul le corps central défile lorsque le contenu dépasse la hauteur disponible.
- La liste utilise maintenant six colonnes sur grand écran, puis passe à cinq, quatre, trois, deux et enfin une colonne selon des paliers responsive.
- Les cartes sont verticales, de hauteur cohérente, avec les actions alignées en bas et réparties sur toute la largeur.
- L’état vide couvre toutes les colonnes de la grille.
- À l’ouverture, le modal verrouille maintenant le défilement de `html` et de `body`, puis restaure leurs valeurs précédentes à la fermeture.
- Le corps du modal conserve son propre `overflow-y:auto` et utilise `overscroll-behavior:contain` afin que les longues listes défilent sans transmettre le mouvement à la page arrière.
- Un groupe de boutons accessible permet de basculer entre `Grille` et `Liste`, avec la grille sélectionnée par défaut.
- Le mode liste reprend les mêmes cartes et informations dans une présentation compacte en deux lignes sur desktop (identité/métadonnées puis progression/date), avec des actions réduites et alignées à droite ; il revient à un empilement compact sur mobile.

## Prévention

- Ne pas réintroduire de largeur maximale fixe sur le gestionnaire de projets.
- Conserver six colonnes sur grand écran, les paliers intermédiaires et une seule colonne sur mobile.
- Garder le défilement dans le corps du gestionnaire afin que la fermeture et le statut inférieur restent accessibles.
- Tout modal plein écran doit verrouiller puis restaurer les deux racines de défilement de la page, pas seulement `body`.
- Une bascule de présentation doit conserver le même contenu métier et n’agir que sur la classe de mise en page.
- Le mode liste doit rester visiblement plus dense que la grille : limiter le padding, les espacements, la hauteur des actions et regrouper les informations en lignes sans supprimer les données utiles.

## Validation

- `pnpm build` : réussi.
- `pnpm lint` : réussi avant l’arrivée des modifications concurrentes du module des brouillons d’idées.
- Suite Node : 124 tests réussis, dont le nouveau contrat plein écran et grille responsive.
- Contrat du gestionnaire : 8 tests réussis après ajout du verrouillage `html` + `body`, de la vérification de restauration et des paliers de grille à six colonnes.
- Contrat du gestionnaire : 9 tests réussis après ajout des boutons de vue et du rendu `.is-list`.
- Contrat du gestionnaire : 9 tests réussis après densification du mode liste et contrôle de sa grille interne en deux lignes.
- ESLint ciblé sur le composant et le contrat : réussi.
- `git diff --check` : réussi.

## Limites / risques

- Aucun contrôle visuel automatisé du navigateur n’a été demandé pour cette modification.
- `pnpm typecheck` et le nouveau passage global de `pnpm lint` restent bloqués par des erreurs indépendantes dans le module des brouillons d’idées, ajouté parallèlement et hors de ce changement.
