# Suppression d’un clip sur piste verrouillée — 12 novembre 2026

**Statut : proposition comportementale ciblée, sans refonte visuelle.** Le cadre cyan de `mockup.png` repère l’action « Supprimer » existante; c’est une annotation de revue, pas un nouvel état graphique à livrer.

## Parcours visé

Dans **Montage vidéo**, sélectionner un clip de la timeline puis cliquer sur la corbeille. La suppression doit enlever ce clip même si sa piste est verrouillée. Le verrou continue de protéger les déplacements, coupes et autres modifications; la suppression reste annulable avec **Ctrl+Z**. Le bouton n’apparaît activé que lorsqu’un montage modifiable et une sélection valides existent.

## Preuves avant correction

- `baseline-live.png` est une capture egui live de la session Desktop `b2754bc9-efd1-4e0d-b005-c9505507a9a2`, projet **L’énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile**, vue **Montage vidéo**, 1920 × 1028 points à 1 pixel par point. SHA-256 : `71aa6af48e4db4bc243feaf61499fc46d69d324f2846dd14751c26c8c46e945e`.
- Elle montre un clip texte sélectionné, sa valeur dans l’Inspecteur et la corbeille existante. Le snapshot ne prouve pas l’état de verrouillage de la piste ni les pixels enfants WebView2.
- Dans le code avant correction, `editing_studio_rush_ui.rs::toolbar` utilisait `can_delete_selected()`, qui exigeait des pistes déverrouillées; `Composition::apply_timeline_edit` rejetait aussi `Delete` via `ensure_clip_track_unlocked` et rejetait `DeleteWithTrackRipple` si sa piste cible était verrouillée.
- `mockup.png` reprend cette capture et encadre seulement le bouton existant. Le résultat attendu (le clip disparaît, puis **Ctrl+Z** le restaure) ne modifie ni la géométrie, ni les couleurs du produit, ni les autres commandes.

## Correction et vérifications

Le code et la capture concordent sur le nom et l’emplacement de la commande et sur la sélection visible. `can_delete_selected()` vérifie maintenant une sélection valide et le mode lecture seule, sans bloquer sur le verrou. `TimelineEdit::Delete` et `DeleteWithTrackRipple` passent aussi sur une piste verrouillée; les autres transformations gardent leur vérification de verrou. Le tooltip de la corbeille l’indique. Aucun contrôle ni espacement visuel n’a été ajouté.

Le test Rust `selected_clip_on_locked_track_can_be_deleted_and_undone` passe (1/1). Il couvre la suppression d’un clip verrouillé sur une piste secondaire et sur la piste principale avec aimant actif, puis restaure les deux clips et leurs verrous avec **Ctrl+Z**. La commande Cargo a compilé le binaire de test avec un avertissement `unused_mut` dans `script_ui.rs`.

La tentative distincte de `timeline_toolbar_capabilities_match_the_full_selection_and_edit_state` n’a pas atteint le test : une modification concurrente dans `src/app/editing_studio_text_audio_ui.rs` présente un délimiteur non fermé. Ce fichier n’appartient pas au correctif et reste intact. `rustfmt --check` signale aussi des écarts de formatage dans des blocs préexistants de `composition_editor.rs` et `editing_studio_rush_ui.rs`; il ne signale pas le nouveau test. `git diff --check` passe.

La capture visible reste le snapshot live pré-correction; le projet utilisateur n’a pas été modifié. Faute de compilation finale de l’arbre après l’erreur hors périmètre, aucune capture post-build ni action de suppression dans la fenêtre live n’est revendiquée.

### Contrôle complémentaire — 12 novembre 2026

La reprise a confirmé la correction dans le code courant et `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi sous le scheduler partagé. Le seul avertissement est `unused_mut` dans `script_ui.rs`. `git diff --check` sur les fichiers Rust du correctif passe. Aucun test n’a été relancé dans cette reprise; le test ciblé ci-dessus est le résultat documenté de son exécution antérieure. L’image MP4 fournie contient une seule frame et le snapshot live ultérieur était sur **Texte**, donc aucune suppression dans la fenêtre ni capture post-build n’est revendiquée. Le bandeau de chevauchement texte visible dans l’image n’est pas démontré comme étant la cause du refus de suppression.

### Audit complémentaire et correction du validateur — 12 novembre 2026

La contre-analyse a confirmé un second refus : `apply_timeline_edit` validait globalement tous les intervalles texte après une suppression, si bien qu’un overlap préexistant ailleurs pouvait annuler le `Delete`. Pour une suppression `Delete { ripple: false }` hors séquence, le code saute maintenant les validations globales d’overlap vidéo/texte : aucun autre clip ne change de timecode. Les vérifications structurelles restent actives. Les opérations avec ripple, les suppressions qui recompactent une séquence et les autres transformations gardent leur validation, car elles peuvent déplacer des clips.

Preuves sur l’état final : filtre de tests `overlap` **16/16** (dont la suppression verrouillée malgré un overlap préexistant, et les refus attendus pour les coupes/déplacements invalides); suppression verrouillée + Undo **1/1**; capacité de la barre **1/1**; clic egui sur la corbeille verrouillée + Undo **1/1**; `cargo check`, `rustfmt --check` et `git diff --check` passent. Une première compilation a observé un fichier Texte & audio pendant une sauvegarde concurrente; les relances sur son état stabilisé passent.

Le clic est synthétique, pas dans le montage utilisateur. Le MP4 joint ne contient qu’une frame et la fenêtre live a été laissée intacte. Le binaire d’usage n’a pas été publié ou relancé, car le dépôt partagé contient d’autres changements locaux qui seraient chargés avec lui.
