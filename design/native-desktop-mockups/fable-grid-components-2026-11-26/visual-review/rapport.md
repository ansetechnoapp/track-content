# Revue visuelle — Fable CSS Wave Card

## Rendu et revue v3 — 27 novembre 2026

Le manifeste actif est [`fable-css-wave-card.v3.json`](../../../../templates-hub/manifests/fable-css-wave-card.v3.json). Il épingle `fable-kinetic-tech` 1.4.2, SHA-256 `689c58ad185682c832bd36b6555a39b84798881fdd017c229088f75b4cd09b63`, et compose 3 `GraphicClip`, 6 `TextClip`, 0 `VideoClip` source. La CLI applique 1 600 000 µs par `durationUsDefault`; les secondes entières restent un champ de compatibilité. Les anciennes bornes `settle_*`, qui immobilisaient la grille, ont été supprimées.

Le [MP4 v3](fable-css-wave-card-preview-60fps-v3/preview.mp4) est un rendu HyperFrames 0.8.41, H.264, **1080 × 1920, 60/1 i/s, 96 images et 1,6 s**, SHA-256 `65727eb33191f30069583ab381d82e5c92ae673cc9bd6d0eec0b479f79e0cd76`. Le [reçu](fable-css-wave-card-preview-60fps-v3/receipt.json) confirme `sourceAssets: []`, `videoClipVariations: []` et aucune piste audio source. FFmpeg/FFprobe ont décodé 96 images; les 96 empreintes de pixel diffèrent et aucune paire consécutive n’est identique. Ce contrôle vérifie l’absence de gel exact, pas la qualité de chaque mouvement.

La [planche de revue v3](fable-css-wave-card-preview-60fps-v3/contact-sheet.png) rassemble neuf instants de 0 à 1,583 s. Comparée à la [planche source](source-13.4-17.4-10fps.jpg), elle montre que le rendu reste une approximation : le fond est plus uni et les poses/le rythme de grille divergent. Cette scène autonome ne contient pas la carte `backend?` suivante; le playbook l’enchaîne plus tard dans son montage condensé. Le contrôle n’est pas une comparaison pixel à pixel et la lecture intégrale à vitesse réelle reste à faire; le MP4 contient uniquement une piste AAC silencieuse générée par le renderer. Les assets du rendu sont locaux; aucun MP4 n’a été téléversé.

Le [manifeste de la composition synthétique](fable-css-wave-card-preview-60fps-v3/manifest.json) est conservé avec le reçu. Le build `gui-diagnostics` isolé et la composition de test n’ont pas utilisé le projet `0927`.

### Capture native de la timeline v3 — 27 novembre 2026

La [capture de l’interface](../captures/graphic-v3-current-2026-11-27/editing-studio-montage-video.png) et son [reçu](../captures/graphic-v3-current-2026-11-27/snapshots.json) proviennent du build `gui-diagnostics` dont le SHA-256 est `0D81F2907BB7B6418EC6F2D79378B03BE20811177A06DE1EE877EDA6DAA7A0E3`. La fixture affiche `Fable CSS Wave Card 7×7` à 1,6 s : trois lignes `Graphisme`, six lignes `Texte`, zéro `VideoClip`; le projet utilisé est synthétique et le MP4 source n’est pas placé en arrière-plan. C’est la preuve visuelle que les catégories de clips sont séparées dans cette version du Studio.

Le clip sélectionné est `Graphisme · Cadre de fenêtre`; son inspecteur n’expose que `Position X` et `Position Y`. Le lecteur porte encore l’état `Préparation…`; l’image ne vérifie donc ni lecture continue, ni actions natives, ni build de production. Elle confirme la structure de timeline, pas l’édition complète de chaque paramètre ni l’équivalence visuelle à la référence.

L’aperçu v1 décrit ci-dessous reste historique : il documente l’ancien gel de l’onde. Les erreurs de compilation, essais et durées antérieurs doivent être lus comme des snapshots de leurs versions, pas comme l’état courant.

## État v1 vérifié — 27 novembre 2026 (historique)

Le manifeste v1 séparait déjà la scène en **3 `GraphicClip` + 6 `TextClip` + 0 `VideoClip` source**, sur neuf pistes par rôle. La composition synthétique CLI a permis de modifier le titre, de vérifier la sauvegarde, puis de restaurer le titre de référence. `template show` vérifiait alors le skill `fable-kinetic-tech` version `1.4.0`; le hash combiné du Markdown et des règles était `52306edbc5c64f15e7c3cddbf43f4e476fd6d120666be48ed7e4cb690196986f`.

Le [rendu HyperFrames de contrôle](fable-css-wave-card-preview-60fps/preview.mp4) fait **2 s, 360 × 640, 60 i/s et 120 images**. Il est composé des clips natifs; le reçu confirme qu’aucun média ou clip vidéo source n’a été incorporé. Les 20 images du reçu ont été inspectées : la grille passe de son état violet à une pose entièrement lime vers 0,5–0,7 s, puis reste fixe aux instants suivants. Les échantillons de 0,8 à 1,5 s (indices 48 à 90) ont tous le même hash de frame `924e7a7c32a17014a1a196df72571031d7548a754ff755b3823804b670b11317`; la feuille source montre que la référence poursuit les déformations et variations après cette pose. La similitude porte donc sur une étape visuelle, pas sur la chorégraphie complète. Le titre et la signature restent visibles dans les frames contrôlées. Le MP4 copié dans le dossier de revue a le SHA-256 `658cbf7ade50b802adfff692df0ef09ad9a3eff3b98f0465a6b9e11432b78485`.

Dans la v1, la scène ne reproduisait pas encore fidèlement la source : texture de fond, fonte condensée, forme et inclinaison de plusieurs cellules restaient différentes. Le contrat de cette version exprimait son défaut et ses bornes en secondes entières, pour un défaut de 2 s. Le WebP du pêle-mêle était le seul fichier téléversé selon l’inventaire du 26 novembre; le MP4 source n’était pas téléversé.

Les PNG des dossiers `graphic-reviewed`, `template-reviewed`, `graphic-clean-verified`, `typography-corrected` et `provenance-corrected` documentent des états précédents du pilote. La [capture native finale du 27 novembre](../captures/graphic-versioned-verified-2026-11-27/editing-studio-montage-video.png) montre trois pistes graphiques et six pistes texte distinctes dans une fixture; elle ne constitue pas une preuve d’équivalence pixel par pixel à la source. Le projet utilisateur `0927` n’est pas utilisé.

## Référence observée

Source : [extrait vidéo Fable 5.2](https://media.skillry.dev/fable-5-2/iamwesleysmits-599912/video.098948ba5b.w1920.mp4), plan repéré à 00:13.4. La source fait 1080 × 1920 à 60 i/s. Les pièces locales de référence sont [source-13.400.jpg](source-13.400.jpg) et [source-13.4-17.4-10fps.jpg](source-13.4-17.4-10fps.jpg).

La capture exacte à 13.4 s montre un titre blanc condensé « a css animation », l’étiquette lime « FRONTEND · 4/4 », le fichier `wave.css`, une grille carrée 7 × 7 et le code `@keyframes wave { 50% { scale: .3; rotate: 90deg } }`. Le cadre est presque noir et arrondi. Les cellules du pourtour sont lime/vert pâle; le centre forme des tons lavande et violets. La feuille multi-instants rassemble 40 échantillons espacés de 100 ms entre 13.4 et 17.3 s. La carte Wave laisse place à la carte rouge « backend? » autour de 15.0 s : la durée visible de ce passage est donc d’environ 1.5–1.6 s.

## Historique des modifications du pilote jusqu’au 26 novembre

La capture intégrée `captures/provenance-corrected/editing-studio-montage-video.png` a montré le kicker et le titre en collision à 1.5 s. Comparés à la source portrait, ils étaient trop rapprochés et le titre était trop grand. Le manifeste place maintenant le kicker à 13 % / 18 px et le titre à 16.5 % / 64 px (interlignage 72 px) en 9:16. Cette correction est une révision de mise en page basée sur la capture observée.

Une [capture diagnostique post-correction](../captures/typography-corrected/editing-studio-montage-video.png) prise ensuite à 1,5 s montre que le kicker et le titre sont distincts. La fixture est isolée et sa révision est inchangée. Cette pose unique ne démontre pas la lecture continue ni la fidélité de l’export; la fonte et la distribution des couleurs restent visiblement différentes de la source.

Le manifeste garde tous les éléments éditables : grille 7 × 7, cadrage portrait et carte recentrés, titre condensé, accents lime et violet, et ligne de code CSS. La durée par défaut devient 2 s, correspondant à la fenêtre de mouvement observée; plage éditable conservée : 2–8 s. Les métadonnées skill du manifeste sont `1.2.0` et `b088423fb2ab482b311058cc3121407808f59fc4df704f20d453dff9d5d34645`.

Les quatre moteurs autorisés acceptent désormais `center_band_size`, `wave_scale_min`, `wave_rotation_degrees` et `wave_phase_offset`. La grille pilote utilise respectivement 3, 0.3, 90° et π. Pour chaque cellule, la phase est `2π × progress × wave_speed − 0.7 × distance + phase_offset`; la pulsation vaut `(1 − cos(phase)) / 2` et module l’échelle et la rotation. La rotation va de 0° à la valeur configurée puis revient à 0°. Quand les options sont absentes ou `null`, le tracé de grille historique est conservé, avec une rotation nulle.

## Compatibilité temporelle du playbook

La scène CSS autonome v3 dure 1,6 s, tandis que le playbook v3 conserve 4 s par scène dans son montage condensé de 28 s. Pour cette brique, l’instance assemblée est donc 2,5 fois plus longue que l’aperçu autonome; le texte et les graphismes restent éditables après l’insertion. Cette durée est une décision d’adaptation, pas une copie du minutage source de 47,55 s.

## Vérifications historiques et limites consignées le 26 novembre

- Le manifeste passe l’analyse JSON.
- `node --check` passe pour `composition-renderer.js` et `studio-hyperframes-scene.mjs`.
- `null-compatibility-check.mjs` compare les deux rendus JS avec options omises et explicitement nulles : résultats égaux, 49 cellules et zéro rotation dans le cas historique.
- Le générateur HyperFrames ciblé produit 49 cellules et atteint 90° au pic configuré. Le build Rust intégré a réussi avec trois avertissements `dead_code`.
- Les deux images source et la feuille multi-instants documentent la référence; aucun média source n’est utilisé comme fond de composition.
- La capture post-correction confirme l’absence de collision à un instant. La comparaison de l’export complet avec les frames de la source reste à effectuer; aucune équivalence visuelle complète n’est revendiquée.
- Une composition synthétique créée et éditée via la CLI contient trois clips graphiques, quatre clips texte, aucun clip vidéo et conserve le titre « TITRE RÉÉDITÉ » après sauvegarde (révisions 2 puis 3). Le script `inspect-template-flow.mjs` reproduit cette vérification dans un profil temporaire.
- Un rendu test HyperFrames 0.8.41 de cette composition (2 s, 450 × 800, 30 i/s, H.264) s’est terminé avec le SHA-256 `c1367f41602f41c755f3784ce5d040b2708edba4a09ccb821b20aba03e1d6ca4`, mais les trois images de contrôle [`export-crop/`](export-crop/) montrent que la scène est coupée en haut à gauche. L’encodage réussi ne constitue donc pas une validation visuelle. Un premier essai sous un chemin temporaire plus long a échoué lors de `mkdtemp`; le rendu s’est lancé seulement après déplacement de la fixture sous un chemin court. Les deux défauts sont en cours de diagnostic.

La source ne fournit pas le fichier CSS original. La vitesse exacte, la fonction d’easing et la durée précise du cycle ne peuvent donc pas être récupérées avec certitude à partir de la vidéo seule; les valeurs de mouvement du manifeste sont une approximation paramétrable des instants observés.

## Compilation et capture diagnostique — continuation du 27 novembre

La première tentative de build sur le code courant s’est arrêtée sur un identifiant `is_backdrop` non déclaré dans une boucle de journalisation de `template_macro.rs`. Cette boucle n’était pas l’algorithme de sélection des pistes; elle a été retirée. Une seconde compilation sur le `target/debug` standard a terminé la compilation Rust avec deux avertissements `dead_code`, mais Windows a refusé de remplacer `track-content-desktop.exe`, verrouillé par le processus Desktop PID 24696. Aucun processus utilisateur n’a été arrêté.

Le build `gui-diagnostics` a ensuite réussi dans `target/codex-gui-diagnostics-2026-11-27`; après retrait des deux autres `eprintln!` de diagnostic, le build incrémental est terminé en 2 min 46 s avec deux avertissements `dead_code`. Le correctif du chargeur de manifests a ensuite été compilé en 3 min 36 s avec les mêmes avertissements. Il trie les chemins et choisit le manifeste de numéro de version le plus élevé pour chaque identifiant. L’exécutable ayant produit la capture ci-dessous a le SHA-256 `96aac3e3cda4246a8ca27de0132b5bd6dc7e031be8e22335ccdcea4b2fda6fa8`. Le binaire isolé recompilé avant le rendu v3 a ensuite été relu à `0D81F2907BB7B6418EC6F2D79378B03BE20811177A06DE1EE877EDA6DAA7A0E3`; aucune nouvelle capture GUI n’a été faite avec celui-ci.

La [capture finale de la timeline](../captures/graphic-versioned-verified-2026-11-27/editing-studio-montage-video.png), 1920 × 1080, a le SHA-256 `289f83682342080aed101a52988e629072fc45d322c7c24d906a20ebcab921e6`. L’inspecteur indique `Graphisme` pour le cadre sélectionné; trois pistes `GRAPHISME` et six `TEXTE` sont visibles. Le badge `Préparation…` appartient à l’état du lecteur, pas aux clips texte. `snapshots.json` atteste `fixtureRevisionUnchanged: true`; la capture a été inspectée visuellement après sa création. Elle vérifie la séparation de types dans l’interface, pas le comportement du paquet de livraison ni l’équivalence du rendu à la source.
