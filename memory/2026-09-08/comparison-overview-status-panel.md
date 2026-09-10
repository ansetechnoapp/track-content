# Déplacement de l’aperçu dans l’état du montage — 8 septembre 2026

## Contexte

- Interface du comparateur A/B sur `/studio?environment=tools&tool=comparison`.
- Demande de regrouper « Aperçu du montage » avec « État du montage », sans modifier les données du projet ni l’automatisation CapCut.

## Symptôme observé

- La grande carte d’aperçu occupait le haut de la colonne de travail.
- Le suivi de préparation était rendu séparément dans le panneau latéral droit.

## Cause confirmée

- `app/components/video-comparison-builder.tsx` rendait `comparison-overview-card` dans `comparison-content-column`, avant le parcours en six étapes, alors que `comparison-status-panel` était son frère dans la grille principale.

## Résolution

- Déplacement de l’unique `comparison-overview-card` dans `comparison-status-panel`, immédiatement après l’en-tête « État du montage ».
- Passage du titre imbriqué au niveau `h3` pour conserver une hiérarchie accessible sous « Suivi de préparation ».
- Adaptation compacte des sources A/B et du profil à la largeur du panneau latéral.
- Limitation du panneau sticky à la hauteur du viewport avec défilement vertical interne ; sous 1000 px, le panneau redevient statique et sans défilement interne.
- Conservation du comportement mobile existant, où le grand panneau latéral reste masqué au profit du parcours compact.
- Vérification de la checklist latérale : son rendu répétait les états déjà visibles dans les six étapes du workflow. Suppression de `comparison-status-items` et de ses styles dédiés, sans supprimer `readinessItems`, qui reste utilisé par le compteur, la progression et la prochaine action.
- Vérification du bloc « Prochaine action » : son bouton ne faisait que conduire vers la première étape incomplète, déjà accessible par le stepper, les accordéons et les boutons de navigation du workflow. Suppression de `comparison-next-action`, de ses styles et de sa logique de navigation dédiée.

## Prévention

- Garder un seul exemplaire de l’aperçu dans le DOM et le rendre à l’intérieur de `comparison-status-panel`.
- Toute extension du panneau latéral doit préserver l’absence de débordement horizontal et l’accès à tous les contrôles par défilement.
- Ne pas dupliquer l’état des sources ou du profil pour réaliser ce regroupement visuel.
- Ne pas réintroduire une seconde checklist dans `comparison-status-panel` lorsque le workflow expose déjà les étapes et leur état.
- Garder les contrôles de progression et les actions principales dans leurs surfaces dédiées ; ne pas ajouter un encart d’action qui répète la navigation du workflow.

## Validation

- Test contractuel dédié : l’aperçu est unique et son nœud se trouve entre l’ouverture et la fermeture du panneau d’état.
- `node --test tests/studio-navigation-contract.test.mjs` : 21 tests réussis.
- `pnpm run typecheck` : réussi.
- ESLint ciblé sur le composant et le test : réussi.
- `pnpm run build` : réussi.
- Contrôle navigateur local à 1265 × 712 : aperçu unique dans le panneau droit, largeur du panneau 286 px, aucun débordement horizontal du document et accès aux contrôles par le défilement interne.
- Contrat de régression ajouté : la checklist `comparison-status-items` et ses styles ne sont plus présents, tandis que le compteur et le statut de traitement local restent présents ; suite ciblée : 25 tests réussis.
- Contrat de régression étendu : `comparison-status-items`, `comparison-status-item` et `comparison-next-action` ne sont plus présents, et les variables/fonctions de navigation dédiées ont disparu ; la suite ciblée passe avec 25 tests.

## Limites / risques

- Sur un viewport desktop peu haut, le panneau d’état doit être défilé pour passer de l’aperçu aux contrôles inférieurs.
- Aucun projet CapCut, média ou lien Studio / CapCut n’a été créé, modifié ou supprimé par ce changement d’interface.
