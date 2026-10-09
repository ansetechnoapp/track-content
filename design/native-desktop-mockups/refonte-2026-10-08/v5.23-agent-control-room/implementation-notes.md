# Notes d’implémentation — Accueil agents v5.23

## Propriétaires

- `app/home_dashboard_ui.rs::home_screen` : état actif, CTA, actions, métriques, plans, erreurs et exécutions.
- `app/home_dashboard_ui.rs::show_home_plan`, `show_home_executions`, `show_home_issues` : groupes de contenu et leurs actions.
- `app/shell_ui.rs` : navigation, onglets, docks et contexte du shell.

## État de référence

La capture [home-current-v523-projectless.png](../observations/build-current/home-current-v523-projectless.png) vient du build `gui-diagnostics` `25dc05e30e6712f1ee75dcb18abcf9345b8158e10ce0f33c12666db3df995eaa`, en 1600 × 1000. Profil temporaire isolé; racine projet synthétique vide. Auto suit Windows clair, densité Standard, aucun projet actif, zéro plan récent, zéro script, zéro script actif, zéro échec non résolu. Le bouton de création est désactivé; les actions de navigation/actualisation restent visibles. Capture sans interaction.

## Comparaison code–capture–maquette

| Élément | Build courant | Maquette v5.23 |
|---|---|---|
| Projet | `PROJET REQUIS`, aucun projet importé ou sélectionné; texte exact sur le rattachement au `projectId`. | Même état, sans identifiant ni titre inventé. CTA création toujours désactivé. |
| Actions | `Projets`, `Voir les exécutions`, `Consulter les ressources Stickman`, `Actualiser le suivi`. | Quatre commandes conservées en rangée secondaire. |
| Métriques | Plans récents, historique de scripts, activités et erreurs à reprendre : tous à zéro dans cette capture. | Quatre tuiles utilisant les mêmes compteurs et libellés. |
| Plan | Sans projet : `Choisis un projet actif pour afficher ses plans et tâches.` et accès projets. | Même message et action dans la zone Plan et tâches. |
| Exécutions | Aucun script récent dans le périmètre actif; aucun plan récent ne peut être montré sans projet. | Les deux conditions vides restent distinctes dans la carte Exécutions récentes. |
| Reprise | Aucune erreur non résolue; anciennes tentatives conservées dans l’historique. | Même message et commande « Consulter tous les résultats ». |
| Coque | Menu, onglets, rail, commandes Atelier/Outils web et docks restent natifs. | État du shell aligné sur la capture; le contenu React `/tools` n’est pas inclus. |

L’ancienne image `native/home.png` est rejetée comme référence : elle inventait un état de démonstration, une prochaine étape et un panneau de contexte non représentés par la capture projectless. La composition active de v5 présente des erreurs/activité provenant d’une autre fixture et ne prouve pas le même état. La maquette v5.23 est limitée à la capture projectless ci-dessus; le cas actif exige une capture diagnostique synthétique correspondante avant d’être utilisé comme preuve.

## Implémentation réalisée

`home_screen` recompose les quatre métriques en tuiles à largeur égale et les trois groupes en colonnes adaptatives à partir de 1 300 points. Entre 920 et 1 300 points, Plan et validations restent côte à côte et les exécutions prennent toute la largeur; en dessous, chaque zone revient à une colonne. La bande du projet occupe la largeur disponible et les panneaux vides gardent une hauteur stable. Les mêmes helpers conservent leurs données, boutons, gardes et actions. Aucune donnée n’est persistée par cette page.

Le [rendu post-build](../observations/build-current/home-current-v523-final.png) a été capturé à 1600 × 1000 dans le profil TEMP isolé et comparé à la maquette. Le build `gui-diagnostics` compile. Aucun état d’exécution, erreur ou plan n’est fabriqué pour remplir les cartes.

La parité interactive des CTA et les états avec projet, plan, exécutions et erreurs n’ont pas été simulés. Le framebuffer vérifie l’organisation visuelle et l’état projectless, pas les parcours d’action.
