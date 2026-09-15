# Onglets Production spécialisée / Animation Motion — 2026-09-14

## Contexte

Le catalogue de templates de `/tools` affichait les chaînes multi-outils et les recettes Motion classiques dans deux sections verticales. L’objectif était de permettre un basculement clair entre les deux modes de production.

## Symptôme observé

Les deux familles étaient visibles simultanément, ce qui allongeait fortement la page et mélangeait deux chaînes de production différentes dans le même flux.

## Cause confirmée

`app/components/motion-template-workspace.tsx` rendait directement deux `TemplateCollection` successives lorsque la recherche était vide.

## Résolution

- Ajout de deux onglets accessibles dans `/tools` : `PRODUCTION SPÉCIALISÉE` et `ANIMATION MOTION`.
- Conservation des compteurs dynamiques, de la recherche et du filtre de famille.
- Le filtre `multi-tool-pipeline` ouvre automatiquement l’onglet spécialisé ; les autres familles ouvrent l’onglet Motion.
- Ajout d’un état vide indépendant pour l’onglet sélectionné et d’un style responsive dans `app/globals.css`.
- Audit senior : les deux panneaux de catalogue sont maintenant toujours présents avec des identifiants stables, `aria-labelledby`, `tabIndex` cohérent et `hidden` sur le panneau inactif ; cela évite un `aria-controls` qui pointait vers un élément absent du DOM.

## Prévention

Les futures familles de recettes doivent être rattachées à un onglet explicite plutôt que rendues en sections concurrentes dans le même flux. La surface concernée reste `/tools`; `/studio` n’est pas modifiée.

## Validation

- `pnpm exec tsc --noEmit` : réussi.
- `pnpm exec eslint app/components/motion-template-workspace.tsx` : réussi.
- `node --test --experimental-strip-types tests/motion-visual-story-contract.test.mjs` : 2/2 réussis.
- Contrat + tests domaine Motion : 14/14 réussis.

## Limites / risques

L’onglet actif est conservé pendant le montage du composant, mais n’est pas persisté après rechargement de la page. Les données et recettes restent inchangées.
