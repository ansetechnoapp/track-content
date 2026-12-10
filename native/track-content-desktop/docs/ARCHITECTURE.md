# Architecture — Track Content Desktop

Document de référence de l'architecture active sous `native/track-content-desktop/`.
Le code web historique (`app/`, `components/`, `db/`, `worker/` à la racine du dépôt) est abandonné et hors périmètre.

---

## 1. Vue d'ensemble des couches

```text
+-------------------------------------------------------------------------+
|                    Point d'entrée binaire (Rust 2024)                   |
|        src/main.rs -> src/desktop_main.rs (UI v2 par défaut / CLI)      |
+------------------------------------+------------------------------------+
                                     |
                                     v
                        +------------------------+
                        | Shell UI v2 (unique)   |
                        | src/ui_v2/ (wry)       |
                        | src/ui_bridge/ (RPC/WS)|
                        | resources/ui-v2/src/   |
                        +-----------+------------+
                                    |
                                    v
+-------------------------------------------------------------------------+
|                       Moteurs métier & Domaines                         |
|  - Services métier extraits        : src/services/                      |
|  - Studio montage & lecture native : src/editing_studio/                |
|  - Navigateur CEF intégré          : src/sites/ + browser-runtime/      |
|  - HyperFrames & Motion            : src/hyperframes_studio*, motion*   |
|  - Couche Agent-First (CLI/live)   : src/agent_cli/, src/agent_runtime/ |
|  - Dossiers & Google Drive API v3  : src/dossiers.rs, src/google_drive/ |
|  - Persistance SQLite & Migrations : src/storage.rs, src/migration.rs   |
+-------------------------------------------------------------------------+
                                      |
                                      v
+-------------------------------------------------------------------------+
|             Ressources, Contrats, Runtimes & Packaging                  |
|  resources/ | schemas/ (38 JSON Schemas v1) | recipes/ | packaging/     |
+-------------------------------------------------------------------------+
```

---

## 2. Cartographie détaillée des modules

### 2.1 Entrée binaire & Services transverses
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/main.rs`, `src/desktop_main.rs` | Démarrage CLI/GUI, lancement UI v2 par défaut (`--ui-bridge-only`, CLI headless). |
| `src/services/` | Services métier purs extraits (sans dépendance UI) : `audacity.rs`, `context_share/`. |
| `src/project_coordinator.rs` | Cycle de vie du projet actif, exécutions et coordination inter-modules. |

### 2.2 Interface UI v2 (unique : Svelte 5 + WebView2 + Pont Rust)
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/host_window.rs` | Primitives neutres de géométrie (`HostRect`), réveil de boucle d'événements (`HostWakeup`) et handle fenêtre Win32 (`win32_hwnd`). |
| `src/ui_v2/mod.rs` | Hôte fenêtre natif `tao` + WebView2 (`wry`), routage des commandes fenêtre et sync CEF/HyperFrames. |
| `src/ui_v2/agent_live.rs` | Pont temps réel entre `UiV2HostApp` (`tao`) et `agent_runtime::RuntimeActor` (snapshot live, exécution `Command`, diffusion `EventHub`). |
| `src/ui_v2/native_audio_host.rs` | Hôte thread-safe (`SharedNativeAudioHost`) du moteur audio et de mesure natif (`NativePlaybackEngine`). |
| `src/ui_bridge/cli_notify.rs` | Notification temps réel best-effort CLI → `POST /api/internal/notify` → `EventHub` après écriture SQLite. |
| `src/ui_v2/cef_compositor.rs` | Compositeur Win32 GDI (`SetWindowRgn` + `RGN_DIFF` + Z-order) pour afficher CEF au-dessus de WebView2 sans écran noir ni masquage des menus. |
| `src/ui_v2/window_drag.rs` | Déplacement natif Win32 de la fenêtre sans bordure malgré la capture souris inter-processus de WebView2. |
| `src/ui_bridge/` (25 modules) | Serveur HTTP/WebSocket local, contrat JSON-RPC v1 (`protocol.rs`), dispatch (`handlers.rs`) et adaptateurs par domaine (`studio_*`, `browser.rs`, `drive.rs`, `home.rs`, `motion.rs`, `production.rs`, `scripts.rs`, `workspace_data.rs`). |
| `resources/ui-v2/src/` | Sources Svelte 5 / TypeScript / CSS compilées via `pnpm build` (Vite) en un bundle autonome dans `resources/ui-v2/dist/` (exclu des snapshots). |

### 2.3 Studio de montage & Lecture native
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/editing_studio/composition*.rs` | Modèle de composition, persistance (`composition_store.rs`), bake (`composition_bake.rs`) et validation. |
| `src/editing_studio/timeline_edit*.rs` | Opérations d'édition de timeline (coupe, trim, ripple, pistes, variations, images-clés). |
| `src/editing_studio/native_playback/` | Moteur de lecture temps réel (`engine.rs`, `clock.rs`, `audio.rs`, `video.rs`, `metering.rs`, `motion_cache.rs`). |
| `src/editing_studio/workspace/` | État d'édition interactif (`composition_editor.rs` + sous-modules CapCut/clipboard/quiz/recap, `composition_render.rs`, `composition_silence.rs`, `composition_speech.rs`, `creative_proposals.rs`, `render_review.rs`, `design_review.rs`). |
| `src/editing_studio/script_visuals*.rs` & `text_audio*.rs` | Pipeline Script -> Visuels et atelier Texte/Audio/Propositions créatives. |
| `src/editing_studio/code_artifacts*.rs` | Scanner et purge des artefacts de code générés par le studio. |

### 2.4 Navigateur intégré CEF & HyperFrames
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `browser-runtime/` | Crate Rust autonome (`track-content-browser.exe`) hébergeant CEF isolé : IPC authentifié (`ipc.rs`, `protocol.rs`), viewport Win32 (`native_viewport.rs`), garde-fous fenêtre (`native_window_guard.rs`), chien de garde orphelins (`orphan_watchdog.rs`), multi-sessions (`session_contexts.rs`). |
| `src/sites.rs`, `src/sites/` | Intégration du navigateur côté app (onglets, favoris, sessions, contrôleur `flow_browser/`, téléchargements natifs, import média, picker JS). |
| `src/hyperframes_studio.rs`, `src/hyperframes_studio/startup.rs`, `src/webview_host.rs` | Studio HyperFrames embarqué et gestionnaire de surfaces CEF/WebView. |

### 2.5 Couche Agent-First, Scripts & Contrats
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/agent_cli.rs`, `src/agent_cli/` (28 modules) | Interface CLI structurée pour agents externes (projets, dossiers, montage, CapCut, texte/audio, visuels, quiz, Drive, raccourcis). |
| `src/agent_runtime/` | Acteur runtime (`actor.rs`), contrat versionné (`contract.rs`), store (`store.rs`), suite de tests (`tests.rs`). |
| `schemas/` (38 fichiers `*.v1.schema.json`) | Contrats JSON Schema v1 de validation des requêtes/réponses CLI et commandes desktop. |
| `agent-control.mjs`, `agent-control/` (15 `.mjs`), `script-bridge.mjs` | Scripts Node.js de pilotage CDP, B-roll et Google Flow. |

### 2.6 Persistance, Dossiers, Google Drive & Packaging
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/storage.rs`, `src/storage/` | Couche SQLite (`rusqlite`), médias navigateur et révisions de projet. |
| `src/migration.rs`, `src/migration_tests.rs` | Migrations de schéma SQLite et tests de non-régression. |
| `src/dossiers.rs`, `src/project_registry_sync.rs`, `src/project_media_paths.rs` | Structure canonique des dossiers projets et registre synchronisé. |
| `src/google_drive/` (10 modules) | Client Google Drive API v3, OAuth, synchronisation automatique, pont d'édition (`editing_bridge.rs`) et fallback dossier local. |
| `packaging/` | Scripts PowerShell/Node de build, installation, validation runtime, ACL sandbox CEF et nettoyage (`Invoke-WorkspaceCleanup.ps1`). |
| `tests/` (23 suites) | Tests d'intégration/smoke (embedding CEF, OSR canvas, storm fenêtre, agent runtime, commandes protégées `no_unprotected_commands.rs`). |

---

## 3. Règles d'ingénierie et garde-fous

1. **UI v2 unique & Agent-First :** toute nouvelle capacité métier est exposée en Rust (CLI / JSON-RPC + WebSocket) avant ou avec son exposition Svelte ; `resources/ui-v2/src/` et `dist/` restent synchronisés via `pnpm --dir native/track-content-desktop/resources/ui-v2 check && build`. Plan directeur : [docs/agent-first-evolution/MASTER-PLAN.md](agent-first-evolution/MASTER-PLAN.md).
2. **Modularité obligatoire :** ne jamais grossir les monolithes existants (`composition_editor.rs`, `timeline_edit.rs`, `storage.rs`, `sites.rs`). Toute nouvelle responsabilité va dans un sous-module dédié.
3. **Pipeline qualité local :**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets`
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets -- -D warnings`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
4. **Encodage scripts PowerShell :** tous les fichiers `.ps1` sont strictement en **ASCII pur** (aucun caractère accentué ou Unicode).
5. **Périmètre Auto-Bridge :** `Cargo.toml` n'est pas modifié sans `-AllowCargoToml` ; les artefacts locaux générés (`target_check/`, `work/`, archives CEF obsolètes) doivent rester hors du code source suivi.
