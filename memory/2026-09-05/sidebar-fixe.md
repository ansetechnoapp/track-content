# Sidebar fixe du shell studio — 5 septembre 2026

## Contexte

- Correction du shell principal `/studio` après signalement visuel de l’utilisateur.
- La capture fournie montrait une sidebar qui ne restait pas fixe pendant le défilement du contenu.

## Symptôme observé

- La navigation latérale du studio n’était pas garantie comme panneau fixe au viewport.
- Le shell utilisait une grille et une sidebar en `position: sticky`, ce qui laissait le comportement dépendre de la hauteur et du contexte de défilement du shell.

## Cause confirmée

- `app/globals.css` déclarait `.studio-shell` en grille et `.studio-sidebar` uniquement en `position: sticky`.
- La navigation desktop n’avait donc pas de positionnement viewport explicite ni de largeur réservée hors flux pour le contenu principal.

## Résolution

- `.studio-shell` passe en bloc avec la variable `--studio-sidebar-width`.
- `.studio-sidebar` est fixée de `top` à `bottom` du viewport, avec `height: 100dvh`, largeur explicite et défilement interne vertical.
- `.studio-main` réserve la largeur de la sidebar via `margin-left`.
- Sous `760px`, la sidebar revient en position relative et le contenu reprend toute la largeur afin de conserver le shell mobile compact.

## Prévention

- Tester séparément le défilement desktop et le parcours mobile avant toute modification du shell.
- Toute nouvelle variante de sidebar desktop doit conserver un panneau indépendant du flux et un offset identique sur le contenu principal.
- Ne pas appliquer le mode fixe au breakpoint mobile, où la navigation fait partie du flux de l’application.

## Validation

- `pnpm typecheck` réussi.
- ESLint ciblé sur `app/components/unified-studio-shell.tsx` réussi.
- `pnpm build` réussi.
- `git diff --check` réussi.

## Limites / risques

- La validation réalisée ici est statique et de build ; un contrôle visuel manuel du défilement dans le navigateur reste utile après rechargement de la page.
