# Spécification — portée des overlays du Studio

## But

Garder la barre de menus/fenêtre, les sélecteurs globaux d’espace/projet et les onglets hors des voiles des panneaux propres au Studio. Le rectangle propriétaire commence au haut de la surface centrale du Studio, inclut son en-tête et sa navigation, et s’arrête aux limites du viewport central/dock. `egui::Context::content_rect()` donne une zone sûre dans le viewport, mais ne représente pas la hiérarchie des panneaux applicatifs; il ne remplace donc pas le rectangle fourni par le composant propriétaire ([API egui 0.33.3](https://docs.rs/egui/0.33.3/egui/struct.Context.html#method.content_rect)).

## Cartographie code / capture

| Élément capturé | Propriétaire actuel | Changement |
|---|---|---|
| Menus, boutons de fenêtre | `app/shell_ui.rs::window_titlebar` | Aucun; conserver au-dessus du Studio |
| Sélecteurs d’espace et de projet, onglets | `app/shell_ui.rs::application-toolbar` / `primary-tabs` | Aucun; aucun voile local ne les intercepte |
| Titre, état et actions Studio | `app/editing_studio_ui.rs::editing_studio_screen` | Reste dans la portée du Studio |
| Navigation Montage / Frame / Lecteur / Timeline | `app/editing_studio_editor_ui.rs::render_view_navigation` | Reste sous le voile lorsque la planche modale est ouverte |
| Panneau Frames de conception | `app/editing_studio_editor_ui.rs::design_board_modal` + `editing_studio_design_ui.rs::board_strip_ui` | À gauche, largeur maximale 620 points; contenu et actions inchangés |
| Voile de la planche | `design_board_work_area` | Rectangle entier `studio_content_rect` du parent, qui inclut aperçu et Commentaires et s’arrête au dock partagé |
| Tiroir Bibliothèque | `library_drawer` dans `editing_studio_editor_ui.rs` | Voile et rectangle du panneau suivent `studio_rect`, ancrage haut/droite relatif à cette zone |
| Dock Navigateur partagé | `sites/browser_tab_rail.rs::show_navigator_dock` | Aucun; `bounds` existants restent la limite |
| Confirmation reprise `/tools` | `tools_web_workspace.rs` | Exception conservée : modal bloquant qui avertit d’une perte possible d’édition mémoire |

## Interactions à préserver

- **Frames de conception** : le bouton Fermer, Échap, le clic dans le vide à l’intérieur du Studio et le choix d’une frame/version ferment le modal selon les règles existantes. Le clic de fermeture est consommé et ne déclenche jamais le contrôle sous-jacent.
- Les contrôles de la barre globale restent hors de la zone couverte par le voile local et demeurent utilisables. Quitter le Studio ou changer de projet ne doit pas activer involontairement le contenu sous la planche.
- **Bibliothèque** conserve son contenu, son bouton Fermer et son comportement de fermeture actuel; cette correction ne lui ajoute pas une nouvelle fermeture au clic extérieur.
- La scrim app-wide n’est utilisée que si l’action est réellement bloquante pour toute l’application. Un panneau de consultation/édition contextuelle ne justifie pas de couvrir le chrome global.

## Revue pré-code

La capture utilisateur et le code gardent les mêmes libellés visibles : *Fichier, Modifier, Affichage, Aide*, sélecteurs d’espace/projet, onglets, *Studio de montage*, *Frame sélectionnée*, *Frames de conception*, *Fermer* et commandes déjà présentes. Le voile couvre maintenant toute la surface Studio sous le shell; la capture avec dock confirme que sa colonne reste hors du voile.

## Contrôles et limites

- Le test de géométrie vérifie que le voile couvre toute la largeur du Studio même si la colonne de navigation/édition est plus étroite; le panneau reste plafonné à 620 points.
- La validation visuelle post-build doit confirmer le voile sur l’aperçu et Commentaires, avec le dock séparé hors de sa portée.
- Ne pas déclarer le rendu runtime, les clics réels, le focus, le CEF ou la réponse aux changements de DPI validés sur la base de ces SVG.
