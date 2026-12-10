# LOT-H1-SPEC — Correctif Live Post-Clôture : Isolation Synchrone CEF HyperFrames (0 ms de fuite), Démarrage Navigateur sans Faux Timeout & Fiabilisation Lecteur / Audio

Date : 2026-12-09  
Origine : Retour de test vidéo réel (`20261209-1306-22.6633316.mp4`, 03:11) après clôture du Lot U1  
Objectif : Corriger définitivement les **3 défauts observés en conditions réelles** sans aucune régression sur les 6 portes de qualité ni modification de `Cargo.toml`.

---

## 0. Synthèse des 3 défauts & causes racines vérifiées

1. **Bug 1 (CRITIQUE — HyperFrames CEF collé 3–4 s par-dessus `Paramètres` / `Projets & Médias` + 2–3 s d'écran blanc au retour) :**
   - `CefBrowserWindow` (HyperFrames) est un enfant direct du HWND `tao` appartenant au processus externe `track-content-browser.exe`.
   - Lors d'un changement d'écran, `cef_compositor.rs` retire immédiatement la découpe GDI WebView2 mais masque le HWND externe via `ShowWindowAsync(SW_HIDE)` + `SetWindowPos(SWP_ASYNCWINDOWPOS)` — qui attendent le thread UI CEF (occupé par WebGL 2).
   - De plus, `cef_compositor.rs` envoie `ShowWindowAsync` + `SetWindowPos` **à chaque `tick()` (toutes les 12–16 ms = ~83 Hz)** tant que `IsWindowVisible` n'a pas basculé, inondant la file Win32 de CEF et provoquant 2–3 s de latence au retour sur HyperFrames.
2. **Bug 2 (HAUT — Lecteur central `Montage vidéo` : streaming audio > 32 Mo tronqué en 206 + reprise `<video>` sur `oncanplay` + ancrage `rAF`) :**
   - `serve_local_media` (`src/ui_bridge/mod.rs`) renvoie `206 Partial Content` (4 Mo tronqués) sur tout fichier > 32 Mo sans header `Range`. Or `audioEngine.ts::preload()` fait `fetch(url)` sans `Range` puis `decodeAudioData(arr)` sur la piste audio de 8 min (`CHRONIQUE 2 septembre 2026.mp3` / WAV) et bloque/échoue silencieusement ; il manque également une déduplication des préchargements en vol et un repli streaming `HTMLAudioElement`.
   - `StudioPreviewStage.svelte` ne relance pas `el.play()` sur `oncanplay` quand le `<video>` finit de charger pendant que `studio.playing === true`, et `.stage-layer-media` ne déclare pas explicitement `transform-origin: center center;`.
   - `StudioPlaybackController.play()` ancre `playbackLastTs = performance.now()` avant le premier `rAF` au lieu d'initialiser sur le premier horodatage `now` du callback `rAF`.
3. **Bug 3 (MOYEN — Navigateur intégré CEF : faux timeout 10 s au démarrage à froid + flashs crème `.fallback-nav` et saut 38 px au changement de session) :**
   - `embed::request_runtime_validation()` (SHA-256 de `libcef.dll` + `track-content-browser.dll`) n'est pas pré-lancé au boot de `UiV2HostApp`, donc le premier clic sur **Navigateur** paie tout le coût SHA-256 disque et déclenche `preparingTimedOut` (10 s) avant la fin du cold-start.
   - `NavigatorWorkspace.svelte` affiche `.fallback-nav` (38 px, fond crème) dès que `nativeNavigationReady === false` pendant un switch de session (`preparing`/`hidden`), ce qui décale `rect.y` de 38 px et déclenche un cycle supplémentaire de recalcul `Bounds` côté CEF.

---

## 1. Inventaire exact des fichiers

### Nouveau fichier Rust à créer (≤ 8 Ko)
1. `native/track-content-desktop/src/ui_v2/host_cef_slot.rs` *(conteneur Win32 léger `TrackContent.HostCefSlot` appartenant au thread UI hôte `tao` pour masquer/afficher HyperFrames CEF de façon 100 % synchrone en < 0,1 ms)*

### Fichiers Rust existants à modifier
1. `native/track-content-desktop/src/ui_v2/cef_compositor.rs` *(intégrer la détection `TrackContent.HostCefSlot` dans `resolve_webview_hwnd`, découper `slot_hwnd` via `SetWindowRgn` au rectangle exact d'HyperFrames, et ajouter un anti-inondation 250 ms sur `ShowWindowAsync`/`SetWindowPos(SWP_ASYNCWINDOWPOS)` pour tous les enfants CEF externes + tests unitaires)*
2. `native/track-content-desktop/src/ui_v2/mod.rs` *(déclarer `mod host_cef_slot;`, créer/synchroniser `HostCefSlot` pour `HyperframesStudio`, appeler `crate::sites::prewarm_cef_runtime_validation()` dans `UiV2HostApp::new()`)*
3. `native/track-content-desktop/src/sites.rs` & `native/track-content-desktop/src/sites/flow_browser.rs` *(exposer une petite fonction `pub(crate) fn prewarm_cef_runtime_validation()` déléguant vers `embed::request_runtime_validation()` sous `#[cfg(windows)]`)*
4. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer `src/ui_v2/host_cef_slot.rs` dans `expected_paths`)*

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/audioEngine.ts` *(déduplication `inFlightPreloads`, `Promise.allSettled`, et repli streaming `HTMLAudioElement` propre quand `res.status === 206` ou que `decodeAudioData` échoue)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioPlayback.ts` *(ancrage `playbackLastTs: number | null` sur le premier `now` du callback `rAF`, garde `Number.isFinite` sur `playbackRate` et `playheadUs`)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(**rester strictement ≤ 45 Ko / 46 080 octets** : retry `el.play()` dans `oncanplay` si `studio.playing && !isSuspendedByExpanded && el.paused`, et initialisation immédiate `stageWidthPx = stageFrameEl.clientWidth || 640` dans le `$effect` ResizeObserver)*
4. `native/track-content-desktop/resources/ui-v2/src/styles/studio-layout.css` *(ajouter `transform-origin: center center;` explicite sur `.stage-layer-media`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` *(n'afficher `.fallback-nav` que lorsque `presentationPhase === 'visible'`, porter `preparingTimedOut` à 22 s cold / 12 s warm et `hiddenRetrySuggested` à 8 s, et ajouter une grâce de 280 ms sur le spinner lors des bascules à chaud quand `pages.length > 0`)*

### Garde-fous stricts
* **Ne PAS modifier `Cargo.toml`** (0 nouvelle dépendance, 0 modification de features).
* **Ne PAS modifier `browser-runtime/`** (zéro rebuild CEF nécessaire).
* **Ne PAS modifier `resources/ui-v2/src/lib/studio.svelte.ts`** (44 995 o).
* **Zéro `#[allow(dead_code)]` ajouté.**
* **0 fichier UI v2 > 45 Ko (`46 080` octets)** (attention particulière à `StudioPreviewStage.svelte`, actuellement 43 394 o) et **0 fichier `.rs` > 200 Ko (`204 800` octets)**.

---

## Étape 1 — Conteneur Win32 synchrone `HostCefSlot` + Anti-inondation `cef_compositor.rs` (Bug 1 — 0 ms de fuite HyperFrames)

### 1.1 Créer `native/track-content-desktop/src/ui_v2/host_cef_slot.rs` (≤ 8 Ko)
Créer un conteneur enfant Win32 appartenant au thread UI hôte (`std::process::id()`), classe **`"TrackContent.HostCefSlot"`** :
- Sous `#[cfg(windows)]` :
  - `pub(crate) struct HostCefSlot { hwnd: usize, visible: bool, last_client_size: (i32, i32), last_clip: Option<PixelRect> }`
  - `pub(crate) fn ensure_created(&mut self, parent: &dyn HasWindowHandle) -> Option<usize>` :
    - Enregistre une fois (`OnceLock`) la classe `WNDCLASSW` `"TrackContent.HostCefSlot"` avec une `wnd_proc` minimale (retournant `1` sur `WM_ERASEBKGND` et `DefWindowProcW` sinon ; `hInstance: std::ptr::null_mut()`).
    - Crée l'enfant via `CreateWindowExW(0, class, empty, WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, w, h, parent_hwnd, null_mut(), null_mut(), null())` (initialement **masqué**, sans `WS_VISIBLE`).
    - Implémente `wry::raw_window_handle::HasWindowHandle` (renvoyant `RawWindowHandle::Win32(Win32WindowHandle::new(NonZeroIsize::new(self.hwnd as isize)?))`) sur un wrapper `HostSlotWindowHandle(usize)` pour pouvoir le passer directement à `hyperframes_workspace.sync_browser(...)` !
  - `pub(crate) fn sync_host_client_size(&mut self, parent: &dyn HasWindowHandle)` :
    - Maintient la taille cliente de `slot_hwnd` égale à `(0, 0, parent_client_w, parent_client_h)` via `SetWindowPos(..., SWP_NOZORDER | SWP_NOACTIVATE)` uniquement quand `(w, h)` change.
    - Comme l'origine de `slot_hwnd` est `(0, 0)` de la zone cliente `tao` et que son DPI est identique, `embed::bounds(slot_hwnd, hyperframes_rect, pixels_per_point, ...)` positionne `CefBrowserWindow` au pixel près sans aucun décalage !
  - `pub(crate) fn hide_sync(&mut self)` :
    - Si `self.visible` ou `IsWindowVisible(hwnd) != 0` : appelle **`ShowWindow(hwnd, SW_HIDE)`** de façon **100 % synchrone sur le thread UI hôte** (< 0,1 ms). Windows DWM coupe instantanément le rendu DirectComposition d'HyperFrames sur la frame courante.
  - `pub(crate) fn show_clipped_sync(&mut self, parent_hwnd: HWND, clip: PixelRect)` :
    - Applique `SetWindowRgn(hwnd, CreateRectRgn(clip.left, clip.top, clip.right, clip.bottom), 1)` (uniquement si `self.last_clip != Some(clip)`), afin que `slot_hwnd` n'intercepte ni pixels ni clics en dehors du rectangle exact d'HyperFrames.
    - Appelle `ShowWindow(hwnd, SW_SHOWNOACTIVATE)` (si caché) puis `SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER)` — tout étant **même processus / même thread**, c'est instantané et non bloquant.
  - `impl Drop for HostCefSlot` : appelle `DestroyWindow(hwnd)` si `IsWindow(hwnd) != 0`.
- Sous `#[cfg(not(windows))]` : stub vide propre (aucun warning).
- Note `windows-sys` : vérifier à la compilation que tous les symboles utilisés sont déjà activés dans `Cargo.toml` ; si un symbole Win32 de `windows_sys` (ex. `CreateWindowExW` / `RegisterClassW` / `DefWindowProcW`) n'était pas activé dans `Cargo.toml`, le déclarer via un petit bloc `#[link(name = "user32")] unsafe extern "system" { ... }` exactement comme dans `src/ui_v2/window_drag.rs` (zéro modification de `Cargo.toml` !).

### 1.2 Mettre à jour `native/track-content-desktop/src/ui_v2/cef_compositor.rs`
1. Exclure `"TrackContent.HostCefSlot"` dans `is_host_cef_slot_hwnd(hwnd)` (utilisé par `register_webview_child` et `resolve_webview_hwnd`) afin que `CefWebViewCompositor` ne confonde jamais `slot_hwnd` avec la fenêtre enfant WebView2.
2. Ajouter un variant clair à `CefCompositorTarget` :
   ```rust
   HostSlot { slot_hwnd: usize, cutout_in_parent: PixelRect },
   ```
   - Dans `hide_mode_for_target` : `CefCompositorTarget::HostSlot { .. }` utilise `UnauthorizedCefHideMode::AllForeign` (masque tout enfant Sites CEF étranger).
   - Dans `CefWebViewCompositor::sync()` :
     - Lorsque `target` est `CefCompositorTarget::HostSlot { slot_hwnd, cutout_in_parent }` (et `parent_exposed`) :
       - Carve le trou GDI exact sur `webview_hwnd` pour `cutout_in_parent`,
       - Demote les autres enfants CEF étrangers (Sites),
       - Laisse `slot_hwnd` au-dessus de WebView2 (`ensure_hwnd_on_top(parent, slot_hwnd as HWND)`).
     - Lorsque `target` n'est PAS `HostSlot` : ne pas traiter `slot_hwnd` comme WebView2 (sa visibilité est déjà coupée synchroniquement par `HostCefSlot::hide_sync()`).
3. **Anti-inondation Win32 cross-process (fin de la tempête à 83 Hz) :**
   - Ajouter `last_async_hide: HashMap<usize, Instant>` et `last_async_show: HashMap<usize, Instant>` dans `CefWebViewCompositor` (purgés des HWNDs morts avec `hidden_by_compositor`).
   - Ajouter une fonction pure testable `pub(crate) fn should_throttle_async_window_op(last_sent: Option<Duration>, min_interval: Duration) -> bool` (intervalle `ASYNC_CEF_WINDOW_OP_THROTTLE = Duration::from_millis(250)`).
   - Dans `demote_other_cef_siblings` et `sync()` (pour les HWNDs étrangers `ShowWindowAsync` / `SetWindowPos(SWP_ASYNCWINDOWPOS)`), ne renvoyer le message asynchrone que si aucune commande identique n'a été envoyée à ce HWND dans les **250 dernières ms**.
   - Ajouter **2 tests unitaires** dans `cef_compositor.rs` :
     - `async_window_op_throttle_prevents_83hz_cross_process_flood`
     - `host_slot_target_hides_all_foreign_cef_siblings`

### 1.3 Mettre à jour `native/track-content-desktop/src/ui_v2/mod.rs`
1. Ajouter `mod host_cef_slot;` et un champ `#[cfg(windows)] hyperframes_slot: host_cef_slot::HostCefSlot` dans `UiV2HostApp`.
2. Dès `UiV2HostApp::new(...)` (sous `#[cfg(windows)]`), appeler `crate::sites::prewarm_cef_runtime_validation();` (cf. Étape 3).
3. Dans `UiV2HostApp::tick()` :
   - Dès que `active_screen != self.last_active_screen` :
     - Si `active_screen != "hyperframes_studio"`, appeler **immédiatement** `self.hyperframes_slot.hide_sync();` avant tout polling CEF.
   - Synchroniser la taille du slot (`self.hyperframes_slot.ensure_created(window)` + `sync_host_client_size(window)`), et passer le handle `HostSlotWindowHandle` du slot à `self.hyperframes_workspace.sync_browser(...)` (avec repli sur `window` si `ensure_created` échoue).
   - Calculer le rectangle physique `hyperframes_pixel_rect` depuis `hyperframes_rect` et `pixels_per_point`.
   - Si `hyperframes_visible && self.hyperframes_workspace.is_ready_for_viewport()` et qu'on a un `slot_hwnd` + `cutout` non vide :
     - Appeler `self.hyperframes_slot.show_clipped_sync(parent_hwnd, cutout)` et passer `CefCompositorTarget::HostSlot { slot_hwnd, cutout_in_parent: cutout }` à `self.cef_compositor.sync(...)`.
   - Sinon :
     - Appeler `self.hyperframes_slot.hide_sync()` (synchrone, 0 ms de fuite !) avant `self.cef_compositor.sync(...)`.
   - Note importante : quand `hyperframes_slot` est masqué (changement d'écran ou overlay `Ctrl+K`), `hyperframes_workspace.sync_browser` continue de recevoir `hyperframes_visible = false` proprement sans jamais laisser HyperFrames visible à l'écran.

---

## Étape 2 — Fiabilisation Lecteur Central & Streaming Audio (`audioEngine.ts`, `studioPlayback.ts`, `StudioPreviewStage.svelte`, `studio-layout.css`)

### 2.1 `native/track-content-desktop/resources/ui-v2/src/lib/audioEngine.ts`
1. **Déduplication des préchargements (`inFlightPreloads`):**
   - Ajouter `private inFlightPreloads = new Map<string, Promise<AudioBuffer | null>>();` pour éviter les `fetch` + `decodeAudioData` redondants quand `sync()` est déclenché plusieurs fois de suite.
2. **Détection `206 Partial Content` / échec de décodage → Repli streaming `HTMLAudioElement` :**
   - Dans `preload(url)` :
     - Si `res.status === 206` (fichier > 32 Mo tronqué à 4 Mo par `serve_local_media` faute de `Range`), marquer cette URL dans `private streamingUrls = new Set<string>()` et retourner `null` immédiatement sans tenter un `decodeAudioData` voué à l'échec.
     - Si `ctx.decodeAudioData(arr)` échoue, marquer également `streamingUrls.add(url)` et retourner `null`.
   - Ajouter une gestion propre `private activeElements = new Map<string, HTMLAudioElement>()` :
     - Dans `stopAll()` : mettre en pause (`el.pause()`), vider `src` / retirer chaque `HTMLAudioElement` actif de `activeElements`.
     - Dans `sync()` : utiliser `Promise.allSettled` pour précharger les buffers ; pour chaque clip dont `buffer` est `null` (gros fichier > 32 Mo ou codec streamé) :
       - Créer/démarrer un `HTMLAudioElement` (`el.src = clip.url`, `el.playbackRate = safeRate`, `el.volume = effectiveClipVolume`, `el.muted = this.masterMuted || Boolean(clip.muted)`), positionné à `offsetSec`, démarré après `delaySec` (ou immédiatement si `delaySec === 0`) via `void el.play().catch(() => undefined)`.
       - Appliquer aussi `setMasterVolume` / `setMasterMuted` / `setMonitorDim` sur tous les `activeElements` en cours de lecture.

### 2.2 `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioPlayback.ts`
1. Remplacer `private playbackLastTs = 0;` par `private playbackLastTs: number | null = null;`.
2. Dans `play(host)` :
   - Remettre `this.playbackLastTs = null;` avant le premier `requestAnimationFrame(tick)`.
   - Dans `tick(now)` :
     ```ts
     const rate = Number.isFinite(host.playbackRate) && host.playbackRate > 0 ? host.playbackRate : 1;
     const dtMs =
       this.playbackLastTs === null
         ? 16.67
         : Math.min(100, Math.max(0, now - this.playbackLastTs));
     this.playbackLastTs = now;
     const baseUs = Number.isFinite(host.playheadUs) ? host.playheadUs : 0;
     const next = baseUs + dtMs * 1000 * rate;
     ```
   - Dans `pause(host)` : remettre `this.playbackLastTs = null;`.

### 2.3 `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` (≤ 45 Ko strict) & `studio-layout.css`
1. Dans `StudioPreviewStage.svelte` :
   - Dans le `$effect` du `ResizeObserver` sur `stageFrameEl` : mesurer immédiatement `const initialW = stageFrameEl.clientWidth; if (initialW > 0) stageWidthPx = initialW;` avant `ro.observe(stageFrameEl)`.
   - Sur le `<video>` principal (`oncanplay`) : ajouter :
     ```ts
     if (studio.playing && !isSuspendedByExpanded && e.currentTarget.paused) {
       void e.currentTarget.play().catch(() => undefined);
     }
     ```
   - Vérifier que `StudioPreviewStage.svelte` reste **strictement ≤ 45 Ko (`46 080` octets)** (actuellement 43 394 o → attendu ~43 600 o).
2. Dans `native/track-content-desktop/resources/ui-v2/src/styles/studio-layout.css` :
   - Ajouter `transform-origin: center center;` dans `.stage-layer-media`.

---

## Étape 3 — Démarrage Navigateur rapide sans faux timeout & Suppression des flashs de session (Bug 3)

### 3.1 Pré-validation SHA-256 CEF en tâche de fond au démarrage (`sites.rs` + `sites/flow_browser.rs` + `ui_v2/mod.rs`)
1. Dans `native/track-content-desktop/src/sites/flow_browser.rs` (sous `#[cfg(windows)]`) :
   - Ajouter `pub(in crate::sites) fn prewarm_runtime_validation() { embed::request_runtime_validation(); }`.
2. Dans `native/track-content-desktop/src/sites.rs` :
   - Exposer :
     ```rust
     pub(crate) fn prewarm_cef_runtime_validation() {
         #[cfg(windows)]
         flow_browser::prewarm_runtime_validation();
     }
     ```
3. Appeler `crate::sites::prewarm_cef_runtime_validation();` dans `UiV2HostApp::new()` (`src/ui_v2/mod.rs`).

### 3.2 `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte`
1. **Supprimer le flash crème `.fallback-nav` et le saut de 38 px lors des transitions :**
   - Remplacer `{#if browser.snapshot?.flow.nativeNavigationReady === false}` par :
     `{#if browser.snapshot?.flow.nativeNavigationReady === false && presentationPhase === 'visible'}`
2. **Seuils de timeout honnêtes pour le cold-start multi-sessions :**
   - `preparingTimedOut` : passer de `(isColdRestore ? 10_000 : 5_000)` à **`(isColdRestore ? 22_000 : 12_000)`**.
   - `hiddenRetrySuggested` : passer de `4_500` à **`8_000`**.
3. **Grâce visuelle de 280 ms sur les bascules à chaud :**
   - Définir `const showWarmTransitionOverlay = $derived(isColdRestore || phaseElapsedMs >= 280);`
   - Pour les blocs `presentationPhase === 'preparing'` et `presentationPhase === 'hidden' && !overlayHidden`, n'afficher le spinner/texte que lorsque `showWarmTransitionOverlay` est vrai (évite le flash d'écran de chargement sur les changements de session/onglet rapides).

---

## Étape 4 — Contrat de modularité & Portes de validation bloquantes

1. Dans `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` :
   - Ajouter `"src/ui_v2/host_cef_slot.rs"` dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.
2. **Exécuter séquentiellement toutes les portes (TOUTES à code retour 0) :**
   1. Fermer toute instance de `track-content-desktop.exe` (`Get-Process track-content-desktop -ErrorAction SilentlyContinue | Stop-Process -Force`).
   2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (`0 errors`)**
   3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré)**
   4. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**
   5. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**
   6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**
   7. **Contrôle modularité strict :** 0 fichier UI v2 > 46 080 octets (`StudioPreviewStage.svelte` ≤ 45 Ko), 0 fichier `.rs` > 204 800 octets.
3. **Rapport obligatoire :** créer `native/track-content-desktop/docs/agent-first-evolution/LOT-H1-REPORT.md` avec les tailles exactes de chaque fichier créé/modifié et les résultats des 7 vérifications ci-dessus.
