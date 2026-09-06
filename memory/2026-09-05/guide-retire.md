# Suppression de la page Guide — 5 septembre 2026

## Contexte

- Demande de suppression de la page affichée sous « Guide du parcours » dans Outils du studio.
- La capture montrait la page sombre « Un dossier, cinq environnements » ouverte dans `/studio`.

## Symptôme observé

- La page Guide était encore accessible depuis la sidebar, le centre de sauvegarde et la route historique `/v2/guide`.
- Une ancienne session sans outil explicite pouvait ouvrir cette page par défaut.

## Cause confirmée

- `unified-studio-shell.tsx` déclarait l’outil `guide` dans `TOOL_OPTIONS` et rendait `ProductionGuideContent`.
- `production-sync-status.tsx` proposait le lien « Guide et sauvegardes ».
- `app/v2/guide/page.tsx` redirigeait encore vers cet outil.

## Résolution

- Retrait de l’entrée « Guide du parcours » et de son rendu du shell.
- Suppression du lien Guide dans le centre de sauvegarde.
- Suppression de `app/components/production-guide-content.tsx` et `app/v2/guide/page.tsx`.
- Le premier outil réel devient « Paroles et transcription » pour les sessions anciennes ou incomplètes.

## Prévention

- Lorsqu’un outil est retiré, supprimer simultanément son entrée de navigation, son rendu, ses liens secondaires, sa route legacy et son fallback de session.
- Conserver un test contractuel qui vérifie l’absence de l’outil retiré.

## Validation

- Tests de session et de navigation mis à jour pour l’absence de `guide`.
- Vérification statique des références restantes avant build.
- `pnpm build` réussi ; la liste des routes générées ne contient plus `/v2/guide`.

## Limites / risques

- Les anciens favoris `/v2/guide` ne sont plus une page valide ; il faut utiliser `/studio` et choisir un outil disponible.
