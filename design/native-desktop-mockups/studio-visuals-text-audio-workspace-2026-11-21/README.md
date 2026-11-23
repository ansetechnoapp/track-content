# Visuels et Texte & audio — espace de travail — 22 novembre 2026

## Résultat implémenté

Cette livraison traite les deux vues du Studio sur Windows. Visuels perd son bandeau d’édition et ses commandes manuelles de sauvegarde; sa galerie utilise l’espace restant tandis que l’aperçu et les détails restent dans une colonne de 380 points. L’autosauvegarde, le watcher et Ctrl+S couvrent la sauvegarde et la synchronisation. Texte & audio supprime la rangée d’historique vide et place Annuler/Rétablir dans la barre de timeline.

## Référence live

Les captures `baseline/live-visuals-1280x820.png` et `baseline/live-text-audio-1280x820.png` proviennent de la fenêtre Track Content Desktop déjà ouverte, viewport 1280 × 820 points à 1 pixel par point. Le projet et la composition ont été laissés intacts; la fenêtre a été ramenée à Montage vidéo après les captures.

- Visuels : SHA-256 `9E258111395F00E64F60926E6C48AF033FDD607F5098E38A6B647C2127220A30`. Le bandeau avec titre, statut et commandes occupe le haut de la vue; l’inspecteur est tronqué à droite et les cellules de la galerie sont irrégulières.
- Texte & audio : SHA-256 `00036F3D1C5C4CC139C9CE41DBD14E54B5EA6447658F4DDB8E0FF8C9D6EAA8FB`. La rangée grise sous la barre de titre ne contient qu’Annuler/Rétablir; la toolbar de timeline ne contient que le titre et **+ Passage**.

Les captures sont issues du binaire local dont la date d’écriture est postérieure aux sources observées. Elles documentent l’état live avant ces changements; elles ne remplacent pas les captures post-build.

## Proposition pré-code

Les images `proposal/visuals-fixed-preview-1280x820.png` et `proposal/text-audio-timeline-history-1280x820.png` sont des compositions déterministes dessinées sur les captures live pour comparer le placement et l’espace réservé avant l’édition Rust. Le rendu est reproduit par `render-proposals.ps1`.

- Visuels : la rangée d’édition supérieure disparaît. La rangée Visuels / Script & Passages et son compteur restent. Le panneau droit occupe x = 900–1280 (380 points) avec lecteur 16:9, timecode, détails et action. La galerie reste à gauche, clippe son contenu et garde le défilement vertical. À ce viewport, une grille de trois colonnes s’adapte à la largeur restante après réservation de la scrollbar.
- Texte & audio : les panneaux supérieurs remontent de 29 points dans l’espace libéré; leurs contenus ne sont pas comprimés. La timeline conserve sa position, et les deux icônes grises d’historique apparaissent immédiatement après **TIMELINE**, avant le séparateur et **+ Passage**. Si plusieurs compositions existent sous Windows, leur sélecteur compact reste disponible dans cette même rangée.

La comparaison fixe la géométrie attendue : le panneau de droite conserve ses 380 points, la grille utilise la largeur résiduelle et l’atelier Texte & audio garde ses trois panneaux. Les captures post-build ci-dessous vérifient ce rendu à la taille de référence et en viewport compact.

## Contrat livré

- Conserver l’autosauvegarde différée, l’enregistrement asynchrone et le watcher de révision déjà présents. Ajouter Ctrl+S pour déclencher immédiatement le même chemin d’enregistrement.
- Retirer les actions manuelles Enregistrer / Recharger de Visuels. Montrer la résolution de conflit uniquement quand un brouillon sale a une erreur de synchronisation.
- Donner une cellule egui à chaque carte en confinant son contenu et ses actions dans un sous-Ui à l’intérieur du rectangle alloué.
- Calculer les colonnes de la galerie à partir de sa largeur utile et de la place de la scrollbar; clipper le panneau gauche.
- Garder l’annulation et le rétablissement de Texte & audio connectés à l’historique de la composition et accessibles dans la toolbar de timeline.
- Préserver le sélecteur de composition dans cette toolbar Windows quand le projet en contient plusieurs.

## Captures post-build — 22 novembre 2026

Ces quatre framebuffers natifs proviennent du bundle `gui-diagnostics` `bb257994a1d94c2dcc124e331086c427ee78c6bea90b4da5279e44af54655b52` (SHA-256 de l’exécutable `55cf3007c49af2b48067a6cd6099554c7d31c6086a9070e4f07965bb90402e20`). Chaque manifeste confirme que la révision de la fixture est restée inchangée. Les fixtures sont synthétiques et isolées; elles ne contiennent aucun script, média ou montage du projet utilisateur.

- Visuels, 1280 × 820 : [capture](post-build-diagnostic-2026-11-22/visuals-1280x820/editing-studio-script-visuals.png). Le bandeau supérieur a disparu; la galerie reste à gauche et le panneau Aperçu 16:9 + Détails occupe la colonne droite de 380 points.
- Visuels, 980 × 680 : [capture compacte](post-build-diagnostic-2026-11-22/visuals-980x680/editing-studio-script-visuals-compact.png). La colonne droite garde sa largeur et ses sections continuent par défilement sous la zone visible.
- Texte & audio, 1280 × 820 : [capture](post-build-diagnostic-2026-11-22/text-audio-1280x820/editing-studio-text-audio.png). La bande grise vide a disparu; Annuler et Rétablir suivent `TIMELINE`, avant le séparateur et `+ Passage`.
- Texte & audio, 980 × 680 : [capture compacte](post-build-diagnostic-2026-11-22/text-audio-980x680/editing-studio-text-audio-compact.png). Les commandes restent dans la toolbar; la rangée est dense avec le clip synthétique sélectionné.

Les quatre captures ont été ouvertes et inspectées. Les manifestes `snapshots.json` marquent `visualInspectionComplete: true`. Elles valident le rendu, pas les clics, Ctrl+S, l’annulation/rétablissement interactifs, le paquet de production ni la parité de chaque action. La fenêtre utilisateur a seulement été observée par `agent-control status/snapshot` : elle est restée sur Montage vidéo, `timeline.dirty=false`, `script_visuals.dirty=false`; aucun clic ni changement de vue n’a été envoyé.

## Validation initiale — bundle précédent

Sous le bail Cargo partagé, `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi, avec 59 avertissements dans l’arbre de travail.

La suite `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` a réussi : **1 327 réussis, 0 échec, 4 ignorés**. Une première exécution avait donné deux échecs de sous-processus parce que le runner de validation transmettait par erreur le budget Cargo aux workers; le runner corrigé n’hérite plus de ce bail étroit et la suite complète repasse. Aucun contournement du scheduler ni arrêt du processus détenteur n’a été fait.

Le `cargo build` ordinaire a compilé mais n’a pas pu remplacer `target/debug/track-content-desktop.exe`, tenu ouvert par la fenêtre Desktop (PID 16412). Le script documenté `packaging/Build-AgentUpdate.mjs --diagnostics` a ensuite produit avec succès le bundle side-by-side indiqué ci-dessus; il n’a pas été activé et la fenêtre ouverte est restée intacte. `rustfmt --edition 2024 --check --config skip_children=true` sur `editing_studio_text_audio_ui.rs` et `git diff --check` passent. Le build de diagnostic rapporte 59 avertissements, sans erreur.

## Audit correctif — 22 novembre 2026

La revue du code et des captures a corrigé trois défauts : (1) une révision externe détectée pendant une activité restait parfois en attente d’un rechargement manuel; elle se recharge maintenant dès que l’éditeur est propre et inactif, tandis qu’un brouillon sale conserve le conflit visible et suspend l’autosauvegarde; (2) la hauteur d’aperçu appelait `f32::clamp` avec des bornes inversées dans une fenêtre basse; le calcul garantit maintenant des bornes valides; (3) en Texte & audio compact, le contexte sélectionné et les commandes de zoom se chevauchaient; le contexte est raccourci et le groupe zoom/curseur passe sur une seconde rangée sous 1 120 points.

Les régressions couvertes par la suite incluent `external_revision_waits_for_edits_and_reloadable_state`, `dirty_state_keeps_conflict_visible_and_cancels_autosave` et `preview_height_clamp_is_valid_for_short_panels`.

**Validation du correctif :** `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit; `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` réussit avec **1 343 tests passés, 0 échec, 4 ignorés**. Les contrôles `rustfmt --check` sur `editing_studio_text_audio_ui.rs` et `editing_studio_script_visuals_ui/gallery.rs`, ainsi que `git diff --check` sur les fichiers de code ciblés, passent. `rustfmt --check` du fichier principal Visuels signale encore des écarts de format dans le tri des imports/modules et le bloc de scan des médias; ces lignes hors correction n’ont pas été reformattées.

`packaging/Build-AgentUpdate.mjs --diagnostics` a produit un nouveau bundle side-by-side non activé : identifiant `f5f7a55f9c9d9a9dad3fb7fa5c22bfddc17d403ad270495b7a2e25b1a21f454e`, SHA-256 exécutable `73c240ca79fbb21f791850707c623bfa0b0e83eceb09c7ebfbd1958132c57437`, taille 83 666 944 octets. Le build finit avec 59 avertissements et aucune erreur.

Les nouvelles captures ont été prises depuis ce bundle dans [les preuves post-audit](post-audit-correction-2026-11-22/README.md). Elles utilisent des fixtures synthétiques temporaires; leurs manifestes confirment l’empreinte PNG et l’absence de changement de révision. La revue visuelle confirme l’absence des bandes superflues, la galerie confinée à gauche, l’inspecteur à droite, l’ordre des boutons d’historique et l’absence de chevauchement dans la toolbar compacte. L’aperçu Visuels montre l’état « Aucun montage » et une seule carte synthétique; la grille à plusieurs cartes et les actions par clic ne sont donc pas validées par ces images. Aucun clic, Ctrl+S ou test de parité interactif n’a été exécuté.

Le compact Texte & audio corrigé : [capture 980 × 680](post-audit-correction-2026-11-22/text-audio-980x680/editing-studio-text-audio-compact.png). Les trois autres vues et leurs empreintes figurent dans leurs dossiers voisins. La fenêtre utilisateur n’a pas été pilotée; aucun projet, média ou montage utilisateur n’a été chargé ou modifié par les captures.
