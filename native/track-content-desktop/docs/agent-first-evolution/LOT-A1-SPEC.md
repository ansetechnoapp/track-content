# LOT-A1-SPEC — Cœur Agent-First temps réel, `desktop.inspect` & Moteur Audio/Mesure natif dans UI v2

Date : 2026-12-09  
Dépendances : **Lot E2 Validé** (`LOT-E2-REPORT.md` — 0 dépendance `egui`/`eframe`, hôte natif `tao`)  
Objectif : **Fermer définitivement la boucle Agent-First dans UI v2** en raccordant `agent_runtime::RuntimeActor`, la notification temps réel CLI → SQLite → WebSocket, l'inspection rapide `desktop inspect` / `desktop.inspect`, et le moteur audio/mesure natif (`NativePlaybackEngine` / `metering.rs`) directement dans `UiV2HostApp` et `UiBridgeServer` — tout en supprimant les **3 dernières annotations temporaires `// LOT-A1`** sans laisser aucun code mort.

---

## 1. Périmètre exact et inventaire des fichiers

### Nouveaux fichiers Rust à créer (modularité stricte, chaque module < 25 Ko)
1. **`native/track-content-desktop/src/ui_v2/agent_live.rs`** : pont entre `UiV2HostApp` (`tao`) et `crate::agent_runtime::RuntimeActor` (construction du snapshot live compatible `agent-control/core.mjs`, exécution des `contract::Command` dans UI v2, diffusion d'événements `EventHub`, fermeture propre de session sur `CloseRequested`).
2. **`native/track-content-desktop/src/ui_v2/native_audio_host.rs`** : hôte thread-safe (`SharedNativeAudioHost`) embarquant `crate::editing_studio::native_playback::NativePlaybackEngine`, exposant les réglages monitoring (`mono`, `dim`, `listenLevel`, `listenMuted`), la lecture de la mesure live (`AudioMeterReadout`) et les commandes de transport natif.
3. **`native/track-content-desktop/src/ui_bridge/cli_notify.rs`** : notification best-effort ultra-rapide (timeout TCP 150 ms) depuis tout processus CLI vers `POST /api/internal/notify` du `UiBridgeServer` ouvert (lu depuis `Desktop/ui-v2-session.json`) pour rafraîchir instantanément la fenêtre UI v2 ouverte après une écriture SQLite.

### Fichiers existants à modifier
1. **`native/track-content-desktop/src/desktop_main.rs`** : retirer `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring` au-dessus de `mod agent_runtime;`.
2. **`native/track-content-desktop/src/editing_studio/mod.rs`** : retirer `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring` au-dessus de `mod native_playback;` et ré-exporter `pub(crate) use native_playback::{AudioMeterReadout, NativePlaybackEngine};`.
3. **`native/track-content-desktop/src/editing_studio/native_playback/mod.rs`** et **`engine.rs`** : retirer `#[allow(unused_imports)] // LOT-A1: pending UiV2HostApp wiring`, nettoyer ou passer en `#[cfg(test)]` les méthodes privées/publiques devenues inutilisées hors tests (`sync_review`, `sync_reference_file`, `set_review_actual_size`, etc., sans jamais supprimer le cœur audio, `metering.rs`, `clock.rs`, `motion_cache.rs` ni aucun test unitaire).
4. **`native/track-content-desktop/src/agent_runtime/mod.rs`** & **`contract.rs`** : nettoyer / passer en `#[cfg(test)]` les seuls symboles `SnapshotSaveWorker` / `SnapshotControl` s'ils ne sont utilisés que par `agent_runtime/tests.rs` (0 `#[allow(dead_code)]`), et ajouter `"desktop inspect"` dans `contract::capabilities()`.
5. **`native/track-content-desktop/src/agent_cli/desktop.rs`** : ajouter la sous-commande **`desktop inspect`** (< 50 ms, lecture seule).
6. **`native/track-content-desktop/agent-control.mjs`** : ajouter la commande **`inspect`** (`desktop inspect`) et la documenter dans `help`.
7. **`native/track-content-desktop/src/editing_studio/composition_store.rs`** : après `tx.commit()?` dans `save_composition_with_transaction` et `delete_composition_inner`, appeler `crate::ui_bridge::cli_notify::notify_composition_changed(...)` (non bloquant, silencieux hors session UI v2, désactivé sous `#[cfg(test)]`).
8. **`native/track-content-desktop/src/ui_bridge/mod.rs`** :
   - Exposer `pub fn context(&self) -> Arc<BridgeContext>`, `pub fn hub(&self) -> Arc<EventHub>`, `pub fn active_studio_view(&self) -> String`, `pub fn session_snapshot(&self) -> BridgeSessionSnapshot` et `pub fn native_audio(&self) -> SharedNativeAudioHost`.
   - Ajouter la route HTTP authentifiée **`POST /api/internal/notify`** (vérifie `X-Ui-Token == expected_token`, limite 64 Ko, recharge la composition en lecture seule si `event == "studio.composition.updated"` et diffuse sur `EventHub`).
9. **`native/track-content-desktop/src/ui_bridge/handlers.rs`**, **`handlers/shell_handlers.rs`**, **`handlers/studio_dispatch.rs`** et **`studio_audio.rs`** :
   - Ajouter la méthode RPC **`desktop.inspect`** (déléguée à `shell_handlers::handle_desktop_inspect(context)`).
   - Connecter **`studio.audio.monitor`**, **`studio.audio.meter`** et le nouveau RPC **`studio.audio.native_transport`** à `context.native_audio` (`SharedNativeAudioHost`).
   - Ajouter dans `BridgeContext` le champ `pub agent_live_status: Arc<Mutex<serde_json::Value>>` (alimenté par `UiV2HostApp` et exposé par `desktop.inspect` et `system.diagnostics`).
10. **`native/track-content-desktop/src/ui_v2/mod.rs`** :
    - Instancier `AgentLiveBridge` (`agent_live.rs`) et le rattacher à `tick()` et `shutdown_surfaces()`.
    - Synchroniser `SharedNativeAudioHost` avec le `HostWakeup` et le projet actif dans `tick()`.
11. **`native/track-content-desktop/docs/ARCHITECTURE.md`** : documenter `src/ui_v2/agent_live.rs`, `src/ui_v2/native_audio_host.rs` et `src/ui_bridge/cli_notify.rs`.

### Hors périmètre de A1 (NE PAS toucher ici)
- **Ne pas modifier `Cargo.toml`** (0 nouvelle dépendance — `rusqlite`, `serde_json`, `tungstenite`, `cpal`, `tao`, `wry` suffisent à 100 %).
- **Ne pas modifier `resources/ui-v2/src/`** (aucune refonte UI Svelte dans A1 ; les améliorations UI Shell/Copilote viennent aux Lots S1 et S2). Le frontend UI v2 consomme déjà `studio.composition.updated`, `navigation.changed`, `project.changed`, `settings.changed`, `layout.changed`, `studio.audio.meter` et `studio.audio.monitor` !

---

## 2. Étape 1 — Raccordement live `agent_runtime::RuntimeActor` (`src/ui_v2/agent_live.rs`)

### 2.1 Cycle de vie sans blocage sur le thread UI `tao`
Créer `src/ui_v2/agent_live.rs` contenant `pub(super) struct AgentLiveBridge` :
- Champs :
  - `workspace: crate::agent_runtime::Workspace`
  - `poll_interval: Duration` (250 ms)
  - `last_state_hash: u64` (ou comparaison `Value` pour poll immédiat quand l'état change)
- `AgentLiveBridge::new()` : appelle `RuntimeActor::spawn(1)`, stocke l'acteur dans `workspace.actor` (`actor_generation = 1`). En cas d'échec, mémorise `workspace.error` et planifie `workspace.actor_retry_at = Some(Instant::now() + Duration::from_secs(5))`.
- `AgentLiveBridge::poll(&mut self, bridge: &UiBridgeServer, sites: &mut crate::sites::Workspace, hyperframes: &mut crate::hyperframes_studio::Workspace, host_rect: HostRect, pixels_per_point: f32, wakeup: &HostWakeup)` :
  1. Si `actor.is_none()` et `actor_retry_at` est atteint : relancer `RuntimeActor::spawn(actor_generation + 1)`.
  2. Construire le snapshot live `build_live_state_snapshot(...)` (voir 2.2) et mettre à jour `bridge.set_agent_live_status(...)` (session ouverte/erreur/generation/messages_count/last_cursor).
  3. Si `last_poll.is_none_or(|t| t.elapsed() >= Duration::from_millis(250))` ou s'il y a un `pending_completion` :
     - Appeler `actor.poll(snapshot, workspace.blocks_agent_queue(), workspace.pending_completion.clone())`.
  4. Drainer `while let Ok(reply) = actor.try_recv()` :
     - `Ready { generation, messages, warning }` : vérifier `generation == workspace.actor_generation`, mettre à jour `workspace.messages`, `workspace.error = warning`.
     - `Updated { generation, cursor, messages }` : mettre à jour `workspace.cursor = cursor`; si `Some(msgs)` = `messages`, mettre à jour `workspace.messages` et diffuser `PushEvent::new("agent.messages.updated", json!({ "messages": msgs }))` sur `bridge.hub()`.
     - `CompletionPersisted { request_id, .. }` : appeler `workspace.acknowledge_completion(&request_id)`.
     - `CompletionRetrying { error, .. }` | `Error { error, .. }` : enregistrer `workspace.error = Some(error)`.
     - `StartupFailed { generation, error }` : si même génération, passer `workspace.actor = None`, `workspace.error = Some(error)`, `workspace.actor_retry_at = Some(Instant::now() + Duration::from_secs(5))`.
     - `Stopped { .. }` : marquer `workspace.actor_shutdown_state = RuntimeActorShutdownState::Complete`.
     - `Request { generation, request, expires_at_ms }` : si `generation == workspace.actor_generation`, exécuter immédiatement `execute_live_request(request, expires_at_ms, bridge, sites, hyperframes, wakeup)` et envoyer le résultat via `actor.decide(decision)` (en cas de canal plein, mettre dans `workspace.pending_actor_decision` et retenter au tick suivant).
- `AgentLiveBridge::shutdown(&mut self)` (appelé depuis `UiV2HostApp::shutdown_surfaces()`) :
  - Utiliser `workspace.actor_shutdown_state.prepare_close(workspace.actor.is_some())`.
  - Si un acteur tourne, appeler `actor.try_shutdown()` (avec mini boucle d'attente bornée à **500 ms max**, pas de blocage infini) pour attendre `RuntimeActorReply::Stopped` afin que `desktop_agent_sessions.active = 0` et l'événement `session.closed` soient persistés proprement avant la sortie du processus.

### 2.2 Format exact du snapshot live (compatibilité stricte `agent-control/core.mjs`)
Le JSON publié à chaque `actor.poll(snapshot, ...)` **DOIT** contenir au minimum :
```json
{
  "live_contract_revision": 1,
  "ui_host": "ui_v2_tao",
  "destination": "editing-studio",
  "screen": "editing_studio",
  "studio_view": "montage_video",
  "project_id": "<active_project_id ou null>",
  "folder_id": "<active_folder_id>",
  "project_title": "<active_project_title>",
  "bridge_port": 54321,
  "viewport": [1360.0, 860.0, 1.0],
  "studio": {
    "active_view": "montage_video",
    "project_id": "<active_project_id ou null>",
    "composition_id": "<composition_id actif ou null>"
  },
  "browser": { "...": "résumé sites_workspace.browser_snapshot()" },
  "hyperframes": { "...": "hyperframes_workspace.snapshot()" }
}
```
> **Vérification critique :** `agent-control/core.mjs::selectSession` vérifie `session.state.live_contract_revision === 1`, `submit()` vérifie `session.state.studio` pour `studio_reveal`, et `withExpectedProjectContext()` vérifie `Object.prototype.hasOwnProperty.call(sessionState, 'project_id')`.

### 2.3 Exécution des commandes `contract::Command` dans UI v2
Avant d'exécuter une `Request` :
1. Vérifier expiration : si `crate::agent_runtime::store::now_ms() > expires_at_ms`, retourner `Err("Commande Desktop expirée avant son traitement.".to_owned())`.
2. Vérifier `expected_project_id` : si `Some(expected)` est fourni et `expected != current_project_id` (en normalisant `""` et `None`), retourner `Err("Le projet actif a changé avant exécution de la commande.".to_owned())`.
3. Dispatcher chaque `Command` sans jamais paniquer :
   - **`Command::Navigate { destination }`** : mapper `destination` → `screen` UI v2 :
     - `"home"` | `"history"` -> `"home"`
     - `"sites"` | `"browser"` -> `"browser"`
     - `"scripts"` | `"agent-scripts"` -> `"agent_scripts"`
     - `"settings"` -> `"settings"`
     - `"editing-studio"` | `"editing_studio"` -> `"editing_studio"`
     - `"hyperframes-studio"` | `"hyperframes_studio"` -> `"hyperframes_studio"`
     - `"motion"` | `"module:motion"` -> `"motion"`
     - `"production"` -> `"production"`
     - `"projects"` | `"project-media"` -> `"projects"`
     - `"import"` -> `"import"`
     - `"dossier"` -> ouvrir l'onglet `"dossier"` du WorkPanel via push `agent.work_panel.command`
     Appeler le même dispatcher interne `ui_bridge::handlers::dispatch` (`navigation.set_screen`) et diffuser tous les `PushEvent` sur `bridge.hub()`.
   - **`Command::SelectProject { project_id }`** : déléguer à `ui_bridge::handlers::dispatch` (`projects.activate`) + diffuser les `PushEvent` sur `bridge.hub()`.
   - **`Command::StudioReveal { project_id, view }`** :
     - Activer `project_id` si différent (`projects.activate`), naviguer vers `"editing_studio"` (`navigation.set_screen`), puis mapper `view` vers l'ID UI v2 (`design`|`frame` → `"frame_review"`, `video` → `"video_review"`, `montage_video` → `"montage_video"`, `comparison`|`comparaison`|`references` → `"reference_comparison"`, `timeline` → `"timeline"`, `text`|`text_audio`|`text_audio_workbench` → `"text_audio_workshop"`, `audio`|`audio_workbench`|`audio_workshop` → `"audio_workshop"`, `script_visuals` → `"script_visuals"`, `rhythm` → `"rhythm"`, `code_artefacts` → `"code_artefacts"`) via `navigation.set_studio_view`, et diffuser tous les `PushEvent` sur `bridge.hub()`.
   - **`Command::Panel { tab }`** : diffuser `PushEvent::new("agent.work_panel.command", json!({ "action": "open_tab", "tab": tab }))` et retourner `Ok(json!({ "disposition": "applied", "tab": tab }))`.
   - **`Command::WorkPanelControl { operation }`** : diffuser `PushEvent::new("agent.work_panel.command", serde_json::to_value(&operation)...)` et retourner `Ok(json!({ "disposition": "applied" }))`.
   - **`Command::ShellPreferences { preferences }`** : appliquer les champs présents via `settings.update` / `layout.update` de `ui_bridge::handlers::dispatch` et diffuser les `PushEvent`.
   - **`Command::BrowserNavigate { url }`** : passer à l'écran `"browser"` si nécessaire + appeler `sites.execute_browser_ui_command(wakeup, BrowserUiCommand::Navigate { url })`.
   - **`Command::BrowserNavigateInSession { url, browser_session_id }`** : basculer sur `browser_session_id` puis naviguer via `sites.execute_browser_ui_command`.
   - **`Command::BrowserMode { controlled }`** : appliquer le mode contrôlé/manuel dans `sites` (via `BrowserUiCommand` ou méthode dédiée sur `sites::Workspace`).
   - **`Command::BrowserControl { operation }`** : traduire les variantes (`NewTab`, `ActivateTab`, `CloseTab`, `Navigation`, `CreateSession`, `RenameSession`, `SwitchSession`, `FocusAddress`, `EnsureBookmarkFolder`) en commandes `sites` existantes.
   - **`Command::StudioChronology { project_id, operation }`** : déléguer directement aux handlers `studio.composition.*` existants dans `ui_bridge` (Select / Create / Rename / Duplicate / SetPrimary / Delete) et diffuser `studio.composition.updated`.
   - **`Command::StudioTimeline { .. }`**, **`Command::StudioTimelineAction { .. }`**, **`Command::StudioPanels { .. }`** : diffuser `PushEvent::new("agent.studio.control", ...)` vers la fenêtre UI v2 ouverte et retourner `Ok(json!({ "disposition": "dispatched_to_ui_v2" }))`.
   - **`Command::Message { text, project_id, links, reveal }`** : construire le payload `agent.message` (`message_id`, `agent_id`, `text`, `project_id`, `links`), le passer dans `UiDecision::Completed { event: Some(("agent.message".into(), payload.clone())), ... }` ET diffuser `PushEvent::new("agent.message", payload)` (plus ouverture du panneau Copilote si `reveal`).
   - **`Command::Refresh`** : diffuser `PushEvent::new("app.refresh_requested", json!({ "source": "agent_runtime" }))` et retourner le snapshot live courant.
   - **`Command::Snapshot`** : retourner `Ok(json!({ "mode": "ui_v2_structured_state", "state": live_snapshot }))`.
   - **Commandes non applicables en mode headless / WebView2 (`Command::Input`, etc.) ou commandes métier spécialisées non câblées en live :** retourner une erreur claire en français (ex. pour `Command::Input` : `"Les entrées synthétiques par coordonnées egui ont été supprimées ; utilisez les commandes structurées desktop ou CDP."` ; pour les autres, indiquer la commande CLI/RPC équivalente) sans jamais paniquer ni bloquer la file FIFO.

---

## 3. Étape 2 — `desktop inspect` (CLI + RPC `desktop.inspect` < 50 ms)

### 3.1 RPC `desktop.inspect` (`src/ui_bridge/handlers/shell_handlers.rs` + `handlers.rs`)
- Routage dans `src/ui_bridge/handlers.rs` : `"desktop.inspect" => shell_handlers::handle_desktop_inspect(context),`
- Retourne en **< 10 ms** (0 écriture SQLite, lecture mémoire + requête lecture seule légère pour la révision de la composition active) :
  ```json
  {
    "schema_version": 1,
    "ui_host": "ui_v2_tao",
    "pid": 12345,
    "bridge_port": 54321,
    "active_screen": "editing_studio",
    "active_studio_view": "montage_video",
    "active_project": {
      "project_id": "...",
      "folder_id": "...",
      "title": "...",
      "draft_id": "..."
    },
    "active_composition": {
      "composition_id": "...",
      "name": "...",
      "revision": 12,
      "duration_us": 45000000,
      "track_count": 4,
      "clip_count": 18
    },
    "agent_runtime": { "...": "snapshot agent_live_status" },
    "native_audio": { "...": "snapshot SharedNativeAudioHost (available, monitor, meter)" },
    "browser": { "mode": "...", "visible": false },
    "hyperframes": { "statusBadge": "..." }
  }
  ```

### 3.2 CLI `desktop inspect` (`src/agent_cli/desktop.rs` + `agent-control.mjs`)
- Dans `src/agent_cli/desktop.rs` : ajouter la branche `[action] if action == "inspect" => inspect()`.
- `inspect()` lit :
  1. `Store::open()?.status()?` (sessions live actives dans SQLite),
  2. `Desktop/ui-v2-session.json` (si présent) — et si un `UiBridgeServer` local répond sur `POST http://127.0.0.1:<port>/api/rpc` avec `method: "desktop.inspect"` (timeout court **150 ms**, en-tête `X-Ui-Token`), fusionne directement le rapport live ultra-frais !
  3. Sinon (fenêtre fermée / mode headless), retourne immédiatement en **< 30 ms** l'état SQLite (`running: false`, `ui_host: "headless"`, `active_project_id` lu depuis `app_settings`, résumé de ses compositions, `sessions: []`).
- Dans `src/agent_runtime/contract.rs` : ajouter `"desktop inspect"` dans `capabilities()["commands"]`.
- Dans `native/track-content-desktop/agent-control.mjs` : ajouter `case 'inspect': if (values.length) break; return native(executable, ['desktop', 'inspect']);` et lister `'inspect'` dans `help`.

---

## 4. Étape 3 — Notification temps réel CLI → `UiBridgeServer` → WebSocket (`src/ui_bridge/cli_notify.rs`)

Objectif : quand un agent IA exécute une commande CLI (`editing-studio timeline edit`, `quiz apply`, `template apply`, `text-audio`, etc.) qui modifie une composition dans SQLite, la fenêtre UI v2 ouverte reçoit automatiquement `studio.composition.updated` en temps réel sans rechargement manuel.

### 4.1 Module `src/ui_bridge/cli_notify.rs`
- Fonction `pub(crate) fn notify_composition_changed(project_id: &str, composition_id: &str, revision: u64, deleted: bool)` :
  - Sous `#[cfg(test)]` : **no-op immédiat** (ne jamais perturber ni ralentir les 1 272+ tests unitaires !).
  - En exécution normale :
    1. Lire `crate::desktop_data::root()?.join("ui-v2-session.json")` (`port`, `token`, `pid`). Si absent ou illisible → retour silencieux immédiat.
    2. Ignorer si `pid == std::process::id()` (si la mutation vient déjà du processus UI v2 lui-même, `ui_bridge` diffuse déjà l'événement directement sur `EventHub`, ce qui évite tout doublon !).
    3. Envoyer un `POST /api/internal/notify` sur `127.0.0.1:<port>` via `std::net::TcpStream::connect_timeout(..., Duration::from_millis(100))` avec `read_timeout`/`write_timeout` de `150 ms`, en-tête `X-Ui-Token: <token>`, corps JSON :
       ```json
       {
         "event": "studio.composition.updated",
         "projectId": "<project_id>",
         "compositionId": "<composition_id>",
         "revision": 42,
         "deleted": false,
         "source": "cli"
       }
       ```
    4. Ignorer silencieusement toute erreur réseau (ex. session obsolète après crash). **Ne jamais faire échouer une commande CLI à cause de la notification.**

### 4.2 Endpoint serveur `POST /api/internal/notify` (`src/ui_bridge/mod.rs`)
- Vérifie strictement `header_token == expected_token` (sinon `403 Forbidden`).
- Vérifie `content_length <= 64 * 1024` (sinon `413 Payload Too Large`).
- Parse le JSON :
  - Si `event == "studio.composition.updated"` et `!deleted` et `projectId` + `compositionId` non vides :
    - Ouvre `StudioStore::open()` en lecture seule, charge la composition exacte (`composition_id`), et diffuse sur `hub` :
      `PushEvent::new("studio.composition.updated", json!({ "projectId": project_id, "composition": composition, "source": "cli" }))`.
  - Si `deleted == true` ou autre événement (`projects.updated`, `agent.activity`) :
    - Diffuse `PushEvent::new(event_name, payload)` sur `hub`.
- Répond `200 OK` avec `{"ok":true}`.

### 4.3 Branchement dans `src/editing_studio/composition_store.rs`
- Dans `save_composition_with_transaction` : juste après `tx.commit()?;`, appeler :
  `crate::ui_bridge::cli_notify::notify_composition_changed(&saved.project_id, &saved.composition_id, saved.revision, false);`
- Dans `delete_composition_inner` : juste après `tx.commit()?;`, appeler :
  `crate::ui_bridge::cli_notify::notify_composition_changed(project_id, composition_id, 0, true);`

---

## 5. Étape 4 — Hébergement du moteur Audio/Mesure natif dans UI v2 (`src/ui_v2/native_audio_host.rs`) & Retrait des 3 annotations `// LOT-A1`

### 5.1 Module `src/ui_v2/native_audio_host.rs`
Créer `SharedNativeAudioHost = Arc<Mutex<NativeAudioHost>>` :
- `NativeAudioHost` encapsule :
  - `engine: crate::editing_studio::native_playback::NativePlaybackEngine`
  - `active_project_id: String`
  - `active_composition_id: Option<String>`
  - `playing: bool`
  - `playhead_us: i64`
  - `seek_generation: u64`
- Méthodes exposées :
  - `set_monitor(&mut self, mono: Option<bool>, dim: Option<bool>, listen_level: Option<f32>, listen_muted: Option<bool>) -> Value` : appelle directement `engine.set_monitor_mono`, `engine.set_monitor_dim`, `engine.set_master_volume`, `engine.set_master_muted` et retourne le snapshot de monitoring à jour.
  - `monitor_snapshot(&self) -> Value` : lit `engine.monitor_mono_enabled()`, `engine.monitor_dim_enabled()`, `engine.master_volume()`, `engine.master_muted()`, `meter_available`.
  - `meter_snapshot(&self) -> Value` : appelle `engine.meter_readout()` (`AudioMeterReadout`) et retourne :
    - Quand `AudioMeterReadout::Measured { .. }` : `{ "available": true, "source": "native-cpal", "momentaryLufs": ..., "shortTermLufs": ..., "integratedLufs": ..., "truePeakDbtp": ..., "clipping": ..., "monitor": ... }`.
    - Quand `AudioMeterReadout::Unavailable` : `{ "available": false, "source": "preview-web-audio", "reason": "native_engine_idle", "notice": "Moteur audio natif en veille : les mesures basculent automatiquement sur Web Audio pendant l'aperçu navigateur.", "monitor": ... }`.
  - `apply_transport(&mut self, project_id: &str, action: &str, composition_id: Option<&str>, playhead_us: Option<i64>) -> Result<Value, String>` :
    - `"play"` / `"pause"` / `"seek"` / `"stop"` / `"clear"` (appelle `set_position`, `pause_at_current_time`, `clear_active_media` sur `engine`, met à jour `playing` / `playhead_us` / `seek_generation`).
  - `tick(&mut self, wakeup: &HostWakeup, active_project_id: &str)` :
    - Si `active_project_id != self.active_project_id` : appelle `engine.clear_active_media()` et met à jour `self.active_project_id`.
    - Si `self.playing` et `active_composition_id` est défini : synchronise via `engine.sync_composition(wakeup, ffmpeg_path, &composition, ...)` (avec chargement composition mis en cache par `(composition_id, revision)` pour ne pas relire SQLite 60×/s !).

### 5.2 Connexion dans `src/ui_bridge/studio_audio.rs`, `handlers.rs` & `studio_dispatch.rs`
- Dans `BridgeContext` (`src/ui_bridge/handlers.rs`) : ajouter `pub native_audio: SharedNativeAudioHost`.
- Dans `src/ui_bridge/studio_audio.rs` :
  - `monitor_snapshot` & `handle_audio_monitor` synchronisent désormais `context.native_audio` (`set_monitor`) !
  - `handle_audio_meter` appelle `context.native_audio.lock()...meter_snapshot()` (fin du commentaire obsolète *"Le processus `--ui=v2` n'héberge aucun moteur de lecture natif"*).
  - Ajouter `pub fn handle_audio_native_transport(context: &BridgeContext, project_id: &str, params: &Value) -> RpcResult` routé sur `"studio.audio.native_transport"` dans `studio_dispatch.rs`.

### 5.3 Retrait définitif des 3 annotations temporaires `// LOT-A1` (Zéro `#[allow(dead_code)]` orphelin)
1. **Retirer** `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring` de `src/desktop_main.rs:3`.
2. **Retirer** `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring` de `src/editing_studio/mod.rs:20`.
3. **Retirer** `#[allow(unused_imports)] // LOT-A1: pending UiV2HostApp wiring` de `src/editing_studio/native_playback/mod.rs:12`.
4. **Propreté Rust stricte (0 warning Clippy, 0 `#[allow(dead_code)]` ajouté) :**
   - Si des symboles historiques de `agent_runtime/mod.rs` (ex. `SnapshotControl`, `SnapshotSaveWorker`, `SnapshotWorkerResult`, `SnapshotWorkerOutcome`, `pending_input`, `pending_snapshot`, `snapshot_worker`, `snapshot_warning`, `frame_serial`, `injected_this_frame`, `input_started`, `viewport`, `snapshot_in_flight`) ne sont utilisés que par `agent_runtime/tests.rs` : les annoter `#[cfg(test)]` (et retirer les champs inutilisés en production) plutôt que de mettre `#[allow(dead_code)]` ou supprimer les tests.
   - Si des méthodes historiques de `native_playback/engine.rs` (ex. `sync_review`, `sync_reference_file`, `sync_single_video_file`, `set_review_actual_size`, `capture_composition_frame_png`, `cached_motion_covers`, `motion_cache_status`, `error`) ne sont appelées que par des tests ou plus du tout : les passer en `#[cfg(test)]` si testées, ou les retirer proprement si inutilisées (en conservant 100 % des tests unitaires existants et l'intégralité de `clock.rs`, `audio.rs`, `metering.rs`, `video.rs`, `motion_cache.rs`).

---

## 6. Tests unitaires obligatoires à ajouter dans le Lot A1

1. **`src/ui_v2/agent_live.rs` (`#[cfg(test)]`) :**
   - `live_state_snapshot_satisfies_agent_control_contract` : vérifie `live_contract_revision == 1`, `project_id` présent (null ou string), `studio` présent, `destination` canonique.
   - `destination_and_studio_view_mapping_covers_all_canonical_aliases` : vérifie le mapping de toutes les destinations et vues Studio (`design`/`frame` -> `frame_review`, `text_audio_workbench` -> `text_audio_workshop`, etc.).
   - `navigate_and_message_commands_emit_push_events_and_complete` : teste l'exécution en mémoire de `Command::Navigate` et `Command::Message` via un `UiBridgeServer::start_ephemeral()` / `BridgeContext` + `EventHub`.
2. **`src/ui_bridge/mod.rs` ou `cli_notify.rs` (`#[cfg(test)]`) :**
   - `internal_notify_rejects_missing_token_and_broadcasts_valid_event` : vérifie que `POST /api/internal/notify` retourne `403 Forbidden` sans jeton valide, et retourne `200 OK` + diffuse le `PushEvent` sur `EventHub` avec le jeton valide.
3. **`src/ui_bridge/mod.rs` (`#[cfg(test)]`) :**
   - `desktop_inspect_rpc_returns_structured_host_state` : vérifie `desktop.inspect` via `handlers::dispatch` (`schema_version == 1`, `ui_host == "ui_v2_tao"`, `bridge_port`, `active_screen`, `native_audio`).
4. **`src/ui_v2/native_audio_host.rs` (`#[cfg(test)]`) :**
   - `native_audio_host_updates_monitor_and_reports_honest_meter_when_idle` : vérifie que `set_monitor` met à jour `mono`, `dim`, `listenLevel`, `listenMuted` et que `meter_snapshot` retourne `available: false` (jamais `-120`) tant qu'aucune sortie audio active n'a mesuré de signal.

---

## 7. Portes de validation bloquantes (à exécuter séquentiellement — NE JAMAIS paralléliser Cargo)

1. **Zéro annotation `// LOT-A1` restante :**
   - `rg -n "LOT-A1" native/track-content-desktop/src` -> **0 occurrence**.
2. **Zéro `Cargo.toml` modifié / zéro `egui` :**
   - `rg -n "eframe|egui|egui_extras" native/track-content-desktop/Cargo.toml native/track-content-desktop/src native/track-content-desktop/tests` -> **0 occurrence** d'import/dépendance.
3. **Compilation complète :**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0 (0 erreur)**.
4. **Clippy strict :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **code 0 (0 warning)**.
5. **Suite complète des tests unitaires :**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0 (100 % PASS, incluant tous les nouveaux tests A1)**.
6. **Contrôle CLI `desktop inspect` & `agent-control.mjs help` :**
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- desktop inspect` -> retourne un JSON valide `schema_version: 1` en **< 200 ms** (après build).
   - `node native/track-content-desktop/agent-control.mjs help` -> liste `inspect` et code retour **0**.
7. **Rapport obligatoire :** créer `native/track-content-desktop/docs/agent-first-evolution/LOT-A1-REPORT.md` contenant :
   - Les fichiers créés et modifiés avec leurs tailles en octets (vérifier 0 fichier Rust > 200 Ko).
   - La confirmation du retrait des 3 annotations `// LOT-A1` (0 occurrence).
   - La sortie exacte et les codes retour des 6 portes ci-dessus (dont le JSON réel de `desktop inspect`).
   - Les points d'attention éventuels pour le **Lot S1** (Assainissement du Shell & Rationalisation).
