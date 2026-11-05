# Format de sortie et adaptation vidéo — aperçu de montage

## Demande et constat

L’utilisateur veut pouvoir choisir une sortie 16:9 ou 9:16 pour un montage et disposer de plusieurs façons d’adapter les vidéos au cadre.

La capture live du 5 novembre 2026 montre **Montage vidéo** dans Desktop, à 1920 × 1028 points et `pixels_per_point = 1`. Le projet `Expérience avec une bouteille Mirinda` a un montage actif de 576 × 1024 à 30 i/s, une tête de lecture à 0 et aucune sélection de clip. Le centre de l’aperçu est noir à cet instant. La capture de référence est [preview-live.png](baseline/preview-live.png); son statut est `agent-control snapshot`, surface `egui_framebuffer`, build de la fenêtre live. Le rendu de lecture WebView2 n’est pas qualifié par cette capture.

La capture précède l’ajout des commandes. Elle montre **Aperçu du montage**, les dimensions et les actions de partage/plein écran, sans choix de ratio. Le montage est en 576 × 1024 (9:16), à 30 i/s, sans clip sélectionné; le cadre est noir au temps 0. La lecture des médias WebView2 n’est pas attestée par la capture.

## Parcours ajouté au code

Avant de créer une composition, l’agent choisit **16:9 · Paysage** ou **9:16 · Vertical**. Le choix s’applique à la création vide, à l’import d’une vidéo et à la création depuis un rendu. Une composition déjà ouverte garde les mêmes choix dans le bandeau de l’aperçu, à côté des dimensions.

Les commandes agents exposent aussi `aspect_ratio` (`16:9` ou `9:16`) à `editing-studio timeline create`, `fit_mode` à la création/import d’une vidéo et `set_aspect_ratio` / `set_fit_mode` dans les éditions typées. L’agent peut donc choisir le format au démarrage et modifier le cadrage sans passer par une interaction souris.

- **Format** modifie les dimensions de la composition et de la sortie. Les clips, leur durée, les pistes, l’audio et la cadence restent inchangés. Le ratio choisi est enregistré; un format atypique reste **Personnalisé** jusqu’à conversion.
- Les résolutions converties gardent un ratio exact et des côtés pairs. Le côté long vise la valeur actuelle, arrondie au multiple de 32 le plus proche, entre 640 et 3840 px.
- **Ajuster** garde toute la vidéo visible. **Remplir** couvre le canevas avec un recadrage centré, sans étirer l’image. Les images fixes gardent leur ajustement actuel.
- Si un clip vidéo est sélectionné, le cadrage change pour cette occurrence. Sans sélection, le cadrage change pour toutes les vidéos. L’état **Mixte** signale des modes différents; choisir une option les uniformise. Sans vidéo ou en lecture seule, le contrôle est désactivé. Une piste verrouillée bloque l’action qui la cible.
- Les modes par clip sont enregistrés avec la composition et annulables. Les découpes Split et Ripple conservent le cadrage de chaque segment vidéo; supprimer un clip nettoie son mode associé. Les anciennes compositions gardent **Ajuster** par défaut. Le renderer Pixi choisit l’échelle `min`/`max`; HyperFrames utilise le même mode avec `object-fit`. Le repositionnement et l’échelle manuels restent dans l’Inspecteur.

En mode compact, le bandeau masque les étiquettes « Format » et « Vidéo », mais garde les deux valeurs accessibles. Son calcul de largeur inclut ces commandes.

## Comparaison code–capture existante

| Élément capturé | Preuve dans le code | Résultat |
|---|---|---|
| Titre et badge `576 × 1024` | `src/app/editing_studio_composition_ui.rs` — `preview_header_identity` et préparation de `dimensions` | Correspondent à la capture |
| Actions à droite | `preview_header_actions` — partage de sélection, mode de partage, expansion de l’aperçu | Correspondent aux boutons visibles |
| Cadre noir au temps `0` | `agent-control status` : `playhead_us = 0`, `selected_clip_id = null`; les clips du montage commencent plus tard | État cohérent; pixels WebView2 non attestés séparément |
| Ratio de la composition | `Composition.width` / `height` et statut Desktop `studio` | 576 × 1024, ratio 9:16 |

Le screenshot fourni par l’utilisateur ne contient pas de contrôle de ratio. La capture live complète confirme ce constat sur le build ouvert.

## Maquettes déterministes

Les commandes sont superposées à la capture live sans remplacer ni inventer les autres éléments de l’écran. Elles montrent la disposition cible; ce ne sont pas des captures du binaire compilé :

- [Bandeau avec les deux choix visibles](format-controls.png)
- [Menu de ratio ouvert](format-menu-open.png)
- [Menu d’adaptation vidéo ouvert](video-fit-menu-open.png)

Le script [render-mockups.mjs](render-mockups.mjs) régénère les PNG à partir de la capture de base.

Le choix au début de la création est détaillé dans les maquettes [16:9 / 9:16](../studio-aspect-ratio-2026-11-05/creation-format.png). Le code ajoute ces choix aussi aux parcours « depuis un rendu » et « importer une vidéo ».

## Contrôles de conception

- Format et cadrage ne sont pas confondus : le premier change le canevas de sortie; le second change l’échelle du média vidéo dans ce canevas.
- Le défaut conserve la totalité de la vidéo, ce qui évite une coupe silencieuse lors de la conversion d’un format existant.
- Le cadrage **Remplir** est centré et peut couper un sujet près d’un bord. Quand une vidéo est sélectionnée, le menu agit sur cette occurrence; sans sélection vidéo, il agit sur toutes les vidéos ciblées en une seule modification annulable. **Échelle** et **Position X/Y** de l’Inspecteur restent disponibles pour repositionner chaque clip.
- Si une des pistes vidéo visées est verrouillée, l’action globale est désactivée afin d’éviter un résultat partiel. En lecture seule, les deux menus restent visibles mais désactivés.
- Les clips superposés gardent leur ordre de piste; le nouveau mode ne change ni leur chronologie ni leur opacité.
- La capture native ne démontre pas la lecture vidéo, l’export ni les pixels produits par le cadrage.

## Vérification et limites

Vérifications initiales : `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`, `rustfmt --check` sur les fichiers Rust modifiés, `node --check` sur le renderer Pixi et les scripts de rendu, et `git diff --check`. La compilation se termine sans avertissement après retrait d’un ancien wrapper inutilisé. Aucun test automatisé n’avait été lancé à ce stade; les tests ciblés ajoutés pendant l’audit sont consignés ci-dessous.

La fenêtre Desktop live était dans un autre projet et une autre vue; je ne l’ai ni changée ni relancée. `cargo build` a compilé le crate mais Cargo n’a pas pu remplacer `target/debug/track-content-desktop.exe` (accès refusé, fichier verrouillé par le Desktop ouvert). La capture de référence et les images superposées restent une baseline et des maquettes déterministes, pas des captures post-build. L’exécutable mis à jour, l’aperçu en lecture, les exports Pixi/HyperFrames et les pixels finaux restent à qualifier.

Sources modifiées : `native/track-content-desktop/src/app/editing_studio_composition_ui.rs`, `native/track-content-desktop/src/app/editing_studio_composition_ui/format_controls.rs`, `native/track-content-desktop/src/editing_studio/composition.rs`, `native/track-content-desktop/src/editing_studio/timeline_edit.rs`, `native/track-content-desktop/src/editing_studio/composition-renderer.js`, `native/track-content-desktop/src/agent_cli/editing_studio/timeline.rs`, `tools/studio-hyperframes-composition-render.mjs`, `tools/studio-hyperframes-composition-render.test.mjs` et `tools/studio-hyperframes-scene.mjs`.

## Audit ciblé et corrections — 5 novembre 2026

- La détection des ratios refuse maintenant les dimensions nulles. Les anciennes compositions de schéma 1 à 8 dont le canevas est exactement 16:9 ou 9:16 enregistrent ce ratio pendant la migration, sans modifier leurs dimensions; l’ajout du premier média ne remplace plus un canevas personnalisé existant. Seul un nouveau canevas par défaut 1920 × 1080 sans choix explicite adopte automatiquement le format de son premier média.
- L’aperçu HyperFrames utilise les dimensions source comme repère et réduit la scène entière au facteur du preview, comme Pixi. Ses bandes d’ajustement utilisent maintenant le fond commun `#080d0f`; les modes **Ajuster** et **Remplir** restent respectivement `contain` et `cover`.
- L’audit a aussi trouvé une attente obsolète dans le test du renderer Pixi : le schéma 9 était accepté par le code, mais le test attendait qu’il soit rejeté. Le test réserve désormais le rejet au schéma 10.
- Vérifications ciblées : 14 tests Rust `editing_studio::composition::tests::` et 40 tests `editing_studio::timeline_edit::tests::` passés; 39 tests Node ciblant les runners Pixi et HyperFrames passés; contrôles `node --check`, `cargo fmt --check` et `git diff --check` sans erreur.

La fenêtre Desktop n’a pas été relancée et aucun export réel n’a été rendu dans cet audit. Les résultats démontrent les contrats testés et la construction du HTML, pas encore les pixels d’un aperçu ou d’un export réel sur la machine.

## Audit des transformations de clips — 5 novembre 2026

La revue a trouvé que **Remplir** était perdu sur le suffixe vidéo créé quand une suppression avec ripple coupait un autre clip traversant la plage retirée. `ripple_delete_video` transmet maintenant le mode d’adaptation aux nouveaux identifiants de segment; le mode associé aux clips effectivement supprimés reste nettoyé. Un test Rust vérifie le scénario complet de suppression ripple. La validation HyperFrames rejette aussi les maps nulles, les valeurs de mode inconnues et les entrées visant des clips supprimés, en cohérence avec `Composition::validate`.

Après correction : le test Rust ripple et deux tests de migration de schéma passent; les quatre tests Node HyperFrames passent, dont les cas de map orpheline et invalide. `cargo check`, `rustfmt --check`, `node --check` et `git diff --check` passent. Le binaire de la fenêtre Desktop ouverte reste verrouillé; aucune capture post-build ou export réel n’a été produit.
