# Refonte du sélecteur de projet dans la navbar — 5 septembre 2026

## Contexte

- Ajustement ciblé du shell commun du studio après retour visuel sur la présentation « PROJET ACTIF » dans la barre supérieure.
- Périmètre limité à l’identité visuelle du bouton de changement de projet, à son accessibilité et à son comportement responsive ; le gestionnaire de projets et la sélection métier restent inchangés.

## Symptôme observé

- Le projet actif apparaissait comme une grande carte blanche bordée, avec un libellé en capitales et trois niveaux de texte peu différenciés.
- Sur petit écran, le contexte projet pouvait prendre trop de place par rapport aux contrôles de synchronisation et de thème.
- Après la première passe, le bouton restait visuellement trop haut dans la barre et occupait encore trop de hauteur.

## Cause confirmée

- `studio-project-launcher` utilisait le style générique d’un bouton encadré sans repère d’identité visuelle du projet et sans séparation nette entre statut, titre et métadonnées.
- La barre d’actions ne réservait pas une grille explicite aux contrôles du projet, de la synchronisation et du thème en responsive.

## Résolution

- Ajout d’un monogramme calculé depuis le titre du projet, d’un indicateur de projet actif, d’une hiérarchie typographique resserrée et d’un chevron séparé dans `app/components/unified-studio-shell.tsx`.
- Refonte du bouton dans `app/globals.css` : accent violet discret, surface légère, états hover/focus, variante sombre et grille mobile compacte.
- Deuxième passe : navbar desktop portée à 72 px avec `box-sizing` explicite pour créer un espace vertical régulier, bouton réduit à une densité de 44 px minimum et monogramme ramené à 28 px ; le mode mobile conserve une hauteur automatique.
- Le clic continue d’ouvrir le gestionnaire de projets et le nom complet reste disponible via le titre natif et le libellé accessible.

## Prévention

- Garder le sélecteur global comme un contrôle d’identité et d’ouverture du gestionnaire, sans y mélanger les actions de page.
- Conserver une hiérarchie lisible entre statut, nom du projet et métadonnées, avec un comportement compact sous 760 px.

## Validation

- `pnpm exec eslint app/components/unified-studio-shell.tsx` : réussi.
- `pnpm typecheck` : réussi.
- `pnpm run build` : réussi.
- `node --test tests/studio-navigation-contract.test.mjs` : 10 tests réussis.
- `git diff --check` : réussi ; les avertissements restants concernent la conversion de fin de ligne déjà présente dans plusieurs fichiers suivis.

## Limites / risques

- Le rendu visuel final dépend des dimensions de la fenêtre et du thème actif ; le contrôle sur appareil réel reste utile avant une diffusion publique.
