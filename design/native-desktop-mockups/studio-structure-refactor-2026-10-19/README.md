# Studio de montage — réorganisation interne — 19 octobre 2026

## Portée

Cette tranche annule le hub/routage **Texte/Audio** erroné et réorganise les responsabilités des vues qui existent déjà. Elle ne crée pas la vue Texte/Audio et ne change pas les actions visibles. **Frames de conception** reste dans l’en-tête de **Frame sélectionnée**.

## Comparaison visuelle

La [capture avant réorganisation](../studio-text-audio-2026-10-19/post-cancellation/frame-review-1920x1028.png) et la [capture après réorganisation](post-refactor/frame-review-projectless-1920x1028-settled.png) représentent **Frame sélectionnée**, dans le profil diagnostique isolé `gui-fixture`, à 1920 × 1028. Une comparaison des pixels ne trouve aucune différence. Le message « Le projet gui-fixture n’existe pas… » est attendu dans cette fixture; ces captures ne représentent pas un projet réel et ne valident pas la fenêtre utilisateur ouverte.

La capture après réorganisation provient du build diagnostique non activé, exécutable SHA-256 `1053619F8EB9F06E50EA84B05386B06856F68EF95093FBC7D325ACC93A0F4189`. Elle précède la dernière extraction des méthodes du workspace; celle-ci ne modifie aucun composant d’interface et `cargo check` a été relancé après son ajout. La fenêtre de l’utilisateur n’a pas été redémarrée.

## Responsabilités actuelles après extraction

| Responsabilité | Propriétaire |
|---|---|
| Écran Studio, contexte projet, raccourcis et coordination des fenêtres | `src/app/editing_studio_ui.rs` |
| Navigation, disposition des vues, tiroir Bibliothèque, modal de planche et interaction de la timeline de revue | `src/app/editing_studio_editor_ui.rs` |
| Rendus, lecteur MP4, commentaires vidéo, corrections, lots de correction et fenêtres liées aux rendus | `src/app/editing_studio_render_ui.rs` |
| Frame sélectionnée, planche, annotations et commentaires de conception | `src/app/editing_studio_design_ui.rs` |
| Palette commune du Studio | `src/app/editing_studio_theme.rs` |
| État et workers de revue des frames | `src/editing_studio/workspace/design_review.rs` |
| Agrégat du projet, identité active et transitions entre projets | `src/editing_studio/workspace.rs` |
| Chargement, sélection et indexation des rendus/versions | `src/editing_studio/workspace/render_review.rs` |
| Playhead, navigation temporelle et zoom | `src/editing_studio/workspace/playback.rs` |
| Rédaction, preuve image et sauvegarde des remarques | `src/editing_studio/workspace/comment_composer.rs` |
| Collecte des résultats, lecteur et workers d’aperçu | `src/editing_studio/workspace/workers.rs` |
| Rendus, versions, commentaires vidéo et corrections persistés | `src/editing_studio/store.rs` |
| Frames, commentaires de conception et approbation persistés | `src/editing_studio/design.rs` |

Le coordinateur appelle les composants de revue et de disposition. `editing_studio_editor_ui.rs` ne réimporte plus ses fonctions depuis le coordinateur; le cycle de dépendance entre ces deux modules a disparu. Les méthodes du workspace sont maintenant réparties par responsabilité, mais `Workspace` reste l’agrégat commun : l’état vidéo est encore à plat et l’état DesignReview est regroupé dans `design`. Un type autonome `RenderReviewState` n’a pas été introduit.

## Points qui restent à traiter

- `editing_studio_screen` relit encore `StudioStore::latest_event_id()` directement chaque seconde. Plusieurs callbacks de `editing_studio_render_ui.rs` et `editing_studio_design_ui.rs` ouvrent aussi les stores synchroniquement pour écrire une remarque, résoudre une correction ou valider la planche.
- Les boîtes de dialogue de fichiers d’import/export sont encore demandées depuis les callbacks UI. Ces accès et actions doivent être déplacés vers des commandes asynchrones bornées, avec résultats rattachés au projet actif; ils restent dans le périmètre L15c/L15d de [`rust-quality-reform.md`](../../../native/track-content-desktop/docs/rust-quality-reform.md).
- Le Studio n’a toujours pas de modèle persistant de `Composition`, de clips de texte/audio ou de moteur de prévisualisation/export. Les mentions `TextAudio` et `text_audio` sont absentes du code et du protocole actifs. La [proposition de maquette Texte/Audio](../studio-text-audio-composition-2026-10-19/README.md) reste un document de conception, pas une implémentation.

## Validation

- `cargo check --locked --offline --jobs 2 --bin track-content-desktop` : réussi après l’extraction des modules UI et du workspace. Les avertissements affichés concernent `terminal.rs` et des membres Flow déjà inutilisés.
- `rustfmt --edition 2024 --config skip_children=true --check` sur les fichiers Rust touchés : réussi.
- Comparaison visuelle de la capture diagnostique avant/après : 1920 × 1028, pixels identiques.
- Aucun test automatisé n’a été lancé.
