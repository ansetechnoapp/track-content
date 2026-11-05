# Studio de montage — redimensionnement des panneaux — 4 novembre 2026

## Demande

Dans **Montage vidéo**, le séparateur entre **Médias** et **Aperçu** ainsi que celui entre **Aperçu** et **Inspecteur** deviennent déplaçables horizontalement à la souris, comme le séparateur jaune au-dessus de la timeline l’est verticalement.

## Éléments à préserver

- Les contenus et commandes des trois panneaux gardent leur place et leur fonctionnement.
- Le séparateur gauche règle la largeur du panneau latéral gauche — Séquences, Médias ou Bibliothèque selon l’onglet actif; l’Aperçu absorbe la variation.
- Le séparateur droit règle la largeur de l’Inspecteur; le panneau Aperçu absorbe la variation.
- Les deux poignées ont des identifiants egui distincts, le curseur `ResizeHorizontal`, une zone de prise sur toute la hauteur des panneaux et une indication accessible qui nomme le panneau latéral gauche ou l’Inspecteur.
- L’état normal montre une prise discrète au centre du séparateur; le survol et le glissement utilisent la couleur accent déjà employée par la poignée de timeline.
- Les largeurs retombent sur les calculs automatiques existants tant qu’aucun glissement n’a réglé de valeur. Les valeurs glissées restent en mémoire pendant la session comme la hauteur de timeline.
- Le glissement s’applique à la disposition large de **Montage vidéo**. Les états compacts gardent leurs onglets/piles; **Timeline** conserve ses panneaux latéraux et son interaction actuels.
- Les panneaux Médias, Aperçu et Inspecteur gardent leurs minima existants ou équivalents. Le clamp réserve aussi une largeur d’aperçu utile et s’adapte quand la fenêtre change de taille.

## Comparaison avant code

La capture fournie par l’utilisateur (`baseline-user-capture.png`, 1919 × 1030) montre exactement les trois panneaux au-dessus de la timeline et marque les deux séparateurs concernés en rouge. Son build n’est pas identifié. Le snapshot de la fenêtre ouverte, pris le 4 novembre, montre **Frame sélectionnée** à 1920 × 1028; ce n’est pas le même état et il ne remplace pas la capture utilisateur comme référence de cette demande.

Le code source courant relie **Montage vidéo** à `composition_editor_ui` et dessine Médias, Aperçu et Inspecteur dans une rangée. La largeur Médias et celle de l’Inspecteur sont recalculées à chaque frame; la poignée de timeline possède, elle, une interaction `Sense::drag`, un curseur de redimensionnement et un état de largeur/hauteur temporaire. Le code ne crée pas encore de réponse de glissement sur les deux séparateurs verticaux. Les commandes visibles et la hiérarchie des panneaux de la capture concordent avec cette composition source; le contenu du projet n’est pas utilisé comme donnée de test.

## Maquette avant code

`proposal-wide-hover.png` reprend la capture sans changer ses textes ni ses contenus et indique l’état survolé des deux séparateurs à l’aide d’une poignée horizontale discrète. Les annotations rouge et jaune d’origine restent des repères de la capture utilisateur, pas des éléments de l’interface.

La fenêtre live n’étant pas dans la vue Montage vidéo, cette comparaison s’appuie sur la capture de l’utilisateur et le code source. La maquette représente l’état de survol; elle ne prouve pas encore le hit-testing ou le rendu du binaire modifié.

## Couverture à la revue

- Grande largeur : tirer chaque séparateur dans les deux sens; vérifier que seul le panneau correspondant change de largeur et que l’aperçu garde sa place.
- Butées : vérifier minima/maxima sans chevauchement ni dépassement du viewport.
- Redimensionnement de fenêtre : vérifier que les largeurs réglées se recalent et retrouvent leur proportion utile lorsque la fenêtre s’élargit.
- Compact : confirmer que les onglets/piles existants restent visibles et que les poignées verticales n’apparaissent pas.
- Timeline : confirmer que l’état de ses panneaux et la poignée horizontale existante restent inchangés.

## Implémentation et preuves post-code

`src/app/panel_resize.rs` fournit les largeurs de panneaux et les prises à curseur horizontal; `src/app/editing_studio_composition_ui.rs` les relie à la rangée de panneaux. En vue large de **Montage vidéo**, la poignée de gauche règle le panneau latéral actif (**Séquences**, **Médias** ou **Bibliothèque**) et celle de droite règle **Inspecteur**; l’aperçu absorbe le changement. La zone interactive mesure 16 points sur toute la hauteur, avec deux traits centraux visibles au repos puis l’accent au survol/pendant le glissement. Les minima sont 320 points pour le panneau gauche, 260 pour Inspecteur et 220 pour l’Aperçu; les largeurs latérales sont plafonnées à 560 points. Les valeurs manuelles restent dans l’état de workspace pendant la session et reviennent aux largeurs automatiques au prochain lancement.

Le bundle diagnostics du 4 novembre compile ces changements. Les captures de [l’état large](post-build/montage-video-large-1920x1028.png) et [compact](post-build/montage-video-compact-980x780.png), avec leurs manifestes, viennent du même exécutable et d’un projet synthétique. La capture large montre la structure trois panneaux et ses poignées au repos; la capture compacte garde les onglets dédiés. Après la première revue, le contraste et la taille des traits neutres ont été augmentés pour rendre les prises plus repérables. Un diagnostic dans une fenêtre synthétique du bundle `e79342ed85a1d86628bddd92149b7d07147aef60ea1c382ade3650ae045b0d0f` a ensuite exercé les deux glissements par événements pointeur séparés : le panneau gauche et l’Inspecteur changent de largeur et gardent leur réglage après relâchement. Les captures [avant](post-build/drag-diagnostic-2026-11-04/before-drag-1280x820.png) et [après](post-build/drag-diagnostic-2026-11-04/after-drag-1280x820.png), accompagnées de leur [manifeste](post-build/drag-diagnostic-2026-11-04/manifest.json), documentent cette vérification. Les butées dans chaque direction, le redimensionnement de la fenêtre, la souris physique et le comportement dans la fenêtre réelle restent à qualifier. Aucun test automatisé n’a été ajouté ou lancé. Le bundle n’a pas été activé dans l’application ouverte. Le build a réussi avec trois avertissements situés dans des modules sans rapport avec cette modification; les revues indépendantes du code et de l’apparence n’ont pas relevé de défaut bloquant.

