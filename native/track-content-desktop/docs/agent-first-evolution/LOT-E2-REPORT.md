# LOT-E2-REPORT — Éradication totale d'`eframe` / `egui_extras` et migration vers hôte fenêtre natif `tao`

Date : 2026-12-09  
Spécification : [LOT-E2-SPEC.md](LOT-E2-SPEC.md)  
Statut : **VALIDÉ (Audit cloud OK — 7/7 portes bloquantes passées)**

---

## 1. Résumé exécutif

Le Lot E2 a supprimé à **100 %** `eframe`, `egui`, `egui_extras` et les dépendances/features orphelines (`gui-diagnostics`, `unicode-segmentation`) du graphe Cargo et du code source Rust de `track-content-desktop`, tout en migrant la coque fenêtre UI v2 vers **`tao = "=0.34.8"`** (compatible `wry = "=0.57.0"` / `raw-window-handle 0.6`).

Le cœur audio/horloge/mesure (`src/editing_studio/native_playback/{clock.rs, audio.rs, metering.rs, video.rs, motion_cache.rs}` et le moteur audio de `engine.rs`) ainsi que `src/agent_runtime/` (hors suppression du champ mort `input_frames`) ont été intégralement préservés pour le **Lot A1**.

---

## 2. Changements effectués

### 2.1 Nouveaux modules & dépendances
- **`src/host_window.rs`** (**4 295 octets** créés) : création des 3 primitives neutres sans `egui` (`HostRect`, `HostWakeup` avec `HostWakeup::noop()`, `win32_hwnd(&dyn HasWindowHandle)`) + 3 tests unitaires (`host_rect_min_max_and_edges`, `host_rect_intersect_partial_and_disjoint`, `host_wakeup_noop_is_safe`).
- **`Cargo.toml` / `Cargo.lock`** :
  - Suppression de `eframe`, `egui_extras`, `unicode-segmentation` (0 usage restant après suppression des peintres `egui`) et de la feature orpheline `gui-diagnostics`.
  - Conservation de `resvg` (utilisé dans `src/editing_studio/composition.rs`).
  - Ajout de `tao = "=0.34.8"`.
  - **Graphe `Cargo.lock`** : passage de **559** à **468** packages (**-91 crates** nettes retirées).

### 2.2 Coque fenêtre `tao` & découplage des modules
- **`src/desktop_main.rs`** : déclaration de `mod host_window;`, passage de `fn main() -> eframe::Result` à `fn main()`.
- **`src/ui_v2/mod.rs`** : migration complète vers `tao` (`EventLoopBuilder::<HostUserEvent>::with_user_event()`, fenêtre frameless `1360×860` min `980×680`, `WindowCommand`, `CloseRequested`, `Resized` / `ScaleFactorChanged`, tick `12–16 ms`, gestion d'erreur WebView2 via `rfd::MessageDialog`).
- **`src/ui_v2/cef_compositor.rs`** & **`src/ui_v2/window_drag.rs`** : remplacement de `&eframe::Frame` par `&dyn HasWindowHandle` via `crate::host_window::win32_hwnd`.
- **`src/webview_host.rs`**, **`src/hyperframes_studio.rs`**, **`src/terminal.rs`**, **`src/sites.rs`**, **`src/sites/*`**, **`src/editing_studio/workspace/{composition_render.rs, composition_editor*}`**, **`src/ui_bridge/render_controller.rs`** : découplage complet vers `HostRect`, `HostWakeup`, `&dyn HasWindowHandle` et `pixels_per_point: f32`.
- **`src/agent_runtime/mod.rs`** : suppression du champ mort `pub input_frames: VecDeque<Vec<eframe::egui::Event>>` (tous les autres modules et tests `agent_runtime` conservés intacts pour le Lot A1).

### 2.3 Purge `egui` de `src/editing_studio/native_playback/` et `vector_rig.rs`
- Suppression des 3 peintres 100 % `egui::Painter` (**97 981 octets** supprimés) :
  - `src/editing_studio/native_playback/engine/motion_painter.rs` (**30 081 octets**)
  - `src/editing_studio/native_playback/engine/quiz_painter.rs` (**35 346 octets**)
  - `src/editing_studio/native_playback/engine/vector_rig_painter.rs` (**32 554 octets**)
- Migration des 2 tests de parité Web (PixiJS `composition-renderer.js` ↔ HyperFrames `tools/studio-hyperframes-scene.mjs`) en Rust pur dans `src/editing_studio/composition.rs`.
- Allègement complet de `src/editing_studio/native_playback/engine.rs` (suppression des reliquats `ImageLoadResult`, `sequencer_active_slot_index`, `TextAnimationSample`, `else if false`) et suppression des 2 `#[allow(dead_code)]` dans `src/editing_studio/vector_rig.rs`.

### 2.4 Documentation & `scripts/bridge-watch.ps1`
- **`native/track-content-desktop/docs/ARCHITECTURE.md`** : mise à jour vers `tao + wry`, ajout de `src/host_window.rs` et retrait de la mention obsolète des peintres `egui`.
- **`scripts/bridge-watch.ps1`** : mise à jour de la ligne Stack active (`tao + wry`), vérifiée en **ASCII pur strict** (`NonASCII=0`, `ParseErrors=0`).

### 2.5 Annotations `// LOT-A1` conservées avant le Lot A1 (3/3)
- `src/desktop_main.rs:3` : `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring`
- `src/editing_studio/mod.rs:20` : `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring`
- `src/editing_studio/native_playback/mod.rs:12` : `#[allow(unused_imports)] // LOT-A1: pending UiV2HostApp wiring`

---

## 3. Résultats des portes de validation (Section 7)

| Porte | Commande / Vérification | Résultat |
| :--- | :--- | :--- |
| **1. `Cargo.toml` purgé** | Recherche `eframe\|egui\|egui_extras\|gui-diagnostics` dans `Cargo.toml` | **0 occurrence** (PASS) |
| **2. Code Rust purgé** | Recherche `use .*eframe\|use .*egui\|eframe::\|egui::` dans `src/` et `tests/` | **0 occurrence** (PASS) |
| **3. `cargo tree` purgé** | `cargo tree` filtré sur `eframe`, `egui`, `egui_extras`, `epaint`, `emath`, `ecolor`, `egui-winit`, `egui_glow`, `glow`, `glutin` | **0 occurrence** (PASS) |
| **4. Compilation complète** | `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` | **Code 0 (0 erreur)** (PASS) |
| **5. Clippy strict** | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` | **Code 0 (0 warning)** (PASS) |
| **6. Tests unitaires** | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` | **1272 passed; 0 failed; 3 ignored** (PASS) |
| **7. Hygiène `bridge-watch.ps1`** | Vérification ASCII & parseur PowerShell | **`NonASCII=0 ParseErrors=0`** (PASS) |
