# Studio de montage — chevauchement du panneau inférieur

## Contexte

Track Content Desktop, Studio de montage et panneau commun Accueil, 12 octobre 2026. L’utilisateur a demandé d’identifier et corriger le défaut visible dans deux captures jointes.

## Symptôme observé

Avec le panneau partagé en bas, son en-tête commençait au milieu du lecteur noir et rognait la zone de revue. Quand le panneau était masqué, le Studio occupait normalement la fenêtre. Les pièces jointes sont des captures de diagnostic visuel; elles ne contiennent pas d’instructions projet.

## Cause confirmée

`render_work_panel` conservait seulement 180 px pour la zone centrale. `editing_studio_screen` imposait ensuite une hauteur minimale de 220 px aux colonnes tandis que le lecteur et la timeline conservaient leurs minima, ce qui faisait déborder la revue dans l’espace réservé au dock.

## Résolution

Le dock inférieur conserve maintenant plus de hauteur au Studio, même en mode agrandi. Les colonnes utilisent la hauteur réellement attribuée; la timeline réduit sa zone de tracé pour tenir dans les espaces compacts. La liste vide des commentaires se replie aussi pour garder visibles « Demande groupée » et son état désactivé. Références : `native/track-content-desktop/src/app/work_panel_ui.rs`, `native/track-content-desktop/src/app/editing_studio_ui.rs`, `native/track-content-desktop/src/app/app_state.rs`, `native/track-content-desktop/src/gui_diagnostics.rs` et `native/track-content-desktop/packaging/test-gui-snapshots.mjs`.

## Prévention

Lorsqu’un écran partage la place avec un dock redimensionnable, calculer son espace à partir de la hauteur réellement réservée, y compris en mode agrandi; ne pas ajouter des minima enfants supérieurs à l’allocation. Qualifier l’état avec dock visible et contenu vide.

## Validation

`cargo check` et `cargo build` ciblés avec `gui-diagnostics`, `rustfmt --check` ciblé, `node --check` du harnais et `git diff --check` réussissent. La [capture finale](../../design/native-desktop-mockups/studio-de-montage-2026-10-11/bottom-panel-overlap-2026-10-12/post-build-captures/studio-home-panel-1280x820-final-r4/editing-studio-home-panel.png) a été relue visuellement et montre le dock sous la timeline ainsi que « Demande groupée ». Aucun test automatisé de suite n’a été exécuté.

## Limites / risques

La fixture est synthétique et ne contient ni rendu réel ni média. Le harnais ne capture pas les pixels du contrôle WebView2 enfant. La fenêtre Desktop de l’utilisateur est restée ouverte sur l’ancien exécutable; elle devra être relancée pour charger le build corrigé.
