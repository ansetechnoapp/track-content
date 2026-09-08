# Destination Studio et résultat CapCut — 8 septembre 2026

## Contexte

- Refonte du parcours CapCut « Paroles et humains » dans le projet Studio actif.
- Décision appliquée : le projet Studio est la destination canonique; un projet CapCut existant est une source de travail; le projet CapCut final est créé et lié après l’opération.

## Symptôme observé

- La barre affichait simultanément un « Projet actif » Studio et un « Projet CapCut » sélectionné sans préciser si ce dernier était une source ou le résultat attendu.
- Le bouton « Nouvelle session vidéo » réinitialisait l’état local mais ne créait pas réellement une session à lui seul.
- Le sélecteur pouvait conserver une source CapCut qui ne correspondait pas au projet Studio nouvellement actif.

## Cause confirmée

- Le sélecteur compact regroupait une bibliothèque de sources et une liaison persistante dans un même libellé.
- Le changement de projet Studio vidait parfois la route CapCut sans rouvrir le `draftId` lié au projet cible.
- Le parcours de copie générait un titre à partir de la source puis pouvait renommer le Studio pour satisfaire la liaison, alors que le projet Studio devait rester la destination de référence.

## Résolution

- Le sélecteur distingue maintenant « RÉSULTAT DU PROJET ACTIF », « SOURCE CAPCUT » et « PROJET CAPCUT LIÉ ».
- Le `draftId` CapCut lié au projet Studio actif est rouvert automatiquement lors du changement de projet; la sélection manuelle d’une source ne crée aucune liaison implicite.
- L’écran initial propose deux branches explicites : utiliser un projet CapCut existant ou créer depuis une vidéo.
- « Nouvelle session vidéo » est remplacé par « Changer de source », avec confirmation lorsqu’une analyse ou une sélection est en cours.
- Une copie produite depuis un projet existant reçoit le titre exact du projet Studio actif. Le renommage automatique du Studio a été retiré de ce flux.

## Prévention

- Toute automatisation doit conserver la séparation `projectId` Studio, `draftId` CapCut source/résultat et `mediaId` vidéo.
- Une liaison persistante reste un-à-un, exige un titre exact et doit être validée explicitement par les contrôles existants.
- Une source CapCut existante reste protégée; l’écriture passe par une copie avec nouveau `draftId`.
- Le média doit encore être choisi explicitement après l’ouverture du projet CapCut.

## Validation

- `pnpm typecheck` réussi.
- ESLint ciblé réussi sur les deux composants Studio modifiés.
- Contrats ciblés Studio, navigation et automatisation : 27/27 tests réussis.
- Aucun projet CapCut réel n’a été modifié pendant la refonte.

## Limites / risques

- Le contrôle navigateur complet doit encore être rejoué sur l’interface locale pour vérifier le rendu desktop et mobile.
- La création finale peut rester bloquée par les conditions CapCut existantes : CapCut fermé, miroir de timeline valide, service local disponible et titre conforme.
