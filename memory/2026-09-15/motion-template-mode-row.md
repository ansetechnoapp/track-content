# Rangée desktop pour les blocs de mode du template Motion — 15 septembre 2026

## Contexte

Dans l'éditeur de template Motion (`/tools?tool=motion`, onglet `Éditeur du template`), les trois blocs `Format de sortie`, `Arrière-plan` et `Organisation des images` s'empilaient verticalement sur toute la largeur, même sur écran bureau, ce qui allongeait inutilement la page avant la section Automatisation.

## Faits observés

- Les trois `fieldset` (`motion-template-format-mode`, `motion-template-background-mode`, `motion-template-image-mode`) étaient rendus en blocs successifs pleine largeur dans `app/components/motion-template-workspace.tsx`.
- Leur mise en page était décrite dans `app/globals.css` : options internes en grille 2 colonnes, mais chaque bloc occupait seul une ligne du formulaire.
- Les paliers responsifs existants du fichier sont `max-width: 1300px` et `max-width: 760px`.

## Cause confirmée

Aucun conteneur ne regroupait les trois blocs : chaque `fieldset` était un enfant direct de `.motion-template-editor`, donc forcément empilé, quel que soit l'écran.

## Résolution appliquée

- Les trois `fieldset` sont maintenant enveloppés dans un `<div className="motion-template-mode-row">` dans `motion-template-workspace.tsx`.
- Nouvelle règle CSS `.motion-template-mode-row` : grille 3 colonnes égales (`repeat(3, minmax(0, 1fr))`), `align-items: stretch`, marge nulle sur les enfants pour reprendre l'espacement de la grille.
- Palier `max-width: 1300px` : la rangée passe à 2 colonnes et `Organisation des images` s'étend sur toute la largeur (`grid-column: 1 / -1`).
- Palier `max-width: 760px` : la rangée passe à 1 colonne, les trois blocs s'empilent comme avant.

## Prévention à conserver

- Tout nouveau bloc de mode ajouté dans cet éditeur doit être placé dans `.motion-template-mode-row` (ou une rangée équivalente) plutôt qu'en enfant direct de l'éditeur.
- Les grilles de l'éditeur doivent utiliser `minmax(0, 1fr)` pour éviter les débordements à contenu large.
- Respecter les paliers existants 1300 px et 760 px pour rester cohérent avec le reste de la surface Motion.

## Validation réalisée

- `pnpm run typecheck` : aucune erreur.
- Test de contrat `tests/motion-visual-story-contract.test.mjs` : 2/2 réussis.
- Vérification navigateur sur le serveur dev local `localhost:3101` : la rangée est bien en 3 colonnes égales sur grand écran (chaque `fieldset` sur la même ligne), 2 colonnes à 1300 px et empilement simple sous 760 px ; aucune erreur console liée au changement.
