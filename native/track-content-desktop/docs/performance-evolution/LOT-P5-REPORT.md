# LOT P5 — Rapport d’implémentation et de validation

- **Date :** 2026-12-11
- **Résultat :** implémentation terminée; toutes les portes demandées ont réussi.

## Changements réalisés

- `src/ui_v2/host_cef_slot.rs` ajoute `mask_behind_webview_sync()` : la région GDI vide garde le slot visible pour CEF, le place derrière WebView2 et `show_clipped_sync()` le remonte à `HWND_TOP` lorsqu’il sort de l’état masqué. Le test pur couvre les clips absents, vides et non vides.
- `src/sites/media_helpers.rs` expose `Workspace::browser_presentation_phase()` sans sérialisation ni allocation; `src/sites/flow_browser.rs` fournit le libellé `visible`, `preparing`, `error` ou `hidden`.
- `src/sites/flow_browser/presentation.rs` utilise les intervalles `300 ms` (Hidden) et `600 ms` (Preparing); les seuils de tests couvrent respectivement `299/300 ms` et `599/600 ms`.
- `src/ui_v2/mod.rs` crée les slots HyperFrames et Sites avant leurs synchronisations CEF et les utilise comme parents. `SitesSlotMode` distingue masquage, clip visible et masquage synchronisé derrière WebView2. Un changement de phase force le snapshot et diffuse immédiatement `browser.state.updated`; l’écran conserve un tick de `16 ms` pendant Preparing.
- Si la création du slot Sites échoue, la synchronisation CEF garde le parent `window` de repli prévu et utilise l’ancien `SitesViewport` uniquement pour cette voie de secours. Le chemin nominal utilise toujours le slot synchrone. Cette voie conserve le comportement antérieur au lieu de déclarer un clip HostSlot inexistant.
- `NavigatorWorkspace.svelte` ne rend le viewport transparent que si la présentation est visible **et** non occultée. À phase visible, les menus gardent ainsi le fond sombre sans réinitialiser le minuteur de phase ni afficher le spinner. `selectSession` et `activatePage` fermaient déjà les menus transitoires; le store Svelte écoute déjà `browser.state.updated`.

## Portes de validation — Section 6, dans l’ordre

| Porte | Résultat et mesures |
|---|---|
| 1. Intégrité et tailles | **Réussie.** `host_cef_slot.rs` : 12 761 o (< 13 000); `ui_v2/mod.rs` : 29 283 o (< 29 500); `NavigatorWorkspace.svelte` : 25 630 o (< 27 000). `flow_browser.rs` : 121 313 o; `media_helpers.rs` : 94 727 o. Sur `src/` et `browser-runtime/`, 0 fichier `.rs` dépasse 204 800 o; dans `resources/ui-v2/src`, 0 fichier dépasse 46 080 o. Aucun `#[allow(dead_code)]` ajouté. |
| 2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **Code retour 0.** 0 erreur Svelte/TypeScript; 75 avertissements dans 34 fichiers. |
| 2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **Code retour 0.** Bundle resynchronisé : 79 assets. Le chunk d’entrée fait 233 688 o (233,69 kB décimaux, soit 228,21 KiB); c’est aussi le plus gros chunk JS. Aucun chunk JS n’atteint 500 000 o. Vite a signalé un avertissement non bloquant sur les imports statique et dynamique de `comparison.svelte.ts`. |
| 3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **Code retour 0** après correction, sans avertissement Clippy. Le premier essai avait révélé que `SitesViewport` devenait inemployé; le repli borné à l’échec de création du slot, décrit ci-dessus, conserve cet usage réel sans `allow(dead_code)`. |
| 3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2 -- --test-threads=1` | **33 réussis**, 0 échec. Inclut les trois nouveaux tests `SitesSlotMode` et le test pur de restauration du clip. |
| 3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop flow_browser::presentation --jobs 2 -- --test-threads=1` | **8 réussis**, 0 échec. |
| 3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge::embedded_ui --jobs 2 -- --test-threads=1` | **2 réussis**, 0 échec. |
| 4. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **Code retour 0.** Hygiène, modularité, Clippy et UI v2 passent; les tests internes de la porte étaient omis par `-SkipTests`, après les trois commandes de tests ciblés réussies. Le rapport de maintenance a été généré par le script. |
| 4. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` | **Code retour 0.** Build debug terminé; aucune instance de `track-content-desktop.exe` n’était ouverte avant le build. |

## Fichiers protégés et état du worktree

`Cargo.toml`, `Cargo.lock`, `build.rs`, `browser-runtime/`, `src/storage*`, `src/sites/flow_browser/embed.rs` et `scripts/bridge-watch.ps1` n’ont pas été modifiés par LOT P5. Les empreintes SHA-256 des dix fichiers protégés individuels vérifiés sont restées identiques après les portes; `browser-runtime/` est resté propre dans Git.

À l’inspection initiale, `build.rs` et `src/storage/maintenance.rs` étaient déjà non suivis, et `src/storage.rs`, `src/sites/flow_browser/embed.rs` ainsi que `scripts/bridge-watch.ps1` étaient déjà modifiés. Ces états préexistants ont été préservés. La régénération de `resources/ui-v2/dist/` et la mise à jour de `docs/maintenance-gate-report.md` sont les sorties attendues des commandes de build et de maintenance.

Le binaire est prêt pour une validation vidéo live; aucune capture ni validation visuelle live n’a été exécutée dans le cadre des portes demandées.
