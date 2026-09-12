# Déplacement du bouton Nouveau projet

## Contexte

Le 12 septembre 2026, l’action de création de projet a été déplacée vers la barre globale de la surface `/tools`, conformément à l’indication visuelle fournie par l’utilisateur.

## Symptôme observé

Le bouton « Nouveau projet » apparaissait dans la barre de recherche du gestionnaire plein écran. Il n’était donc disponible qu’après l’ouverture du gestionnaire et occupait la zone d’action de la recherche.

## Cause confirmée

Le bouton était rendu directement dans `StudioProjectManager`, à côté du champ de recherche. Le shell global ne proposait pas d’action de création dédiée sur `/tools`.

## Résolution

Le shell affiche maintenant un bouton « Nouveau projet » dans `.studio-global-actions`, avant le sélecteur de projet, uniquement dans `/tools`. Le clic ouvre `StudioProjectManager` en mode création avec le champ du nom prêt à recevoir la saisie. L’ancien bouton a été retiré de la barre de recherche et le rendu mobile lui réserve une ligne pleine largeur.

## Prévention

Les actions globales de contexte projet doivent rester dans la barre globale de `/tools`. Le gestionnaire conserve la recherche, la sélection et l’archivage ; une ouverture demandant la création doit être transmise explicitement et ne doit pas déduire un projet ou modifier les règles de persistance.

## Validation

Le contrat de navigation ciblé passe à 34/34, le typecheck et le lint ciblé passent sans erreur, et `pnpm run build` termine avec les routes `/tools` et `/api/tools/*` générées.

## Limites / risques

Le contrôle visuel navigateur complet reste soumis à l’authentification locale de la build du projet ; aucun contournement d’authentification n’a été ajouté.
