# Sélecteur de projet Studio enrichi — 11 septembre 2026

## Contexte

Dans `Track Content Studio`, la zone compacte du projet actif ouvrait uniquement `StudioProjectManager`. L’objectif était d’en faire un sélecteur de projet directement exploitable, sans modifier la persistance, les liens Studio/CapCut ni les autorités de navigation.

## Symptôme observé

Le contrôle présentait le projet actif mais ne permettait pas de comparer rapidement les projets disponibles, leur progression, leur niche ou leur statut. Il fallait ouvrir le gestionnaire plein écran pour changer de projet.

## Cause confirmée

Le shell utilisait un bouton `studio-project-launcher` dont l’unique action était `setProjectManagerOpen(true)`. Le gestionnaire restait adapté à la recherche, la création et l’archivage, mais pas au changement compact de contexte.

## Résolution

- Création de `StudioProjectSelector` dans `app/components/studio-project-selector.tsx`.
- Affichage du projet actif, du format, de la niche, de la progression et du statut dans un menu ancré.
- Tri des projets actifs par dernière modification, avec contexte en lecture seule pour le projet courant archivé.
- Navigation conservée via `selectProject()` puis `navigate()` ; le bouton « Gérer les projets » conserve `StudioProjectManager`.
- Ajout des comportements clavier, du clic extérieur, d’Échap, de la fermeture après sélection et des rôles ARIA `combobox`, `listbox` et `option`.
- Styles responsive clair/sombre ajoutés dans `app/globals.css` sans réintroduire l’ancienne grande carte mobile.
- Contrats de navigation et d’accessibilité ajoutés dans `tests/studio-navigation-contract.test.mjs`.

## Prévention

Les futurs changements du contexte projet doivent garder `selectProject()` et `navigate()` comme autorités uniques, limiter l’état du sélecteur à l’ouverture et à la ligne survolée, et ne jamais contourner les règles d’identité Studio/CapCut.

## Validation

- Navigateur local : sélection par clic et clavier, fermeture automatique, gestionnaire conservé, projet sans contexte et projet archivé couverts par le composant.
- Affichages desktop/mobile et clair/sombre contrôlés visuellement ; aucune erreur ou alerte console détectée.
- 32 contrats ciblés réussis.
- ESLint ciblé, typecheck global et build réussis.
- TypeScript isolé du nouveau composant réussi.

## Limites / risques

La création, la recherche et l’archivage restent volontairement dans le gestionnaire plein écran. Le statut affiché décrit la liaison Studio enregistrée ; la surveillance de l’inventaire CapCut conserve sa responsabilité de réconciliation en cas de suppression externe.
