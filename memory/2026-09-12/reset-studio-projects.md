# Réinitialisation des projets Studio — 12 septembre 2026

## Contexte

- Demande de repartir de zéro depuis la liste « Gérer tes projets vidéo » visible dans l’espace `/tools`.
- L’action concernait uniquement les projets Studio du compte local `local-dev-user`.

## Symptôme observé

- La base locale contenait 25 projets Studio : 11 actifs et 14 archivés, soit exactement les compteurs de la capture.
- Le gestionnaire ne proposait pas de suppression définitive, seulement l’archivage et la restauration.

## Cause confirmée

- Les projets affichés provenaient de `content_production_projects` dans la base D1 locale Miniflare.
- Les historiques et reçus de sauvegarde associés étaient stockés séparément dans `production_document_history` et `production_write_receipts`.

## Résolution

- Suppression transactionnelle des 25 lignes de `content_production_projects` pour `local-dev-user`.
- Suppression des historiques et reçus de sauvegarde de type `project` pour ce même compte.
- Désactivation de la réinjection automatique des deux projets modèles dans `app/features/production/workspace-store.ts`, afin qu’un espace vidé reste vide jusqu’à la création explicite d’un nouveau projet.
- Les brouillons d’idées, les fichiers locaux et les projets CapCut n’ont pas été supprimés.

## Prévention

- Ne pas recréer automatiquement des projets Studio après une réinitialisation explicite.
- Pour une prochaine purge, contrôler séparément les projets Studio, les brouillons d’idées et les données CapCut avant toute suppression.

## Validation

- Requête SQLite après transaction : 0 projet, 0 historique et 0 reçu pour `local-dev-user`.
- API `/api/content-production/projects?includeArchived=true` : HTTP 200, 0 total, 0 actif, 0 archivé.
- Interface `/tools?tool=capcut` rechargée : « SANS PROJET CAPCUT », « Aucun dossier actif ».
- `pnpm typecheck` : réussi.

## Limites / risques

- Les médias physiques et les projets CapCut indépendants restent volontairement présents.
- Un onglet déjà ouvert peut conserver une ancienne liste jusqu’à son actualisation.
