# Timeline — panneaux latéraux repliables — 26 octobre 2026

La [fiche de conception](implementation-spec.md) limite le changement à **Studio de montage → Timeline**. Les boutons visibles **Médias**, **Séquences** et **Inspecteur** contrôlent les panneaux; le premier état laisse les panneaux latéraux repliés et agrandit horizontalement l’aperçu.

## Baseline et proposition

La baseline [`native-live-current-988b2fd8.png`](../studio-capcut-timeline-2026-10-26/baseline/native-live-current-988b2fd8.png) est une capture complète 1280 × 820 du bundle ouvert `988b2fd8…`, dans le projet **Expérience avec une bouteille Mirinda**, vue Timeline, avec les panneaux Médias et Inspecteur ouverts. Les sources locales comprennent aussi des modifications Timeline antérieures qui ne sont pas dans cette capture. Les propositions sont générées par [`render-proposal.mjs`](render-proposal.mjs); elles conservent le bouton **＋ Piste** de ces sources et montrent les panneaux repliés et les deux contenus réouvrables du panneau gauche.

![Panneaux repliés](proposal-panels-collapsed.png)

![Médias et Inspecteur ouverts](proposal-media-inspector-open.png)

![Séquences et Inspecteur ouverts](proposal-sequences-inspector-open.png)

La fenêtre egui ne capture pas les pixels WebView2; la proposition repliée compose la frame vidéo depuis `player-frame-current.png`. Ces images sont des maquettes, pas des captures du code modifié.

## Implémentation et vérification

`editing_studio_composition_ui.rs` pilote les commandes et l’affichage responsive. `EditingStudioUiState` garde pour Timeline son propre onglet et l’état d’ouverture, séparés de ceux de **Montage vidéo**. À partir de 920 points, les panneaux gauche et droit sont indépendants; en dessous, un seul panneau est affiché dans la zone supérieure et la timeline reste visible.

`rustfmt --edition 2024 --config skip_children=true --check` sur les deux fichiers Rust modifiés et `git diff --check` passent. `cargo check --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` n’aboutit pas à cause de six erreurs dans les changements d’animation/timeline présents dans le workspace : deux `Option` sans type explicite dans `src/editing_studio/animation.rs` et quatre appels à cinq arguments vers des fonctions à quatre arguments dans `src/editing_studio/timeline_edit.rs`. Ces erreurs ne sont pas dans les changements de panneaux. Aucun binaire postérieur à la modification des commandes n’a donc pu être capturé; les images ci-dessus sont des propositions, pas une validation du rendu compilé. Aucun test automatisé n’a été ajouté ni exécuté.
