# Studio de montage — pistes génériques et glisser-déposer

## Intention et preuves de départ

- Page : **Studio de montage → Montage vidéo**, dans la fenêtre native, avec l’onglet **Médias** et la timeline visible.
- Capture de référence : [`baseline/studio-user-capture.png`](baseline/studio-user-capture.png), capture fournie dans la demande du 26 octobre 2026, 1 918 × 1 027 px. Elle montre des rangées séparées **Vidéo**, **Texte** et **Audio**; son identité de build n’est pas présente.
- L’inventaire antérieur confirme les captures natives compilées dans [`studio-capcut-timeline-2026-10-26/README.md`](../studio-capcut-timeline-2026-10-26/README.md). Elles corroborent la hiérarchie et les contrôles de la timeline, sans prouver le glisser-déposer.
- Le code actuel place les clips par catégorie dans [`editing_studio_composition_ui.rs`](../../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs) : `timeline_track_layout` (lignes 28–61), `draw_timeline_panel` (1153–1220), construction/peinture des clips (1222–1616). Le drag d’un clip ne modifie que le temps; aucun Y/piste cible n’est transmis.
- [`composition_editor.rs`](../../../../native/track-content-desktop/src/editing_studio/workspace/composition_editor.rs) conserve un drag `clip_id/mode/original` (lignes 60–70, 769–897), mais pas la piste. Les cartes de [`composition_assets_panel_ui`](../../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs) rendent aperçu et nom, sans sense drag.
- [`composition.rs`](../../../../native/track-content-desktop/src/editing_studio/composition.rs) persiste `video_clips`, `text_clips` et `audio_clips` séparément; `CompositionAssetKind` ne contient que `Video` et `Audio`. Il n’existe actuellement ni rangée persistée ni asset image.

## Proposition comportementale

1. Les lignes sont des **Piste 1**, **Piste 2**, etc. Elles sont génériques : vidéo, image, texte et audio peuvent être déposés sur chacune. La différence de type reste visible sur le clip (étiquette et traitement visuel), jamais dans le nom de la piste.
2. Glisser une carte depuis **Médias** montre un aperçu de clip sous le pointeur. Le relâchement dans la timeline crée le clip à l’instant et sur la rangée visés; le relâchement hors timeline ou Échap annule sans mutation.
3. Glisser le centre d’un clip vers une autre rangée déplace la piste et le temps; les bords gardent leur geste actuel de rognage et n’interprètent pas le mouvement vertical comme un changement de piste.
4. Les positions se calent à l’image. La rangée cible et la position finale sont visibles pendant le geste. Si la destination contient déjà un clip incompatible sur le même intervalle, l’aperçu avance vers le créneau libre le plus proche; si aucun créneau ne tient, le drop est refusé et l’original reste en place.
5. La piste et le temps changent dans une seule opération annulable. Un drop terminé est sauvegardé selon le mécanisme actuel; un drag annulé ne marque pas le montage modifié.
6. Une image importée devient un asset image et un clip fixe rognable, avec une durée initiale visible dans l’inspecteur. Le moteur d’aperçu et de rendu doit afficher cette image pendant la durée du clip.

## Présentation et revue de proposition

- Le thème anthracite, la règle, le curseur blanc, la grille et les contrôles viennent de la timeline actuelle. Le mockup conserve la fenêtre et la disposition du screenshot utilisateur; la seule nouvelle carte de bibliothèque et les clips illustratifs sont des données synthétiques.
- [`proposal-mixed-tracks.png`](proposal-mixed-tracks.png) montre plusieurs types successifs sur une ligne générique. [`proposal-asset-drop.png`](proposal-asset-drop.png) montre le dépôt d’une image depuis Médias. [`proposal-track-drop.png`](proposal-track-drop.png) montre le déplacement vertical d’un clip texte en cours.
- Contrôle avant code : les libellés des onglets et des panneaux visibles reprennent le screenshot; les nouveaux éléments sont limités à **Image**, **Piste 1–3**, l’aperçu de dépôt et l’aide gestuelle. Aucun statut de verrouillage, visibilité ou sourdine n’est présenté comme opérationnel.
- Critique : la piste cible reçoit une bordure et un fond légers afin que l’utilisateur garde son repère en glissant; le type reste écrit sur le clip pour ne pas dépendre uniquement de la couleur. Le pointeur et la ligne de dépôt restent dans la timeline, où les erreurs de placement peuvent être corrigées immédiatement.

## États non représentés / non encore vérifiés

- Le mockup ne démontre pas le drag réel, les règles de collisions, la compatibilité du format des compositions enregistrées, ni l’aperçu WebView2/Pixi. Ces points nécessitent une revue du code puis une capture du build après implémentation.
- Les icônes de verrouillage, visibilité et volume restent visuelles et désactivées comme dans la version existante.

## Implémentation du suivi — 26 octobre 2026

- `Composition.tracks` conserve des pistes génériques ordonnées et chaque clip conserve son `track_id`. Les compositions version 1 migrent à l’ouverture; l’import image crée des clips de 5 secondes modifiables.
- **＋ Piste** ajoute une ligne. Cliquer sur une rangée la sélectionne pour les prochains clips. Les cartes d’assets de **Médias** sont des sources de glisser-déposer et peuvent créer un clip image, vidéo ou audio sur n’importe quelle piste.
- Pendant le drag, la rangée cible reçoit un contour, et une vignette translucide indique le type, le nom, la position temporelle et la durée visés. Le dépôt dans une rangée ajoute le clip; relâcher hors timeline ou appuyer sur Échap annule le dépôt d’asset. Échap annule aussi un déplacement de clip et restaure l’état précédent.
- Glisser le centre d’un clip ajuste le temps et sa piste; glisser les bords conserve le trim horizontal. Les déplacements restent calés à l’image. Une action terminée se sauvegarde en un seul geste annulable; un drag sans changement ne crée pas d’entrée d’historique.
- Une vidéo évite les chevauchements sur sa piste cible et peut se superposer aux vidéos des autres pistes en conservant l’instant demandé. L’aperçu, la lecture et le rendu choisissent alors la vidéo active de la piste au plus grand index; deux flux vidéo opaques ne sont pas composités. Images, vidéos, textes et audio restent des types de clips indépendants de la piste générique.
- Le moteur Pixi transmet les clips image à l’aperçu et à l’export; le runner valide les références d’assets image et leur durée. Les images acceptées sont JPG, PNG et WEBP.

`cargo check --manifest-path native/track-content-desktop/Cargo.toml` avait terminé avec succès avant l’audit (52 avertissements). Le contrôle syntaxique du runner Node et `git diff --check` passaient alors également. L’audit a ensuite corrigé le delta cumulatif du déplacement de clip, la règle de collision vidéo par piste, l’ordre de rendu, et l’acceptation du schéma v3 par le runner. La validation finale est consignée dans la note d’audit liée depuis le README de la timeline automatique; les maquettes ci-dessus restent des références visuelles, pas une preuve d’interaction native.
