# Menus visibles dans Outils web — 23 octobre 2026

![Proposition de la barre de titre Outils web](proposed-tools-titlebar-menus.png)

**Écran :** `Screen::Tools` dans Track Content Desktop, contenu `/tools` hors ligne comme sur la capture fournie.  
**Capture de départ :** écran utilisateur 1274 × 827 px, reçue le 23 octobre 2026 à 19:43.  
**État de la fenêtre :** `agent-control status` indique `running: false`; l’identité du build de la capture n’est donc pas disponible. La capture est conservée comme référence visuelle fournie par l’utilisateur, sans la présenter comme une capture live vérifiée.

## Comparaison code–capture

La capture montre la marque `e` à gauche, une grande zone sombre vide, puis les commandes réduire, agrandir/restaurer et fermer. La rangée inférieure commence à **TRACK CONTENT / ESPACE OUTILS WEB** et garde ses commandes Outils web.

Dans `src/app/shell_ui.rs::window_titlebar`, `menus_visible` vaut actuellement `false` sur `Screen::Tools`. Cette condition masque à la fois les quatre menus de `draw_application_menus` et les commandes de contexte/panneau de la barre de titre. Le vide de la capture correspond à cette branche du code. Les libellés et actions demandés existent déjà dans le menu natif : **Fichier**, **Modifier**, **Affichage** et **Aide**.

## Proposition pré-code

La maquette reprend la capture réelle en conservant son shell et son état hors ligne. Elle enlève le rectangle rouge d’annotation, reproduit la marque `e` du code actuel et place les quatre menus après celle-ci, dans l’ordre **Fichier**, **Modifier**, **Affichage**, **Aide**. Après la capture native, les positions du texte ont été alignées sur le rendu observé. Le fond de barre reste `#1F1F1F`; la zone centrale reste disponible pour déplacer la fenêtre; les trois commandes Windows restent alignées à droite.

La correction sépare la visibilité des menus de celle des commandes globales de contexte et de panneau. Outils web montre les quatre menus, tandis que ses commandes de contexte/panneau restent cachées dans la barre supérieure pour éviter de les dupliquer avec les contrôles de la rangée Outils web. Les autres écrans conservent leur disposition. La rangée sous la barre, le contenu WebView2 et les actions des menus ne changent pas.

La [spécification d’implémentation](implementation-spec.md) précise les libellés, les actions et les critères de comparaison. L’image est générée par [render_mockup.py](render_mockup.py) depuis [la capture utilisateur](baseline-user-capture.png); aucun contenu métier fictif n’est ajouté.

## Revue après build

`cargo build --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit. Il émet 47 avertissements Rust dans des modules existants; aucun ne concerne la ligne de changement des menus. L’exécutable debug capturé a le SHA-256 `E73FA844DF329AB7C94F4C32E573B3CE3E4E4C1EAA0183F1BFB84ECE3B4B3F27`.

La fenêtre native est sur `Screen::Tools`, projet **Une minute pour commencer**, viewport `1280 × 820`, session `ac77dc85-67c6-4d52-9ea1-fb857f5d0fd6`. La capture egui [post-build](post-build-egui-1280x820.png), SHA-256 `1FEFD817BCB7EE6C230900A82B5ECD1EC7B3B931BC526E48FE25244A4DA56C2C`, confirme les quatre libellés, les trois commandes Windows à droite et l’absence de doublons de contexte/panneau dans la barre de titre. Elle ne contient pas les pixels d’une WebView2 intégrée. La rangée Outils web de cette capture reflète d’autres changements déjà présents dans la source; cette correction ne la modifie pas.

La capture vérifie l’état fermé du menu. Une entrée native de clic a été livrée au contrôle **Fichier**, mais la capture suivante est restée identique; l’ouverture du menu et son contenu ne sont donc pas revendiqués comme vérifiés. Les actions du menu sont inchangées et restent dans `draw_application_menus`. Aucun test automatisé n’a été exécuté.
