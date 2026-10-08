# Atelier Workbench · refonte v3 (historique)

Cette passe compare le code natif aux six captures utilisateur, puis recompose les 36 vues recensées. Elle vise une hiérarchie et des pages métier refaites, en gardant les commandes, les liaisons et les états réels. Les PNG sont des maquettes éditables générées par `generate_v3_mockups.py`, pas des captures de l’application.

## Revue visuelle

![Accueil actif avec panneau Terminal et menu ouvert](native/home-active-terminal-menu.png)

![Contact sheet des dix-huit modules natifs](native/modules-v3-contact-sheet.png)

![États du navigateur, des docks et du mode Outils web](native/docks-v3-contact-sheet.png)

![Destinations et écrans principaux](native/destinations-v3-contact-sheet.png)

Voir [l’audit de comparaison v1/v2/v3](../COMPARISON-AUDIT.md), [la spécification complète](implementation-spec.md) et [les contrôles par écran](implementation-spec.json).

## Décisions de fidélité

- L’accueil reprend le projet et le menu Terminal de la première capture jointe, avec les mêmes `projectId`, `draftId`, cinq exécutions, zéro exécution active et quatre erreurs HyperFrames.
- Le rail iconographique des destinations reste à gauche, à l’endroit indiqué par la flèche, tandis que le panneau adjacent reste dédié à la recherche et au catalogue des modules. L’accueil et les pages ont une composition par métier; la palette graphite et lime sert de thème sombre de proposition.
- Les états Terminal à droite ou en bas, Navigateur à droite ou agrandi, Ports et WebView claire gardent leurs rôles. Les valeurs propres à la machine (ports, PID et chemins) ne sont pas fabriquées.
- Chaque capture de module utilise l’état vide isolé décrit dans `../observations/build-current/README.md`. Les gardes et les actions désactivées restent visibles.
- Le contenu `/tools` lié à un projet n’a pas été dessiné : l’application le bloque sans projet actif. Aucun projet n’a été créé pour débloquer ces routes.

## État après comparaison utilisateur

La comparaison des six captures natives a montré que cette galerie gardait les mêmes bandes de menus et d’onglets, le rail avec catalogue voisin, le canvas central et les docks de l’application. Elle corrigeait le contenu sans refaire l’architecture visuelle. L’utilisateur a jugé le résultat trop proche de l’existant; ne pas l’utiliser comme base d’implémentation. La proposition suivante est [Focused Workspace v5](../v5-focus-workspace/README.md). Les routes métier `/tools` liées à un projet restent à capturer avec un contexte autorisé.
