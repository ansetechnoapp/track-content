# LOT-P5-SPEC — Hotfix Surfaces CEF (HyperFrames Blanc P3, `sites_slot` Synchrone Anti-Fuite & Fin du Gel Noir 10 s sur Menus/Sessions)

- **Date :** 2026-12-11
- **Plan directeur :** `native/track-content-desktop/docs/performance-evolution/MASTER-PLAN.md`
- **Origine (analyse image par image de la vidéo live du 11 déc. 2026) :**
  1. **HyperFrames Studio blanc malgré badge `CONNECTÉ` (00:00–00:17 & 01:15) — Régression P3 :** dans `src/ui_v2/mod.rs:422–455`, la création paresseuse de `hyperframes_slot` laisse `window_handle()` à `None` au tick où `hyperframes_workspace.sync_browser` passe `connected = true` et appelle `self.open(...)`. Le CEF HyperFrames est alors parenté sur `window` au lieu de `hyperframes_slot`, puis masqué définitivement au tick suivant lorsque `hyperframes_slot` est créé vide et que `cef_compositor` masque les enfants directs étrangers (`AllForeign`).
  2. **Fuite de Google par-dessus HyperFrames Studio pendant 3–5 s (01:10–01:12) :** `Surface::Sites` reste parenté directement sur `window` ; son masquage dépend d'un `ShowWindowAsync(SW_HIDE)` cross-process bloqué dans la file du thread UI de `track-content-browser.exe`.
  3. **Gel noir `Préparation de la vue du navigateur…` de 8 à 10 s sur menus & sessions (00:35–00:45 & 00:57–01:05) :**
     - Ouvrir le menu `SESSION` (ou `Ctrl+K`) passait `visible = false` à `sites_workspace.sync_browser(...)`, détruisant `PresentationPhase::Visible` et forçant une ré-assertion complète CEF (`PREPARING_REASSERT_INTERVAL = 2 500 ms` jusqu'à 10 s).
     - Les transitions réelles `Preparing -> Visible` attendaient ensuite le polling 250 ms + 500 ms avant que l'UI Svelte ne retire l'overlay noir.
- **Rapport obligatoire à produire :** `native/track-content-desktop/docs/performance-evolution/LOT-P5-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/build.rs`
- Tout dossier `native/track-content-desktop/browser-runtime/` *(aucune recompilation CEF C++ nécessaire)*
- `native/track-content-desktop/src/storage.rs` et `src/storage/*`
- `native/track-content-desktop/src/sites/flow_browser/embed.rs` *(conserver intact le fix Winsock2 P4 !)*
- `scripts/bridge-watch.ps1`

### Fichiers à modifier (5 fichiers chirurgicaux uniquement)
1. `native/track-content-desktop/src/ui_v2/host_cef_slot.rs` *(ajouter `mask_behind_webview_sync()` + test unitaire pur ; taille finale **< 13 000 octets**)*
2. `native/track-content-desktop/src/sites/media_helpers.rs` *(exposer `pub fn browser_presentation_phase(&self) -> &'static str` sur `sites::Workspace`, ~6 lignes ; garder sous 96 Ko)*
3. `native/track-content-desktop/src/sites/flow_browser/presentation.rs` *(ramener `PREPARING_REASSERT_INTERVAL` à `600 ms` et `HIDDEN_REASSERT_INTERVAL` à `300 ms` + mise à jour des 2 tests de seuils)*
4. `native/track-content-desktop/src/ui_v2/mod.rs` *(création inconditionnelle de `hyperframes_slot` et `sites_slot`, encapsulation synchrone de `Surface::Sites`, conservation de `browser_surface_active` sous `overlay_occluding`, push WebSocket immédiat sur changement de `presentation_phase`, fonction pure `resolve_sites_slot_mode(...)` + 3 tests unitaires ; taille finale **< 29 500 octets**)*
5. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` *(supprimer l'écran noir `overlayHidden` qui clignotait lors de l'ouverture du menu `SESSION` quand la phase est déjà `visible` ; taille finale **< 27 000 octets**)*

> **Note `ui-v2/dist/` :** Comme `NavigatorWorkspace.svelte` est modifié, exécuter obligatoirement `pnpm --dir native/track-content-desktop/resources/ui-v2 check` ET `pnpm --dir native/track-content-desktop/resources/ui-v2 build` avant Cargo pour resynchroniser `dist/` et l'embarquement `build.rs`.

### Garde-fous non négociables
- **Zéro `#[allow(dead_code)]`** ajouté.
- **Ne pas casser `browser-runtime` :** `browser-runtime/src/native_viewport.rs:235` et `native_window_guard.rs:299` vérifient `IsWindowVisible(parent) != 0` ! C'est pourquoi `sites_slot` DOIT utiliser **`mask_behind_webview_sync()`** (fenêtre `WS_VISIBLE` avec région GDI vide `0×0`, derrière WebView2) pendant `Preparing` et pendant `overlay_occluding`, et **`hide_sync()`** (`SW_HIDE`) uniquement quand l'écran Navigateur n'est pas actif.
- **0 fichier `.rs` > 204 800 o**, **0 fichier UI v2 > 46 080 o**.

---

## 1. Étape 1 — Méthode `mask_behind_webview_sync` sur `HostCefSlot` (`src/ui_v2/host_cef_slot.rs`)

### 1.1 Pourquoi une région GDI vide `0×0` plutôt que `SW_HIDE` pendant `overlay_occluding` et `Preparing`
Sous Win32 :
- `SetWindowRgn(hwnd, CreateRectRgn(0, 0, 0, 0), 1)` clippe **100 % des pixels et des clics** de `HostCefSlot` (et de son enfant DirectComposition CEF) en **< 0,1 ms synchroniquement** sur le thread UI hôte.
- `WS_VISIBLE` reste actif (`IsWindowVisible(slot_hwnd) != 0`) et `GetClientRect(slot_hwnd)` reste intact : `browser-runtime` (`native_viewport.rs:235` et `native_window_guard.rs:299`) continue donc de voir un parent valide, ne détruit **jamais** `PresentationPhase::Visible` à l'ouverture d'un menu, et peut passer librement de `Preparing` à `Visible` pendant que WebView2 affiche le spinner par-dessus.

### 1.2 Implémentation exacte dans `src/ui_v2/host_cef_slot.rs`
1. Importer `HWND_BOTTOM` (constante `const HWND_BOTTOM: HWND = 1isize as HWND;`).
2. Ajouter sur `HostCefSlot` (sous `#[cfg(windows)]`) :
   ```rust
   /// Keeps the slot WS_VISIBLE so CEF's `IsWindowVisible(parent)` stays true
   /// during `Preparing` or transient UI menus (`overlay_occluding`), while
   /// clipping 100% of its surface to an empty 0x0 region and placing it at
   /// HWND_BOTTOM so WebView2 renders cleanly on top without DirectComposition bleed.
   pub(crate) fn mask_behind_webview_sync(&mut self) {
       if self.hwnd == 0 {
           return;
       }
       let hwnd = self.hwnd as HWND;
       let empty_clip = PixelRect {
           left: 0,
           top: 0,
           right: 0,
           bottom: 0,
       };
       if self.last_clip != Some(empty_clip) {
           let rgn = unsafe { CreateRectRgn(0, 0, 0, 0) };
           if !rgn.is_null() {
               // SAFETY: SetWindowRgn takes ownership of `rgn` only when it returns non-zero.
               let applied = unsafe { SetWindowRgn(hwnd, rgn, 1) };
               if applied != 0 {
                   self.last_clip = Some(empty_clip);
               } else {
                   unsafe {
                       let _ = DeleteObject(rgn);
                   }
               }
           }
       }
       unsafe {
           if IsWindowVisible(hwnd) == 0 {
               let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
           }
           let _ = SetWindowPos(
               hwnd,
               HWND_BOTTOM,
               0,
               0,
               0,
               0,
               SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
           );
       }
       self.visible = true;
   }
   ```
3. Vérifier dans `show_clipped_sync(&mut self, clip: PixelRect)` :
   - Dès que `clip` repasse d'un `empty_clip` (`0,0,0,0`) à un rectangle non vide, `self.last_clip != Some(clip)` est vrai -> `SetWindowRgn` applique le rectangle exact !
   - **Important :** s'assurer que `show_clipped_sync` appelle aussi `SetWindowPos(hwnd, HWND_TOP, ...)` lorsque `was_masked` (i.e. `prev_clip` était vide ou `!was_visible`), pas uniquement quand `!was_visible` ! Sinon le slot resterait à `HWND_BOTTOM` après un `mask_behind_webview_sync()` !
   - Concrètement, dans `show_clipped_sync`:
     ```rust
     let was_masked = self.last_clip.is_none_or(|c| !c.is_non_empty());
     // ... apply SetWindowRgn if self.last_clip != Some(clip) ...
     let was_visible = self.visible && unsafe { IsWindowVisible(hwnd) } != 0;
     if !was_visible || was_masked {
         unsafe {
             if !was_visible {
                 let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
             }
             let _ = SetWindowPos(
                 hwnd,
                 HWND_TOP,
                 0,
                 0,
                 0,
                 0,
                 SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
             );
         }
     }
     self.visible = true;
     ```

---

## 2. Étape 2 — Helper `browser_presentation_phase` & Ré-assertion rapide (`media_helpers.rs` + `presentation.rs`)

### 2.1 `native/track-content-desktop/src/sites/media_helpers.rs`
Ajouter une méthode légère O(1) (0 allocation JSON) sur `sites::Workspace` :
```rust
pub fn browser_presentation_phase(&self) -> &'static str {
    self.flow_browser.presentation_phase_label()
}
```
*(Et exposer `pub(super) fn presentation_phase_label(&self) -> &'static str` dans `src/sites/flow_browser.rs` si non encore exposé, en réutilisant la même logique que `browser_snapshot` l. 919 : `"visible"`, `"preparing"`, `"error"` ou `"hidden"` ; garder `flow_browser.rs` sous 122 Ko.)*

### 2.2 `native/track-content-desktop/src/sites/flow_browser/presentation.rs`
1. Définir :
   ```rust
   pub(super) const HIDDEN_REASSERT_INTERVAL: Duration = Duration::from_millis(300);
   pub(super) const PREPARING_REASSERT_INTERVAL: Duration = Duration::from_millis(600);
   pub(super) const PREPARING_REASSERT_MAX_WINDOW: Duration = Duration::from_secs(10);
   ```
   *(600 ms reste largement au-dessus des 32 ms de `WindowReady` et des 150 ms de mesure `native_metrics`, donc zéro course tout en divisant par **4×** le temps d'attente en cas de reprise.)*
2. Dans `should_reassert(...)`, remplacer `Duration::from_millis(750)` par `HIDDEN_REASSERT_INTERVAL`.
3. Mettre à jour les 2 tests unitaires `requests_are_rate_limited` (`299 ms` false / `300 ms` true) et `preparing_phase_polls_at_sparse_cadence_until_window_expires` (`599 ms` false / `600 ms` true).

---

## 3. Étape 3 — `hyperframes_slot` inconditionnel + `sites_slot` synchrone + Push phase immédiat (`src/ui_v2/mod.rs`)

### 3.1 Fonction pure testable `SitesSlotMode`
Ajouter dans `src/ui_v2/mod.rs` :
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SitesSlotMode {
    /// Browser screen/dock inactive: hide slot synchronously via SW_HIDE (< 0.1 ms, 0 bleed).
    Hidden,
    /// Browser screen/dock active, but occluded by a UI menu or still in Preparing/Hidden/Error:
    /// keep WS_VISIBLE with empty 0x0 clip region behind WebView2 so CEF stays alive & visible.
    MaskedBehindWebview,
    /// Browser screen/dock active, not occluded, and presentation_phase == "visible":
    /// clip slot to viewport rect and raise to HWND_TOP with WebView2 GDI cutout.
    VisibleClipped,
}

pub(crate) fn resolve_sites_slot_mode(
    browser_surface_active: bool,
    overlay_occluding: bool,
    presentation_visible: bool,
    parent_exposed: bool,
    has_cutout: bool,
) -> SitesSlotMode {
    if !browser_surface_active || !parent_exposed {
        SitesSlotMode::Hidden
    } else if overlay_occluding || !presentation_visible || !has_cutout {
        SitesSlotMode::MaskedBehindWebview
    } else {
        SitesSlotMode::VisibleClipped
    }
}
```

### 3.2 Champs ajoutés sur `UiV2HostApp`
- `last_browser_presentation_phase: &'static str` (initialisé à `"hidden"`)
- `#[cfg(windows)] sites_slot: host_cef_slot::HostCefSlot` (initialisé à `HostCefSlot::default()`)

### 3.3 Correctif 1 — HyperFrames Studio (fin de l'écran blanc P3)
Dans `UiV2HostApp::tick(...)` :
1. Sur `screen_changed`:
   - Si `active_screen != "hyperframes_studio"`, appeler `self.hyperframes_slot.hide_sync();`.
   - Si `!browser_screen_allows_mode(&active_screen, &self.bridge.browser_viewport_request().mode)`, appeler `self.sites_slot.hide_sync();`.
2. **Avant** `self.hyperframes_workspace.sync_browser(...)` :
   - **Supprimer** la garde `need_hyperframes_slot` qui empêchait la création du slot !
   - Toujours exécuter :
     ```rust
     #[cfg(windows)]
     let hf_slot_hwnd = {
         let hwnd = self.hyperframes_slot.ensure_created(window);
         self.hyperframes_slot.sync_host_client_size(window);
         hwnd
     };
     ```
   - Passer `&slot_handle` à `self.hyperframes_workspace.sync_browser(...)` (avec repli `window` uniquement si `ensure_created` a échoué). Ainsi, **100 % des CEF HyperFrames sont parentés dans `hyperframes_slot` dès le premier démarrage, même si l'utilisateur démarre sur Montage vidéo !**

### 3.4 Correctif 2 — `sites_slot` synchrone & Fin du cycle noir sur menus
Dans `UiV2HostApp::tick(...)` :
1. Avant `self.sites_workspace.sync_browser(...)` :
   ```rust
   #[cfg(windows)]
   let sites_slot_hwnd = {
       let hwnd = self.sites_slot.ensure_created(window);
       self.sites_slot.sync_host_client_size(window);
       hwnd
   };
   ```
2. Définir :
   - `let browser_surface_active = browser_screen_allows && viewport_request.visible;`
   - `let viewport_visible = browser_surface_active && !viewport_request.overlay_occluding;`
3. Appeler `self.sites_workspace.sync_browser(...)` en passant :
   - parent : `&sites_slot_handle` (depuis `self.sites_slot.window_handle()`, repli `window` uniquement si `None`) ;
   - `visible`: **`browser_surface_active`** *(et NON `viewport_visible` !)* — ainsi, ouvrir un menu (`overlay_occluding == true`) sur l'écran Navigateur ne réinitialise **plus jamais** CEF en `Hidden`/`Preparing`, tandis que changer d'écran (`browser_surface_active == false`) continue de suspendre proprement CEF.
4. Lire `let sites_phase = self.sites_workspace.browser_presentation_phase();` et `let sites_phase_changed = sites_phase != self.last_browser_presentation_phase;` (`self.last_browser_presentation_phase = sites_phase;`).
5. **Snapshot & Push WebSocket immédiat sur changement de phase :**
   - Dans le bloc de rafraîchissement de `browser_snapshot` : forcer le recalcul dès que `screen_changed || project_changed || had_browser_commands || sites_phase_changed` !
   - Lorsque `sites_phase_changed` est vrai, diffuser immédiatement `self.bridge.hub().broadcast(&crate::ui_bridge::protocol::PushEvent::new("browser.state.updated", snapshot.clone()));` afin que `NavigatorWorkspace.svelte` retire son overlay de transition dès la frame suivante (< 16 ms).
6. **Composition Win32 unifiée dans `UiV2HostApp::tick(...)` :**
   - Calculer `sites_cutout` depuis `viewport_rect` et `pixels_per_point` (même formule que `hyperframes_cutout`).
   - Calculer `sites_mode = resolve_sites_slot_mode(browser_surface_active, viewport_request.overlay_occluding, sites_phase == "visible", host_cef_slot::parent_is_exposed(window), sites_cutout.is_some())`.
   - Choisir `cef_target` :
     - **Cas 1 (HyperFrames actif) :** `hyperframes_visible && self.hyperframes_workspace.is_ready_for_viewport() && hf_identity.is_some() && host_cef_slot::parent_is_exposed(window)` avec `(Some(hf_slot_hwnd), Some(cutout))` :
       - `self.sites_slot.hide_sync();` *(coupe Google en < 0,1 ms !)*
       - `self.hyperframes_slot.show_clipped_sync(cutout);`
       - `CefCompositorTarget::HostSlot { slot_hwnd: hf_slot_hwnd, cutout_in_parent: cutout }`
     - **Cas 2 (Sites actif & visible) :** sinon `self.hyperframes_slot.hide_sync();`, puis selon `sites_mode` :
       - `SitesSlotMode::VisibleClipped` avec `(Some(sites_slot_hwnd), Some(cutout))` :
         - `self.sites_slot.show_clipped_sync(cutout);`
         - `CefCompositorTarget::HostSlot { slot_hwnd: sites_slot_hwnd, cutout_in_parent: cutout }`
       - `SitesSlotMode::MaskedBehindWebview` :
         - `self.sites_slot.mask_behind_webview_sync();` *(garde `WS_VISIBLE` pour `browser-runtime`, 0 pixel affiché, 0 fuite !)*
         - `CefCompositorTarget::None`
       - `SitesSlotMode::Hidden` :
         - `self.sites_slot.hide_sync();`
         - `CefCompositorTarget::None`
   - Garder la cadence 60 Hz (`16 ms`) dans `compute_host_repaint_ms` quand `viewport_visible || hyperframes_visible || audio_playing || (browser_surface_active && sites_phase == "preparing")` afin que la transition `Preparing -> Visible` soit immédiate, tout en conservant `250 ms` / `500 ms` au repos.

---

## 4. Étape 4 — Fluidité de `NavigatorWorkspace.svelte` (`resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte`)

1. Lorsque `presentationPhase === 'visible'` ET `overlayHidden` est vrai (menu `SESSION` ou `Ctrl+K` ouvert au-dessus d'une page déjà prête) :
   - Le slot CEF est déjà masqué proprement derrière WebView2 via `mask_behind_webview_sync()`, et le conteneur `.browser-viewport-slot` affiche son fond sombre propre sans réinitialiser `phaseSinceMs` ni déclencher le spinner `Préparation de la vue du navigateur…`.
2. Vérifier que le clic sur un item de `selectSession(...)` ou `activatePage(...)` appelle bien `browser.closeTransientMenus()` immédiatement (déjà présent) et que `browser.svelte.ts` reçoit le push `browser.state.updated` instantané émis par Rust à l'étape 3.5.

---

## 5. Tests unitaires obligatoires

1. **`src/sites/flow_browser/presentation.rs::tests`** :
   - `requests_are_rate_limited` mis à jour sur `HIDDEN_REASSERT_INTERVAL` (`299 ms` false / `300 ms` true).
   - `preparing_phase_polls_at_sparse_cadence_until_window_expires` mis à jour sur `PREPARING_REASSERT_INTERVAL` (`599 ms` false / `600 ms` true).
2. **`src/ui_v2/mod.rs::tests`** (3 nouveaux tests) :
   - `sites_slot_mode_hides_synchronously_when_leaving_browser_or_minimized` : vérifie `SitesSlotMode::Hidden` dès que `browser_surface_active == false` ou `parent_exposed == false`.
   - `sites_slot_mode_masks_behind_webview_for_menus_and_preparing` : vérifie `SitesSlotMode::MaskedBehindWebview` quand `overlay_occluding == true` OU `presentation_visible == false` OU `has_cutout == false` (avec `browser_surface_active == true`).
   - `sites_slot_mode_shows_clipped_only_when_visible_and_unoccluded` : vérifie `SitesSlotMode::VisibleClipped` uniquement quand les 5 conditions sont réunies.

---

## 6. Portes de validation obligatoires (séquentielles — TOUTES à code retour 0)

Exécuter dans cet ordre exact et consigner toutes les sorties dans `native/track-content-desktop/docs/performance-evolution/LOT-P5-REPORT.md` :

1. **Contrôle fichiers protégés & tailles exactes :**
   - `Cargo.toml`, `Cargo.lock`, `build.rs`, `browser-runtime/`, `src/storage*`, `src/sites/flow_browser/embed.rs`, `scripts/bridge-watch.ps1` **intacts** sur la passe P5.
   - `src/ui_v2/host_cef_slot.rs` **< 13 000 o**, `src/ui_v2/mod.rs` **< 29 500 o**, `NavigatorWorkspace.svelte` **< 27 000 o**, **0 fichier `.rs` > 204 800 o**, **0 fichier UI v2 > 46 080 o**, **0 `#[allow(dead_code)]` ajouté**.
2. **Synchronisation UI v2 (`pnpm` obligatoire avant Cargo) :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
   *(0 erreur, chunk d'entrée JS toujours `< 250 Ko`, 0 chunk `>= 500 Ko`).*
3. **Clippy strict + Tests ciblés :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop flow_browser::presentation --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge::embedded_ui --jobs 2 -- --test-threads=1
   ```
4. **Porte Maintenance + Build binaire debug à jour :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
   ```
   *(Fermer toute instance ouverte de `track-content-desktop.exe` avant `cargo build` si le binaire est verrouillé, puis laisser le nouveau binaire prêt pour le test vidéo live.)*
