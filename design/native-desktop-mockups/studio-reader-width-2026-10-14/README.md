# Largeur cohérente du lecteur — 14 octobre 2026

## Portée

Correction ciblée de la vue **Lecteur vidéo** du Studio de montage. Le cadre 16:9 de prévisualisation reste la référence géométrique : le panneau de commandes a sa largeur et son bord gauche, puis suit la même mise à l’échelle quand la fenêtre ou l’espace disponible change.

Le panneau reste proportionnel au cadre affiché, il n’a pas une largeur absolue en pixels. Les deux zones restent centrées ensemble lorsque la hauteur limite la prévisualisation. Lorsque le cadre se rétrécit, les commandes se replient dans ce même panneau; les actions, raccourcis et libellés sont conservés.

## Correspondance code et capture de départ

- `editing_studio_ui.rs::reader_ui` calcule une image 16:9 selon la largeur et la hauteur disponibles. Le panneau des commandes, rendu juste après, prenait jusque-là sa largeur naturelle et ne reprenait pas l’inset horizontal du cadre.
- Les captures de référence [1600 × 1000](../studio-rebuild-2026-10-13/post-build-2026-10-13/video-final-v4-wide/editing-studio-video.png) et [980 × 680](../studio-rebuild-2026-10-13/post-build-2026-10-13/video-final-v4-compact/editing-studio-video.png) sont des captures framebuffer de la build `gui-diagnostics` (SHA-256 `1fea23d994294e8ca6928e18e18d063716fafe6fe433a37e786989f9817f64bc`) et d’une vidéo synthétique. Le hash de l’exécutable disponible correspond à ces manifestes.
- La capture envoyée par l’utilisateur montre le même écart à une autre taille : le rectangle rouge est nettement plus étroit et plus à gauche que le rectangle vert. Ces couleurs sont les repères dessinés pour la demande, pas l’habillage du logiciel.

Dans les captures code/baseline, le contenu et les actions visibles sont cohérents avec `reader_ui`: lecture, début/fin, pas d’image, ±1 seconde, position, volume, Son, Cadre, 100 %, saisie temporelle, Aller et raccourcis. La capture framebuffer ne contient pas les pixels du WebView2 vidéo réel; l’image de mire est celle d’une fixture de diagnostic. Aucun changement de comportement vidéo n’est proposé.

## Proposition visuelle

![Maquette large : la barre de commandes prend la largeur du cadre 16:9](controls-width-wide.png)

![Maquette compacte : la barre suit le cadre centré et les contrôles se replient](controls-width-compact.png)

Ces maquettes déterministes conservent les captures de départ et isolent la géométrie proposée : transport et position à gauche, réglages de volume et d’affichage à droite, saisie temporelle sous le transport. Le script source est [render_mockups.py](render_mockups.py). Les captures post-build ci-dessous font foi pour l’alignement final.

## Spécification d’implémentation

- Donner au panneau de commandes la largeur et le bord gauche du rectangle vidéo calculé. Le cadre de 16:9 et son panneau suivent ainsi la même géométrie lorsque le viewport change.
- Garder la hauteur 16:9 et `object-fit: contain` inchangés; ne pas agrandir ou recadrer le média pour remplir l’espace.
- Préserver les actions, états, raccourcis et couleurs. La rangée de transport reste à gauche; volume et cadrage occupent une rangée dédiée alignée à droite; timecode et raccourcis restent dessous. Cette séparation évite de couper le groupe de réglages à la largeur compacte de 980 points.
- Ne pas ajouter de mouvement : lors d’un redimensionnement, le cadre et sa barre suivent immédiatement la nouvelle géométrie calculée par egui.

## État

Après l’audit, la correction a été réappliquée dans `editing_studio_ui.rs::reader_ui` et recompilée. La build diagnostique courante porte le SHA-256 `5ccbc9a56525c610acc0ebe159a775d66f1610c837ec55c837982b756208ca72`; la capture compacte provient de cette build. La capture large avait été produite par la build diagnostique précédente `621acf748970d38d9e76c08cef7dd49a9cc09efa60c1c2050337937fe9e723fc`, dont le code de `reader_ui` est identique.

- [Lecteur vidéo — compact, 980 × 680](post-build/verified6-compact-980x680/editing-studio-video.png)
- [Lecteur vidéo — large, 1600 × 1000](post-build/verified5-wide-1600x1000/editing-studio-video.png)
- [Manifestes de capture compacte](post-build/verified6-compact-980x680/snapshots.json) et [large](post-build/verified5-wide-1600x1000/snapshots.json)

Les deux captures montrent des bords gauche et droit communs entre l’aperçu et le panneau; tous les contrôles restent visibles à 980 × 680. Les deux manifestes confirment leurs hashes d’image et d’exécutable, et que la fixture synthétique est restée inchangée. Ces captures ne contiennent pas les pixels du WebView2 enfant et ne valident ni le comportement interactif ni le paquet distribué. La fenêtre de bureau ouverte doit être redémarrée pour charger la build courante. `rustfmt` et `git diff --check` passent; aucun test n’a été exécuté.
