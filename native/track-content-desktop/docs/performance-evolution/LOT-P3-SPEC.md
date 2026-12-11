# LOT-P3-SPEC — Boucle Hôte Rust Événementielle (83 Hz → 4 Hz / 2 Hz au Repos, Réveil Instantané via `HostWakeup`)

- **Date :** 2026-12-11
- **Plan directeur :** `native/track-content-desktop/docs/performance-evolution/MASTER-PLAN.md`
- **Problèmes mesurés dans le code source :**
  1. `src/ui_v2/mod.rs` impose un réveil permanent toutes les **12 ms (83 Hz)** quand CEF est masqué (et 16 ms quand visible), même lorsque l'application est totalement inactive ou en arrière-plan.
  2. `src/ui_v2/agent_live.rs::poll()` reconstruit `build_live_state_snapshot(...)` (l. 86) et réécrit `bridge.set_agent_live_status(...)` (l. 94) **83 fois par seconde**, alors que `RuntimeActor` n'est interrogé que toutes les **250 ms** (`POLL_INTERVAL`).
  3. `src/ui_v2/mod.rs` crée et synchronise la fenêtre Win32 `HostCefSlot` dès le démarrage et à chaque tick, même lorsque HyperFrames Studio n'est jamais ouvert.
  4. `BridgeContext` ne possède pas de `HostWakeup` : le thread UI `tao` dépendait de la boucle à 12 ms pour réagir aux commandes fenêtre (`StartDrag`, `Minimize`, `Close`), navigateur CEF, HyperFrames, audio natif et `agent.live.ack`.
- **Rapport obligatoire à produire :** `native/track-content-desktop/docs/performance-evolution/LOT-P3-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/build.rs`
- `native/track-content-desktop/src/storage.rs` et `src/storage/*`
- Tout dossier `native/track-content-desktop/resources/ui-v2/` (déjà optimisé en P2)
- `native/track-content-desktop/src/ui_v2/cef_compositor.rs` *(conserver intact pour éviter toute régression Z-order Win32 ; la baisse de 83 Hz → 4 Hz / 2 Hz divise déjà son coût par 20×–40× tout en préservant l'appel immédiat sur transition d'écran)*

### Fichiers Rust à modifier (changements chirurgicaux uniquement — 11 fichiers)
1. `native/track-content-desktop/src/host_window.rs` *(contrat `HostWakeup::request_repaint_after` + 1 test unitaire)*
2. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(champ `host_wakeup` + `set_host_wakeup` / `notify_host_wakeup` + appel dans `handle_agent_live_ack`)*
3. `native/track-content-desktop/src/ui_bridge/mod.rs` *(méthode `attach_host_wakeup`, taille finale **<= 46 500 octets**)*
4. `native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs` *(appels `notify_host_wakeup` dans `handle_window_command`, `handle_set_screen`, `handle_set_studio_view`)*
5. `native/track-content-desktop/src/ui_bridge/handlers/projects_handlers.rs` *(appels `notify_host_wakeup` lors des mutations de `active_project_id`)*
6. `native/track-content-desktop/src/ui_bridge/handlers/browser_dispatch.rs` *(appel `notify_host_wakeup` sur toute méthode mutatrice `browser.*` hors `browser.state`)*
7. `native/track-content-desktop/src/ui_bridge/home.rs` *(appels `notify_host_wakeup` après les envois sur `context.browser_tx`)*
8. `native/track-content-desktop/src/ui_bridge/hyperframes.rs` *(appel `notify_host_wakeup` sur toute méthode mutatrice `hyperframes.*` hors `hyperframes.state`)*
9. `native/track-content-desktop/src/ui_bridge/studio_audio.rs` *(appel `notify_host_wakeup` dans `handle_audio_native_transport`)*
10. `native/track-content-desktop/src/ui_v2/native_audio_host.rs` *(retourner `bool` `is_playing` depuis `tick(...)` ou exposer `is_playing(&self) -> bool`)*
11. `native/track-content-desktop/src/ui_v2/agent_live.rs` *(calcul paresseux de `build_live_state_snapshot`, déduplication `set_agent_live_status`, `needs_fast_tick(&self) -> bool`, taille finale **< 35 840 octets**)*
12. `native/track-content-desktop/src/ui_v2/mod.rs` *(attachement `HostWakeup`, écoute `WindowEvent::Focused`, création paresseuse `HostCefSlot`, fonction pure `compute_host_repaint_ms(...)` + 3 tests unitaires, taille finale **< 25 600 octets**)*

### Garde-fous non négociables
- **Zéro `#[allow(dead_code)]`** ajouté.
- **Jamais d'appel à `EventLoopProxy::send_event` sous verrou `Mutex`** : toujours cloner l'`Option<HostWakeup>`, relâcher le verrou, puis appeler `wakeup.request_repaint()`.
- **Zéro fichier `.rs` > 204 800 octets (200 Ko)**.

---

## 1. Étape 1 — Contrat `HostWakeup` (`src/host_window.rs`)

1. Dans `HostWakeup::request_repaint_after(&self, delay: Duration)` :
   - Remplacer la garde `if delay.is_zero()` par :
     ```rust
     if delay <= Duration::from_millis(50) {
         self.request_repaint();
     }
     ```
   - Mettre à jour le commentaire pour documenter la nouvelle cadence adaptative (`16 ms` actif / `32 ms` ack / `250 ms` veille / `500 ms` arrière-plan) : tout appelant demandant un réveil rapide (`<= 50 ms`) déclenche immédiatement `HostUserEvent::Wakeup`, tandis que les délais lents (`>= 100 ms`) sont naturellement couverts par le tick de veille sans créer de thread timer.
2. Ajouter un test unitaire `host_wakeup_request_repaint_after_wakes_for_short_delays_only` dans `src/host_window.rs::tests` vérifiant qu'un callback compteur est incrémenté pour `0 ms` et `16 ms`, mais pas pour `250 ms` (ajouter un constructeur `#[cfg(test)] pub(crate) fn from_callback(cb: impl Fn() + Send + Sync + 'static) -> Self` si utile, sans code mort hors test).

---

## 2. Étape 2 — Câblage `HostWakeup` dans `UiBridgeServer` & `BridgeContext` (7 points de réveil)

### 2.1 `src/ui_bridge/handlers.rs` & `src/ui_bridge/mod.rs`
1. Dans `BridgeContext` (`src/ui_bridge/handlers.rs`) :
   - Ajouter le champ :
     ```rust
     pub(crate) host_wakeup: Mutex<Option<crate::host_window::HostWakeup>>,
     ```
     initialisé à `Mutex::new(None)` dans `BridgeContext::build(...)`.
   - Ajouter deux méthodes :
     ```rust
     pub(crate) fn set_host_wakeup(&self, wakeup: crate::host_window::HostWakeup) {
         *self
             .host_wakeup
             .lock()
             .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(wakeup);
     }

     pub(crate) fn notify_host_wakeup(&self) {
         let wakeup = self
             .host_wakeup
             .lock()
             .unwrap_or_else(std::sync::PoisonError::into_inner)
             .clone();
         if let Some(wakeup) = wakeup {
             wakeup.request_repaint();
         }
     }
     ```
   - Dans `handle_agent_live_ack` (l. 471) : après `context.ui_live_acks.lock()...insert(...)`, appeler `context.notify_host_wakeup();`.
2. Dans `UiBridgeServer` (`src/ui_bridge/mod.rs`) :
   - Ajouter :
     ```rust
     pub(crate) fn attach_host_wakeup(&self, wakeup: crate::host_window::HostWakeup) {
         self.context.set_host_wakeup(wakeup);
     }
     ```

### 2.2 Les 6 autres points d'appel exacts (zéro oubli)
1. **`src/ui_bridge/handlers/shell_handlers.rs` :**
   - `handle_window_command` : après `context.window_tx.send(command)...?;`, appeler `context.notify_host_wakeup();`.
   - `handle_set_screen` : juste après avoir relâché le verrou `context.session`, appeler `context.notify_host_wakeup();`.
   - `handle_set_studio_view` : juste après avoir relâché le verrou `context.session`, appeler `context.notify_host_wakeup();`.
2. **`src/ui_bridge/handlers/projects_handlers.rs` :**
   - Juste après chaque bloc qui modifie `state.active_project_id` / `session.active_project_id` (et après relâchement du verrou `Mutex`), appeler `context.notify_host_wakeup();`.
3. **`src/ui_bridge/handlers/browser_dispatch.rs` :**
   - Dans `dispatch(...)`, lorsque `method != "browser.state"` et que la méthode a été traitée (`result.is_ok()`), appeler `context.notify_host_wakeup();` en fin de fonction (couvre en un seul endroit `viewport.sync`, `surface.select`, `rail.toggle`, `dock_overlay.set`, `session.*`, `page.*`, `nav`, `bookmarks.*`, `close_retry`).
4. **`src/ui_bridge/home.rs` :**
   - Après chacun des envois `context.browser_tx.send(...)` (l. 352, 374, 382), appeler `context.notify_host_wakeup();`.
5. **`src/ui_bridge/hyperframes.rs` :**
   - Dans `dispatch(...)`, juste après `drop(state);`, si `method != "hyperframes.state"` et `result.is_ok()`, appeler `context.notify_host_wakeup();`.
6. **`src/ui_bridge/studio_audio.rs` :**
   - Dans `handle_audio_native_transport`, capturer le `Result`, relâcher le verrou `context.native_audio`, et si `Ok(...)`, appeler `context.notify_host_wakeup();`.

---

## 3. Étape 3 — Élimination du Snapshot 83 Hz dans `src/ui_v2/agent_live.rs` (< 35 840 octets)

1. Ajouter sur `AgentLiveBridge` :
   ```rust
   last_published_status: Option<(bool, u64, u64, usize, Option<String>)>,
   ```
   (initialisé à `None` dans `new()`).
2. Exposer :
   ```rust
   pub(super) fn needs_fast_tick(&self) -> bool {
       self.deferred_ui_request.is_some()
           || self.workspace.pending_completion.is_some()
           || self.workspace.pending_actor_decision.is_some()
   }
   ```
3. **Calcul paresseux de `build_live_state_snapshot(...)` dans `poll(...)` :**
   - Supprimer l'appel inconditionnel `let snapshot = build_live_state_snapshot(...);` en début de `poll(...)`.
   - Déclarer `let mut cached_snapshot: Option<Value> = None;`.
   - Dans `if should_poll && let Some(actor) = self.workspace.actor.as_ref()` :
     ```rust
     let snapshot = cached_snapshot.get_or_insert_with(|| {
         build_live_state_snapshot(bridge, sites, hyperframes, host_rect, pixels_per_point)
     });
     let _ = actor.poll(
         snapshot.clone(),
         self.workspace.blocks_agent_queue(),
         self.workspace.pending_completion.clone(),
     );
     self.last_poll_at = Some(Instant::now());
     ```
   - Dans le bras `RuntimeActorReply::Request { generation, request, expires_at_ms }` (l. 214) :
     ```rust
     let snapshot = cached_snapshot.get_or_insert_with(|| {
         build_live_state_snapshot(bridge, sites, hyperframes, host_rect, pixels_per_point)
     });
     let decision = execute_live_request(
         request,
         expires_at_ms,
         snapshot,
         ...
     );
     ```
   - *Bénéfice exact :* quand aucun `should_poll` (250 ms) ni `Request` n'est actif, **0 allocation JSON et 0 verrou `inspect` sur `agent_live::poll`**.
4. **Déduplication de `bridge.set_agent_live_status(...)` :**
   - Calculer le tuple d'état à la **fin** de `poll(...)` (après traitement des `replies`, pour refléter immédiatement les nouveaux messages/curseurs sans attendre le tick suivant) :
     ```rust
     let status_key = (
         self.workspace.actor.is_some(),
         self.workspace.actor_generation,
         self.workspace.cursor,
         self.workspace.messages.len(),
         self.workspace.error.clone(),
     );
     if self.last_published_status.as_ref() != Some(&status_key) {
         bridge.set_agent_live_status(json!({
             "running": status_key.0,
             "generation": status_key.1,
             "cursor": status_key.2,
             "messages_count": status_key.3,
             "error": status_key.4,
         }));
         self.last_published_status = Some(status_key);
     }
     ```

---

## 4. Étape 4 — Boucle Hôte Adaptative & `HostCefSlot` Paresseux (`src/ui_v2/mod.rs` + `native_audio_host.rs`)

### 4.1 `src/ui_v2/native_audio_host.rs`
- Modifier `pub(crate) fn tick(&mut self, wakeup: &HostWakeup, active_project_id: &str) -> bool` pour qu'il retourne `self.playing` (false si projet changé ou en pause, true si lecture native active). Aucune allocation ni verrou supplémentaire.

### 4.2 `src/ui_v2/mod.rs` (< 25 600 octets)
1. Ajouter la fonction pure testable :
   ```rust
   pub(crate) fn compute_host_repaint_ms(
       viewport_visible: bool,
       hyperframes_visible: bool,
       audio_playing: bool,
       agent_fast_tick: bool,
       window_focused: bool,
   ) -> u64 {
       if viewport_visible || hyperframes_visible || audio_playing {
           16
       } else if agent_fast_tick {
           32
       } else if window_focused {
           250
       } else {
           500
       }
   }
   ```
2. Dans `run(dev_url: Option<String>)` :
   - Juste après `let wakeup = HostWakeup::from_proxy(event_loop.create_proxy());`, appeler :
     `bridge.attach_host_wakeup(wakeup.clone());`
   - Dans `event_loop.run(...)`, ajouter le bras `WindowEvent::Focused(focused)` :
     ```rust
     Event::WindowEvent {
         event: WindowEvent::Focused(focused),
         ..
     } => {
         app.set_window_focused(focused);
         let (should_close, repaint_ms) = app.tick(&window, &wakeup);
         if should_close {
             *control_flow = ControlFlow::Exit;
         } else {
             *control_flow =
                 ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(repaint_ms));
         }
     }
     ```
3. Dans `UiV2HostApp` :
   - Ajouter le champ `window_focused: bool` (initialisé à `true` dans `new()`) et `fn set_window_focused(&mut self, focused: bool) { self.window_focused = focused; }`.
   - Capturer `let audio_playing = self.bridge.native_audio().lock().unwrap_or_else(std::sync::PoisonError::into_inner).tick(wakeup, &active_project_id);`.
   - **Création paresseuse de `self.hyperframes_slot` (sous `#[cfg(windows)]`) :**
     ```rust
     let need_hyperframes_slot = hyperframes_visible
         || active_screen == "hyperframes_studio"
         || self.hyperframes_workspace.is_ready_for_viewport();
     let slot_hwnd = if need_hyperframes_slot {
         let hwnd = self.hyperframes_slot.ensure_created(window);
         self.hyperframes_slot.sync_host_client_size(window);
         hwnd
     } else if self.hyperframes_slot.window_handle().is_some() {
         self.hyperframes_slot.hide_sync();
         None
     } else {
         None
     };
     ```
   - Déterminer l'état de visibilité/focus effectif :
     - Sous `#[cfg(windows)]` : `let effectively_focused = self.window_focused && host_cef_slot::parent_is_exposed(window);`
     - Sous `#[cfg(not(windows))]` : `let effectively_focused = self.window_focused;`
   - Remplacer l'ancien calcul `repaint_ms` (l. 366–371) par :
     ```rust
     let repaint_ms = compute_host_repaint_ms(
         viewport_visible,
         hyperframes_visible,
         audio_playing,
         self.agent_live.needs_fast_tick(),
         effectively_focused,
     );
     (false, repaint_ms)
     ```

---

## 5. Tests unitaires obligatoires (5 tests minimum)

1. **`src/host_window.rs::tests::host_wakeup_request_repaint_after_wakes_for_short_delays_only`** : vérifie le déclenchement sur `0 ms` et `16 ms`, et l'absence de déclenchement sur `250 ms`.
2. **`src/ui_v2/mod.rs::tests::host_repaint_interval_drops_to_idle_when_no_cef_or_audio_active`** : vérifie `250 ms` (focused), `500 ms` (unfocused) et `32 ms` (`agent_fast_tick == true`).
3. **`src/ui_v2/mod.rs::tests::host_repaint_interval_stays_60hz_when_cef_or_audio_active`** : vérifie `16 ms` dès que `viewport_visible`, `hyperframes_visible` ou `audio_playing` est vrai (même si `window_focused == false`).
4. **`src/ui_v2/mod.rs::tests::bridge_commands_trigger_host_wakeup_immediately`** : attache un `HostWakeup` compteur sur `BridgeContext`, exécute via `ui_bridge::handlers::dispatch` au moins :
   - `window.command` (`start_drag`)
   - `navigation.set_screen` (`settings`)
   - `browser.rail.toggle`
   - `hyperframes.reload`
   - `agent.live.ack`
   et vérifie que le compteur a bien été incrémenté de **5** (et reste à 5 sur une lecture `browser.state` / `hyperframes.state`).
5. **`src/ui_v2/agent_live_tests.rs`** (ou `agent_live.rs::tests`) : vérifier que `needs_fast_tick()` vaut `false` au repos et `true` dès qu'un `deferred_ui_request` ou `pending_completion` est présent.

---

## 6. Portes de validation obligatoires (séquentielles — TOUTES à code retour 0)

Exécuter dans cet ordre exact et consigner toutes les sorties exactes dans `native/track-content-desktop/docs/performance-evolution/LOT-P3-REPORT.md` :

1. **Contrôle fichiers protégés & tailles exactes :**
   - `Cargo.toml`, `Cargo.lock`, `build.rs`, `src/storage*`, `resources/ui-v2/*`, `src/ui_v2/cef_compositor.rs` **intacts** (`git diff --name-only` sur la passe P3).
   - `src/ui_v2/mod.rs` **< 25 600 o**, `src/ui_v2/agent_live.rs` **< 35 840 o**, `src/ui_bridge/mod.rs` **<= 46 500 o**, **0 fichier `.rs` > 204 800 o**, **0 fichier UI v2 > 46 080 o**.
2. **Compilation & Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
   *(code 0, 0 warning, 0 `#[allow(dead_code)]` ajouté).*
3. **Tests ciblés + suite complète :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop host_window --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- --test-threads=1
   ```
4. **Porte Qualité Unifiée (clôture du cycle P1 + P2 + P3) & Baseline Perf :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Capture-PerfBaseline.ps1 -Samples 3 -IntervalSeconds 2
   ```
   *(**BLOQUANT :** Porte Qualité **6/6 PASS** avec `FAIL: 0, WARN: 0`, rapport `maintenance-gate-report.md` et `perf-baseline.json` synchronisés sur Drive).*
