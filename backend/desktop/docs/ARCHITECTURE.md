# Architecture — Track Content Desktop

Document de référence canonique de l'architecture active sous `backend/desktop/` et `frontend/desktop-ui/` (mis à jour le 2026-12-30, cycle de stabilisation Tier-1).
L'ancien dossier `native/track-content-desktop/` ainsi que le code web historique (`app/`, `components/`, `db/`, `worker/`) et l'interface `egui` / `HyperFrames` sont définitivement retirés.

---

## 1. Vue d'ensemble des couches

```text
+-------------------------------------------------------------------------+
| Point d'entrée binaire (Rust 2024 · Workspace 4 crates + CEF isolé)     |
| backend/desktop/src/main.rs -> desktop_main.rs (UI v2 par défaut / CLI) |
+------------------------------------+------------------------------------+
                                     |
                                     v
                        +------------------------+
                        | Shell UI v2 (unique)   |
                        | src/ui_v2/ (tao + wry) |
                        | src/ui_bridge/ (61 mod)|
                        | frontend/desktop-ui/   |
                        +-----------+------------+
                                    |
                                    v
+-------------------------------------------------------------------------+
| Workspace Rust & Domaines Métier                                        |
| - Socle `crates/tc-core/` : SQLite WAL (`sqlite_pragmas`), `panic_hook`,|
|   `storage/`, `workspace_hub/`, `workspace_leases/`, `dispatch_supervisor`|
| - Studio `crates/tc-studio/` : `editing_studio/` (timeline, playback,   |
|   `native_export/`, storyboard, voice_studio, frame_studio, motion_craft)|
|   + `active_planner/`, `niche_forge/`, `channel_plan/`, `creators_radar/`,|
|   `capability_lab/`, `vision_missions/`, `memory_index/`, `local_chat/`,|
|   `factory_orchestrator/`, `dossiers.rs`, `google_drive/`               |
| - Agent-First `crates/tc-agent-cli/` : `agent_cli/` (62 modules),       |
|   `agent_registry/` (SSOT), `agent_runtime/` (actor/contract/telemetry) |
| - Navigateur CEF isolé : `browser-runtime/` (`track-content-browser.exe`)|
|   + intégration hôte `src/sites/` (`flow_browser/`, extensions, sessions)|
+-------------------------------------------------------------------------+
                                    |
                                    v
+-------------------------------------------------------------------------+
| Contrats, Runtimes, Tests & Packaging                                   |
| schemas/ (134 JSON Schemas v1) | resources/ | recipes/ | packaging/     |
| tests/ (dont garde AST `no_unprotected_commands.rs`) | Vitest + Biome   |
+-------------------------------------------------------------------------+
```

---

## 2. Cartographie détaillée des modules

### 2.1 Entrée binaire & Socle (`crates/tc-core/`)
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/main.rs`, `src/desktop_main.rs` | Démarrage GUI (`tao` + WebView2 par défaut), `--ui-bridge-only` ou CLI headless ; installation du `panic_hook` au démarrage. |
| `crates/tc-core/src/sqlite_pragmas.rs` | Configuration SQLite uniforme (`busy_timeout = 10 s`, `WAL`, `synchronous = NORMAL`, garde RAII `ImmediateTxGuard`) partagée par tous les stores. |
| `crates/tc-core/src/panic_hook.rs` | Hook de panique non-bloquant avec journal rotatif borné (`logs/panic.log`, max 512 KiB) pour éliminer les crashs GUI silencieux sous Windows. |
| `src/storage/` | Couche SQLite (`rusqlite`), migrations (`schema_migrations.rs`), médias navigateur, révisions de projet et compaction (`maintenance.rs`). |
| `src/workspace_hub/`, `src/workspace_leases/` | Multi-comptes / multi-chaînes (niches) et co-édition déterministe par baux SQLite (`workspace_leases.db`, `10 s`). |
| `src/dispatch_supervisor/` | Superviseur de file autonome multi-projets, garde disque (`disk_guard.rs`) et notifications temps réel. |

### 2.2 Interface UI v2 (unique : Svelte 5 + WebView2 + Pont Rust)
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/host_window.rs` | Primitives neutres de géométrie (`HostRect`), réveil de boucle (`HostWakeup`) et handle fenêtre Win32. |
| `src/ui_v2/` | Hôte fenêtre natif `tao` + WebView2 (`wry`), compositeur Win32 CEF (`cef_compositor.rs`, `host_cef_slot.rs`), `cef_idle_reaper.rs`, `webview_memory_guard.rs`, `native_audio_host.rs` et pont live `agent_live*.rs`. |
| `src/ui_bridge/` (`61` modules `.rs`) | Serveur HTTP/1.1 + WebSocket loopback borné (sémaphore atomique RAII `64` connexions max + `503`), streaming média sécurisé par jeton, contrat JSON-RPC v1 et inspecteur mutualisé (`inspect.rs`, `inspect_headless.rs`). |
| `frontend/desktop-ui/` | Sources Svelte 5 / TypeScript strict (`tsconfig.json`, 0 `as any`, 0 `@ts-ignore`) compilées par Vite (`dist/` + moteur de scène partagé `tc-scene-engine.js`), avec suite de tests unitaires `tests/` (Vitest) et hygiène Biome. |

### 2.3 Studio de montage, Export Unifié & Production Autonome (`crates/tc-studio/`)
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/editing_studio/composition*.rs`, `timeline_edit*.rs` | Modèle de composition, persistance, bake, opérations de timeline et vérification. |
| `src/editing_studio/native_export/` | Pipeline unique `NativeUnified` (FFmpeg matériel/logiciel, protocole binaire OSR, cache de segments, masterisation audio -14 LUFS). |
| `src/editing_studio/native_playback/` | Moteur de lecture temps réel (`engine.rs`, `clock.rs`, `audio.rs`, `video.rs`, `metering.rs`, `motion_cache.rs`). |
| `src/editing_studio/voice_studio/`, `frame_studio/`, `storyboard/`, `asset_vault/`, `cloud_stt/` | Ateliers Voix, Frame/Thumbnail, Storyboard, Coffre d'actifs cloud (`b2_backup.rs` + cache LRU) et cascade STT gratuite. |
| `src/active_planner/`, `niche_forge/`, `channel_plan/`, `channel_publish/`, `creators_radar/`, `capability_lab/`, `vision_missions/`, `memory_index/`, `local_chat/`, `factory_orchestrator/` | Planification active, forge de niche, calendrier chaîne, publication YouTube hybride, veille créateurs, Capability Lab, missions Vision, mémoire hybride cross-projets et usine autonome. |

### 2.4 Navigateur intégré CEF (`browser-runtime/` + `src/sites/`)
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `browser-runtime/` | Crate Rust isolée (`track-content-browser.exe`, CEF 154) : IPC authentifié (`protocol.rs`), viewport Win32, garde-fous fenêtre, chien de garde orphelins (`orphan_watchdog.rs`), multi-sessions et extensions partagées. |
| `src/sites/` | Intégration côté app : onglets, favoris (`bookmarks.rs`), sessions, extensions, contrôleur `flow_browser/`, téléchargements natifs et import média. |

### 2.5 Couche Agent-First, Scripts & Contrats (`crates/tc-agent-cli/`)
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/agent_cli/` (`62` modules `.rs`) | Interface CLI structurée couvrant 100 % des domaines métier. |
| `src/agent_registry/` | Registre SSOT unifié (`agent index`, `search`, `suggest`, `history`, gouvernance outils). |
| `src/agent_runtime/` | Acteur runtime (`actor.rs`), contrat versionné (`contract.rs`), store et télémétrie skills. |
| `schemas/` (`134` fichiers `*.v1.schema.json`) | Contrats JSON Schema v1 stricts validés automatiquement. |
| `agent-control.mjs`, `agent-control/` | Scripts Node.js de pilotage CDP, B-roll et Google Flow. |

---

## 3. Règles d'ingénierie et garde-fous

1. **UI v2 unique & Agent-First :** toute capacité métier est exposée en Rust (CLI / JSON-RPC + WebSocket) avec son schéma v1 et son entrée `agent_registry` ; `frontend/desktop-ui/src/` et `dist/` restent synchronisés via `pnpm`.
2. **Stabilisation & modularité :** voir `docs/stabilization-pro/MASTER-PLAN.md` (`0` fichier Rust production > 200 KiB, `0` fichier UI `src/` > 45 KiB, `0` `std::process::Command::new` brut grâce à `tests/no_unprotected_commands.rs`).
3. **Pipeline qualité unifié :** `packaging/Invoke-MaintenanceGate.ps1` (Clippy `--workspace --bins --tests -- -D warnings`, `cargo test --workspace --tests` sans doublon `agent-update`, `pnpm check` & `pnpm build` ventilés).
4. **Encodage PowerShell :** tous les fichiers `.ps1` sont strictement en **ASCII pur**.
5. **Périmètre Auto-Bridge v3 :** `Cargo.toml` et `scripts/` ne sont jamais modifiés automatiquement sans autorisation explicite.
