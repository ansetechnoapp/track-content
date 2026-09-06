# Refonte du sélecteur de projets liés — 5 septembre 2026

## Contexte

- Amélioration de la zone « Projets liés » de l’éditeur plein écran des cartes de brouillon dans le Track Content Studio.
- Demande : rendre cette partie plus réfléchie, lisible et personnalisée à partir des captures de l’interface.

## Symptôme observé

- La sidebar affichait une suite uniforme de cases à cocher et de titres, sans résumé des liens déjà choisis, recherche ni distinction entre projets disponibles et projets liés.
- Les titres identiques pouvaient être répétés plusieurs fois et la limite d’affichage pouvait masquer des projets pertinents.

## Cause confirmée

- Le rendu se limitait à `projects.filter(...).slice(0, 20).map(...)` dans `app/components/idea-drafts-inbox.tsx`.
- Aucun état local ne permettait de rechercher, de retirer rapidement un lien ou de regrouper visuellement les projets portant le même titre.

## Résolution

- Ajout d’un sélecteur de contexte personnalisé avec résumé « Liés à cette carte », retraits individuels et retrait global.
- Ajout d’une recherche par titre, niche ou format, d’un compteur de projets disponibles et d’états vides explicites.
- Ajout d’avatars typographiques, de métadonnées de projet et du regroupement dépliable des projets actifs portant le même titre, sans supprimer les identifiants persistés.
- Déduplication des entrées par `projectId` et retrait de la limite arbitraire de 20 projets.
- Fichiers concernés : `app/components/idea-drafts-inbox.tsx`, `app/globals.css`.

## Prévention

- Une relation entre une carte et ses projets doit rester visible comme un contexte choisi, pas comme une liste brute de cases à cocher.
- Ne pas masquer les projets disponibles par une tranche fixe ; préférer la recherche, le regroupement explicite et le défilement local.
- Toute déduplication visuelle doit conserver les `projectId` et permettre de retrouver chaque variante via un groupe dépliable.

## Validation

- `pnpm typecheck` : réussi.
- ESLint ciblé sur `app/components/idea-drafts-inbox.tsx` : 0 erreur, 1 avertissement existant sur l’élément `<img>` d’aperçu local.
- `pnpm build` : réussi.
- `git diff --check` : réussi.

## Limites / risques

- Le regroupement repose sur le titre et les métadonnées visibles ; des projets volontairement homonymes apparaissent donc dans un même groupe dépliable.
- La vérification navigateur interactive n’a pas été exécutée, car elle n’a pas été demandée dans ce tour.
