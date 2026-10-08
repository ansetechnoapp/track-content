# Spécification v5 · Focused Workspace

Les 37 maquettes sont générées par `generate_v5_mockups.py`; leurs propriétaires, états et actions sont indexés dans `implementation-spec.json`. Elles reprennent les six captures natives fournies et les 18 états projetless observés dans `../observations/build-current/README.md`.

## Direction

- Un bandeau fusionne commandes globales, onglets et contexte de projet. Le rail de destinations reste à l’extrême gauche. La bibliothèque conserve la recherche, les 18 modules, les deux ressources et l’ouverture dans l’onglet courant ou un nouvel onglet, mais elle se déploie depuis le rail au lieu d’occuper en permanence une deuxième colonne. `module-library-open.png` expose cet état.
- Canvas central reconstruit autour du flux de production. L’identité projet devient un ruban, les quatre indicateurs forment un ledger horizontal, le plan a sa propre zone de travail, et les échecs deviennent une file d’attention distincte de l’activité récente.
- Chaque module adopte une composition adaptée à son travail : revue de segments, réglages de capture, chaîne audio, templates CapCut, cues et aperçu vertical, registre de scripts ou état bloqué par un projet absent.
- Graphite, surfaces sobres et accent lime pour la variante sombre. Clair/Sombre/Automatique et densité Standard/Compact restent des réglages de l’application.
- Les panneaux Terminal/Journal/Ports/Sortie, le navigateur et leurs commandes restent accessibles. Outils web garde son shell sans rail, avec `Panneaux` et `Panneau bas`; le Terminal reste docké à droite et Ports occupe le bas du workspace jusqu’au bord du Terminal.

## Comparaison au code natif

La première galerie avait un projet vide et des cartes de tâches inventées. La v2 corrigeait les données, mais reproduisait presque le découpage et l’ordre de l’accueil natif. La v3 et la v4 ont été comparées aux captures utilisateur : elles conservent les mêmes bandes de menus et d’onglets, le catalogue à gauche, le canvas central et le panneau droit; les variations de l’accueil ne suffisent pas au critère « refait de zéro ». La v5 propose une autre architecture visuelle : un seul bandeau de commandes, un rail natif, une bibliothèque repliable et un canvas plus large. La première maquette Outils web a été corrigée après comparaison : elle ajoutait à tort le rail et faisait passer Terminal/Ports devant la même surface. La nouvelle image conserve le shell Outils web sans rail, docke Terminal à droite et limite le panneau Ports au workspace inférieur. Les structures des 18 modules restent dessinées depuis les commandes et états capturés, avec les actions inactives clairement rendues. Le [rapport](../COMPARISON-AUDIT.md) distingue les différences de structure des éléments conservés.

Les six images de la comparaison couvrent : Accueil avec Terminal et menu `+`, Navigateur docké, Navigateur agrandi, Terminal inférieur, Ports et mode Outils web. Le viewport de référence est 1920 × 1030. L’accueil garde les valeurs exactes de la capture jointe. Outils web masque le rail comme dans le code courant; le Terminal reste une colonne droite et le panneau Ports s’arrête à son bord. Les états des modules sont les fixtures isolées, sans projet. Aucune route métier `/tools` liée à un projet n’a été ouverte ni fabriquée.

## Correspondance et limites

- `screens` indique le nom de chaque fichier, le type d’état et sa source dans `implementation-spec.json`.
- `module_workflows` identifie les propriétaires egui et les capacités documentées par le catalogue natif; cela ne signifie pas que toutes sont activées dans l’état vide montré.
- `captured_state_file` et `captured_state` distinguent les commandes visibles dans les captures des capacités disponibles seulement après préconditions.
- Les maquettes ne prouvent pas les tailles minimales, les thèmes clairs, les DPI Windows ou la navigation clavier. À vérifier sur l’interface exécutée pendant l’implémentation.
- Les écrans `/tools` dépendant d’un projet demeurent hors de cette galerie parce que la garde applicative les empêche de s’ouvrir sans projet; le registre réel n’a pas été modifié pour les déverrouiller.

## Statut

V5 est une proposition à revoir sur les six états joints et les propriétaires de contrôle. Elle n’est pas une capture de l’application ni une approbation de l’implémentation. Chaque page générée doit être inspectée avant toute modification Rust fondée sur cette version.
