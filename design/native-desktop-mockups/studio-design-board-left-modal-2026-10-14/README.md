# Studio de montage — planche en modal gauche — 14 octobre 2026

**Mise à jour du 26 octobre 2026 :** le modal occupe toute la largeur disponible du Studio, y compris l’inspecteur Commentaires, mais reste sous le shell global et avant les docks frères. La capture utilisateur de 1920 × 1032 sert de référence visuelle, pas d’instruction attachée. Le panneau intégré, le modal agrandi et les captures post-build sont documentés dans [la spécification du 26 octobre](implementation-spec-2026-10-26.md).

## Demande

Conserver le contenu et les actions de **Frames de conception**, mais l’ouvrir en modal superposé à gauche. À l’ouverture du Studio, **Frame sélectionnée** devient la vue de travail par défaut.

Les captures jointes par l’utilisateur sont des références visuelles, pas des consignes incluses dans un document. La première montre la planche ouverte; la seconde montre la revue d’une frame avec la bibliothèque. Elles représentent le build précédent et servent de référence pour la nouvelle disposition. Le binaire modifié a été compilé séparément; la fenêtre utilisateur déjà ouverte n’a pas été redémarrée.

## Preuve et état de départ

- Le code de [l’éditeur](../../../native/track-content-desktop/src/app/editing_studio_editor_ui.rs) utilisait `EditingStudioView::DesignBoard` comme écran complet et rendait la planche avec `board_strip_ui`.
- [Le module de planche](../../../native/track-content-desktop/src/app/editing_studio_design_ui.rs) possède les scènes, vignettes, versions, actions de validation, actualisation et sélection. La sélection d’une frame choisit déjà `FrameReview`.
- [La revue de frame capturée après build](../studio-rebuild-2026-10-13/post-build-2026-10-13/design-final-v5/frame-1600x1000.png) et [la planche capturée après build](../studio-rebuild-2026-10-13/post-build-2026-10-13/design-final-v5/board-1600x1000.png) sont des états diagnostiques synthétiques du build de référence. Les captures utilisateur du 14 octobre montrent les mêmes commandes et la même hiérarchie avec le projet actif.
- Le processus natif observé est le build `72c741bba29c7cc1ae695ac8f05780360b2ee203f3f442e6eacf20d61372cebf`. Son écran courant était la revue vidéo; la capture d’écran fournie par l’utilisateur reste donc la preuve visuelle des états planche et revue de frame.

## Proposition

![Revue de frame en arrière-plan et planche dans un modal à gauche](mockup-default-frame-review-left-board-modal.png)

- Le fond est la capture native **Frame sélectionnée** du build de référence; la scrim l’assombrit pendant l’ouverture du modal.
- Le modal apparaît à gauche, avec `Fermer`, puis le titre du projet, les commandes de validation et d’actualisation, le statut et les scènes. La planche réutilise son rendu actuel; les vignettes conservent leur taille et leur défilement horizontal.
- **Frame sélectionnée** reste la vue de fond et devient l’état par défaut. Le bouton `Frames de conception` ouvre ou ferme le modal.
- Choisir une frame dans la planche sélectionne sa révision, ferme le modal et affiche cette frame dans la vue principale.
- `Lecteur vidéo`, `Timeline`, la bibliothèque, les commentaires et leurs commandes conservent leur comportement actuel.
- L’image est une maquette déterministe à 1600 × 1000. Elle utilise seulement les captures locales de diagnostic avec des données explicitement synthétiques; elle n’est pas une capture du produit modifié.

## Correspondance code / image

| Élément illustré | Comportement existant ou proposé |
|---|---|
| Barre et shell Track Content | Gardés tels qu’ils apparaissent dans la capture native de revue |
| `Frame sélectionnée` sélectionnée sous le voile | Vue principale par défaut proposée |
| `Frames de conception` en modal gauche | Le déclencheur existant ouvre le modal; le bouton Fermer et le voile le ferment |
| Projet, révision, statut, scènes et cartes | Contenu diagnostique de `board_strip_ui`; données synthétiques |
| Sélection d’une carte ou version | Garde la commande actuelle et revient à `Frame sélectionnée` |
| Bande ambre de bas d’image | Annotation de maquette, aucun contrôle du produit |

## Mouvement

Ouverture/fermeture immédiate, sans animation décorative. L’assombrissement du fond sert à signaler le modal et à bloquer les clics derrière lui. La sélection de frame ferme le modal au même cycle de rendu et conserve le projet, la révision et le brouillon.

## Implémentation initiale — état remplacé par l’ajustement ci-dessous

Cette première implémentation a rendu `FrameReview` comme vue par défaut et `board_strip_ui` dans un modal à gauche. Son build et ses captures historiques sont conservés ci-dessous; la nouvelle demande de pleine largeur et de densités de cartes est implémentée et vérifiée dans la section qui suit.

Les scènes, cartes, vignettes, versions, boutons de validation et d’actualisation restent les éléments du module de planche. Son titre et ses actions passent sur des rangées adaptées à la largeur du panneau; les scènes restent défilables dans le modal.

Le build `gui-diagnostics` a réussi le 14 octobre 2026. SHA-256 et dossier du binaire : `42f7de01706cba812b12584b79e55216804d1241e99c13e55f30d40320bf2990`. Le [captureur post-build](capture_post_build.mjs) a produit six captures 1600 × 1000 et 980 × 680 sous `post-build-42f7de0/`: la planche, Frame sélectionnée et la bibliothèque aux deux tailles. Elles ont toutes été inspectées; la petite bibliothèque a été relue à taille réduite. Le manifeste confirme `syntheticOnly: true` et `productionDataRead: false`.

Ces images sont des diagnostics egui avec fixture synthétique; elles ne capturent pas les pixels de la WebView2 enfant et ne remplacent pas les captures utilisateur du vrai projet. Les actions souris, le voile et Échap n’ont pas fait l’objet d’une session d’interaction automatisée. Le nouveau binaire doit être chargé par un redémarrage de l’application. `rustfmt --edition 2024 --check` ciblé et `git diff --check` passent; aucun test n’a été exécuté.

## Ajustement de la demande — 14 octobre 2026

La nouvelle capture annotée précise trois besoins : le modal doit remplir la largeur de travail pour recouvrir l’espace rouge à droite; un clic sur toute zone extérieure visible, y compris l’en-tête et la navigation jaunes, doit fermer le modal; les cartes doivent avoir des densités sélectionnables et rester lisibles quand la fenêtre change de taille.

Le modal occupe la largeur disponible entre deux petites marges, juste sous la navigation du Studio. Sa largeur vient de la surface de travail réelle, et sa hauteur s’arrête au bas disponible de cette surface : il ne passe pas sous le dock partagé à droite ou en bas. Le voile remonte au haut de la fenêtre dans la colonne du Studio afin qu’un clic extérieur au panneau ferme le modal sans activer la commande sous-jacente.

Le sélecteur **Cartes par ligne** propose **1**, **6** et **12**. Le choix est un maximum de colonnes : la grille en utilise autant que la largeur permet avec une carte d’au moins 142 points; elle réduit automatiquement le nombre de colonnes à mesure que la fenêtre rétrécit. Le mode **1** utilise une carte horizontale pleine largeur. Les modes denses conservent le ratio des vignettes, sélection, statut, description et commandes de version.

![Modal pleine largeur avec six cartes par ligne](mockup-wide-board-6-per-row.png)

![Variante compacte avec une carte horizontale par ligne](mockup-compact-board-1-per-row.png)

Ces deux images sont des maquettes de direction avant la modification Rust, basées sur les captures de diagnostic et les vignettes de la fixture locale. Elles montrent **6 par ligne** sur une fenêtre large et **1 par ligne** en variante compacte; **12** reste disponible comme densité maximale sur un écran assez large.

## Implémentation et vérification post-build — 14 octobre 2026

Le panneau **Frames de conception** occupe maintenant presque toute la surface de travail principale, sous la navigation du Studio. Son voile remonte sur l’en-tête et la barre de vues de la colonne Studio, mais s’arrête avant le dock partagé à droite ou en bas. Cliquer dans l’espace extérieur du modal au sein du Studio le ferme. **Fermer** et Échap gardent le même effet. La sélection d’une frame ou d’une version ferme également le panneau.

Le sélecteur **Cartes par ligne** offre 1, 6 ou 12. Le mode 6 est choisi par défaut; les colonnes sont réduites selon la largeur disponible. À 1600 × 1000, la capture native montre les six cartes de la scène principale sur une ligne. À 980 × 680, cinq colonnes sont visibles et les autres cartes restent dans le défilement vertical. Le mode 1 présente une carte horizontale; la [maquette compacte](mockup-compact-board-1-per-row.png) illustre cette disposition. Le captureur natif impose une largeur minimale de 980 points; le mode 12 n’a donc pas fait l’objet d’une capture post-build dédiée.

Le build `gui-diagnostics` final a réussi. SHA-256 du binaire : `4c38a42849c192b44b2ba01380a5927b7c7826f8baed01d6b935fe48afd47cd7`. Les captures de la [planche 1600 × 1000](post-build-wide-grid-v1/board-1600x1000.png), de la [planche 980 × 680](post-build-wide-grid-v1/board-980x680.png), de [Frame sélectionnée](post-build-wide-grid-v1/frame-1600x1000.png) et de la [bibliothèque 980 × 680](post-build-wide-grid-v1/library-drawer-980x680.png) ont été inspectées. Le [manifeste](post-build-wide-grid-v1/snapshots.json) confirme `syntheticOnly: true`, `productionDataRead: false` et `visualInspectionComplete: true`.

Ces captures utilisent le profil temporaire et la fixture synthétique; elles ne lisent pas le projet actif et ne contiennent pas les pixels de la WebView2 enfant. Les clics extérieurs, Échap et les boutons de densité sont raccordés au code, mais n’ont pas fait l’objet d’un parcours automatisé. Le nouveau binaire demande un redémarrage de l’application déjà ouverte. Le formatage Rust ciblé et `git diff --check` passent; aucun test n’a été lancé. Pour compiler le travail courant, une valeur de résumé dans `sites.rs` est conservée dans une variable locale avant l’emprunt de son champ; ce correctif ne change pas le comportement de migration des favoris.

## Audit correctif — 14 octobre 2026

L’audit du responsive a trouvé un cas limite : en mode **6** ou **12**, une fenêtre assez étroite pour ne garder qu’une colonne faisait basculer les cartes au format horizontal, réservé au mode **1**. La mise en page horizontale dépend maintenant du mode explicitement sélectionné; les modes denses gardent leur vignette au-dessus du texte pendant la réduction du nombre de colonnes.

Le build `gui-diagnostics` incluant ce correctif a réussi. SHA-256 : `893fb4bfbe2e8beaae7e0340251356c8bf178b7a573432fdcb86ae500109a512`. `cargo fmt --check` ciblé passe. Les captures précédentes montrent le même rendu aux largeurs 980 et 1600, mais ne couvrent pas cette branche étroite : le captureur impose 980 points minimum. Aucun parcours interactif des clics extérieurs, d’Échap ou des densités n’a été exécuté; la compilation ne les simule pas. Les avertissements de build concernent des méthodes non utilisées dans `sites/bookmarks.rs` et la cible Cargo partagée `main.rs`.

## Défaut d’emprise au-dessus du dock navigateur — 14 octobre 2026

### Constat et cause

L’enregistrement utilisateur `20261014-0545-59.8570804.mp4` montre **Frames de conception** ouverte avec le dock **Navigateur** à droite. Le panneau du modal traverse toute la fenêtre et passe sous la vue CEF. Le navigateur, hébergé dans un HWND enfant distinct, reste dessiné au premier plan; le panneau et son voile continuent pourtant derrière lui. La capture ne donne pas l’empreinte du binaire affiché; elle est utilisée comme preuve de l’état visuel, tandis que le code courant confirme la cause.

Avant le correctif, `editing_studio_editor_ui.rs::design_board_modal` utilisait `ctx.content_rect()` pour le panneau et le voile; ce rectangle couvre toute la fenêtre. Le dock CEF est une fenêtre enfant indépendante qui reste au premier plan, révélant le modal peint dessous. `render_editor_workspace` connaît le viewport réel de la zone centrale et la barre de vues fournit `navigation_rect`; ces bornes définissent l’espace du modal.

### Maquette de correction avant code

![Planche limitée à la colonne du Studio, dock navigateur laissé visible](mockup-board-modal-confined-to-studio.png)

L’image est une composition déterministe à 1920 × 1032 basée sur deux images extraites de l’enregistrement : la revue de frame à 1 s et la planche débordante à 6 s. Le panneau est borné avant le dock; les contrôles, libellés, scènes, images et états restent ceux de la capture. C’est une maquette, pas une capture post-correctif. Les sources sont [la capture de départ](baseline-user-recording-frame-selected.jpg) et [la capture du débordement](baseline-user-recording-board-modal-overflow.jpg); [le script de composition](compose_dock_modal_mockup.py) la régénère.

La spécification conserve les actions existantes :

- Les bords horizontaux du panneau suivent la surface de travail principale : marge interne à gauche et à droite, avec la limite droite plafonnée par `navigation_rect.right()`.
- Le voile couvre la surface Studio du haut de la fenêtre jusqu’au bas réel de la zone centrale. Le dock de droite ou du bas reste hors de cette emprise.
- Un clic à l’extérieur du panneau mais dans la colonne du Studio ferme le modal sans activer le contrôle sous-jacent. Le dock extérieur au Studio reste utilisable.
- Le titre, le contenu, les colonnes, la sélection de carte, `Fermer` et Échap gardent leur comportement actuel.

### Correctif source et revue — 14 octobre 2026

`render_editor_workspace` transmet désormais le viewport egui central à `design_board_modal`. Le panneau est borné horizontalement par ce viewport et la barre Studio; son bas suit le bas disponible du viewport. Le voile utilise la même portée horizontale et verticale, avec son bord supérieur conservé au haut de la fenêtre pour inclure l’en-tête et la navigation Studio. Cela empêche le dessin et le clic extérieur de traverser dans le dock droit ou inférieur.

La revue source confirme que seules les limites de la scrim et du panneau changent; les contrôles, les données de planche et le choix des colonnes restent inchangés. La [maquette](mockup-board-modal-confined-to-studio.png) a été comparée à la capture pré-correctif et au code pour vérifier que les contrôles et contenus visibles restent présents. La capture vidéo ne donne pas le hash de son build. **Aucune capture post-correctif n’a été produite; le rendu runtime du nouveau rectangle reste à qualifier.**

`cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe via le scheduler partagé. `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe : 370 réussis, 0 échec, 1 ignoré, y compris le test de bornes du voile et du modal. L’audit a également complété la variante `Screen::Browser` référencée par les modifications courantes et l’import `media_import` manquant dans un test Flow, qui empêchaient initialement la compilation des tests. `rustfmt --edition 2024 --config skip_children=true --check` et `git diff --check` passent sur les fichiers touchés. Cargo rapporte des avertissements sur les cibles `main.rs` dupliquées et des membres non utilisés dans `terminal.rs` et `sites/flow_browser`. Une instance Desktop lancée après la création du nouvel exécutable est ouverte, mais son rendu avec le dock CEF n’a pas été capturé; l’audit visuel de cette fenêtre reste donc à confirmer.

## Mise à jour : le shell global reste hors du voile — 26 octobre 2026

La règle du 14 octobre qui faisait remonter la scrim au haut du contenu egui est remplacée. La capture utilisateur du 26 octobre encadre le shell commun (menus, sélecteurs d’espace/projet et onglets) : les voiles de **Frames de conception** et de **Bibliothèque** restent désormais dans le rectangle du Studio, sous ce shell et avant le dock. Les coordonnées utilisent le viewport Studio réel, pas `ctx.content_rect()` seul. Le détail et les maquettes pré-code sont dans [l’audit de portée des overlays](../studio-overlay-scope-2026-10-26/README.md). Le comportement du build en fenêtre reste à qualifier; l’empreinte de la capture utilisateur est inconnue.

## Vue intégrée à côté de l’aperçu et modal agrandi — 26 octobre 2026

**Demande retenue :** rendre la planche de conception visible à côté de l’aperçu dans **Frame sélectionnée**; son icône **⛶ Agrandir** ouvre le modal, élargi à toute la largeur disponible du Studio.

**Comparaison code/capture :** la capture live de [Frame sélectionnée](baseline-frame-selected-live-2026-10-26.png) vient du processus Desktop observé à 1920 × 1032, SHA-256 `D593B28747DE56B522D637C4DA06D97D1443703E9F6A305F3C927FEBC3E04D88`. Le code initial concordait sur l’aperçu, le zoom, la justification et les commentaires, mais plaçait le bouton **Frames de conception** à la place d’une liste visible. La capture utilisateur de [la planche ouverte](baseline-board-modal-user-2026-10-26.png) montre l’ancien panneau limité à environ 620 points. Le code final ajoute la liste à côté de l’aperçu et enlève ce plafond.

Les [deux propositions grand écran](proposal-inline-board-2026-10-26.png) et [modal élargi](proposal-expanded-board-2026-10-26.png) utilisent les labels et les vignettes des captures fournies. Les variantes [compactes côte à côte](proposal-inline-board-compact-2026-10-26.png) et [modal](proposal-expanded-board-compact-2026-10-26.png) montrent 1280 × 800. Le [script reproductible](render-inline-modal-proposals-2026-10-26.mjs) construit les quatre images.

Le panneau intégré réutilise les frames du `Workspace`; un clic sélectionne une révision sans fermer cette vue. **Agrandir** ouvre le modal existant. Celui-ci prend presque toute la largeur de la zone de travail du Studio, sous la navigation et avant les docks frères; ses commandes et sa fermeture gardent leur contrat. La sélection dans le modal ferme celui-ci comme aujourd’hui. La spécification détaillée est dans [implementation-spec-2026-10-26.md](implementation-spec-2026-10-26.md).

**État : implémenté et compilé.** Les [captures intégrées post-build](capture-inline-1920x1032-post-build-2026-10-26.png) et [du modal agrandi](capture-modal-1920x1032-post-build-2026-10-26.png), plus la [capture compacte](capture-inline-1280x820-post-build-2026-10-26.png), vérifient l’emprise et la disposition. Le profil de capture est synthétique et ne contient pas la planche du projet; les compositions pré-code ci-dessus montrent les cartes remplies à partir des captures de référence. Le clic de sélection n’a pas été injecté dans une fenêtre; son chemin a été audité dans le code.

## Audit et preuve sur le projet réel — 26 octobre 2026

Le contrôle porte désormais le libellé visible **⛶ Agrandir**. En vue compacte, l’aperçu garde une hauteur minimale et le groupe empilé défile pour laisser la planche accessible. Les deux tests ciblés passent. Les captures du [projet réel en vue intégrée](capture-inline-real-project-1920x1032-post-build-2026-10-26.png), du [modal pleine largeur](capture-modal-real-project-1920x1032-post-build-2026-10-26.png), de la [sélection d’une autre carte](capture-inline-selection-real-project-1920x1032-post-build-2026-10-26.png) et du [défilement compact](capture-compact-scroll-real-project-1280x820-post-build-2026-10-26.png) viennent du binaire compilé, sur la planche approuvée révision 13 avec 12 frames. Le clic d’agrandissement et la sélection en ligne ont été faits dans la fenêtre native et vérifiés par l’état Desktop.

