# Architecture — Track Content Desktop

Document de référence de l'architecture active sous `native/track-content-desktop/`.
Le code web historique (`app/`, `components/`, `db/`, `worker/` à la racine du dépôt) est abandonné et hors périmètre.

---

## 1. Vue d'ensemble des couches

```text
+-------------------------------------------------------------------------+
|                    Point d'entrée binaire (Rust 2024)                   |
|        src/main.rs -> src/desktop_main.rs (eframe / egui / --ui=v2)     |
+------------------------------------+------------------------------------+
                                     |
          +--------------------------+--------------------------+
          |                                                     |
          v                                                     v
+------------------------+                          +------------------------+
|  Shell egui (défaut)   |                          | Shell UI v2 (--ui=v2)  |
|  src/app/shell_ui.rs   |                          | src/ui_v2/ (wry)       |
|  src/app/app_state.rs  |                          | src/ui_bridge/ (RPC/WS)|
|  src/app/editing_*     |                          | resources/ui-v2/src/   |
+-----------+------------+                          +-----------+------------+
            |                                                   |
            +-------------------------+-------------------------+
                                      |
                                      v
+-------------------------------------------------------------------------+
|                       Moteurs métier & Domaines                         |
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

### 2.1 Entrée binaire, Shell natif & État applicatif
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/main.rs`, `src/desktop_main.rs` | Démarrage CLI/GUI, sélection du mode d'interface (`egui` par défaut, `--ui=v2` opt-in). |
| `src/app.rs`, `src/app/app_state.rs` | Boucle principale `eframe::App` et état global de l'application (cible prioritaire de découpage). |
| `src/app/shell_ui.rs`, `src/app/native_titlebar.rs`, `src/app/panel_resize.rs` | Coque Windows sans bordure, barre de titre native, redimensionnement des panneaux et panneau partagé. |
| `src/app/work_panel_ui.rs`, `src/app/work_panel_dossier_ui.rs`, `src/work_panel.rs` | Panneau de travail partagé (Copilote, Dossier & Prompts, Diagnostics, Navigateur docké, Terminal). |
| `src/app/project_state.rs`, `src/app/run_state.rs`, `src/project_coordinator.rs` | Cycle de vie du projet actif, exécutions et coordination inter-modules. |

### 2.2 Interface UI v2 (`--ui=v2` : Svelte 5 + WebView2 + Pont Rust)
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/ui_v2/mod.rs` | Hôte natif `wry` (WebView2) encapsulé dans la fenêtre `eframe`, routage des commandes fenêtre et sync CEF/HyperFrames. |
| `src/ui_v2/cef_compositor.rs` | Compositeur Win32 GDI (`SetWindowRgn` + `RGN_DIFF` + Z-order) pour afficher CEF au-dessus de WebView2 sans écran noir ni masquage des menus. |
| `src/ui_v2/window_drag.rs` | Déplacement natif Win32 de la fenêtre sans bordure malgré la capture souris inter-processus de WebView2. |
| `src/ui_bridge/` (25 modules) | Serveur HTTP/WebSocket local, contrat JSON-RPC v1 (`protocol.rs`), dispatch (`handlers.rs`) et adaptateurs par domaine (`studio_*`, `browser.rs`, `drive.rs`, `home.rs`, `motion.rs`, `production.rs`, `scripts.rs`, `workspace_data.rs`). |
| `resources/ui-v2/src/` | Sources Svelte 5 / TypeScript / CSS compilées via `pnpm build` (Vite) en un bundle autonome dans `resources/ui-v2/dist/` (exclu des snapshots). |

### 2.3 Studio de montage & Lecture native
| Fichier / Dossier | Rôle principal |
| :--- | :--- |
| `src/editing_studio/composition*.rs` | Modèle de composition, persistance (`composition_store.rs`), bake (`composition_bake.rs`) et validation. |
| `src/editing_studio/timeline_edit*.rs` | Opérations d'édition de timeline (coupe, trim, ripple, pistes, variations, images-clés). |
| `src/editing_studio/native_playback/` | Moteur de lecture temps réel (`engine.rs`, `clock.rs`, `audio.rs`, `video.rs`, `metering.rs`, `motion_cache.rs`, painters `motion`/`quiz`/`vector_rig`). |
| `src/editing_studio/workspace/` | État d'édition interactif (`composition_editor.rs` + sous-modules CapCut/clipboard/quiz/recap, `composition_render.rs`, `composition_silence.rs`, `composition_speech.rs`, `creative_proposals.rs`, `render_review.rs`, `design_review.rs`). |
| `src/editing_studio/script_visuals*.rs` & `text_audio*.rs` | Pipeline Script -> Visuels et atelier Texte/Audio/Propositions créatives. |
| `src/editing_studio/code_artifacts*.rs` | Scanner et purge des artefacts de code générés par le studio. |
| `src/app/editing_studio_*` | Écrans UI `egui` du Studio (référence de parité 1:1 pendant la migration UI v2). |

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

1. **Parité stricte 1:1 UI v2 :** toute vue portée sous `resources/ui-v2/src/` respecte le comportement de la référence `egui` ; `resources/ui-v2/src/` et `dist/` restent synchronisés via `pnpm --dir native/track-content-desktop/resources/ui-v2 check && build`.
2. **Modularité obligatoire :** ne jamais grossir les monolithes existants (`app.rs`, `app_state.rs`, `editing_studio_composition_ui.rs`, `composition_editor.rs`, `timeline_edit.rs`, `storage.rs`, `sites.rs`). Toute nouvelle responsabilité va dans un sous-module dédié.
3. **Pipeline qualité local :**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets`
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets -- -D warnings`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`
4. **Encodage scripts PowerShell :** tous les fichiers `.ps1` sont strictement en **ASCII pur** (aucun caractère accentué ou Unicode).
5. **Périmètre Auto-Bridge :** `Cargo.toml` n'est pas modifié sans `-AllowCargoToml` ; les artefacts locaux générés (`target_check/`, `work/`, archives CEF obsolètes) doivent rester hors du code source suivi.
