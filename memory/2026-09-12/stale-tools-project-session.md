# Session `/tools` avec projet supprimé — 12 septembre 2026

## Contexte

- Vérification de l’URL `/tools` après la réinitialisation complète des projets Studio.
- L’ancienne session navigateur contenait encore le projet `projet-cfc16cb8-e604-4f2c-acf8-a60d61b93244` supprimé lors de la purge.

## Symptôme observé

- Une ouverture de `/tools` restaurait une URL contenant `?projectId=projet-cfc16cb8-e604-4f2c-acf8-a60d61b93244`.
- L’interface affichait « Dossier vidéo introuvable » au lieu du tableau de bord outils.

## Cause confirmée

- Le shell restaure la dernière session `/tools` depuis `sessionStorage` quand l’URL ne contient pas de paramètres.
- Le garde-fou `requestedProjectMissing` était appliqué aussi à `/tools` et interrompait l’effet de canonicalisation avant d’effacer l’identifiant supprimé.

## Résolution

- Le garde-fou d’erreur reste réservé au parcours `/studio`.
- Dans `/tools`, un `projectId` inexistant est maintenant retiré de la route, ainsi que ses identifiants CapCut associés, sans ouvrir automatiquement un autre projet.
- L’URL est remplacée par `/tools` propre et le mode rapide reste indépendant d’un projet.

## Prévention

- Conserver la séparation entre le contexte projet obligatoire de `/studio` et le mode rapide autonome de `/tools`.
- Toute restauration de session doit vérifier qu’un identifiant persistant existe encore avant de le réinscrire dans l’URL.

## Validation

- Reproduction avec l’ancien `projectId` : l’URL devient `http://localhost:3100/tools`.
- Le tableau de bord affiche « Mode rapide · Aucun dossier sélectionné » et « Aucun dossier actif ».
- `pnpm typecheck` : réussi.
- ESLint ciblé : réussi sans avertissement.
- Contrats navigation/session : 41 réussis.

## Limites / risques

- Les onglets externes déjà ouverts peuvent rester visuellement périmés jusqu’à leur prochain cycle de rechargement ou de navigation.
