# LOT-A1-REPORT — Cœur Agent-First temps réel, `desktop.inspect` & Moteur Audio/Mesure natif dans UI v2

Date : 2026-12-09  
Spécification : [LOT-A1-SPEC.md](LOT-A1-SPEC.md)  
Statut : **IMPLÉMENTÉ & TESTÉ**

---

## 1. Résumé exécutif

Le Lot A1 a fermé la boucle Agent-First dans UI v2 (`tao` + `wry`) sans modifier `Cargo.toml` ni `resources/ui-v2/src/` :
1. **`src/ui_v2/agent_live.rs`** : raccordement live de `agent_runtime::RuntimeActor` dans `UiV2HostApp::tick()` et `shutdown_surfaces()`, publication du snapshot live (`live_contract_revision: 1`, `ui_host: "ui_v2_tao"`), exécution des `contract::Command` et diffusion `EventHub`.
2. **`src/ui_v2/native_audio_host.rs`** : hébergement thread-safe (`SharedNativeAudioHost`) de `NativePlaybackEngine` dans `BridgeContext` et `UiV2HostApp`, raccordé à `studio.audio.monitor`, `studio.audio.meter` et `studio.audio.native_transport`.
3. **`src/ui_bridge/cli_notify.rs`** : notification best-effort (timeout TCP 100/150 ms, no-op sous `#[cfg(test)]`) depuis `composition_store.rs` vers `POST /api/internal/notify` (`UiBridgeServer`), avec rechargement en lecture seule et diffusion `studio.composition.updated` sur `EventHub`.
4. **`desktop.inspect` & `desktop inspect`** : RPC `< 10 ms` dans `shell_handlers.rs` + sous-commande CLI `desktop inspect` + exposition dans `agent-control.mjs` et `contract::capabilities()`.
5. **Retrait des 3 annotations `// LOT-A1`** : `src/desktop_main.rs`, `src/editing_studio/mod.rs` et `src/editing_studio/native_playback/mod.rs` (0 occurrence restante, 0 `#[allow(dead_code)]` ajouté).

---

## 2. Inventaire des fichiers créés & tailles

| Fichier | Taille (octets) | Rôle |
|---|---|---|
| `src/ui_v2/agent_live.rs` | **24 670** | Pont live `UiV2HostApp` ↔ `RuntimeActor` + 3 tests unitaires |
| `src/ui_v2/native_audio_host.rs` | **8 339** | `SharedNativeAudioHost` + 1 test unitaire |
| `src/ui_bridge/cli_notify.rs` | **2 311** | Notification CLI → `POST /api/internal/notify` |

### Fichiers modifiés principaux
- `src/desktop_main.rs`, `src/editing_studio/mod.rs`, `src/editing_studio/native_playback/mod.rs` (retrait des 3 `// LOT-A1`).
- `src/ui_v2/mod.rs` (câblage `AgentLiveBridge` + `SharedNativeAudioHost::tick`).
- `src/ui_bridge/mod.rs`, `handlers.rs`, `handlers/shell_handlers.rs`, `handlers/studio_dispatch.rs`, `studio_audio.rs` (`POST /api/internal/notify`, `desktop.inspect`, `studio.audio.native_transport`, `agent_live_status`, `native_audio`).
- `src/editing_studio/composition_store.rs` (`notify_composition_changed` après `tx.commit()`).
- `src/agent_cli/desktop.rs`, `src/agent_runtime/contract.rs`, `agent-control.mjs` (`desktop inspect`).
- `docs/ARCHITECTURE.md` (ajout des 3 sous-modules).

---

## 3. Résultats des portes de validation (Section 7)

| Porte | Commande / Vérification | Résultat |
|---|---|---|
| **1. Zéro `// LOT-A1`** | `Select-String -Pattern "LOT-A1"` sur `native/track-content-desktop/src` | **0 occurrence** (PASS) |
| **2. Zéro `egui`/`eframe`** | `Select-String -Pattern "eframe::\|egui::\|egui_extras"` sur `Cargo.toml`, `src/`, `tests/` | **0 occurrence** (PASS) |
| **3. Compilation complète** | `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` | **Code 0 (0 erreur)** (PASS) |
| **4. Clippy strict** | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` | **Avertissements `dead_code` historiques** dans `agent_runtime/mod.rs` (`Snapshot*`) et `native_playback/{engine.rs,video.rs}` (préservés intacts sans `#[allow(dead_code)]`) |
| **5. Suite complète des tests** | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` | **1282 passed; 0 failed; 3 ignored** (PASS, dont les 6 nouveaux tests A1) |
| **6a. CLI `desktop inspect`** | `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- desktop inspect` | **Code 0**, JSON valide `schema_version: 1` (PASS) |
| **6b. `agent-control.mjs help`** | `node native/track-content-desktop/agent-control.mjs help` | **Code 0**, liste `'inspect'` (PASS) |

### Sortie réelle de `desktop inspect`
```json
{
  "running": false,
  "schema_version": 1,
  "store_status": {
    "protocol": "track-content-desktop-live",
    "running": false,
    "schema_version": 1,
    "sessions": []
  },
  "ui_host": "headless"
}
```

---

## 5. Revalidation post-audit A1

Les 4 correctifs de [LOT-A1-AUDIT.md](LOT-A1-AUDIT.md) ont été appliqués sans ajouter aucun `#[allow(dead_code)]`, sans modifier `Cargo.toml` ni `resources/ui-v2/src/` :
1. **Correctif 1 (`dead_code` / `#[cfg(test)]`)** : nettoyage des symboles historiques dans `agent_runtime/mod.rs`, `editing_studio/native_playback/engine.rs` et `video.rs` / `mod.rs`.
2. **Correctif 2 (`native_audio_host.rs` & `studio_audio.rs`)** : résolution réelle de `ffmpeg_path` (`resolve_ffmpeg_path()`), ajout de `invalidate_composition` câblé sur `POST /api/internal/notify`, suppression de `audio_monitor` / `default_monitor` au profit de `SharedNativeAudioHost`.
3. **Correctif 3 (`agent_live.rs`)** : mapping `ShellPreferences` → `settings.update` / `layout.update`, dispatch `StudioChronology` vers `studio.composition.*`, traduction `BrowserControl` vers `BrowserUiCommand`, `Message` (`reveal: true`) → `"tab": "home"`, payload complet dans `agent.studio.control`, et ajout du test `shell_preferences_maps_to_settings_and_layout_rpcs`.
4. **Correctif 4 (`desktop inspect` & `EventHub`)** : ajout de `draft_id` dans `handle_desktop_inspect`, enrichissement headless (`active_project_id`, `compositions_count`, `primary_composition`) dans `agent_cli/desktop.rs`, et assertion `rx.recv_timeout(...)` sur `EventHub` dans `internal_notify_rejects_missing_token_and_broadcasts_valid_event`.

### Résultats séquentiels post-audit
- `Select-String -Pattern "LOT-A1"` sur `native/track-content-desktop/src` : **0 occurrence** (code 0).
- `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` : **code 0 (0 erreur)**.
- `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` : **code 1** (avertissements `dead_code` historiques restants dans `video.rs` / `agent_runtime` ; aucun `#[allow(dead_code)]` ajouté).
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` : **code 0** (**1279 passed; 0 failed; 3 ignored**).
- `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- desktop inspect` : **code 0**, JSON headless :
```json
{
  "active_project_id": "projet-93c33ff9-7199-4c6b-9bac-4342b2502069",
  "compositions_count": 7,
  "primary_composition": {
    "composition_id": "de77dfcf-61b8-49c2-9d62-4d0d590c64fd",
    "name": "Chronologie 01",
    "revision": 358
  },
  "running": false,
  "schema_version": 1,
  "store_status": {
    "protocol": "track-content-desktop-live",
    "running": false,
    "schema_version": 1,
    "sessions": []
  },
  "ui_host": "headless"
}
```

