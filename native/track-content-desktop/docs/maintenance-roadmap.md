# Plan de maintenance, structuration et nettoyage — Track Content Desktop

Audit basé sur l'index complet du dépôt (`1 514` fichiers indexés le `2026-12-05`).
Exécution par lots atomiques SemVer sans casser la parité UI v2 ni les tests existants.

---

## 1. Inventaire du nettoyage intelligent (pollution disque & index)

### A. Nettoyage local via `packaging/Invoke-WorkspaceCleanup.ps1`
Exécuter d'abord en simulation (`-DryRun`, actif par défaut), puis avec `-Apply` :

| Cible | Volume / Impact | Action recommandée |
| :--- | :--- | :--- |
| `target_check/` | ~550+ fichiers `.fingerprint/*.json` Cargo | Supprimer (artefact temporaire de `cargo check` hors `target/`). |
| `work/flow-media-picker-cef-2026-11-02*` | 37 fichiers de logs de tests du 02/11/2026 | Supprimer (runs historiques terminés). |
| `runtime/cef/154.0.34-protocol5-archive-2026-10-24/` | Archive CEF obsolète (~8,8 Mo rien que `CREDITS.html` + binaires) | Supprimer avec `-IncludeCefArchive` une fois confirmé inutilisé. |
| `.text-audio-cdp-diagnostic.json`, `playback-audit-input.json`, `playback-audit-request.json` | 3 artefacts de diagnostic à la racine | Supprimer avec `-IncludeDiagnostics` si aucun script actif ne les référence. |
| `packaging/test-gui-snapshots-studio-rebuild.tmp.mjs` | 13,6 Ko (fichier `.tmp.mjs` résiduel) | Vérifier les références puis supprimer. |

> Note : `scripts/bridge-watch.ps1` devrait également exclure `target_check/`, `work/` et `runtime/` de la génération de `05_context/codebase-index.md` afin de ramener l'index de `1 514` fichiers à ~`850` fichiers source/config réels.

---

## 2. Cartographie des monolithes critiques (dette de structuration)

### A. Rust — Priorité 1 (> 200 Ko)
| Fichier | Taille | Axe de découpage recommandé |
| :--- | ---: | :--- |
| `src/editing_studio/workspace/composition_editor.rs` | 482 Ko | Extraire édition de clips, sélection/snap, historique undo/redo et raccourcis en sous-modules sous `workspace/composition_editor/`. |
| `src/app/editing_studio_composition_ui.rs` | 480 Ko | Extraire timeline, inspecteur, transport lecteur et modales (ou geler si UI v2 remplace `egui`). |
| `src/editing_studio/timeline_edit.rs` | 377 Ko | Fusionner/renommer les lots (`timeline_edit_lot1.rs`, `lot2.rs`) en modules métiers : `split.rs`, `tracks.rs`, `keyframes.rs`, `variations.rs`, `sequences.rs`. |
| `src/sites.rs` | 299 Ko | Déplacer l'état workspace navigateur, le routage commandes et les tests hors de `sites.rs` vers `src/sites/`. |
| `src/app/editing_studio_script_visuals_ui.rs` | 281 Ko | Poursuivre l'extraction vers `editing_studio_script_visuals_ui/` (panneaux déjà amorcés). |
| `src/storage.rs` | 275 Ko | Scinder en `storage/{schema.rs, projects.rs, runs.rs, settings.rs, artifacts.rs}`. |
| `src/app/editing_studio_text_audio_ui.rs` | 239 Ko | Isoler timeline texte/audio, inspecteur et propositions dans un sous-dossier dédié. |
| `src/app/app_state.rs` | 238 Ko | Extraire des sous-états cohérents (`ShellState`, `StudioUiState`, `BrowserUiState`, `DriveUiState`). |
| `src/editing_studio/text_audio.rs` | 230 Ko | Séparer modèle de données, alignement/découpage et persistance. |

### B. Rust — Priorité 2 (100 – 200 Ko)
* **Fait :**
  * `src/editing_studio/workspace/composition_render.rs` (134 Ko → `composition_render/{scope.rs, limits.rs}`, **v1.14.0**)
  * `src/migration.rs` (122 Ko → `migration/{d1_import.rs, browser_import.rs}`, **v1.14.1**)
  * `src/app/agent_runtime_state.rs` (126 Ko → `agent_runtime_state/{canvas_lease.rs, deferred_preview.rs}`, **v1.14.2**)
* **Restants :** `src/dossiers.rs` (182 Ko), `src/editing_studio/native_playback/engine.rs` (154 Ko), `src/editing_studio/composition.rs` (151 Ko), `src/app/editing_studio_ui.rs` (141 Ko), `src/app/shell_ui.rs` (130 Ko), `src/editing_studio/design.rs` (130 Ko), `src/sites/flow_browser.rs` (129 Ko), `src/app/motion_support.rs` (124 Ko), `browser-runtime/src/host.rs` (120 Ko), `src/app.rs` (112 Ko).

### C. Pont `ui_bridge` & Frontend UI v2 (`resources/ui-v2/src/`) — **100 % complété**
| Fichier | État | Action de structuration |
| :--- | :--- | :--- |
| `src/ui_bridge/handlers.rs` | **Fait (v1.10.0)** | Découpé en 4 sous-modules (`browser_dispatch`, `projects_handlers`, `shell_handlers`, `studio_dispatch`) + suppression de 7 handlers Drive morts. |
| `resources/ui-v2/src/components/studio/StudioInspector.svelte` | **Fait (v1.10.1)** | Découpé en 4 sous-composants sous `components/studio/inspector/` (`InspectorProjectDetails`, `InspectorAnimationTab`, `InspectorMediaTab`, `InspectorTextTab`). |
| `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` | **Fait (v1.11.0)** | Découpé en 4 modules sous `components/studio/timeline/` (`timelineHelpers.ts`, `TimelineShareBar`, `TimelineContextMenu`, `TimelineModals`) + correction de 5 icônes UTF-8. |
| `resources/ui-v2/src/styles/studio.css` | **Fait (v1.11.1)** | Scindé en `studio-layout.css`, `studio-timeline.css`, `studio-comparison.css`, `studio-code-artefacts.css` importés depuis `studio.css`. |
| `resources/ui-v2/src/lib/studio.svelte.ts` | **Fait (v1.12.0)** | Extraction des types et helpers purs dans `lib/studio/{studioTypes.ts, studioHelpers.ts}` à parité 100 % des exports. |
| `resources/ui-v2/src/components/motion/MotionTemplatesView.svelte` | **Fait (v1.12.1)** | Découpé en `motionTemplateHelpers.ts`, `MotionTemplateCatalogCard.svelte` et `MotionTemplateStoryboardCard.svelte`. |
| `src/ui_bridge/studio_lot1a.rs` & `studio_lot1b_timeline.rs` | **Fait (v1.13.0)** | Renommés en `studio_assets.rs` et `studio_timeline_ops.rs` avec alias `pub use` zéro-coût et contrats RPC 100 % inchangés. |

---

## 3. Journal d'exécution des lots

| Lot | Bundle SemVer | Objectif | Statut |
| :--- | :--- | :--- | :--- |
| **M1** | `tc_v1.9.0_arch_docs_and_cleanup_tooling` | Création de `docs/ARCHITECTURE.md`, `docs/INDEX.md`, `docs/maintenance-roadmap.md` et `packaging/Invoke-WorkspaceCleanup.ps1` (ASCII pur, `-DryRun` par défaut). | **Appliqué** |
| **M2a** | `tc_v1.9.1_clippy_ui_bridge_and_core_fixes` | Résolution de 9 erreurs `clippy -D warnings` (`ui_bridge/{mod,motion,scripts,studio_visuals}.rs`, `webview_host.rs`, `worktree_runtime.rs`) + `cargo clippy --fix` local (617 → 348). | **Appliqué** |
| **M3** | `tc_v1.10.0_ui_bridge_handlers_modularization` | Découpage de `src/ui_bridge/handlers.rs` (73 Ko → 15 Ko) en 4 sous-modules métiers + extension de `parity_contract_tests.rs`. | **Appliqué** |
| **M4a** | `tc_v1.10.1` + `tc_v1.10.2` | Déblocage `motion_painter.rs:735` pour `clippy --fix` test + découpage de `StudioInspector.svelte` en 4 sous-composants `inspector/*`. | **Appliqué** |
| **M2b** | `tc_v1.10.3_clippy_fixes_workpanel_quiz` | Résolution Clippy dans `work_panel.rs` et `quiz_painter.rs` (erreurs Clippy ramenées à 317). | **Appliqué** |
| **M4b** | `tc_v1.11.0_timeline_strip_modularization_and_lifecycle_clippy` | Découpage de `StudioTimelineStrip.svelte` en 4 modules `timeline/*` + fix UTF-8 + Clippy `flow_browser/lifecycle.rs`. | **Appliqué** |
| **M4c** | `tc_v1.11.1_studio_css_split_and_flow_clippy` | Découpage de `studio.css` en 4 feuilles métiers + Clippy `flow_browser/{human_verification,page_recovery}.rs` + mise à jour roadmap. | **Appliqué** |
| **M5a** | `tc_v1.12.0_studio_store_modularization_and_sites_clippy` | Extraction `lib/studio/{studioTypes,studioHelpers}.ts` + Clippy `dock_ui_tests.rs` & `browser_job.rs`. | **Appliqué** |
| **M5b** | `tc_v1.12.1_motion_templates_split_and_drive_clippy` | Découpage `MotionTemplatesView.svelte` (fin de la modularisation UI v2) + Clippy `google_drive/mod.rs`. | **Appliqué** |
| **M5c** | `tc_v1.12.2_drive_engine_clippy_and_modularity_contracts` | Clippy `google_drive/engine.rs` + garde-fou de modularité dans `parity_contract_tests.rs` + mise à jour roadmap. | **Appliqué** |
| **M6a** | `tc_v1.13.0_ui_bridge_semantic_rename_and_autosync_clippy` | Renommage `studio_lot1a/1b` → `studio_assets.rs` / `studio_timeline_ops.rs` + Clippy `google_drive/auto_sync.rs`. | **Appliqué** |
| **M6b** | `tc_v1.13.1_browser_tab_rail_clippy_and_roadmap` | Clippy `sites/browser_tab_rail.rs` + mise à jour roadmap. | **Appliqué** |
| **M6c** | `tc_v1.13.2_flow_browser_clippy_fixes` | Résolution des derniers lints Clippy dans `sites/flow_browser.rs` (compteur ramené à 292). | **Appliqué** |
| **M7a** | `tc_v1.14.0_composition_render_split_and_clippy` | Découpage `composition_render.rs` → `composition_render/{scope.rs, limits.rs}` + 6 fixes Clippy (compteur ramené à 286). | **Appliqué** |
| **M7b** | `tc_v1.14.1_migration_modularization` | Découpage `src/migration.rs` (122 Ko) → `migration/{d1_import.rs, browser_import.rs}`. | **Appliqué** |
| **M7c** | `tc_v1.14.2_agent_runtime_state_split_and_roadmap` | Découpage `src/app/agent_runtime_state.rs` (126 Ko) → `agent_runtime_state/{canvas_lease.rs, deferred_preview.rs}` + fix Clippy + mise à jour roadmap. | **En cours** |
| **M7d** | `tc_v1.14.3_motion_support_and_design_split` | Poursuite du découpage des monolithes Rust Priorité 2 (`motion_support.rs`, `design.rs`, `shell_ui.rs`) et réduction Clippy vers 0. | Planifié |

## Mise à jour du 2026-12-06

- **Porte 1 (Workspace Hygiene)** : **PASS** (`test-gui-snapshots-studio-rebuild.tmp.mjs` supprimé, 12 scripts `.ps1` de `packaging/` convertis en ASCII pur).
- **Porte 2 (Modularity Budget)** : `storage.rs`, `text_audio.rs`, `editing_studio_composition_ui.rs`, `editing_studio_script_visuals_ui.rs`, `editing_studio_text_audio_ui.rs`, `timeline_edit.rs`, `sites.rs`, `app_state.rs` et `composition_editor.rs` découpés sous 200 Ko.
- **Porte 3 (Cargo Check)** : **PASS** (0 erreur sur `--all-targets`).
- **Porte 4 (Cargo Clippy `-D warnings`)** : **PASS** (0 warning / 0 erreur sur toutes les cibles).
- **Porte 5 (Cargo Test)** : **PASS** (1 781 tests unitaires + 7 tests `no_unprotected_commands` verts).
- **Porte 6 (UI v2)** : **PASS** (`pnpm check` à 0 erreur, `pnpm build` régénéré dans `dist/index.html`).

## Clôture du Plan Directeur Agent-First (2026-12-09)

- **Éradication `egui`/`eframe` (Lots E1/E2)** : suppression définitive du rendu `egui`/`eframe`, bascule intégrale sur l'hôte natif WebView2 + Svelte 5 (`ui_v2_tao`).
- **Architecture Agent-First live & Audio natif (Lot A1)** : introduction de `desktop.inspect`, synchronisation temps réel du runtime agents et du moteur audio natif dans UI v2.
- **Assainissement Shell / Timelines / Workflows (Lots S1/S2)** : modularisation de `state.svelte.ts` (≤ 32 500 o), séparation stricte des composants Studio, zéro fichier UI v2 > 45 Ko.
- **Finition transversale & Porte Qualité 6/6 (Lot U1)** : palette de commandes globale `Ctrl+K` (`CommandPaletteModal.svelte`) avec occlusion CEF propre, panneau live `SettingsAgentHealthCard.svelte`, audit 100 % `tokens.css` clair/sombre, états vides actionnables et validation finale 6/6 PASS (`FAIL: 0, WARN: 0`).

## Clôture du Plan Directeur *Pilotage Agent 100 % Scriptable* (Lots C1–C4, 2026-12-09)

- **Lots C1–C4 validés :** Registre SSOT unifié (`agent index/search/suggest/history`), observabilité `desktop inspect`, acquittement UI v2 réel (`UiDecision::Deferred` + `agent.live.ack` + `agentControlHandler.ts`), parité CLI complète (`projects archive/unarchive`, `settings update`, 9 ops `editing-studio motion *`, 5 ops `editing-studio audio *`), durcissement OSR (`validate_offscreen_renderer_url_for_project`).
- **Preuve CI 100 % couverture :** `agent_full_coverage_contract` (`wired_live: 33`, `unwired_live: 0`) et `agent_registry_integrity_and_zero_egui_leak` bloquants.
- **Stabilisation tests parallèles :** garde RAII partagé `ProjectRootEnvGuard` dans `src/project_root.rs` (`script_visuals.rs` migré).
- **UI v2 branchée sur `agent.registry.*` :** `CommandPaletteModal.svelte` (`Ctrl+K`) et `AgentRegistrySuggestionsBar.svelte` dans `AgentScriptsScreen.svelte`.
