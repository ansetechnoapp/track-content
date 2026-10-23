# Barre de titre sombre et compacte — 19 octobre 2026

## Maquette ciblée

![Maquette sombre de la barre de titre](titlebar-menu-dark.png)

**Écran et état :** bandeau de l’application, menus fermés, commandes de fenêtre au repos.  
**Viewport :** 1920 × 38 px pour le raster; la hauteur reste 38 points egui.  
**Statut :** référence utilisateur appliquée au style; contenu et comportement existants conservés.

## Sources observées

- La capture utilisateur du 19 octobre montre le bandeau existant clair, les menus français, la marque `e` et les commandes Windows à droite. Elle correspond aux contrôles de `app/shell_ui.rs::window_titlebar`; les fenêtres `Outils web` et `Navigateur` masquent déjà les menus.
- Un snapshot live a été pris sur le processus `target/debug/track-content-desktop.exe`, destination `editing-studio`, état `frame`. Le binaire a été construit avant le démarrage du processus. Le viewport du snapshot fait 160 × 28 points et coupe la barre après le début de `Modifier`; il confirme la marque et le fond clair, mais pas la largeur complète ni les boutons de droite. Fichier : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\dff92db608e2cce64253b484684734195978232d9747207fdcc231a0a57162f7.png`.
- La seconde capture utilisateur est la référence de style : bandeau graphite, commandes discrètes, menus en texte simple. Ses flèches et son icône de panneau n’ont pas d’équivalent confirmé dans le shell Track Content; elles ne sont pas reprises.

## Spécification retenue

1. Utiliser un fond uniforme `#1F1F1F`, sans bordure inférieure claire.
2. Garder la marque `e` à gauche et les libellés français `Fichier`, `Modifier`, `Affichage`, `Aide` dans le même ordre. Les menus sont transparents au repos, avec un survol gris graphite discret et aucun contour.
3. Garder les contrôles réduire, agrandir/restaurer et fermer à droite, sur le même fond. Le survol normal devient gris graphite; le survol de fermeture reste rouge. Le contour de focus clavier bleu reste visible.
4. Conserver les actions des quatre menus, leurs états activé/désactivé, les raccourcis, la zone de déplacement, le double-clic pour agrandir/restaurer, et les variantes sans menus d’Outils web et Navigateur.
5. Laisser la rangée egui inférieure inchangée. Cette demande change la présentation de la barre de titre uniquement.

La maquette a été composée en SVG puis rendue en PNG. Le texte et les contrôles sont déterministes; aucune action ou icône métier n’a été ajoutée. L’image correspond à la spécification ci-dessus. La fenêtre ouverte utilise encore l’ancien processus et n’a pas été relancée; la capture native post-build reste à faire.

`cargo check --locked --offline --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`, `rustfmt --check` ciblé et `git diff --check` passent. Cargo signale huit avertissements dans des modules Terminal/Flow sans rapport avec cette barre. Aucun test n’a été lancé. La vérification de couleurs, du survol et du menu déroulant dans la fenêtre compilée reste ouverte.
