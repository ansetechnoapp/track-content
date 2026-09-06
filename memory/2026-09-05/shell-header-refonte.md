# Refonte du shell et des en-têtes du studio — 5 septembre 2026

## Contexte

- Refonte du shell commun du studio demandée après analyse des captures des vues Idée, Production, Opérations, Motion, Atlas et des cinq outils.
- Périmètre limité à la navigation, aux en-têtes, à la sémantique, à la confiance de sauvegarde et aux styles ; les moteurs métier, API D1, opérations CapCut, exports et données existantes restent inchangés.

## Symptôme observé

- Le projet était répété dans plusieurs zones, avec un parcours horizontal, une ligne de synchronisation séparée et un en-tête générique avant les outils.
- Les états visuels pouvaient confondre une simple visite avec une progression validée, et plusieurs vues exposaient plus d’un titre principal accessible.

## Cause confirmée

- `unified-studio-shell.tsx` rendait le parcours horizontal et la carte projet de sidebar en plus du sélecteur global.
- Le shell préchargeait tous les modules après un délai et utilisait une structure d’en-tête commune trop haute pour les outils.
- Les composants Idea, Production et Operations contenaient encore un `h1` interne alors que le shell affichait déjà le titre de la vue.

## Résolution

- Sidebar conservée comme navigation principale ; suppression du rendu `studio-journey`, de la carte projet dupliquée, de l’en-tête générique des outils et du préchargement différé global.
- Ajout de `StudioPageHeader`, progression calculée uniquement depuis `activeProject.stages` et `assets`, avec état neutre à `0/13` et vert réservé aux étapes réellement validées.
- `ProductionSyncStatus` accepte `inline` et rend son détail dans un `<details>` compact de la barre globale ; vocabulaire D1 et médias clarifié.
- Titres de projet tronqués dotés d’un `title`, styles `:focus-visible` ajoutés et en-tête desktop/mobile compacté.
- Outils harmonisés : titres directement visibles, voix off en `h1`, padding de capture réduit, assembleur priorisant « Enregistrer dans le projet », et CapCut libellé « BROUILLON CAPCUT AUDITÉ ».
- H1 internes des vues Idée, Production et Opérations convertis en H2 afin de garantir un seul titre principal par vue.

## Prévention

- Ne pas réintroduire un second sélecteur de projet, un parcours horizontal ou un statut de visite présenté comme validation.
- Toute progression affichée doit être dérivée des étapes métier persistées ; les métadonnées D1 ne doivent pas être décrites comme confinées au navigateur.
- Chaque route du shell doit garder un seul `h1`, des contrôles clavier focalisables et un contenu métier visible sans hero redondant.

## Validation

- `pnpm typecheck` : réussi.
- `pnpm lint` : réussi, avec un avertissement préexistant sur `<img>` dans `capcut-control-room.tsx`.
- `pnpm build` : réussi.
- `pnpm test` : build réussi et 122 tests réussis.
- `node --test tests/studio-navigation-contract.test.mjs` : 6 tests réussis.
- `git diff --check` : réussi.
- Navigateur local : Idée, Production, Opérations, Motion, Atlas et l’outil Transitions CapCut vérifiés ; le centre D1 inline s’ouvre ; le parcours horizontal est absent ; le rendu CapCut affiche « BROUILLON CAPCUT AUDITÉ » ; les vues principales exposent un seul `h1`.

## Limites / risques

- Le contrôle mobile complet dépend de la largeur de la fenêtre utilisée pour la validation ; les règles responsive sont bornées à `760px` et doivent être recontrôlées sur un appareil réel avant diffusion publique.
- Les statuts D1 décrivent une synchronisation de métadonnées et ne constituent pas une garantie de sauvegarde hors machine pour les médias.
