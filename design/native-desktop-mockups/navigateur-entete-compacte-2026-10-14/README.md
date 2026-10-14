# En-tête compact du Navigateur — 14 octobre 2026

## Demande et portée

Sur `Screen::Browser`, retirer la bande supérieure vide et déplacer l’icône **Navigateur** dans la rangée de **Favoris**. La demande porte sur la mise en page de cet écran; le dock Navigateur reste inchangé.

## Preuves

- `baseline-user-annotated-1280x820.png` est la capture fournie avec la demande. Elle montre le projet **Une minute pour commencer**, deux onglets Google, les commandes Flow, **Favoris**, la zone web vide et le message de bas de fenêtre. Le PNG source mesure 1281 × 821; la maquette est recadrée à 1280 × 820 pour aligner le viewport.
- `baseline-build-egui-1280x820.png` est un snapshot de `Screen::Browser` à 1280 × 820, 1 px par point, pris depuis le build de référence `8d12e36d6f36a36435b0aa2c9d65eae193b47f9cdb5749a2fb659ee73a2d12d6`. Le profil Desktop était isolé sous `.tmp`; l’état GUI confirme `screen: browser`, le projet `projet-3f424433-6d23-4ac7-8b78-56d34be295d7` et le titre exact **Une minute pour commencer**. Le snapshot egui est conservé séparément ici; son SHA-256 est `755b41407227e0578c8934e0c42391716d88099ed2b1d8fafc692d2b5a5b40a7`.
- Dans le build de référence, `TrackContentApp::menu_bar` masque les menus et l’onglet d’espace, mais garde l’icône **Navigateur** seule dans la bande supérieure. `SitesWorkspace::browser_panel_header_ui` rend la rangée **Navigateur intégré**, contexte Flow/projet, sélection/import et **Favoris**.
- Le profil isolé a une page Google et un état **Réessayer** de démarrage CEF; la capture utilisateur a deux pages et aucun état d’erreur. Les deux images ne représentent donc pas exactement le même état CEF. Le navigateur enfant n’est pas inclus dans le snapshot egui. Le contenu et les pages ne sont pas des éléments du changement demandé.

## Comparaison code–capture

Le snapshot du build confirme l’icône seule dans la bande supérieure et les commandes existantes de la rangée principale. La capture utilisateur confirme l’emplacement visé par la flèche rouge et les deux onglets à préserver. Les différences d’état sont limitées au profil CEF isolé (nombre de pages et erreur de démarrage); elles ne changent pas les contrôles de l’en-tête. L’inspection croisée porte sur `app/shell_ui.rs::menu_bar`, `sites.rs::browser_panel_header_ui`, `sites.rs::browser_header_actions_ui` et `app/workspace_screens_ui.rs::browser_screen`.

## Maquette pré-code

`proposal-1280x820.png` est une composition déterministe basée sur la capture utilisateur. Elle retire la bande de 32 px, remonte le contenu et garde le pied de fenêtre ancré en bas. Le même bouton **Navigateur** est placé à droite de **Favoris**; le groupe de commandes se décale à gauche pour laisser un intervalle de 8 px et une marge intérieure de 12 px à droite. Les annotations rouges et vertes décrivent la demande; elles ne sont pas des contrôles de l’application.

Le rendu garde tous les libellés et états visibles de la capture fournie. La grande zone web reste vide. Les pixels du navigateur CEF ne servent pas de preuve pour cette maquette.

## Spécification d’implémentation

1. Ne pas rendre `application-menu` sur `Screen::Browser`; les autres écrans gardent leur barre supérieure.
2. Réutiliser le même bouton `Icon::Browser` avec son action existante **Revenir à l’écran précédent** dans l’en-tête du Navigateur plein écran.
3. Aligner le bouton à droite de **Favoris**, centré verticalement dans la rangée, avec environ 8 px entre les boutons et 12 px de marge au bord droit. Réserver 40 px pour la largeur du bouton et son espacement, plus la marge extérieure.
4. Garder la barre dans la rangée des actions quand l’en-tête se replie sur deux rangées. Ne pas ajouter l’icône au dock partagé.
5. Préserver le comportement de retour, les commandes média, le projet, les pages CEF, les favoris, les erreurs et le pied de fenêtre.

## Audit code et vérification post-build

L’implémentation garde l’en-tête partagé du dock inchangé. `compact_browser_ui` ne demande pas de bouton retour; seul `navigator_browser_ui` le rend. Le clic remonte à `TrackContentApp::toggle_browser_screen`, qui conserve la cible de retour existante. `menu_bar` retourne avant de créer `application-menu` quand `Screen::Browser` est actif; les autres écrans gardent leur barre.

Le build diagnostic `bb477ba822b8c0e8b3c80415d617530ad44df6dd44c44e1550d54eb9d4b87bd3` compile. La capture [post-build 1280 × 820](post-build-egui-1280x820.png) confirme l’absence de la bande vide, l’icône à droite de **Favoris**, l’intervalle et la marge prévus, ainsi que l’en-tête et le pied de fenêtre conservés. Son SHA-256 est `1bf084742b5c47fd44cf229469043418b4b3ddad6c0cfad6f63fc30326169e2b`.

La capture post-build provient du framebuffer egui et ne contient pas les pixels CEF. Le profil de recette isolé montre l’état **Réessayer**, un avertissement de restauration des pages et une seule page visible; la capture utilisateur montre deux pages et aucun état d’erreur. Les commandes de l’en-tête sont les mêmes dans les deux captures. Après le build, un clic sur l’icône dans la fenêtre isolée a fait passer `screen: browser` à `screen: home`, confirmé par `agent-control status`; le retour fonctionne. `rustfmt --check` ciblé et `git diff --check` passent. Aucun test automatisé n’a été lancé. Le build conserve quatre avertissements Rust `dead_code` préexistants et l’avertissement de cible binaire dupliquée.
