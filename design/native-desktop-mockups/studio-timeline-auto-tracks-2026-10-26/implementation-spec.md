# Spécification — piste vidéo créée au dépôt

## Objectif

Étendre le glisser-déposer déjà présent dans **Studio de montage → Montage vidéo** : quand un média de **Médias** (vidéo, image ou audio) est relâché dans la zone de timeline située sous la dernière rangée existante, montrer une rangée de création, puis créer une piste et son clip dans une seule opération. Le dépôt sur une rangée existante conserve le comportement actuel. Le contrôle manuel **＋ Piste** reste disponible à ses emplacements existants; cette proposition n’ajoute ni ne supprime de commande.

Le clip de l’exemple commence à **00:07.000**, à l’abscisse du pointeur convertie en temps puis calée à l’image. La rangée ajoutée utilise le modèle générique déjà présent (`Piste N`) et reçoit le `track_id` du nouveau clip.

## Sources et statut de preuve

### Capture utilisateur

La capture clipboard fournie est accessible et copiée dans `user-capture.png` (1919 × 1010). Elle montre **Studio de montage → Montage vidéo**, le projet **Expérience avec une bouteille Mirinda**, les boutons d’en-tête **+ Texte**, **+ Audio**, **+ Vidéo…**, **Enregistrer**, **Rendre la vidéo**, **Enregistré**, ainsi que les panneaux Montage/Médias, aperçu, inspecteur et trois rangées : vidéo, texte **Votre texte** (2–5 s), audio vide. Le playhead est à 2 s et la fenêtre visible est 0–20 s.

L’identifiant de build de cette capture est inconnu. Elle reste la référence visuelle du contexte, sans preuve qu’elle provienne du code inspecté.

### Vérification du code courant

- `native/track-content-desktop/src/editing_studio/composition.rs`: `CompositionTrack { track_id, name }`, `track_id` sur les clips, `Composition::add_track()` qui ajoute `Piste N` et refuse une piste au-delà de `MAX_COMPOSITION_TRACKS = 32` (lignes 10, 22–23, 47–53, 261–271).
- `native/track-content-desktop/src/app/editing_studio_composition_ui.rs::timeline_track_layout` retourne déjà `composition.tracks.clone()`; `track_row` associe chaque clip à sa rangée par `track_id` (lignes 32–43). La boucle de timeline dessine le nom et les contrôles de chaque piste (1660–1722); les clips vidéo, image, texte et audio utilisent leurs `track_id` (1802–1856).
- La carte média a déjà un `Sense::click_and_drag()` et pose `asset_id.clone()` comme payload `String`; son aide dit de glisser le média sur une piste (902–912). La timeline surligne la rangée existante sous le pointeur (1636–1648, 1660–1690) et montre un aperçu translucide du clip vidéo/image/audio avec son libellé (2103–2161).
- Au relâchement dans l’aire temporelle d’une rangée existante, le code convertit le x en temps et appelle `drop_asset_on_track(asset_id, track_id, requested_start_us)` (2081–2100). Le dépôt accepte une piste existante et crée le clip du type de l’asset.
- `CompositionEditorState::drop_asset_on_track` valide asset et piste, cale le temps à l’image, prend un snapshot undo, crée le clip sur le `track_id` cible et marque le montage modifié (`native/track-content-desktop/src/editing_studio/workspace/composition_editor.rs:868–967`). Le chemin vidéo calcule toutefois le créneau le plus proche contre **tous** les clips vidéo (`preview_asset_drop`, lignes 834–864, puis `nearest_video_start`, 1848+), sans filtrer sur `track_id`; un dépôt sur une piste distincte peut donc être décalé à cause d’un clip situé ailleurs.
- L’ajout manuel de piste existe déjà dans l’en-tête (`editing_studio_composition_ui.rs:167–175`) et la barre de timeline (`editing_studio_rush_ui.rs:333–337`). `CompositionEditorState::add_track()` prend un snapshot undo distinct, ajoute le modèle, sélectionne la piste et marque le montage modifié (`composition_editor.rs:803–815`). Ne pas retirer ces contrôles et ne pas en ajouter un autre pour cette proposition.
- Le code dimensionne actuellement les rangées par leur nombre et impose une hauteur minimale de 22 px (`editing_studio_composition_ui.rs:1554–1593`), mais aucun scroll vertical pour la liste de pistes n’a été observé. Le panneau clippe le contenu quand il dépasse sa zone.

### Écart de capture

Le screenshot utilisateur montre les commandes **+ Texte / + Audio / + Vidéo…** dans l’en-tête. Le code courant contient un bouton **＋ Piste** dans l’en-tête et dans la barre timeline. Les maquettes conservent le contexte visuel du screenshot, mais montrent les deux commandes **＋ Piste** existantes pour ne pas représenter le contrôle manuel comme absent. La différence de disposition est une incertitude de build, pas un changement proposé.

Un snapshot live complémentaire est inclus dans `live-timeline-view.png` : session `467ea1fc-155b-47a1-8057-d3dcda1d8ec4`, projet `projet-777d310e-93ff-4e7c-b546-838c5ce79553`, composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, écran `editing-studio`, onglet **Timeline**, `dirty=false`, 1280 × 820 points / 1 px par point. Le reçu donne le SHA-256 `1834014057ff6f507270258c73f9beaa9c0e15a4b377823d26606a291f734078`. Cette vue n’est pas **Montage vidéo**; l’identité du build est inconnue.

## États de conception

### Pendant le glisser — `drag-state.svg` / `drag-state.png`

- Le drag de la carte Médias, son payload, le surlignage de piste et l’aperçu du clip existent déjà. La maquette les reprend.
- Quand le pointeur entre dans la zone de création placée juste après les rangées existantes, présenter une rangée provisoire **Piste 4** avec le même fond de surbrillance et contour turquoise que la cible de rangée existante.
- Montrer dans cette rangée le fantôme translucide déjà utilisé par le code, ici à 7 s, avec le nom de l’asset et l’alignement à l’image. Le fantôme ne modifie pas la composition et n’est pas encore sélectionnable.
- Le contrôle **＋ Piste** de la barre ne change pas de rôle et aucun nouveau bouton n’apparaît dans la rangée.

### Après le dépôt — `proposal.svg` / `proposal.png`

- Transformer la rangée provisoire en piste persistante `Piste 4`, puis rendre le clip vidéo sélectionné dans cette rangée.
- Le clip conserve la durée source entière affichée dans la capture (155,367 s), commence à 7 s et continue hors du viewport 0–20 s. La durée totale illustrée, 02:42.367, est le calcul 7 + 155,367 s, pas un résultat mesuré d’un build.
- Garder le playhead à 2 s et le zoom horizontal visible à 0–20 s. Marquer le montage comme modifié; la commande **Enregistrer** est active. Les commandes **＋ Piste** existantes restent aux mêmes emplacements.

## Comportement à ajouter

### Cible et aperçu

Conserver le payload `String` d’asset, le surlignage et le calcul du fantôme déjà implémentés. Étendre le hit-test pour reconnaître la zone sous la dernière rangée comme cible de création pour un média connu de la composition. Le fantôme suit l’axe horizontal et reprend le style, la durée et la grille d’image de l’aperçu existant. Le type de clip ajouté suit l’asset (vidéo, image ou audio); le comportement sur une rangée existante reste inchangé.

La cible ne doit pas s’activer dans la règle, le rail de contrôles, la barre d’outils ou hors du panneau de timeline. Si le dernier rang est hors zone visible, faire défiler verticalement la timeline juste assez pour révéler la rangée provisoire tout en gardant le pointeur et son abscisse temporelle stables.

### Commit unique

Au relâchement valide :

1. Revalider la composition active, l’asset et la limite de 32 pistes.
2. Prendre un seul snapshot undo.
3. Appeler `Composition::add_track()` et récupérer son nouvel `track_id`.
4. Créer le clip correspondant au type d’asset sur cette piste, avec `start_us` égal au temps sous le pointeur après calage à l’image. Une vidéo conserve sa durée source et `source_in_us = 0`; les images reprennent la durée image par défaut et l’audio la durée source. Sur une piste vidéo vide, ne pas déplacer le clip à cause d’un clip situé sur une autre piste; conserver les chevauchements inter-pistes.
5. Sélectionner le nouveau clip et la piste, marquer le montage modifié, et afficher la rangée nouvellement créée.

L’ajout de la piste et le dépôt du clip forment une seule étape undo/redo. Il ne faut pas appeler séparément les chemins existants `add_track()` puis `drop_asset_on_track()` tels quels : ils prennent chacun leur snapshot undo et le placement vidéo actuel cherche les espaces libres à l’échelle de tous les clips.

### Limite et défilement

Le modèle accepte 32 pistes au total. À la limite, retirer l’état cible, ne modifier ni piste ni clip, conserver l’asset dans Médias et réutiliser l’état d’erreur du montage. À l’insertion, faire défiler la nouvelle piste dans le viewport si la timeline n’a plus assez de hauteur; au-delà de la zone disponible, ajouter un scroll vertical natif qui garde la règle temporelle et l’axe horizontal fixes. Avec quatre rangées, le viewport de la capture suffit; cette image ne spécifie donc que le cas où le scroll devient nécessaire.

### Annulation

Avant commit, Échap, relâchement hors zone, changement de composition/projet ou asset devenu invalide efface le fantôme sans changer la composition, playhead, sélection ni statut de sauvegarde. Un dépôt invalide ou une composition à 32 pistes ne crée rien et ne retire pas le média source. Après commit, un seul undo retire le clip et la piste; redo les restaure ensemble.

## Inconnues et contrôle visuel

- La capture utilisateur d’origine ne porte pas d’identité de build. Les nouvelles captures r46–r48 identifient le build final et la vue **Timeline** à 1280 × 820; elles montrent vidéo et texte sur une rangée puis l’annulation, mais ne montrent pas le dépôt de média depuis **Médias** sur une nouvelle rangée.
- Le hit-test et le glissé-déposé d’un clip vers une rangée existante sont exercés en fenêtre. Le dépôt sur la rangée provisoire, le scroll automatique au bord, le scroll vertical et l’undo combiné de création de piste restent à tester dans egui.
- Le chemin source traite la vidéo, l’image et l’audio. L’essai live du 27 octobre couvre vidéo et texte; image et audio n’ont pas été manipulés.
- L’aperçu vidéo est resté noir dans la session de preuve. Les captures valident le geste et la composition des rangées, pas le décodage ni la lecture du média.
- Les PNG de 1919 × 1010 rendus depuis les SVG ont été inspectés visuellement et comparés au contexte de la capture utilisateur; cela valide les propositions de conception, pas l’interaction native de création de piste.

## Mise en œuvre et limites — 26 octobre 2026

Le dépôt d’un média sur la rangée provisoire appelle un chemin qui revalide l’asset et la limite, prend un seul snapshot undo, ajoute la piste et insère le clip calé à l’image. Le chemin de dépôt sur piste existante reste distinct; le calcul de collision vidéo y est limité à cette piste. Le survol n’altère plus la sélection. L’annulation d’un ajout restaure la composition, et la sélection de piste est nettoyée si son ID disparaît après undo. La hauteur des rangées inclut la rangée provisoire; quand le contenu excède le viewport, un scroll vertical natif apparaît. Garder le pointeur au bord inférieur pendant le glisser fait défiler jusqu’à la rangée de création; après ajout, le scroll reste en bas. Si le média prolonge la durée de composition, le zoom garde le temps sous le pointeur et l’étendue visible. La règle et le défilement horizontal restent fixes.

L’aperçu et le rendu choisissent le clip vidéo actif sur la piste de plus grand index (la rangée la plus basse visuellement); ils ne compositent pas deux flux vidéo opaques entre eux. Les clips vidéo d’une même piste ne se chevauchent pas; ceux de pistes différentes peuvent le faire.

Le build natif final réussit avec SHA-256 `EDEEA1E71E2D217687C2CE132C7C1C172E881B9397EF80BBB005605CC76B7EF5`. Les 23 tests Rust ciblés et 5 tests Node réussissent. Les corrections finales couvrent le déplacement vidéo à piste pleine, le chevauchement interne d’un groupe vidéo, une cible de piste supprimée et le rognage d’au moins une image. Les captures et leurs empreintes figurent dans [la preuve native de l’audit](audit-evidence/README.md).
