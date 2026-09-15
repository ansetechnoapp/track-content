# Transmission du lien CapCut vers l’outil — 12 septembre 2026

## Contexte

Le parcours `/tools` créait ou liait correctement un brouillon CapCut dans le gestionnaire, puis ouvrait l’outil d’animation des captures. La correction a été appliquée le 12 septembre 2026.

## Symptôme observé

Après la sélection d’un brouillon existant, l’outil pouvait afficher « Sélectionner… » au lieu du brouillon CapCut lié au projet Studio. L’inventaire local contenait pourtant bien le `draftId` sélectionné.

## Cause confirmée

Le gestionnaire persistait la liaison avant d’appeler `onSelect(projectId)`, mais le shell pouvait encore exécuter cette callback avec une liste de projets antérieure et perdre le `draftId`. L’outil d’animation initialisait son état uniquement depuis `route.capcutDraftId` et n’utilisait pas le lien reçu dans `linkedDrafts` comme valeur de secours.

## Résolution

- Le gestionnaire transmet maintenant directement le `draftId` sélectionné à `onSelect`.
- Le shell accepte ce `draftId` explicite et reprend aussi le lien `comparison.capcutDraftId` des projets legacy.
- L’outil d’animation utilise le lien Studio comme valeur initiale et comme cible active lorsqu’aucune sélection explicite n’est encore présente.
- La clé de remontage de l’outil inclut le lien effectif afin de réhydrater une liaison arrivée après le chargement initial.
- Un contrat de régression couvre le passage du `draftId` et le préremplissage de l’outil.

## Prévention

Une navigation vers un projet nouvellement persisté ne doit jamais recalculer l’identité CapCut uniquement depuis une collection React potentiellement obsolète. Toute source CapCut doit afficher une cible explicite ou le brouillon canonique déjà lié au projet Studio.

## Validation

Les contrats ciblés Studio/CapCut et `/tools` passent (8/8), `pnpm exec tsc --noEmit` passe, ESLint ciblé passe et `pnpm run build` termine avec succès. L’audit senior a aussi exécuté la suite complète : 251/251 tests passent. Un contrat historique qui attendait l’ancien calcul de liaison a été réaligné sur le nouveau `draftId` explicite.

## Audit senior / correction

La revue finale a vérifié le chemin de création, la sélection d’un projet existant, la reprise legacy `comparison.capcutDraftId`, la synchronisation de l’URL `/tools`, le préremplissage de l’outil d’animation et l’isolation du contexte par projet. Les contrôles ont aussi détecté un `setState` synchrone inutile dans un effet et une fonction de fermeture déclarée après son utilisation ; le brouillon actif est maintenant dérivé du lien sans réécriture d’état dans l’effet, et la fonction est déclarée avant le hook. Un contrat historique obsolète a également été réaligné.

## Limites / risques

Le choix manuel d’un autre brouillon dans l’outil reste autorisé comme source d’opération explicite ; il ne crée pas automatiquement une nouvelle liaison Studio/CapCut. Toute copie finale doit continuer à respecter l’unicité et le titre exact.
