# Audit Architecte & Correctifs Obligatoires — Lot A1

- **Date :** 2026-12-09
- **Verdict d'audit :** **NON VALIDÉ — 4 CORRECTIFS BLOQUANTS / FONCTIONNELS REQUIS**
- **Destinataire :** Agent d'implémentation local.

L'architecture globale du Lot A1 (`agent_live.rs`, `native_audio_host.rs`, `cli_notify.rs`, `POST /api/internal/notify`, `desktop inspect`, retrait des 3 annotations `// LOT-A1`, 1 282 tests PASS) est bien posée, mais l'audit ligne par ligne des 17 fichiers a identifié **1 porte bloquante en échec (`cargo clippy -- -D warnings`)** et **3 bugs fonctionnels concrets** à corriger avant validation et passage au Lot S1.

Appliquer **strictement et intégralement** les 4 correctifs ci-dessous, puis exécuter les validations séquentielles (Section 5) jusqu'au **code retour 0 sur chaque commande (0 erreur, 0 warning Clippy, 0 `#[allow(dead_code)]` ajouté)**.

---

## Correctif 1 (BLOQUANT — Porte 4 `cargo clippy --all-targets -- -D warnings` à 0 warning)

### Problème constaté
`LOT-A1-REPORT.md` rapporte que `cargo clippy --all-targets --jobs 2 -- -D warnings` échoue encore sur des avertissements `dead_code` dans `agent_runtime/mod.rs` et `native_playback/{engine.rs, video.rs}`. De plus, `native_playback/engine.rs` a réintroduit par erreur des imports inutilisés, du code mort déjà purgé en E2 (`sequencer_active_slot_index`, `TextAnimationSample`, `animation_key_value`, `text_animation_start_us`, `text_animation_sample`) et des attributs `#[test]` empilés sans fonction.

### Correction exacte (zéro `#[allow(dead_code)]` ajouté)
1. **`native/track-content-desktop/src/agent_runtime/mod.rs`** :
   - Annoter `#[cfg(test)]` tous les symboles historiques qui ne servent plus qu'à `agent_runtime/tests.rs` :
     - `SnapshotPublicationState`, `SnapshotWorkerResult`, `SnapshotSaveWorker`, `SnapshotWorkerOutcome`, `SnapshotControl` (et son `impl`), `use std::sync::{Mutex, TryLockError};` (sous `#[cfg(test)]`).
     - Dans `RuntimeActorShutdownState` : passer `stay_open` et `close_anyway` sous `#[cfg(test)]` (et `Failed(String)` / `AllowClose` si signalés inutilisés hors tests, ou vérifier qu'ils restent utilisés dans `tests.rs` sans warning).
     - Dans `Workspace` : passer sous `#[cfg(test)]` les champs non lus hors tests (`last_poll`, `actor_shutdown_command_sent`, `pending_input`, `pending_snapshot`, `snapshot_worker`, `snapshot_warning`, `frame_serial`, `injected_this_frame`, `input_started`, `viewport`) et les méthodes `queue_completion` et `snapshot_in_flight`.
     - Pour `Workspace::blocks_agent_queue(&self) -> bool` : retourner `self.pending_input.is_some() || self.pending_snapshot.is_some()` sous `#[cfg(test)]` et `false` sous `#[cfg(not(test))]`.
2. **`native/track-content-desktop/src/editing_studio/native_playback/engine.rs`** :
   - Nettoyer les imports en tête de fichier (retirer `ImageSequencerInstance`, `SequencerCropMode`, `SequencerLayout`, `GraphicClip`, `MediaFitMode`, `TextAlignment`, `TextAnimation`, `TextAnimationProperty`, `TextAnimationTarget`, `TextClip`, `Version`, `parse_color` hors `#[cfg(test)]`).
   - Supprimer définitivement `sequencer_active_slot_index`, `TextAnimationSample`, `animation_key_value`, `text_animation_start_us`, `text_animation_sample` et le commentaire obsolète citant `egui`.
   - Supprimer les attributs `#[test]` empilés/orphelins dans `mod image_preview_tests` et `mod tests`.
   - Passer en `#[cfg(test)]` (si testés) ou supprimer proprement (si inutilisés) les méthodes/champs historiques jamais appelés en production (`review_actual_size`, `set_review_actual_size`, `sync_review`, `sync_reference_file`, `sync_single_video_file`, `start_review_audio_plan`, `decode_review_audio_plan`, `capture_composition_frame_png`, `cached_motion_covers`, `motion_cache_status`, `error`, `select_top_video`, `select_top_image`, `preview_animation`, `video_preview_animation`, `review_audio_plan_signature` — conserver **100 % des tests unitaires existants** en passant `preview_animation`, `video_preview_animation`, `review_audio_plan_signature` et `struct PreviewAnimation` sous `#[cfg(test)]`).
3. **`native/track-content-desktop/src/editing_studio/native_playback/video.rs`** et **`mod.rs`** :
   - Résoudre chaque avertissement `dead_code` restant (ex. `preview_dimensions_capped`, `MAX_PREVIEW_LONG_EDGE`, méthodes/champs de `AsyncClipDecoder` non lus en production) en les passant sous `#[cfg(test)]` s'ils sont testés ou en les nettoyant proprement, **sans jamais supprimer `clock.rs`, `audio.rs`, `metering.rs`, `motion_cache.rs` ni aucun test unitaire**.

---

## Correctif 2 (CRITIQUE — Résolution FFmpeg, invalidation cache & readout dans `native_audio_host.rs` et `studio_audio.rs`)

### Problèmes constatés
1. Dans `src/ui_v2/native_audio_host.rs:163-167`, `self.ffmpeg_path = None;` est codé en dur : `NativePlaybackEngine` ne reçoit jamais le chemin de `ffmpeg.exe`, donc le décodage audio natif ne peut jamais démarrer.
2. `load_cached_composition()` ignore le numéro de révision et ne recharge jamais une composition modifiée.
3. Dans `src/ui_bridge/studio_audio.rs`, `monitor_snapshot()` lit encore l'ancien `context.audio_monitor` (avec la notice obsolète *"Le readout du moteur natif n'est pas encore exposé au pont UI v2"*), `audio_state_json()` code en dur `"meter": { "available": false, ... }`, et `handle_audio_meter` garde un commentaire doc obsolète.

### Correction exacte
1. **`native/track-content-desktop/src/ui_v2/native_audio_host.rs`** :
   - Résoudre réellement `ffmpeg_path` (une seule fois, mis en cache dans `self.ffmpeg_path`) en réutilisant la logique de découverte FFmpeg du dépôt (`crate::worker` / `crate::editing_studio::media` ou recherche dans `<distribution_root>/runtime/ffmpeg.exe`, `<exe_dir>/runtime/ffmpeg.exe` et `PATH` via `ffmpeg.exe`).
   - Ajouter `pub(crate) fn invalidate_composition(&mut self, composition_id: &str)` qui efface `self.cached_composition` si `composition_id` correspond (ou toujours si `composition_id.is_empty()`).
   - Appeler `context.native_audio.lock()...invalidate_composition(...)` lors de chaque diffusion `studio.composition.updated` dans `src/ui_bridge/handlers.rs` et `src/ui_bridge/mod.rs` (`POST /api/internal/notify`).
2. **`native/track-content-desktop/src/ui_bridge/studio_audio.rs`** et **`handlers.rs`** :
   - Dans `studio_audio.rs` :
     - `pub fn monitor_snapshot(context: &BridgeContext, _project_id: &str) -> Value` doit retourner directement `context.native_audio.lock().unwrap_or_else(std::sync::PoisonError::into_inner).monitor_snapshot()`.
     - Dans `handle_audio_monitor`, valider `listenLevel` fini, appeler `context.native_audio.lock()...set_monitor(mono, dim, listen_level, listen_muted)` et retourner directement son résultat (supprimer `default_monitor()` et supprimer le champ `audio_monitor` de `BridgeContext` dans `handlers.rs` s'il n'est plus référencé nulle part).
     - Dans `audio_state_json()`, remplacer l'objet `"meter"` codé en dur par `context.native_audio.lock().unwrap_or_else(std::sync::PoisonError::into_inner).meter_snapshot()`.
     - Mettre à jour le commentaire doc de `handle_audio_meter` pour refléter que UI v2 héberge désormais `SharedNativeAudioHost` (repli Web Audio uniquement quand le moteur natif est en veille).

---

## Correctif 3 (FONCTIONNEL — Commandes live `agent_live.rs`)

### Problèmes constatés dans `native/track-content-desktop/src/ui_v2/agent_live.rs`
1. `Command::ShellPreferences { preferences }` envoie du `snake_case` (`ui_appearance`, `panel_visible`, `reset_layout`, etc.) à `settings.update` qui attend du `camelCase` (`appearance`, `density`, `browserRestoreTabs`) et ne gère pas le layout (`layout.update`).
2. `Command::StudioChronology` et `Command::BrowserControl` se contentent d'émettre des `PushEvent` non écoutés par Svelte au lieu d'exécuter les opérations réelles côté Rust.
3. `Command::Message` (avec `reveal: true`) envoie `"tab": "copilot"` au lieu de `"tab": "home"`.
4. `Command::StudioTimeline` / `StudioTimelineAction` / `StudioPanels` n'inclut que `request_id` dans le `PushEvent` et perd tous les paramètres de la commande.

### Correction exacte dans `native/track-content-desktop/src/ui_v2/agent_live.rs`
1. **`Command::ShellPreferences { preferences }`** :
   - Construire un objet `settings_params` (`appearance`, `density`, `browserRestoreTabs` en camelCase) si au moins un des 3 champs est `Some`, et appeler `dispatch_bridge_rpc(&context, &hub, "settings.update", settings_params)`.
   - Construire un objet `layout_params` (`panelVisible`, `panelDock`, `panelExpanded`, `reset` en camelCase) si au moins un champ layout ou `reset_layout` est présent, et appeler `dispatch_bridge_rpc(&context, &hub, "layout.update", layout_params)`.
   - Retourner un objet JSON combinant les résultats appliqués.
2. **`Command::StudioChronology { project_id, operation }`** :
   - Dispatcher directement sur les handlers Rust existants via `dispatch_bridge_rpc` :
     - `Create {}` -> `"studio.composition.create"` avec `{"projectId": project_id}`
     - `Rename { composition_id, name }` -> `"studio.composition.update_meta"` avec `{"projectId": project_id, "compositionId": composition_id, "name": name}`
     - `Duplicate { composition_id }` -> `"studio.composition.duplicate"` avec `{"projectId": project_id, "compositionId": composition_id}`
     - `SetPrimary { composition_id }` -> `"studio.composition.pin"` avec `{"projectId": project_id, "compositionId": composition_id}`
     - `Delete { composition_id, expected_revision }` -> `"studio.composition.delete"` avec `{"projectId": project_id, "compositionId": composition_id, "expectedRevision": expected_revision}`
     - `Select { composition_id }` -> diffuser `PushEvent::new("agent.studio.chronology", json!({ "action": "select", "projectId": project_id, "compositionId": composition_id }))` et retourner `Ok(json!({ "disposition": "applied", "compositionId": composition_id }))`.
3. **`Command::BrowserControl { operation }`** :
   - Traduire chaque variante en `crate::ui_bridge::browser::BrowserUiCommand` et l'exécuter via `sites.execute_browser_ui_command(wakeup, ...)` (`NewTab` -> `PageNew`, `ActivateTab { page_id }` -> `PageActivate`, `CloseTab { page_id }` -> `PageClose`, `Navigation { direction }` -> `Nav("back"|"forward"|"reload", None)`, `CreateSession { name }` -> `SessionCreate`, `RenameSession { session_id, name }` -> `SessionRename`, `SwitchSession { session_id }` -> `SessionSwitch`) et diffuser un événement uniquement pour les actions UI pures (`FocusAddress` / `EnsureBookmarkFolder` si sans commande `BrowserUiCommand` directe).
4. **`Command::Message`** : remplacer `"tab": "copilot"` par `"tab": "home"`.
5. **`Command::StudioTimeline` | `Command::StudioTimelineAction` | `Command::StudioPanels`** : inclure le payload sérialisé complet de la commande dans `PushEvent::new("agent.studio.control", json!({ "request_id": request_id, "command": serde_json::to_value(&cmd).unwrap_or(Value::Null) }))`.
6. Ajouter un test unitaire dans `agent_live.rs` vérifiant que `Command::ShellPreferences` mappe bien `ui_appearance` / `panel_visible` vers `settings.update` / `layout.update` sans perte.

---

## Correctif 4 (FONCTIONNEL — `desktop inspect` headless + `draft_id` + assertion `EventHub`)

1. **`native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs`** :
   - Dans `handle_desktop_inspect`, ajouter `"draft_id": session.active_draft_id` dans `"active_project"`.
2. **`native/track-content-desktop/src/agent_cli/desktop.rs`** :
   - Dans `inspect()` (branche headless lorsque `try_inspect_live_bridge()` renvoie `None`), lire `active_project_id` depuis `Database::open()` (`setting_value("active_project_id")`) et, s'il est non vide, charger le résumé de ses compositions via `StudioStore::open()` (`list_compositions`) pour inclure :
     ```json
     "active_project_id": "<id ou null>",
     "compositions_count": 2,
     "primary_composition": { "composition_id": "...", "name": "...", "revision": 5 }
     ```
     (tout en restant tolérant : `null` / `0` si aucun projet actif ou base neuve).
3. **`native/track-content-desktop/src/ui_bridge/mod.rs`** :
   - Dans le test `internal_notify_rejects_missing_token_and_broadcasts_valid_event`, s'abonner avant la requête authentifiée avec `let rx = server.hub().subscribe();` et asserter la réception réelle du `PushEvent` (`rx.recv_timeout(Duration::from_secs(2))` contient `"projects.updated"` et `"proj-1"`).

---

## 5. Validations bloquantes obligatoires (exécuter séquentiellement — TOUTES à code retour 0)

1. `rg -n "LOT-A1" native/track-content-desktop/src` -> **0 occurrence**.
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0 (0 erreur)**.
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **OBLIGATOIRE : code 0 (0 warning, 0 erreur)** !
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0 (100 % PASS)**.
5. `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- desktop inspect` -> **code 0**, JSON contenant `active_project_id` / `compositions_count` / `primary_composition` en mode headless.
6. Mettre à jour `native/track-content-desktop/docs/agent-first-evolution/LOT-A1-REPORT.md` avec la section `## 5. Revalidation post-audit A1` contenant tous les codes retour à 0 et la nouvelle sortie de `desktop inspect`.
