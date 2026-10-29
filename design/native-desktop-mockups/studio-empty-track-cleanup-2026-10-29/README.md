# Studio de montage — pistes vides — 29 octobre 2026

## Demande et pièces jointes

La demande utilisateur définit le comportement voulu : retirer une piste lorsqu’elle n’a plus d’élément, puis pouvoir créer une piste en déposant un média dans la zone libre de la timeline. La capture CapCut jointe sert de référence visuelle et de contexte; ses textes ne sont pas des instructions de projet.

L’enregistrement `20261029-0449-51.2255208.mp4` dure 0,03 seconde à 30 i/s. Il fournit une seule image du Studio Track Content et ne montre donc pas le geste de suppression. Cette image (1914 × 322) montre quatre rangées : vidéo sur **Piste 1**, texte sur **Piste 2**, **Piste 3** vide et texte sur **Piste 4**. L’identité du build enregistré n’est pas établie. La capture extraite, utilisée comme baseline, est conservée dans `baseline-user-timeline.png`.

## Comparaison code / capture

- `Composition` accepte 1 à 32 pistes et conserve les pistes dans `tracks`.
- L’édition `Delete` enlève le clip de son tableau, mais ne supprimait pas la piste devenue vide. La vue dessinait ensuite toutes les entrées de `tracks`, ce qui laisse la rangée vide visible.
- Le glisser-déposer de médias comporte déjà une rangée temporaire après les pistes. Au relâchement dans cette rangée, le code crée la piste et le clip ensemble, dans une seule étape annulable. Le chemin est géré dans `src/app/editing_studio_composition_ui.rs` et `src/editing_studio/workspace/composition_editor.rs`.
- La maquette après suppression efface la rangée vide observée et remonte **Piste 4** à sa place. Les noms existants restent inchangés; les noms de piste peuvent être personnalisés.
- La maquette de dépôt montre une rangée cible temporaire et un fantôme de média. C’est une illustration du chemin déjà présent dans le code, pas une capture runtime.

## Recherche CapCut

Recherche effectuée le 29 octobre 2026 dans la documentation officielle CapCut Desktop :

La nouvelle capture fournie montre une timeline à durée nulle, un aperçu noir et deux rangées vides avec des repères typés texte et vidéo. Leur origine n’est pas visible : rangées de départ, pistes déjà créées ou résultat d’une suppression. Elle ne confirme donc ni le retrait automatique d’une piste vidée, ni sa conservation après suppression. La capture est archivée ici :

![Timeline CapCut vide fournie pour l’audit](reference-capcut-empty-timeline.png)

SHA-256 du fichier archivé : `18FDC74C16F60D9A4A96E9D93297E08F738FFBE4F28F662ECE3E822F29819FFE`.

La capture complémentaire montre plusieurs rangées de vidéo avec des clips répartis sur des temps différents; toutes les rangées visibles semblent occupées. Elle documente l’état multi-piste d’un projet rempli, pas la création d’une rangée ni son retrait après suppression :

![Timeline CapCut avec un montage multi-piste](reference-capcut-populated-timeline.png)

SHA-256 du fichier archivé : `54B28C337D8A9150001F549C127F66BC388ABEB5EB9015C51A0C6F8A2123A380`.

Les deux images réunies indiquent que CapCut affiche au moins deux rangées vides dans cet état de départ et plusieurs pistes occupées dans le projet rempli. Elles ne montrent pas le cycle de vie d’une piste ajoutée par-dessus la piste principale. Le modèle Track Content utilise des pistes génériques; le nettoyage conserve sa piste de secours, conformément à sa validation d’au moins une piste.

- Le guide des superpositions conseille de déposer une vidéo sur la piste supérieure; si aucune piste vidéo ne la précède, il indique de créer une piste avec **Add video track** depuis le menu contextuel ou avec `Ctrl+Alt+T`. Il ne précise pas si une piste est supprimée automatiquement après le retrait de son dernier clip, ni si le simple dépôt dans l’espace libre la crée automatiquement. [Mastering Video Overlays: Enhance Your Edits with Impact](https://www.capcut.com/resource/free-video-overlay-effects)
- Le guide général décrit le dépôt de clips dans la timeline et la suppression d’une piste par **Delete**, sans expliquer le sort d’une piste dont le dernier clip est supprimé. [How to Use CapCut](https://www.capcut.com/resource/how-to-use-capcut)
- Le centre d’aide décrit la suppression d’un élément sélectionné de sa piste; il ne documente pas l’effacement automatique de la piste. [How Can I Remove Pro Features from My Project?](https://www.capcut.com/help/how-to-remove-pro-features)

Les sources officielles consultées ne tranchent pas les deux comportements demandés. La décision d’implémentation suit donc la demande utilisateur; elle ne présente pas ces comportements comme des faits confirmés sur CapCut.

## Vérification directe dans CapCut

Le 29 octobre 2026, CapCut a été ouvert dans le projet d’essai vide **1029**. Un clip de bibliothèque de cinq secondes, *Purple Wildflowers — Howard County, Indiana*, occupait ensuite une piste vidéo avec son en-tête et ses commandes. Après retrait du clip avec **Backspace**, cet en-tête a disparu; la timeline n’affichait plus que la zone « Fais glisser les ressources ici et commence à créer ». **Ctrl+Z** a restauré le clip et la piste. Dans cet essai à une piste, CapCut retire donc bien la piste lorsqu’elle perd son dernier élément.

Cette observation confirme le cycle de vie d’une piste occupée puis vidée. Elle ne constitue pas un essai d’une composition à quatre pistes. Le drop target vide est visible au départ; le geste d’ajout du clip depuis la bibliothèque n’a pas pu être isolé avec assez de certitude pour conclure que le glisser seul avait créé la piste.

Le bouton **+** en haut à gauche de la timeline a créé un onglet **Chronologie 02**, pas une piste. Dans cette chronologie vide, le bouton **+** de la carte stock a inséré le clip et fait apparaître une piste vidéo. Le glisser de la carte vers le drop target n’a produit aucun changement visible. Après autorisation utilisateur, le MP4 fourni a été importé dans **Fichiers multimédia**; il ne dure que **0,03 s**. Son glisser dans le drop target d’une **Chronologie 03** vide n’a pas non plus produit de changement visible. Comme le drop target indique bien « Fais glisser les ressources ici », ce résultat reste inconclusif (fichier d’une image et limites possibles de l’automatisation). Le projet d’essai **1029** contient maintenant deux chronologies avec un clip stock, une troisième chronologie vide et le MP4 dans le chutier; aucun autre projet de montage n’a été ouvert.

## Changements source

- `Composition::prune_empty_tracks` considère les clips vidéo, image, texte et audio et garde une piste de secours lorsque la composition n’a plus de clip.
- Les éditions `Delete` et `SetClipTrack` nettoient la composition candidate avant validation.
- Le geste natif qui déplace directement un clip entre pistes nettoie les rangées au relâchement. L’instantané undo précède le déplacement; le retrait de piste reste dans la même étape **Annuler**.
- L’ouverture, la sélection et l’actualisation externe nettoient les rangées vides historiques et enregistrent la composition normalisée.
- La rangée provisoire pour le dépôt d’un média était déjà implémentée. Le dépôt crée sa piste et son clip, puis nettoie les autres rangées vides dans la même édition annulable.

## Audit exécuté

- Les tests du module `timeline_edit` passent (**12/12**) et ceux de `CompositionEditorState` passent maintenant (**27/27**). Ils couvrent la suppression **4→3**, le déplacement du dernier clip, la création d’une piste par dépôt, le retrait des rangées vides et la restauration de la composition par **Annuler**.
- `rustfmt --check --edition 2024` sur les trois fichiers Rust modifiés et `git diff --check` ciblé passent.
- Le nouveau test de dépôt sur une piste vide vérifie la suppression du calque de secours inutilisé et sa restauration par **Annuler**; il passe seul (**1/1**) et dans la suite `CompositionEditorState` (**27/27**).
- `timeline_edit` passe toujours sur sa suite ciblée (**12/12**, exécutée lors de l’audit précédent).
- Le build de l’application et le contrôle des gestes dans une fenêtre native ne sont pas inclus dans cet audit.

## Maquettes

![Après retrait de la rangée vide](mockup-after-empty-track-removal.png)

![Dépôt d’un média dans la rangée de création](mockup-drag-to-create-track.png)

## Limites de preuve

La baseline Track Content est une image extraite de l’enregistrement utilisateur, pas une capture que nous avons reprise du build courant. Les propositions sont des compositions déterministes basées sur cette image. Le comportement CapCut décrit plus haut vient d’un essai live; la création d’une piste par glisser dans une rangée vide n’a pas été confirmée par ce geste. Aucun contrôle live du binaire Track Content après modification n’a été effectué ici.

Voir la [spécification](implementation-spec.md).
