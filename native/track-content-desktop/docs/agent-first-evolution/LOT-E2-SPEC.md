# LOT-E2-SPEC — Éradication totale d'`eframe` / `egui_extras` et migration vers hôte fenêtre natif `tao`

Date : 2026-12-09  
Dépendances : **Lot E1 Validé** (`LOT-E1-REPORT.md`)  
Objectif : **Supprimer à 100 % `eframe`, `egui` et `egui_extras` du code source et du graphe de dépendances Cargo (`Cargo.toml` / `Cargo.lock`)**, remplacer la coque fenêtre de `src/ui_v2/mod.rs` par un hôte natif **`tao`** compatible `wry = "=0.57.0"` (`raw-window-handle 0.6`), découpler tous les modules conservés via 3 primitives pures (`src/host_window.rs`), et préserver intégralement le cœur audio/horloge/mesure et le runtime agent pour le **Lot A1**.

---

## 1. Périmètre exact et frontière E2 vs A1

### Dans le périmètre de E2 (obligatoire)
1. **Création de `native/track-content-desktop/src/host_window.rs`** exposant les 3 primitives neutres sans `egui` : `HostRect`, `HostWakeup` (avec `HostWakeup::noop()` pour les tests unitaires) et `win32_hwnd(&dyn HasWindowHandle)`.
2. **Migration de `src/ui_v2/mod.rs` vers `tao`** : boucle d'événements native (`EventLoopBuilder::<HostUserEvent>::with_user_event()`), fenêtre frameless `1360×860` (min `980×680`), gestion complète de `WindowCommand` (`Minimize`, `ToggleMaximize`, `SetFullscreen`, `Close`, `StartDrag`), `CloseRequested` propre (arrêt des previews HyperFrames + fermeture des surfaces CEF), redimensionnement/DPI immédiat, et tick `12–16 ms`.
3. **Découplage complet des modules conservés** (`desktop_main.rs`, `ui_v2/cef_compositor.rs`, `ui_v2/window_drag.rs`, `webview_host.rs`, `hyperframes_studio.rs`, `terminal.rs`, `sites.rs`, `sites/workspace_routing.rs`, `sites/jobs_poll.rs`, `sites/media_helpers.rs`, `sites/flow_browser.rs`, `sites/flow_browser/{embed,lifecycle,local_surface,native_downloads,session_worker,windows}.rs`).
4. **Suppression du champ mort `egui::Event`** (`input_frames`) dans `src/agent_runtime/mod.rs` (en conservant intacts `Session`, `RuntimeActor`, `contract`, `store`, `Workspace` et `tests.rs` pour le Lot A1).
5. **Nettoyage de `src/editing_studio/native_playback/`** :
   - Supprimer les 3 peintres 100 % `egui::Painter` (`engine/motion_painter.rs`, `engine/quiz_painter.rs`, `engine/vector_rig_painter.rs`).
   - Migrer en Rust pur dans `src/editing_studio/composition.rs` les **2 tests de parité Web** (PixiJS `composition-renderer.js` ↔ HyperFrames `tools/studio-hyperframes-scene.mjs`).
   - Retirer les textures/peintres `egui` de `native_playback/engine.rs` tout en conservant intact le moteur audio, `AudioMasterClock`, `metering.rs`, `audio.rs`, `video.rs`, `motion_cache.rs`, `capture_composition_frame_png` et ses tests purs pour le Lot A1.
6. **Nettoyage de `native/track-content-desktop/Cargo.toml`** : retirer `eframe`, `egui_extras`, la feature orpheline `gui-diagnostics` (et toute dépendance devenue 100 % orpheline comme `unicode-segmentation` si `rg` confirme 0 usage restant), et ajouter `tao` épinglé (`=0.34.x` ou la version exacte résolue compatible `wry = "=0.57.0"` / `raw-window-handle 0.6`).
7. **Mise à jour documentation & `scripts/bridge-watch.ps1`** (`ARCHITECTURE.md` + ligne Stack active de `bridge-watch.ps1` en ASCII pur strict) et rédaction de **`docs/agent-first-evolution/LOT-E2-REPORT.md`**.

### Hors périmètre de E2 (NE PAS modifier / supprimer ici)
- **Réservé au Lot A1 (NE JAMAIS SUPPRIMER) :** `src/agent_runtime/` (`actor.rs`, `contract.rs`, `store.rs`, `tests.rs`, `mod.rs` hors `input_frames`), `src/agent_cli/`, `src/editing_studio/native_playback/{clock.rs, audio.rs, metering.rs, video.rs, motion_cache.rs}` et le cœur audio de `engine.rs`. Conserver les **3 annotations temporaires `// LOT-A1`** tant que le câblage live n'est pas fait en A1.
- **Aucune modification frontend Svelte/TS requise** (aucun changement dans `resources/ui-v2/src/`).

---

## 2. Étape 1 — Créer `native/track-content-desktop/src/host_window.rs`

Créer un sous-module léger (< 5 Ko) déclaré via `mod host_window;` dans `src/desktop_main.rs` :

```rust
//! Primitives neutres de géométrie, réveil de boucle d'événements et handle fenêtre natif (`tao` + `wry`).

use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HostRect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl HostRect {
    pub(crate) fn from_min_size(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self { left, top, width, height }
    }

    pub(crate) fn from_min_max(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Self {
        Self {
            left: min_x,
            top: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        }
    }

    pub(crate) fn right(self) -> f32 {
        self.left + self.width
    }

    pub(crate) fn bottom(self) -> f32 {
        self.top + self.height
    }

    pub(crate) fn is_positive(self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }

    pub(crate) fn intersect(self, other: Self) -> Self {
        let min_x = self.left.max(other.left);
        let min_y = self.top.max(other.top);
        let max_x = self.right().min(other.right());
        let max_y = self.bottom().min(other.bottom());
        Self::from_min_max(min_x, min_y, max_x, max_y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostUserEvent {
    Wakeup,
}

#[derive(Clone, Default)]
pub(crate) struct HostWakeup {
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl HostWakeup {
    pub(crate) fn noop() -> Self {
        Self { notify: None }
    }

    pub(crate) fn from_proxy(proxy: tao::event_loop::EventLoopProxy<HostUserEvent>) -> Self {
        Self {
            notify: Some(Arc::new(move || {
                let _ = proxy.send_event(HostUserEvent::Wakeup);
            })),
        }
    }

    pub(crate) fn request_repaint(&self) {
        if let Some(notify) = &self.notify {
            notify();
        }
    }

    pub(crate) fn request_repaint_after(&self, delay: Duration) {
        if delay.is_zero() {
            self.request_repaint();
        }
        // La boucle hôte `tao` exécute un tick borné (12-16 ms) en continu tant que la fenêtre est active ;
        // les réveils différés (100-250 ms) n'ont donc pas besoin de créer de thread timer.
    }
}

#[cfg(windows)]
pub(crate) fn win32_hwnd(
    window: &dyn wry::raw_window_handle::HasWindowHandle,
) -> Result<windows_sys::Win32::Foundation::HWND, String> {
    let handle = window
        .window_handle()
        .map_err(|error| format!("Fenêtre Track Content inaccessible : {error}"))?;
    match handle.as_raw() {
        wry::raw_window_handle::RawWindowHandle::Win32(win32) => {
            Ok(win32.hwnd.get() as windows_sys::Win32::Foundation::HWND)
        }
        _ => Err("Le composant desktop exige une fenêtre Windows.".to_owned()),
    }
}
```

Ajouter dans `src/host_window.rs` au moins **3 tests unitaires** (`#[cfg(test)]`) vérifiant :
- `HostRect::from_min_max`, `right`, `bottom`, `is_positive`,
- `HostRect::intersect` (chevauchement partiel et disjoint),
- `HostWakeup::noop()` (appel sûr sans panique).

---

## 3. Étape 2 — Migrer `Cargo.toml` et `src/desktop_main.rs`

### 3.1 `native/track-content-desktop/Cargo.toml`
1. **Supprimer** :
   - `eframe = { version = "=0.33.3", ... }`
   - `egui_extras = { version = "=0.33.3", ... }`
   - `[features]` `gui-diagnostics = []` (après vérification `rg -n "gui-diagnostics" native/track-content-desktop/src native/track-content-desktop/tests` et retrait de tout `#[cfg(feature = "gui-diagnostics")]` résiduel).
2. **Ajouter** dans `[dependencies]` :
   - `tao` compatible avec `wry = "=0.57.0"` (`raw-window-handle 0.6`), épinglé sur la version exacte résolue (ex. `tao = "=0.34.x"` — vérifier que `wry::WebViewBuilder::build_as_child(&window)` compile sans adaptateur).
   - *Note :* si le verrouillage hors-ligne/registre local impose une version mineure précise de `tao` (ex. `0.33.x` ou `0.34.x`), utiliser la version exacte qui expose `raw-window-handle 0.6` (`HasWindowHandle`), compatible avec `wry = "=0.57.0"`, et l'épingler avec `=`.
3. **Vérifier les dépendances devenues orphelines après suppression des peintres `egui` :**
   - Exécuter `rg -n "unicode_segmentation|resvg" native/track-content-desktop/src native/track-content-desktop/tests`.
   - Si `unicode-segmentation` ou `resvg` n'a plus **0 occurrence**, retirer également la dépendance inutilisée de `Cargo.toml` (et le consigner dans `LOT-E2-REPORT.md`).

### 3.2 `native/track-content-desktop/src/desktop_main.rs`
1. Ajouter `mod host_window;`.
2. Changer `fn main() -> eframe::Result` en **`fn main()`**.
3. Dans `LaunchMode::UiV2 { dev_url }`:
   ```rust
   LaunchMode::UiV2 { dev_url } => {
       if let Err(error) = ui_v2::run(dev_url) {
           eprintln!("Démarrage de Track Content Desktop impossible : {error}");
           std::process::exit(1);
       }
       return;
   }
   ```
4. Remplacer les `return Ok(());` / `Ok(())` de `main()` par `return;` / fin normale.

---

## 4. Étape 3 — Réécrire la coque fenêtre `src/ui_v2/mod.rs` avec `tao` + découpler `cef_compositor.rs` et `window_drag.rs`

### 4.1 `src/ui_v2/cef_compositor.rs`
- Retirer `use eframe::Frame;`.
- Remplacer `frame: &Frame` par `window: &dyn wry::raw_window_handle::HasWindowHandle` dans `snapshot_direct_children`, `register_webview_child`, `sync` et `parent_hwnd` (déléguer `parent_hwnd` à `crate::host_window::win32_hwnd(window).ok()`).
- Mettre à jour les commentaires qui citaient `eframe` / `--ui=v2`.

### 4.2 `src/ui_v2/window_drag.rs`
- Retirer `use eframe::Frame;`.
- Remplacer `frame: &Frame` par `window: &dyn wry::raw_window_handle::HasWindowHandle` dans `start_native_drag` et `parent_hwnd` (via `crate::host_window::win32_hwnd(window).ok()`).
- Mettre à jour les commentaires qui citaient `eframe` / `egui::ViewportCommand::StartDrag`.

### 4.3 `src/ui_v2/mod.rs`
1. Mettre à jour le commentaire en ligne 1 (`//! Native WebView2 host (`wry` + `tao`) for Track Content Desktop UI v2.`).
2. Retirer `use eframe::egui;`.
3. Remplacer `pub fn run(dev_url: Option<String>) -> eframe::Result` par `pub fn run(dev_url: Option<String>) -> Result<(), String>` :
   - Démarrer `UiBridgeServer::start()`.
   - Créer `let event_loop = tao::event_loop::EventLoopBuilder::<HostUserEvent>::with_user_event().build();`
   - Créer `let wakeup = HostWakeup::from_proxy(event_loop.create_proxy());`
   - Construire la fenêtre :
     ```rust
     let mut builder = tao::window::WindowBuilder::new()
         .with_title("Track Content Desktop")
         .with_inner_size(tao::dpi::LogicalSize::new(1360.0_f64, 860.0_f64))
         .with_min_inner_size(tao::dpi::LogicalSize::new(980.0_f64, 680.0_f64));
     #[cfg(windows)]
     {
         builder = builder.with_decorations(false);
     }
     let window = builder
         .build(&event_loop)
         .map_err(|error| format!("Impossible de créer la fenêtre principale : {error}"))?;
     ```
   - Définir `fn current_host_metrics(window: &tao::window::Window) -> (HostRect, f32)` :
     - `let scale = window.scale_factor().max(0.5) as f32;`
     - `let logical = window.inner_size().to_logical::<f32>(f64::from(scale));`
     - Retourner `(HostRect::from_min_size(0.0, 0.0, logical.width.max(1.0), logical.height.max(1.0)), scale)`.
   - Implémenter `UiV2HostApp::tick(&mut self, window: &tao::window::Window, wakeup: &HostWakeup) -> (bool, u64)` retournant `(should_close, next_tick_ms)` :
     - Drainer `WindowCommand` :
       - `Minimize` -> `window.set_minimized(true);`
       - `ToggleMaximize` -> `window.set_maximized(!window.is_maximized());`
       - `SetFullscreen(fullscreen)` -> `window.set_fullscreen(if fullscreen { Some(tao::window::Fullscreen::Borderless(None)) } else { None });`
       - `Close` -> appeler `self.shutdown_surfaces();` et marquer `should_close = true;`
       - `StartDrag` -> `#[cfg(windows)] window_drag::start_native_drag(window);` / `#[cfg(not(windows))] let _ = window.drag_window();`
     - Exécuter **exactement** la même logique métier que l'actuel `update()` (changement d'écran → `cef_compositor.sync(window, CefCompositorTarget::None)`, `set_active_project`, commandes HyperFrames, `poll_all_cef(wakeup)`, `sites_workspace.poll(wakeup, &active_project_id)`, `execute_browser_ui_command(wakeup, command)`, `sites_workspace.sync_browser(wakeup, window, pixels_per_point, ...)`, `hyperframes_workspace.sync_browser(wakeup, window, host_rect, pixels_per_point, ...)`, mise à jour snapshots `sites` et `hyperframes`, `ensure_webview(window, host_rect)`, `webview.set_bounds(...)`, `cef_compositor.sync(window, cef_target)`).
     - Sur erreur d'initialisation WebView2 (`self.init_error`): logguer sur `eprintln!` une fois et afficher une alerte bloquante `rfd::MessageDialog` (ou quitter proprement avec `should_close = true`) — plus aucun `egui::CentralPanel`.
   - Dans `event_loop.run(move |event, _, control_flow| { ... })` :
     - Sur `Event::WindowEvent { event: WindowEvent::CloseRequested, .. }` : appeler `app.shutdown_surfaces(); *control_flow = ControlFlow::Exit;`.
     - Sur `Event::WindowEvent { event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }, .. }` : forcer un tick immédiat (`app.tick(&window, &wakeup)`).
     - Sur `Event::NewEvents(StartCause::Init | StartCause::ResumeTimeReached { .. }) | Event::UserEvent(HostUserEvent::Wakeup)` :
       - Exécuter `let (should_close, repaint_ms) = app.tick(&window, &wakeup);`
       - Si `should_close` : `*control_flow = ControlFlow::Exit;`
       - Sinon : `*control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(repaint_ms));`
     - Conserver le test unitaire `browser_viewport_mode_is_strictly_scoped_across_all_screens`.

---

## 5. Étape 4 — Découpler `webview_host`, `hyperframes_studio`, `terminal`, `sites/*` et `agent_runtime`

Appliquer un remplacement strict et mécanique des 3 primitives (`HostRect`, `HostWakeup`, `&dyn HasWindowHandle` + `pixels_per_point: f32`) :

1. **`src/webview_host.rs`** :
   - Remplacer `eframe::egui::Rect` par `crate::host_window::HostRect`, `&eframe::egui::Context` par `&crate::host_window::HostWakeup`, `&eframe::Frame` par `&dyn wry::raw_window_handle::HasWindowHandle`.
   - Adapter `browser_bounds(rect: HostRect) -> wry::Rect`.
2. **`src/hyperframes_studio.rs`** :
   - Retirer `use eframe::egui;`.
   - Passer `wakeup: &HostWakeup`, `window: &dyn HasWindowHandle`, `host_rect: HostRect`, `pixels_per_point: f32` à `sync_browser(...)` (et `#[cfg(not(windows))]` stub).
3. **`src/terminal.rs`** :
   - Retirer `use eframe::egui;`.
   - Remplacer `ctx: &egui::Context` / `ctx: egui::Context` par `wakeup: &HostWakeup` / `wakeup: HostWakeup` dans `start_managed_process_tab`, `start_managed_process`, `start_managed_process_with_pipes`, `spawn_managed_pipe_reader` (et vérifier la branche `#[cfg(not(windows))]` si présente).
4. **`src/sites.rs` et `src/sites/*`** :
   - `src/sites/flow_browser/windows.rs` : `owner_window(window: &dyn HasWindowHandle) -> Result<HWND, String>` déléguant à `crate::host_window::win32_hwnd(window)`.
   - `src/sites/flow_browser/embed.rs` : retirer `use eframe::egui;`, remplacer `egui::Rect` par `HostRect` dans `bounds(...)`, `initial_bounds(...)`, `Component::sync(...)`.
   - `src/sites/flow_browser/local_surface.rs` : retirer `use eframe::egui;`, remplacer `ctx: &egui::Context`, `frame: &eframe::Frame`, `rect: egui::Rect` par `wakeup: &HostWakeup`, `window: &dyn HasWindowHandle`, `rect: HostRect`. Dans les tests unitaires, utiliser `&HostWakeup::noop()`.
   - `src/sites/flow_browser/session_worker.rs` : retirer `use eframe::egui;`, remplacer `ctx: egui::Context` / `&egui::Context` par `wakeup: HostWakeup` / `&HostWakeup`.
   - `src/sites/flow_browser/lifecycle.rs` : dans le test `an_overlay_keeps_the_pending_browser_start_current`, remplacer `&eframe::egui::Context::default()` par `&HostWakeup::noop()`.
   - `src/sites/jobs_poll.rs` : remplacer `ctx: eframe::egui::Context` par `wakeup: HostWakeup` (et `HostWakeup::noop()` dans les 2 tests).
   - `src/sites/workspace_routing.rs` : remplacer `frame: &eframe::Frame` par `window: &dyn HasWindowHandle` et `rect: egui::Rect` par `rect: HostRect`.
   - `src/sites.rs`, `src/sites/media_helpers.rs`, `src/sites/flow_browser.rs`, `src/sites/flow_browser/native_downloads.rs` : remplacer tout `egui::Context` / `eframe::Frame` / `egui::Rect` résiduel par `HostWakeup` / `&dyn HasWindowHandle` / `HostRect` + `pixels_per_point: f32`.
5. **`src/agent_runtime/mod.rs`** :
   - Supprimer le champ mort `pub input_frames: std::collections::VecDeque<Vec<eframe::egui::Event>>` de `Workspace` (ainsi que tout import/usage `egui` dans `src/agent_runtime/`).
   - Conserver tout le reste de `src/agent_runtime/` et tous ses tests unitaires 100 % intacts pour le **Lot A1**.

---

## 6. Étape 5 — Purger `egui` de `src/editing_studio/native_playback/` (préserver le cœur Audio/Metering A1)

Audit confirmé : **0 commande CLI, 0 RPC `ui_bridge`, 0 test externe** n'appelle les 3 peintres `egui::Painter` de `native_playback/engine/`.

1. **Supprimer entièrement les 3 fichiers peintres 100 % `egui` :**
   - `native/track-content-desktop/src/editing_studio/native_playback/engine/motion_painter.rs`
   - `native/track-content-desktop/src/editing_studio/native_playback/engine/quiz_painter.rs`
   - `native/track-content-desktop/src/editing_studio/native_playback/engine/vector_rig_painter.rs`
2. **Migrer les 2 tests de parité des moteurs Web (PixiJS ↔ HyperFrames)** depuis `motion_painter.rs` vers `native/track-content-desktop/src/editing_studio/composition.rs` (`#[cfg(test)]`) en Rust pur (0 `egui`, 0 lecture de `motion_painter.rs`) :
   - Vérifier que `src/editing_studio/composition-renderer.js` et `../../tools/studio-hyperframes-scene.mjs` partagent exactement `SUPPORTED_PROCEDURAL_MOTION_PATTERNS`, l'inclinaison `(-2.2 * Math.PI) / 180`, les couleurs `"#0a0c10"`, `"#ffd166"`, `"#ffffff"` et le ratio `"size * 1.5"`.
3. **Alléger `src/editing_studio/native_playback/engine.rs` (0 `egui`) :**
   - Retirer `use eframe::egui;`, les déclarations `mod motion_painter;`, `mod quiz_painter;`, `mod vector_rig_painter;`, les structures/champs de peinture `egui` (`PreviewLayer`, `SequencerPreview`, `SequencerPreviewCell`, `video_textures`, `image_textures`, `video_blur_textures`, `image_dimensions`, `image_loads`, `preview_layers`, `paint_composition`, `paint_review`, `paint_preview_layer`, `paint_sequencer_preview`, `paint_texture_fit`, `paint_texture_actual`, `paint_text_clip`, `paint_procedural_flag`, `prepare_images`, `request_image_load`, `poll_image_loads`, `poll_video_frames` upload texture, `compose_preview_layers`, `color_from_hex`, `canvas_background_color`).
   - Remplacer `ctx: &egui::Context` dans `poll_motion_cache` / `sync_composition` / `sync_review` / `sync_reference_file` par `wakeup: &crate::host_window::HostWakeup` (ou retirer le paramètre inutile là où seul le polling sans texture reste).
   - **Conserver intacts** le moteur audio (`AudioOutput`, `master_volume`, `master_muted`, `monitor_mono`, `monitor_dim`, `meter_readout()`, `AudioPlanCancellation`, `build_audio_plan`, `source_samples`, `decode_audio_samples`, `decode_review_audio_plan`), la synchronisation temporelle (`current_time_us`, `set_position`, `pause_at_current_time`, `clear_active_media`), `MotionCacheState`, `capture_composition_frame_png`, et conserver les tests unitaires purs (`review_audio_signature_changes_when_media_hash_changes`, `seeking_outside_an_inflight_audio_window_cancels_that_worker`, `native_quiz_preview_evaluates_opacity_position_and_scale_keyframes`, `quiz_blur_uses_the_nearest_visible_active_video_below_its_track`, `native_video_preview_applies_crop_and_slow_zoom`).
4. **Conserver intacts sans modification** `clock.rs`, `audio.rs`, `metering.rs`, `video.rs` et `motion_cache.rs` (déjà à 0 `egui`, prêts pour le **Lot A1**).
5. **Conserver les 3 annotations `// LOT-A1`** (`desktop_main.rs`, `editing_studio/mod.rs`, `editing_studio/native_playback/mod.rs`) et ne pas en ajouter hors `agent_runtime` / `native_playback`.

---

## 7. Étape 6 — Documentation, Hygiène & Critères d'Acceptation Bloquants

### Mises à jour documentaires & watcher
1. `native/track-content-desktop/docs/ARCHITECTURE.md` :
   - Remplacer la mention temporaire `transition eframe -> tao prévue au Lot E2` par `Hôte fenêtre natif tao + WebView2 (wry)` et ajouter `src/host_window.rs` dans le tableau 2.1.
2. `scripts/bridge-watch.ps1` :
   - Remplacer `eframe/egui 0.33.3` par `tao + wry` dans le bloc générant `bridge-rules.md`.
   - **Contrainte stricte :** conserver `scripts/bridge-watch.ps1` en **ASCII pur strict** (`NonASCII = 0`, `ParseErrors = 0`).
3. Mettre à jour les commentaires obsolètes citant `eframe` / `egui` dans les fichiers modifiés (`src/ui_v2/*`, `src/sites/flow_browser/*`, `src/webview_host.rs`).

### Portes de validation bloquantes (à exécuter séquentiellement — NE JAMAIS paralléliser Cargo)
1. **Zéro dépendance Cargo `egui`/`eframe` :**
   - `rg -n "eframe|egui|egui_extras|gui-diagnostics" native/track-content-desktop/Cargo.toml` -> **0 occurrence**.
2. **Zéro import ou type `egui`/`eframe` dans tout le code Rust :**
   - `rg -n "use .*eframe|use .*egui|eframe::|egui::" native/track-content-desktop/src native/track-content-desktop/tests` -> **0 occurrence**.
3. **Graphe de dépendances purgé :**
   - `cargo tree --manifest-path native/track-content-desktop/Cargo.toml` ne contient **aucune** crate `eframe`, `egui`, `egui_extras`, `epaint`, `emath`, `ecolor`, `egui-winit`, `egui_glow`, `glow`, `glutin`.
4. **Compilation complète :**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0 (0 erreur)**.
5. **Clippy strict :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **code 0 (0 warning)**.
6. **Suite complète des tests unitaires :**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0 (100 % PASS)**.
7. **Contrôle ASCII `scripts/bridge-watch.ps1` :**
   - `NonASCII = 0`, `ParseErrors = 0`.
8. **Rapport obligatoire :** créer `native/track-content-desktop/docs/agent-first-evolution/LOT-E2-REPORT.md` contenant :
   - Version exacte de `tao` ajoutée et liste des crates retirées de `Cargo.toml` (nombre de crates retirées du graphe `Cargo.lock` / `cargo tree`).
   - Fichiers créés (`src/host_window.rs`) et supprimés (`motion_painter.rs`, `quiz_painter.rs`, `vector_rig_painter.rs`) avec tailles en octets.
   - Liste exhaustive des annotations temporaires `// LOT-A1` restantes.
   - Sortie exacte et codes retour des 7 portes de validation ci-dessus.
   - Éventuels points d'attention pour le démarrage immédiat du **Lot A1** (raccordement live `agent_runtime::Session` + `RuntimeActor` + `metering.rs` dans `UiV2HostApp` sur `tao`).
