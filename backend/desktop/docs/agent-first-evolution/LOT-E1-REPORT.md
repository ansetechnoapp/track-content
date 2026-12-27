# LOT-E1-REPORT — Purge complète des écrans `egui`, levée de la règle 1:1 et bascule UI v2 par défaut

Date : 2026-12-08  
Spécification de référence : [LOT-E1-SPEC.md](LOT-E1-SPEC.md)  
Statut : **VALIDÉ** (toutes les portes de la section 6 passées séquentiellement, 0 erreur, 0 warning Clippy `-- -D warnings`)

---

## 1. Résumé exécutif

Le Lot E1 a été exécuté dans le respect strict des frontières **E1 / E2 / A1** :
- **UI v2** (`wry` WebView2 + Svelte 5) est désormais l'unique interface graphique et le mode de lancement par défaut (`LaunchMode::UiV2` sans flag). L'ancien flag `--ui=egui` / `--ui-egui` échoue explicitement avec le code de sortie `2`.
- **100 % des écrans et panneaux `egui`** (`src/app.rs`, `src/app/`, `src/ui_theme.rs`, `src/shell_icons.rs`, `src/gui_diagnostics*`, `src/work_panel.rs`, `src/bottom_panel.rs`, `resources/ui-v2/parity/` ainsi que les méthodes `egui::Ui` et modules orphelins) ont été supprimés sans code mort.
- **Lot E2 préservé :** `Cargo.toml` n'a pas été modifié ; l'hôte fenêtre minimal `UiV2HostApp` dans `src/ui_v2/mod.rs` et les signatures temporaires `eframe::Frame` / `egui::Context` / `egui::Rect` sont conservés pour le Lot E2.
- **Lot A1 préservé :** `src/agent_runtime/`, `src/agent_cli/` et `src/editing_studio/native_playback/` (dont `metering.rs`) sont intacts.

---

## 2. Fichiers supprimés et volume retiré

**Total supprimé : 168 fichiers — 7 179 671 octets (7 011,4 Ko / ~6,85 Mio)**

| Catégorie | Détail | Fichiers | Octets |
|---|---|---:|---:|
| Purge cœur `egui` | `src/app.rs`, `src/app/`, `src/ui_theme.rs`, `src/shell_icons.rs`, `src/gui_diagnostics*`, `src/work_panel.rs`, `src/bottom_panel.rs`, `resources/ui-v2/parity/` | 151 | 6 676 008 |
| Modules `egui` dans `src/sites/` | `browser_tab_rail.rs`, `favorites_panel.rs`, `flow_browser/ui.rs`, `dock_ui_tests.rs`, `navigator_error_feedback.rs` | 5 | 167 293 |
| Modules top-level orphelins | `src/audio_preview.rs`, `src/artifact_jobs.rs`, `src/capcut_workspace.rs` | 3 | 50 858 |
| Modules `egui` orphelins dans `src/editing_studio/` | `player.rs`, `speech_classification.rs`, `workspace/{comment_composer.rs, composition_speech.rs, design_review.rs, playback.rs, render_review.rs, work_area.rs, workers.rs}` | 9 | 285 512 |
| **Total** | | **168** | **7 179 671** |

En complément, les méthodes `egui::Ui` et helpers morts ont été retirés ou isolés en `#[cfg(test)]` dans les modules conservés (`hyperframes_studio.rs`, `sites.rs`, `sites/bookmarks.rs`, `sites/flow_browser*`, `terminal.rs`, `storage.rs`, `quiz_video.rs`, `editing_studio/workspace/timeline_tools.rs`, `editing_studio/workspace/composition_editor*`, etc.).

---

## 3. Fichiers créés sous `src/services/`

| Fichier | Octets | Rôle |
|---|---:|---|
| `native/track-content-desktop/src/services/mod.rs` | 41 | Expose `pub mod audacity;` et `pub mod context_share;` |
| `native/track-content-desktop/src/services/audacity.rs` | 4 651 | `audacity_stdout_json`, `validate_audacity_project_path` et tests unitaires purs (0 dépendance `egui`) |
| `native/track-content-desktop/src/services/context_share/mod.rs` | 47 609 | `share_composition_selection_sync`, `share_review_instant_sync`, `ShareReceipt`, helpers d'export et tests unitaires purs |
| `native/track-content-desktop/src/services/context_share/comparison.rs` | 13 821 | `ComparisonExampleTarget`, `ComparisonShareReceipt`, `share_comparison_bundle_sync` et tests unitaires purs |

---

## 4. Liste exhaustive des annotations temporaires `// LOT-A1`

Aucune annotation `#[allow(dead_code)]` ou `#[allow(unused_imports)]` n'a été ajoutée hors des modules réservés au **Lot A1** (`agent_runtime` et `native_playback`). Les **3** annotations temporaires présentes sont :

1. `native/track-content-desktop/src/desktop_main.rs:3` — `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring` (sur `mod agent_runtime;`)
2. `native/track-content-desktop/src/editing_studio/mod.rs:20` — `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring` (sur `pub mod native_playback;`)
3. `native/track-content-desktop/src/editing_studio/native_playback/mod.rs:12` — `#[allow(unused_imports)] // LOT-A1: pending UiV2HostApp wiring` (sur le ré-export de `metering`)

---

## 5. Résultats exacts des portes de validation (Section 6)

Toutes les portes ont été exécutées **séquentiellement** après le dernier edit Rust/Svelte/PS1 :

1. **Recherche `egui::Ui` / widgets `egui` :**
   `git grep -n -E "egui::Ui|CentralPanel|TopBottomPanel|SidePanel|ScrollArea|egui::Grid|egui::Button" -- native/track-content-desktop/src`
   - Résultat : **2 occurrences uniquement**, toutes deux dans `native/track-content-desktop/src/ui_v2/mod.rs:331` et `ui_v2/mod.rs:341` (`egui::CentralPanel::default().show(...)` pour l'écran fallback minimal `init_error` de `UiV2HostApp`, autorisé jusqu'au Lot E2).
2. **Absence des fichiers/dossiers `egui` supprimés :**
   - `native/track-content-desktop/src/app.rs` : absent (`False`)
   - `native/track-content-desktop/src/app` : absent (`False`)
   - `native/track-content-desktop/src/ui_theme.rs` : absent (`False`)
   - `native/track-content-desktop/src/shell_icons.rs` : absent (`False`)
   - `native/track-content-desktop/src/gui_diagnostics.rs` : absent (`False`)
   - `native/track-content-desktop/src/gui_diagnostics` : absent (`False`)
   - `native/track-content-desktop/src/work_panel.rs` : absent (`False`)
   - `native/track-content-desktop/src/bottom_panel.rs` : absent (`False`)
   - `native/track-content-desktop/resources/ui-v2/parity` : absent (`False`)
3. **Vérification compilation :**
   `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`
   - Résultat : **code 0** (0 erreur).
4. **Analyse statique stricte :**
   `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`
   - Résultat : **code 0** (0 warning, 0 erreur sur les 4 cibles).
5. **Tests unitaires :**
   `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`
   - Résultat : **code 0** — `test result: ok. 1283 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 40.93s`.
6. **UI v2 TypeScript / Svelte & bundle :**
   `pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`
   - Résultat : **code 0** (`svelte-check` sans erreur, `vite build` réussi, `[ui-v2] index.html autonome (1 script(s) inliné(s))`).
7. **Contrôle ASCII `scripts/bridge-watch.ps1` :**
   - Résultat : `NonASCII = 0, ParseErrors = 0`.

Note hors cibles Cargo : les scripts historiques `native/track-content-desktop/packaging/test-gui-snapshots.mjs` et `native/track-content-desktop/tests/agent-runtime-smoke.mjs` contiennent encore des invocations `--gui-snapshot` et seront à aligner si réutilisés pour UI v2.

---

## 6. Inventaire résiduel `egui` / `eframe` pour amorcer le Lot E2

Commande exécutée : `git grep -l -E "egui|eframe" -- native/track-content-desktop/src` (**49 fichiers**, incluant les occurrences de commentaires/tests/chaînes et les dépendances effectives sur `eframe`/`egui`) :

- `native/track-content-desktop/src/agent_cli/editing_studio.rs`
- `native/track-content-desktop/src/agent_cli/shortcuts.rs`
- `native/track-content-desktop/src/agent_runtime/contract.rs`
- `native/track-content-desktop/src/agent_runtime/mod.rs`
- `native/track-content-desktop/src/desktop_main.rs`
- `native/track-content-desktop/src/editing_studio/code_motion.rs`
- `native/track-content-desktop/src/editing_studio/composition-renderer.js`
- `native/track-content-desktop/src/editing_studio/composition.rs`
- `native/track-content-desktop/src/editing_studio/design.rs`
- `native/track-content-desktop/src/editing_studio/native_playback/engine.rs`
- `native/track-content-desktop/src/editing_studio/native_playback/engine/motion_painter.rs`
- `native/track-content-desktop/src/editing_studio/native_playback/engine/quiz_painter.rs`
- `native/track-content-desktop/src/editing_studio/native_playback/engine/vector_rig_painter.rs`
- `native/track-content-desktop/src/editing_studio/script_visuals_check.rs`
- `native/track-content-desktop/src/editing_studio/template_catalog_db.rs`
- `native/track-content-desktop/src/editing_studio/text_audio.rs`
- `native/track-content-desktop/src/editing_studio/timeline_edit_lot2_tests.rs`
- `native/track-content-desktop/src/editing_studio/vector_rig.rs`
- `native/track-content-desktop/src/editing_studio/workspace/composition_editor.rs`
- `native/track-content-desktop/src/editing_studio/workspace/composition_editor/capcut_chronologies.rs`
- `native/track-content-desktop/src/editing_studio/workspace/composition_editor/clip_clipboard.rs`
- `native/track-content-desktop/src/editing_studio/workspace/composition_editor/editor_ops_part3.rs`
- `native/track-content-desktop/src/editing_studio/workspace/composition_editor/tests.rs`
- `native/track-content-desktop/src/editing_studio/workspace/composition_render.rs`
- `native/track-content-desktop/src/hyperframes_studio.rs`
- `native/track-content-desktop/src/sites.rs`
- `native/track-content-desktop/src/sites/flow_browser.rs`
- `native/track-content-desktop/src/sites/flow_browser/embed.rs`
- `native/track-content-desktop/src/sites/flow_browser/lifecycle.rs`
- `native/track-content-desktop/src/sites/flow_browser/local_surface.rs`
- `native/track-content-desktop/src/sites/flow_browser/native_downloads.rs`
- `native/track-content-desktop/src/sites/flow_browser/session_worker.rs`
- `native/track-content-desktop/src/sites/flow_browser/windows.rs`
- `native/track-content-desktop/src/sites/jobs_poll.rs`
- `native/track-content-desktop/src/sites/media_helpers.rs`
- `native/track-content-desktop/src/sites/workspace_routing.rs`
- `native/track-content-desktop/src/terminal.rs`
- `native/track-content-desktop/src/tool_catalog.rs`
- `native/track-content-desktop/src/ui_bridge/handlers.rs`
- `native/track-content-desktop/src/ui_bridge/production.rs`
- `native/track-content-desktop/src/ui_bridge/render_controller.rs`
- `native/track-content-desktop/src/ui_bridge/studio_audio.rs`
- `native/track-content-desktop/src/ui_bridge/studio_text_audio.rs`
- `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs`
- `native/track-content-desktop/src/ui_bridge/studio_video_review.rs`
- `native/track-content-desktop/src/ui_v2/cef_compositor.rs`
- `native/track-content-desktop/src/ui_v2/mod.rs`
- `native/track-content-desktop/src/ui_v2/window_drag.rs`
- `native/track-content-desktop/src/webview_host.rs`
