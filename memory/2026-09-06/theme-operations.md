# Harmonisation du thème de l’espace Opérations — 6 septembre 2026

## Contexte

- Projet Track Content Studio, route `/studio?environment=operations`.
- Correction demandée après une capture montrant un en-tête et un shell clairs au-dessus d’un espace Opérations entièrement sombre.
- Aucun achat, service externe ou nouvelle dépendance utilisé.

## Symptôme observé

- En mode clair, la sidebar et les en-têtes du studio étaient clairs/sombres selon leur propre thème, mais les métriques, cartes, champs et panneaux Opérations restaient presque noirs.
- Le bouton clair/sombre fonctionnait au niveau du shell, mais son effet n’était pas visible de manière cohérente dans l’espace Opérations embarqué.

## Cause confirmée

- Les règles `.live-deck` de l’ancien espace Opérations contenaient des couleurs sombres littérales pour le fond, les surfaces, les bordures, les boutons, les champs, les tableaux et les messages.
- Le pont de thème existant ciblait d’autres modules et ne redéfinissait pas les couleurs de `.live-deck-embedded`.

## Résolution

- Ajout de tokens `--live-*` dans `.live-deck`, avec conservation de la palette sombre historique par défaut.
- Remplacement des couleurs littérales des éléments Opérations par ces tokens.
- Ajout d’une palette claire dans `.studio-shell[data-studio-theme="light"] .live-deck-embedded` et déclaration explicite de `color-scheme` pour les modes clair et sombre.
- Ajout d’un contrat de régression dans `tests/studio-navigation-contract.test.mjs`.

## Prévention

- Toute surface legacy montée dans le shell doit consommer ses propres tokens de couleur, redéfinis par le thème du shell lorsqu’elle est embarquée.
- Une palette sombre propre au contenu doit rester limitée à une zone explicitement prévue, et ne pas couvrir une surface de travail claire par défaut.

## Validation

- `pnpm run build` : réussi.
- `pnpm run typecheck` : réussi.
- `pnpm exec eslint app/components/dola-operations-deck.tsx` : réussi.
- `node --test tests/studio-navigation-contract.test.mjs` : 11 tests réussis.
- `git diff --check` : réussi.

## Limites / risques

- La validation visuelle finale dans un navigateur n’a pas été relancée, car la demande fournissait une capture de référence sans demander un test navigateur explicite.
- Les vidéos restent volontairement noires dans leur zone de lecture ; cela correspond au contenu média et non au fond du thème Opérations.
