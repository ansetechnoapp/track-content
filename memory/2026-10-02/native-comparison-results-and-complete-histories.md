# Résultats Comparaison et historiques Desktop

## Faits observés et causes confirmées

Le panneau Comparaison ouvrait ses fichiers et lisait les rapports JSON/Markdown directement sur le fil egui, sans revalidation SHA-256. Il conservait une seconde implémentation des actions de résultats, alors que les workers partagés existent déjà. Son historique s’arrêtait à huit opérations; Compilation s’arrêtait à douze et Classification média à huit. La Classification dépendait aussi implicitement du chargement projet-scopé pour son historique.

## Résolution appliquée

- Les rapports Comparaison passent par `project_tool_artifacts`, puis `module_artifact_actions` : projet/module explicites, consultation UTF-8 bornée, empreinte, copie par blocs sans écrasement et worker en arrière-plan.
- Les trois historiques affichent toutes les opérations chargées du projet; Classification contrôle explicitement le `projectId`. Le centre Opérations conserve sa recherche et ses filtres.
- Le catalogue Comparaison distingue ces raccordements du parcours visuel et de l’essai sur copie réelle, encore non validés.

## Prévention

Réutiliser les actions communes et contrôler le projet au point d’affichage. Ne pas présenter une liste tronquée comme historique complet. Garder les limites propres à une comparaison audio ou à un aperçu d’accueil distinctes de l’historique des opérations.

## Validation

Changements source effectués après le staging r31. `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` passe : 118 réussis, 0 échec, 1 ignoré. Le test existant de `project_tool_artifacts` couvre l’exclusion d’un autre projet et d’un autre module. Prochain paquet et validation visuelle des actions GUI restent à consigner.

## Limites

Ces changements ne rendent pas les modules entièrement portés. Aucun projet CapCut utilisateur n’a été modifié. L’archive r31 ne contient pas cette évolution; r32 l’inclut et passe le smoke installé. Le contrôle visuel de ces écrans reste à faire.
