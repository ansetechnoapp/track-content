# Vue note Markdown — 5 septembre 2026

## Contexte

- Surface concernée : éditeur plein écran d’une carte de l’Inbox `Brouillons`.
- Demande : ajouter une vue qui donne l’impression de travailler dans une note tout en conservant le contenu Markdown.

## Symptôme observé

- La première version de `Vue note` était un aperçu décoratif en lecture seule.
- Elle laissait visibles l’éditeur complet et ses panneaux autour de la note, alors que le besoin était un espace d’écriture sans distraction.

## Cause confirmée

- Le composant `DraftEditor` rendait la note comme un aperçu séparé au lieu de créer une surface éditable.
- Aucun aller-retour entre le DOM édité et `bodyMarkdown` n’existait.

## Résolution

- `DraftEditor` possède maintenant une branche plein écran `note` qui ne rend ni en-tête, ni sidebar, ni onglets, ni sections annexes, ni pied de page.
- `FullscreenMarkdownNoteEditor` permet d’éditer le titre dans la note et le corps via `contentEditable`.
- Le Markdown initial est rendu par `renderSafeMarkdown`, puis le DOM édité est reconverti en Markdown par `editableHtmlToMarkdown`; `bodyMarkdown` reste la donnée persistée.
- Les raccourcis titres, listes, citations, gras, code inline et liens HTTP sont pris en charge. Le collage est converti en texte brut et les URLs sont validées par `validUrl`.
- Échap revient d’abord à l’éditeur complet puis ferme la carte ; Ctrl/Cmd+S déclenche la sauvegarde existante et la saisie reste autosauvegardée silencieusement.
- Ajout d’une surface papier responsive et compatible avec le thème sombre dans `app/globals.css`.
- Mise à jour du test contractuel dans `tests/browser-drafts.test.mjs`.

## Prévention

- Ne pas injecter de HTML utilisateur directement : le rendu initial passe par `renderSafeMarkdown`, le collage garde uniquement le texte utile et les liens acceptés sont limités à HTTP/HTTPS.
- Ne pas réinitialiser `innerHTML` à chaque frappe : la synchronisation ne rerend la note que lorsque le Markdown externe change, afin de conserver la sélection et le curseur.
- Ne pas élargir le périmètre Markdown sans mettre à jour les deux conversions et leurs tests.

## Validation

- `pnpm typecheck` : réussi.
- `pnpm build` : réussi après une première copie Drizzle intermittente ; la relance est passée complètement.
- `node --experimental-strip-types --test tests/browser-drafts.test.mjs tests/idea-draft.test.ts` : 9 tests réussis.
- Le serveur de développement a été tenté pour la preuve visuelle, mais l’optimisation Vite a retardé l’ouverture du port pendant le contrôle ; aucune capture interactive n’est déclarée comme validation.

## Limites / risques

- La vue prend en charge le sous-ensemble Markdown déjà compris par le projet ; elle ne vise pas un éditeur Markdown complet.
- La preuve interactive navigateur reste à refaire lorsque le serveur de développement démarre normalement ; les contrôles statiques, typecheck, build et tests ciblés sont validés.
