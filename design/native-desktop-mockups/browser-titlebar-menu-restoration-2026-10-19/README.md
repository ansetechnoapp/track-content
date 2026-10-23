# Menus visibles dans Navigateur — 19 octobre 2026

![Maquette de la barre de titre dans Navigateur](browser-titlebar-menu-mockup.png)

**Écran et état :** `Screen::Browser`, menus fermés, commandes de fenêtre au repos.  
**Viewport de référence :** bandeau 1920 × 38 px, hauteur egui de 38 points.  
**Statut :** maquette pré-code; la demande utilisateur du 19 octobre rétablit les menus dans cet écran.

## État de départ et comparaison

La capture fournie par l’utilisateur (1920 × 1028) montre la fenêtre **Navigateur intégré** et une flèche vers la barre de titre sombre, où la marque `e` et les commandes Windows sont visibles mais où les menus manquent. La fenêtre live a également été observée directement sur l’écran `Screen::Browser` (1280 × 820, projet `Une minute pour commencer`, cinq onglets); son titre vide entre la marque et les commandes correspond à l’implémentation active. Le binaire observé est `target/debug/track-content-desktop.exe`; son processus a démarré après l’écriture du fichier Rust concerné. L’identité de build n’est pas exposée par la fenêtre.

Avant modification, `app/shell_ui.rs::window_titlebar` exclut `Screen::Browser` de `menus_visible`, tandis que `top_toolbar` n’affiche pas une seconde rangée sur cet écran. Le vide indiqué par la flèche vient donc de cette condition. La capture live concorde avec ce code. Le helper `agent-control.mjs status` a refusé la base locale avec le décalage de schéma 7/6; la capture directe de la fenêtre a servi à l’observation visuelle.

## Maquette retenue

L’image reprend la bande sombre déjà approuvée dans [la référence du 19 octobre](../titlebar-menu-dark-2026-10-19/README.md), car les dimensions et les contrôles ne changent pas. Elle présente la marque `e`, puis `Fichier`, `Modifier`, `Affichage` et `Aide`, et conserve les boutons réduire, agrandir/restaurer et fermer à droite. Aucun texte de titre, icône ou commande supplémentaire n’est ajouté.

La comparaison avec le code confirme que les quatre menus et leurs actions existent déjà dans `draw_application_menus`. La seule évolution de comportement est de les rendre visibles dans `Screen::Browser`; **Outils web** continue à les masquer. Les onglets et commandes du navigateur, ainsi que la barre de 38 points, restent inchangés.

La [spécification d’implémentation et les critères de revue](implementation-spec.md) détaillent les libellés, les états et les contrôles à préserver.
