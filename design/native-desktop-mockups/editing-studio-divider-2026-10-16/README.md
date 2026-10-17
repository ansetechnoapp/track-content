# Séparateur du Studio de montage — 16 octobre 2026

Cette correction cible uniquement la jonction verticale entre **Studio de montage** et le panneau **Navigateur** à droite. La demande est venue de la capture utilisateur encadrée en rouge.

## Capture et diagnostic avant code

La fenêtre a été relancée avec le build diagnostique correspondant au code courant (`505f91079713c743b761ed797c7c7866c4c0d62f9734c607b332b3bb95a11a28`). `agent-control status` confirme `screen: editing-studio`, la vue **Frame sélectionnée**, le panneau droit **Navigateur**, et une fenêtre de 1280 × 820 points à `pixels_per_point: 1`.

- [Capture native de référence](baseline-native.png) — framebuffer egui du build courant, SHA-256 `a3a4d17f6899fa21c15ba472ef9cf749f1b60216b9f60521ba3d7706e613f436`.
- [Capture fournie par l’utilisateur](user-reference.png) — fenêtre complète et annotation rouge d’origine.
- [Maquette déterministe pré-code](mockup-pre-code.png) — mêmes pixels natifs, avec uniquement la bande de séparation recolorée.
- [Spécification](implementation-spec.md) et [script de composition](render-pre-code.ps1).

La capture native montre la marge claire du `CentralPanel` (`#F5F7EF`), puis le séparateur clair (`#D2DCD7`) du `SidePanel`. Dans cette capture de référence, le dock était en mode élargi (840 px), alors que la capture utilisateur et le rendu post-build montrent sa largeur normale; les pixels du navigateur enfant CEF ne figurent pas dans le framebuffer egui. La capture CDP séparée n’a pas été prise : le navigateur intégré était en mode manuel et a refusé le contrôle. La capture complète fournie par l’utilisateur reste la référence pour la page Google; elle n’est pas attribuée au build diagnostique.

## Proposition pré-code

La proposition couvre la marge droite du contenu central et la bande réservée à la poignée CEF avec le fond du Studio (`#0E1416`), puis dessine un seul bord de 1 px (`#364546`) à la limite du panneau. Le passage du pointeur ou le glissement garde un retour teal. La réserve de redimensionnement de 7 points et les commandes visibles restent en place.

Le mockup est un rendu déterministe : aucune génération de pixels n’a touché aux textes, aux contrôles ou au projet affiché. La proposition a été comparée au code, à la capture egui du build et à la capture utilisateur avant toute modification Rust.

## Implémentation et revue post-build

La correction est appliquée dans `editing_studio_ui.rs`, `editing_studio_editor_ui.rs` et `work_panel_ui.rs`. La marge claire du Studio et la réserve de 7 points avant le viewport CEF reprennent maintenant le fond `#0E1416`; le séparateur clair par défaut est masqué et remplacé par un unique trait de 1 px `#364546`. Le survol et le glissement du séparateur utilisent l’accent `#109C80`. La poignée et la largeur redimensionnable du dock restent en place.

- [Capture egui post-build](postbuild-native.png), 1280 × 820, build diagnostique `0e0b541406feaa5a3fcc0429f1f0a9b720541cd2c3f6d49126f703eff9b17e44`, SHA-256 de l’image `8089f44f719b4cfd0398bd3afa891ea8d8571234fc383308c45958945e09735f`.
- La capture post-build montre le dock à sa largeur normale. La référence native pré-code avait le dock élargi; la comparaison de géométrie n’est donc pas pixel à pixel. L’image utilisateur fournit la référence de disposition à largeur normale.
- L’inspection du trait dans la capture post-build confirme le raccord sombre, un seul pixel de bordure et aucune bande claire entre l’éditeur et le dock. L’image egui ne capture pas la surface Chromium enfant; le contrôle CDP a été refusé par le navigateur en mode manuel.
- Le build a réussi. `rustfmt --check` ciblé et `git diff --check` passent. Aucun test automatisé n’a été lancé. Le changement visuel du trait au survol/glissement est défini dans le code, mais n’a pas été capturé interactivement.

## Retour utilisateur — marges extérieures du Studio — 16 octobre 2026

La nouvelle [capture annotée](outer-margins-user-report.png) désigne trois bandes claires : sous la barre d’outils, le long du bord gauche et en bas du Studio. Il s’agit des marges du `CentralPanel`, distinctes du filet vertical Studio–Navigateur corrigé plus haut.

### Comparaison avant le correctif

- [Capture native egui existante](postbuild-native.png) : Studio **Frame sélectionnée**, Navigateur à droite, 1280 × 820 points. L’image conserve la page projet au statut de chargement de frame et ne contient pas les pixels CEF.
- [Maquette déterministe pré-code](mockup-outer-margins-pre-code.png) : comparaison côte à côte de la capture et du raccord proposé. Seules les trois marges extérieures du Studio passent à `STUDIO_CANVAS` (`#0E1416`).
- [Script de composition](render-outer-margins-pre-code.ps1) et la présente spécification constituent l’artefact de revue pré-code.

Le code utilisait `Frame::central_panel`, qui remplit les marges avec `panel_fill` et conserve un inset intérieur de 8 points. `editing_studio_screen` peignait le canvas sombre dans le seul `ui.max_rect()`; le code peignait séparément la marge droite, mais laissait les marges supérieure, gauche et inférieure dans la couleur globale claire. Cela correspond aux trois flèches de la capture.

### Spécification de la correction

Pour `Screen::EditingStudio`, peindre le cadre extérieur avec `STUDIO_CANVAS` tout en conservant l’inset de 8 points. Les contrôles et contenus gardent ainsi leur position; seules les bandes du haut, de gauche et du bas se fondent dans le canvas. Conserver le filet droit existant, la réserve CEF et les interactions de redimensionnement.

Critères visuels : aucune bande `panel_fill` claire ne doit rester sur ces trois bords du Studio; l’en-tête clair de l’application, la séparation avec le Navigateur, son filet d’un pixel et le contenu intérieur restent inchangés.

### Implémentation et vérification post-build

`app.rs` réserve maintenant une frame `STUDIO_CANVAS` pour `Screen::EditingStudio` avec le même inset de 8 points qu’avant. La capture [post-build](postbuild-native-outer-margins.png) est le framebuffer egui de la nouvelle fenêtre, 1280 × 820, build diagnostique SHA-256 `0620a2c5fc8f162234b575513a9b43a8aa9d683a8324d4dfe7340cecadc6a897`; SHA-256 de l’image `fe102cbd12e7ab202e9dc9849a17f8101626bac9c2d1d9a612fdd152d95369c7`.

L’inspection des pixels confirme `#0E1416` dans les marges haute, gauche et basse; l’inset de contenu et le filet vertical restent en place. `agent-control status` après relance confirme Studio actif, panneau droit visible, Navigateur sélectionné et Google actif parmi les pages CEF restaurées. La capture egui exclut le HWND enfant; son fond blanc dans l’image post-build ne décrit donc pas la page Google affichée dans la fenêtre.

Le build a réussi avec les avertissements Rust préexistants de méthodes/membres inutilisés et le doublon de cible `main.rs`. `rustfmt --edition 2024 --config skip_children=true --check` sur `app.rs` et `git diff --check` sur les fichiers modifiés passent. Aucun test automatisé n’a été lancé.
