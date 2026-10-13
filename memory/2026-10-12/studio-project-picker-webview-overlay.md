# Studio de montage — menu de projet recouvert par le lecteur

## Contexte

Track Content Desktop, Studio de montage, 12 octobre 2026. L’utilisateur a demandé d’identifier et corriger le défaut visible dans trois captures.

## Symptôme observé

Le menu « PROJET ACTIF » s’ouvre, mais les options qui descendent dans le grand rectangle noir du lecteur sont masquées. Aucun rendu n’est sélectionné. Les images jointes sont des captures de diagnostic, pas des consignes projet.

## Cause confirmée

`editing_studio_screen` retournait la zone vidéo même à l’état vide. `Player::sync` créait ensuite un WebView2 enfant et le gardait visible sans média. Windows compose ce contrôle natif au-dessus du dessin egui; il recouvrait donc le popup du sélecteur.

## Résolution

Le lecteur ne crée ni n’affiche le WebView2 quand il n’y a pas de version sélectionnée. Lorsque le popup du projet est ouvert, le WebView2 est masqué sans effacer la source vidéo, puis réaffiché à la fermeture. Le diagnostic ajoute une surface qui ouvre le menu avec plusieurs projets synthétiques. Fichiers : `native/track-content-desktop/src/app/editing_studio_ui.rs`, `native/track-content-desktop/src/app.rs`, `native/track-content-desktop/src/editing_studio/player.rs`, `native/track-content-desktop/src/app/app_state.rs`, `native/track-content-desktop/src/gui_diagnostics.rs` et `native/track-content-desktop/packaging/test-gui-snapshots.mjs`.

## Prévention

Ne pas garder un contrôle vidéo natif enfant visible quand il n’a aucun média. Pour tout popup egui qui recouvre un contrôle natif, masquer temporairement le contrôle et conserver son état métier afin d’éviter une réinitialisation de la lecture.

## Validation

`cargo check --features gui-diagnostics` et `cargo build --features gui-diagnostics` passent sous le bail partagé de 2 048 Mio / 2 threads. `rustfmt --check` ciblé, `node --check` du harnais et `git diff --check` passent. La [capture post-build 1920 × 1080](../../design/native-desktop-mockups/studio-project-picker-overlay-2026-10-12/post-build-captures/project-picker-1920x1080/editing-studio-project-picker.png) a été vérifiée visuellement : trois options sont visibles au-dessus du lecteur vide.

## Limites / risques

La configuration `cargo check` sans `gui-diagnostics` reste bloquée par des erreurs dans `native/track-content-desktop/src/hyperframes_studio.rs`, fichier laissé intact car hors du défaut présenté. La capture utilise une fixture synthétique sans vidéo; le framebuffer ne comprend pas les pixels du contrôle WebView2 enfant. Le cas avec média sélectionné est couvert par la garde qui masque le contrôle pendant l’ouverture du popup, mais n’a pas été capturé dans une fenêtre interactive. L’application utilisateur déjà ouverte n’a pas été redémarrée.
