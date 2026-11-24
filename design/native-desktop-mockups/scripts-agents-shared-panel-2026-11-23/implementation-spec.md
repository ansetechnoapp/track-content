# Spécification — panneau partagé « Scripts agents »

## Portée

Écran : dock commun **Scripts agents**, onglet **Output** (`RightPanelTab::Output`), avec le dock à droite. Deux contextes à conserver : thème Studio sombre lorsque `Screen::EditingStudio` est actif; thème Clair / Sombre / Auto global sur les autres écrans.

## Composition proposée

1. Garder l’accordéon **Scripts agents** du dock comme titre unique. Retirer le second grand titre rendu dans `work_panel_scripts_contents`; garder l’indicateur **Précontrôle en cours…** quand `plan_pending` est vrai.
2. Conserver les quatre boutons et les règles actuelles de disponibilité. Réduire leur hauteur minimale de 38 à 36 points et garder l’étape sélectionnée lisible par le style egui `selected`.
3. Afficher **Rechercher une action** sur une ligne, puis un champ qui prend l’espace libre et **Actualiser** à sa droite. À largeur utile étroite, le bouton garde sa largeur nécessaire et le champ reçoit le reste.
4. Garder **Famille · Tout** et les familles existantes dans le même contrôle; placer le compte `N action(s) · N résultat(s)` à côté, avec retour à la ligne si nécessaire.
5. Garder la carte **Actions**, le même ordre de résultats, les mêmes lignes cliquables et leurs métadonnées. Conserver le scroll existant, limité à 220 points.
6. Garder la fiche sélectionnée et toutes ses rubriques : catégorie, titre, description, risque, durée, réversibilité, ressources, paramètres, résultats prévus, alertes et bouton **Précontrôler cette action**. Ne pas déplacer ni déclencher l’action.
7. Dans le scroll de la fiche, autoriser la hauteur naturelle si le contenu tient; au-delà de l’espace restant, le scroll vertical prend la place disponible et garde tous les champs accessibles.

## Thèmes et styles

- **Studio** : avant de rendre l’accordéon `RightPanelTab::Output`, appeler `editing_studio_editor_ui::apply_studio_theme` lorsque `self.shell.screen == Screen::EditingStudio`. Cela donne au fond du dock, aux cartes et aux contrôles les mêmes visuels que le contenu natif du Studio.
- **Autres écrans** : ne pas appeler le thème Studio; le contenu garde les visuels définis par **Clair / Sombre / Auto**.
- Réutiliser les jetons existants. En Studio : `APP_BG #111315`, `PANEL #1B1E22`, `PANEL_RAISED #23272C`, `SEPARATOR #363C43`, `ACCENT #08C2CD`, `TEXT #E5E9ED`, `TEXT_MUTED #A0A9B2`. Hors Studio, `workspace_panel` conserve `window_fill()` et la palette claire/sombre courante.
- Conserver l’accent uniquement pour la sélection d’étape et l’action de précontrôle; utiliser les bordures et séparateurs du thème pour distinguer les groupes.

## Correspondance avec les fonctions existantes

| Affichage | Contrat conservé |
| --- | --- |
| **01 Catalogue** | `render_script_catalog_stage_for_work_panel`, recherche, actualisation, familles, compte et sélection |
| **02 Précontrôle** | `render_script_preflight_stage` et son état existant |
| **03 Confirmation** | `render_script_confirmation_stage`, reçu Desktop et garde de confirmation existants |
| **04 Résultats** | `render_script_results_stage` et historique courant |
| Fiche et CTA | `render_script_action_details`; paramètres et précontrôle inchangés |

## Seuils d’acceptation visuelle

- À 1920 × 1028 et panneau droit d’environ 490 points, l’étape, la recherche, Famille, le compte, les premières lignes du catalogue et la fiche sélectionnée restent lisibles.
- Dans le Studio sombre, aucun aplat blanc ne subsiste dans le contenu **Scripts agents**; la surface, le texte, les champs et la sélection restent distincts.
- Sur un écran clair, la même structure conserve fond et texte clairs, sans imposer la palette sombre du Studio.
- Les longues listes, descriptions et paramètres gardent leur défilement. Aucun titre ni bouton ne se chevauche quand le dock est réduit.
- Les quatre étapes, actions, paramètres et conditions sont identiques à ceux du code source pré-changement; aucun run n’est lancé pendant la revue.

## Données de la proposition

Le catalogue affiche les 101 actions et résultats visibles dans la capture fournie; la fiche reprend **Vérifier Node.js**, son risque `read`, sa durée estimée de 2 s, sa réversibilité, les ressources `cpuThreads: 1` et `memoryMiB: 256`, et le résultat prévu **Version Node.js dans le journal**. Ces éléments sont des données capturées, pas une fixture inventée.
