# Raccords de la surface Chromium — Navigateur — 15 octobre 2026

## État

Le raccord plein cadre est implémenté dans `sites.rs::navigator_browser_screen_ui`. Le build diagnostic `a231f7bb21526598f2e7e81286777f5b5ad508205bf3c7c829f4a166fc8c822a` compile. La capture native post-build [1280 × 820](post-build-egui-1280x820.png), SHA-256 `7de07ea1395bbec97a77bf9470432c93db985b6a3de07541be26313cde969c5e`, confirme que la surface blanche atteint le bord droit du rail, le bas du bandeau Flow et le panneau inférieur.

![Proposition plein cadre du Navigateur](proposed-flush-surface.png)

## Éléments examinés

- `baseline-user-capture.png` est la capture utilisateur sans cercle, en 1919 × 1032 pixels. `reference-user-annotations.png` est la seconde capture fournie avec les quatre zones entourées en rouge. Elles montrent **Navigateur intégré**, **Personnel**, un onglet **Google**, le bandeau Flow, la page Google et l’avertissement inférieur. Leur identité de build n’est pas connue.
- Le build diagnostic a été lancé après compilation; `agent-control status` confirme `screen: browser`, `panel.visible: false` et 1280 × 820 points. Son cliché egui montre deux onglets Google restaurés et les boutons média/Favoris à icône seule, conformément au code courant. Le cliché n’inclut pas les pixels de l’enfant CEF. Le dossier de captures est écrit sous le profil Desktop standard par `agent-control snapshot`.
- `agent-control targets chrome_sites` a retourné « sans endpoint CDP actif » parce que le navigateur est en mode manuel. Le contenu Google du PNG de proposition vient donc de la capture utilisateur; ce PNG est un composite déterministe annoté par cette fiche, pas une capture complète post-build. Il garde le contexte utilisateur à un onglet; la capture native post-build confirme séparément le shell à deux onglets.
- La comparaison source confirme les propriétaires dans `Screen::Browser`: `browser_screen` transmet l’espace entier, `BrowserTabRail::show_navigator` réserve le rail de 220 px, puis `navigator_browser_screen_ui` dessine le bandeau et donne le rectangle enfant à CEF. La capture initiale montre les écarts de 12 px sur les côtés et en bas, puis 10 px en haut lorsque les messages temporaires sont absents.

## Proposition

Le viewport CEF rejoint le bord droit du rail, le bas du bandeau Flow et les limites disponibles de la zone principale. Quand aucun message de statut n’est rendu, son bord haut touche immédiatement le bandeau Flow. Un statut existant reste affiché au-dessus du viewport; son texte et son action ne changent pas. La carte blanche arrondie et son trait extérieur disparaissent pour ne laisser qu’un seul raccord net avec le shell.

La proposition conserve le contenu web et l’état à un onglet de la capture utilisateur. Pour refléter le code courant, elle reprend aussi les pixels post-build des icônes média et Favoris; elle ne prétend pas être une capture intégrée de la fenêtre actuelle. Elle étend la région Chromium de 1,5 % en largeur et 2,7 % en hauteur. Le script reproductible est [`render_mockup.ps1`](render_mockup.ps1).

La correspondance détaillée des contrôles, dimensions, états et limites de preuve se trouve dans la [spécification](implementation-spec.md).

### Vérification après la nouvelle capture — 15 octobre 2026

La capture utilisateur `followup-user-capture-top-gap.png` mesure 1919 × 1032 px : le bandeau se termine à `y=88`, la bande pierre occupe `y=89..102` (14 px), et la barre Chromium commence à `y=103`. Cette erreur persistait après le premier correctif. Le conteneur egui d’état vide avait encore une hauteur minimale; le code traitait cette hauteur comme du contenu.

Le code de `navigator_browser_screen_ui` réserve maintenant l’espace au-dessus de CEF uniquement lorsque le statut, une action ou les contrôles de navigation sont effectivement visibles. Sans contenu, le viewport commence à `body_rect.top()`; les éléments de statut gardent leur place lorsqu’ils existent. La maquette `proposed-top-seam-detail.png` montre le raccord visé. Build diagnostic compilé : SHA-256 `53c06ceedb0119e6eed90f225221cd240a5f75b1350bd3d66c2e06f921b83e92`. L’application n’était pas ouverte et le navigateur manuel n’exposait pas CDP; la capture CEF intégrée n’a pas été reprise après ce build.