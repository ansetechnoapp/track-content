# Spécification v4 · Production Board

Les 36 maquettes sont générées par `generate_v4_mockups.py`; leurs propriétaires, états et actions sont indexés dans `implementation-spec.json`. Elles reprennent les six captures natives fournies et les 18 états projetless observés dans `../observations/build-current/README.md`.

## Direction

- Rail iconographique des destinations séparé du panneau de recherche/catalogue des modules; les destinations restent à l’endroit indiqué par la flèche de la demande précédente.
- Canvas central reconstruit autour du flux de production. L’identité projet devient un ruban, les quatre indicateurs forment un ledger horizontal, le plan a sa propre zone de travail, et les échecs deviennent une file d’attention distincte de l’activité récente.
- Chaque module adopte une composition adaptée à son travail : revue de segments, réglages de capture, chaîne audio, templates CapCut, cues et aperçu vertical, registre de scripts ou état bloqué par un projet absent.
- Graphite, surfaces sobres et accent lime pour la variante sombre. Clair/Sombre/Automatique et densité Standard/Compact restent des réglages de l’application.
- Les panneaux Terminal/Journal/Ports/Sortie, le navigateur, le mode Outils web et leurs commandes sont conservés comme états du shell. Les ports, PID, chemins ou projets absents ne sont pas inventés.

## Comparaison au code natif

La première galerie avait un projet vide et des cartes de tâches inventées. La v2 corrigeait les données, mais reproduisait presque le découpage et l’ordre de l’accueil natif. La v3 avait corrigé plusieurs erreurs de contenu, mais sa comparaison avec les captures utilisateur a révélé une composition encore trop proche. V4 conserve les fonctions et états vérifiés tout en refaisant l’ordre des blocs de l’accueil et en gardant une seule navigation de destination. Les structures des 18 modules sont dessinées depuis les commandes et états capturés, avec les actions inactives clairement rendues. Le [rapport](../COMPARISON-AUDIT.md) distingue les différences de structure des éléments conservés.

Les six images de la comparaison couvrent : Accueil avec Terminal et menu `+`, Navigateur docké, Navigateur agrandi, Terminal inférieur, Ports et mode Outils web. L’accueil garde les valeurs exactes de la capture jointe. Les états des modules sont les fixtures isolées, sans projet. Aucune route métier `/tools` liée à un projet n’a été ouverte ni fabriquée.

## Correspondance et limites

- `screens` indique le nom de chaque fichier, le type d’état et sa source dans `implementation-spec.json`.
- `module_workflows` identifie les propriétaires egui et les capacités documentées par le catalogue natif; cela ne signifie pas que toutes sont activées dans l’état vide montré.
- `captured_state_file` et `captured_state` distinguent les commandes visibles dans les captures des capacités disponibles seulement après préconditions.
- Les maquettes ne prouvent pas les tailles minimales, les thèmes clairs, les DPI Windows ou la navigation clavier. À vérifier sur l’interface exécutée pendant l’implémentation.
- Les écrans `/tools` dépendant d’un projet demeurent hors de cette galerie parce que la garde applicative les empêche de s’ouvrir sans projet; le registre réel n’a pas été modifié pour les déverrouiller.

## Statut

V4 est prête pour une revue visuelle; elle n’est pas encore une capture de l’application. L’implémentation attend la revue des pages générées, puis un audit du rendu natif.
