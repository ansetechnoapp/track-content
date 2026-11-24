# Spécification — Navigation globale dans la Sidebar

## Écran et état

- Écran : **Accueil agents**, Sidebar ouverte, projet **L’énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile** dans la capture utilisateur.
- Source utilisateur : capture 1919 × 1029 pixels, build et DPI inconnus.
- Baseline diagnostique pré-code : capture 1920 × 1028 framebuffer, fixture synthétique, thème sombre, binaire SHA-256 `7ce3dd50d691940602587232e449c0e501d63c21f824065416e9ba6f9df40976`.
- Maquette : [proposal-global-navigation-1920x1029.png](proposal-global-navigation-1920x1029.png), superposition déterministe sur la capture utilisateur avec Sidebar ouverte.

## Ordre et apparence

Dans la Sidebar Windows, afficher trois lignes pleine largeur dans cet ordre :

1. Icône `Icon::Home`, texte **Accueil agents**.
2. Icône `Icon::Production`, texte **Nouvelle production**.
3. Icône `Icon::Settings`, texte **Paramètres**.

Réutiliser `studio_shell_theme::sidebar_row_ui`, son icône de 15 points, son label, la hauteur `VIEW_ROW_HEIGHT` (31 points), sa capsule d’état actif et son focus egui. La ligne active suit `shell.screen`; l’information du widget annonce une commande activée et son état sélectionné. Hors de la vue Montage vidéo, le bouton **Nouveau projet / montage** garde sa position actuelle avant les destinations globales. Dans Montage vidéo, les destinations globales précèdent **VUES DU STUDIO** et le bouton de création garde sa position actuelle après les vues. Un espacement court puis un séparateur visuel précèdent **VUES DU STUDIO**. Conserver l’ordre et les états des huit vues du Studio, leur sélection mémorisée, ainsi que l’accordéon et les actions de **Projets**. Ne pas ajouter de libellé de section, route, page ou action.

Le rail `navigation-rail` de 76 points et ses boutons Maison, Projets, Nouvelle production et Paramètres sont absents sur Windows. L’entrée Projets du rail est retirée; l’arborescence **Projets** reste présente dans la Sidebar. Le contrôle de barre de titre **Afficher/Masquer le panneau Projets** demeure le moyen d’ouvrir ou de replier la Sidebar.

## Mapping d’action

| Ligne | Action existante à conserver | État sélectionné |
|---|---|---|
| Accueil agents | `open_or_focus_tab(WorkspaceTab::for_screen(Screen::Home))` ouvre cette destination ou active son onglet existant. | `shell.screen == Screen::Home` |
| Nouvelle production | `open_or_focus_tab(WorkspaceTab::for_screen(Screen::Production))` ouvre cette destination ou active son onglet existant. | `shell.screen == Screen::Production` |
| Paramètres | `open_or_focus_tab(WorkspaceTab::for_screen(Screen::Settings))` ouvre cette destination ou active son onglet existant. | `shell.screen == Screen::Settings` |
| Projets (section existante) | Les lignes et actions de projet restent celles de `active_project_sidebar`. | Projet actif selon la logique actuelle |

Les entrées globales n’apparaissent que sur Windows, où la Sidebar existe. Préserver la navigation de la plateforme non-Windows. Un second clic doit activer l’onglet correspondant au lieu d’en créer un doublon. Le bouton de barre de titre et la préférence épinglée conservent leur comportement; supprimer le chemin de bascule du rail rendu inutile.

## Layout et viewport compact

- Sidebar : largeur et fond actuels; aucune réduction de cible.
- Contenu : récupérer les 76 points alloués au rail; ne pas changer le contenu, les cartes, les données ou les seuils responsives d’Accueil agents.
- Vérifier 1920 × 1028 points demandés (capture raster 1919 × 1029 fournie par l’utilisateur; DPI inconnu) et 1280 × 820 points avec Sidebar ouverte.
- À 1280 × 820, contrôler que les trois entrées restent visibles, que les vues du Studio et la liste Projets se parcourent dans la Sidebar, et que le défilement du contenu central garde ses bornes. Vérifier aussi le dock droit ouvert si sa largeur modifie le seuil de mise en page.
- À Sidebar repliée, le bouton de barre de titre reste un déclencheur visible et nommé. La surface récupère les 270 points de la Sidebar et les 76 points du rail retiré selon les panneaux encore ouverts.

## Motion, focus et interruption

Aucune animation n’est ajoutée. L’ouverture/repli conserve la transition existante du panneau. Un clic sur une destination ouvre son onglet ou active celui qui existe déjà; son déclencheur reste fixe et le focus suit le comportement actuel de navigation. Un clic hors du bouton ne doit pas réouvrir le panneau si celui-ci vient d’être replié.

## Critères d’acceptation

- Sur Windows, aucun `SidePanel` global `navigation-rail` n’est dessiné.
- Accueil agents, Nouvelle production et Paramètres sont atteignables depuis la Sidebar et affichent chacune son état sélectionné.
- Aucune icône Projets de rail ne subsiste; les projets restent dans la Sidebar.
- Le bouton de barre de titre ouvre/replie toujours la Sidebar.
- Les vues du Studio, leurs actions, les onglets, le projet actif et les autres contenus ne changent pas.
- Sur les deux viewports, aucun texte ou contrôle n’est tronqué et le contenu central exploite la largeur récupérée.
- La compilation et le contrôle de diff ciblé réussissent. Une revue en fenêtre native distingue clics observés, code seul et limites de DPI.
