# Assembler A/B — remplacement dans la séquence active

**Date : 2 novembre 2026**  
**Périmètre : Studio natif → Montage vidéo**  
**Statut : build diagnostique natif réussi; bouton confirmé dans l’application réelle; 12 tests métier A/B réussis.**

## Référence du build courant

La capture native [current-build-egui.png](reference/current-build-egui.png) a été prise le 2 novembre 2026 dans la fenêtre Desktop ouverte, sur la vue Montage vidéo, à **1920 × 1032 px**, avant l’intégration A/B. SHA-256 : 1dad0b4d5346b0124f63f78778bf326fe43233bb3d3b4b3ab87826e9a4ad0eb6. Le binaire qui a produit cette capture ne contient donc pas le bouton A/B.

Cette capture est le framebuffer natif egui. Le contenu de la fenêtre enfant WebView2/CEF n’y est pas inclus; l’aperçu central apparaît donc noir dans le PNG. Ce noir ne décrit pas le contenu attendu du lecteur. Le dock navigateur est fermé dans cet état de référence.

## Validation native du build A/B

La capture [editing-studio-montage-video.png](postbuild-native-2026-11-02/editing-studio-montage-video.png) provient du véritable exécutable Track Content Desktop compilé avec `gui-diagnostics`, à **1920 × 1080 px**, sur une composition active synthétique isolée. Elle montre **Assembler A/B** en bas de l’écran, dans le panneau Timeline de **Montage vidéo**, juste sous la barre d’outils et avant la règle. Le bouton est aussi visible à **980 × 780 px** dans [la capture compacte](postbuild-native-compact-2026-11-02/editing-studio-montage-video.png). Le manifeste [snapshots.json](postbuild-native-2026-11-02/snapshots.json) consigne les empreintes SHA-256 de la capture et du binaire; SHA-256 du binaire : `62ba4701a7131595e56c1784c3ead16b273f5a49732142fb8b67ed196eef5d05`.

La composition de diagnostic utilise des médias générés et n’accède pas aux projets de l’utilisateur. Le framebuffer natif n’inclut pas le lecteur enfant WebView2/CEF, donc l’aperçu central reste noir. Cette capture vérifie le bouton dans l’application et son emplacement; elle ne simule pas de clics. Les **12 tests Rust `video_ab_`** vérifient l’alternance, les bornes, les paires refusées, l’atomicité et Annuler/Rétablir. Les tests de rendu audio/vidéo JavaScript passent aussi **34/34**. La validation d’un clic réel dans une fenêtre persistante et du lecteur vidéo n’est pas enregistrée dans le manifeste (`actionParityTested: false`).

## Proposition initiale — emplacement remplacé le 2 novembre

Le bouton d’accès apparaît dans **Studio → Montage vidéo**, dans le panneau de timeline du bas, sous sa barre d’outils et avant **Sélection de passages** et la règle. La vue **Timeline** séparée ne propose pas cette commande. Après clic, le premier clip choisi devient A et le clip suivant devient B; l’ordre A puis B doit être conservé.

Les maquettes conservent la structure réelle observée et ajoutent un bandeau temporaire au-dessus de la règle de la timeline. Les étiquettes « Plan A », « Plan B », les clips précédents et la suite sont des données d’exemple dessinées par le script. La ligne de piste est redessinée autour d’une paire située vers **00:34** afin de montrer le remplacement à son emplacement dans la séquence; les autres pixels proviennent de la capture du build.

- [Point d’entrée dans Montage vidéo](mockup/montage-entry.png) : bouton accentué et instruction de choisir A, puis le clip suivant B.

- [Mode de sélection A/B](mockup/montage-selection.png) : deux emplacements montrent les bornes source et la vitesse; la timeline illustre deux clips voisins de 6 s à 00:34. Inverser les rôles, retirer A ou B, créer ou quitter sont visibles.
- [Résultat dans la séquence active](mockup/montage-result.png) : la paire à 00:34 est remplacée au même endroit par A[0–3], B[0–3], A[3–6], B[3–6]. La suite reste en place, la tête de lecture rejoint le début du résultat et le message indique qu’un seul Annuler restaure l’ordre précédent.

**Mise à jour du 2 novembre :** l’emplacement initial sous la barre a été remplacé par un accès permanent dans la barre, juste avant **Sélection de passages**; la rangée A/B apparaît seulement pendant le mode actif. La spécification et les captures après build sont consignées dans [le suivi d’accès A/B](../studio-ab-toolbar-access-2026-11-02/README.md). La nouvelle capture diagnostique confirme l’état au repos à 1920 × 1080 et 980 × 780 px; elle n’enregistre pas encore le clic ni le panneau actif.

La maquette ne présente pas une séquence « Comparaison A/B », ne conserve pas l’ancienne disposition comme deuxième version et ne suggère aucun export automatique. Les pistes audio indépendantes restent hors de l’opération; les segments vidéo générés sont muets pour leur audio source.

Le bandeau de commandes occupe 58 px supplémentaires dans l’image composite afin de garder les contrôles lisibles. Les trois sorties font 1920 × 1152 px; elles ne constituent pas des captures natives redimensionnées ni une preuve d’intégration.

## Reproduction

Le script déterministe [render-mockup.mjs](render-mockup.mjs) utilise Sharp et la capture conservée dans le dossier reference. Relancer :

~~~powershell
node design/native-desktop-mockups/studio-ab-montage-video-replacement-2026-11-02/render-mockup.mjs
~~~

Les anciens concepts [Montage vidéo initial](../studio-ab-montage-video-concept-2026-11-02/README.md) et [Timeline](../studio-ab-timeline-concept-2026-11-02/README.md) restent conservés comme explorations historiques; leurs propositions de nouvelle séquence ou de calque A/B sont remplacées par cette V1.

## Vérifications complémentaires restantes

- Dans la fenêtre native, avec le dock ouvert : défilement de la timeline, focus clavier, Échap, Annuler et messages d’éligibilité. La capture compacte confirme l’accès au bouton, pas encore tout le parcours de sélection.
- Un aperçu central réel, une fois le lecteur enfant capturé séparément.
- Les états incomplets/inéligibles et la sélection clavier.

## Suivi — accès dans la barre de timeline

La capture de la nouvelle demande montre la rangée A/B permanente sous la barre et indique, par la flèche jaune, l’accès souhaité près de **Sélection de passages**. Avant ce suivi, `editing_studio_ab_ui.rs::draw_timeline_controls` montrait l’entrée au repos dans cette rangée et les choix A/B pendant le mode actif; `editing_studio_rush_ui.rs::toolbar` se terminait par **Sélection de passages**. Le build qui suivait ce changement déplace l’entrée dans la barre et cache la rangée au repos, comme le confirment les captures post-build du [suivi d’accès A/B](../studio-ab-toolbar-access-2026-11-02/README.md).

La proposition initiale d’un bouton sous la barre est donc remplacée : **Assembler A/B** reste dans la barre de timeline, juste avant **Sélection de passages**; la rangée sous la barre reste cachée au repos et ne contient les choix et actions A/B que pendant le mode actif. La vue **Timeline** séparée ne reçoit pas cette commande. Maquettes et spécification : [accès A/B dans la barre](../studio-ab-toolbar-access-2026-11-02/README.md).

La maquette du mode actif reste une composition sur capture synthétique. Les captures post-build confirment l’état de repos à **1920 × 1080** et **980 × 780 px**; elles ne documentent pas le clic, le focus clavier ni le panneau actif.

## Suivi — espace libre sur une piste après A/B

Les clips produits par **Assembler A/B** restent dans leur séquence narrative. Cette appartenance fixe leur ordre et empêche les clips libres de les chevaucher sur la même piste; elle ne réserve pas les autres intervalles. Le texte, les médias déposés depuis la bibliothèque, les imports et la voix off peuvent donc remplir les espaces libres de cette piste. Leur placement tient compte des clips vidéo de la piste cible seulement; les clips des autres pistes ne le bloquent pas. Le verrou manuel d’une piste reste actif jusqu’à ce que l’utilisateur le retire.

Le correctif couvre aussi la fin d’un import asynchrone : le Studio vérifie à nouveau la piste, choisit un intervalle libre avec la durée réelle du média et valide le changement avant de l’appliquer. Le suivi de code et ses tests ciblés sont consignés dans [la note de diagnostic Studio](../../../memory/2026-11-03/studio-media-ab-diagnostic.md).

## Audit et correction — 3 novembre 2026

La suite complète a révélé un défaut distinct dans `split_keyframes` : le suffixe Bézier était calculé après la mutation de l’interpolation du préfixe. Les données de la coupure (valeur et interpolation du suffixe) sont maintenant capturées avant toute mutation; les deux côtés gardent ainsi leur courbe à cadence fractionnaire. Le test A/B compare plusieurs images des deux côtés et la clé terminale à 23,5 images/s. Résultat Rust : **760 réussis, 0 échec, 4 ignorés sur 764**; `rustfmt --check` et `git diff --check` passent. Le comportement doit encore être constaté dans la fenêtre après son prochain redémarrage.
