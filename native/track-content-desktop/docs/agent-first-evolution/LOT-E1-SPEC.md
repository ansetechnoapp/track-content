# LOT-E1-SPEC — Purge complète des écrans `egui`, levée de la règle 1:1 et bascule UI v2 par défaut

Date : 2026-12-08 (révision 1.1 — cartographie complète des exports `crate::app::*`)  
Dépendances : Aucune (premier lot de `docs/agent-first-evolution/MASTER-PLAN.md`)  
Objectif : **Faire de UI v2 l'unique interface graphique de Track Content Desktop et supprimer 100 % du code d'interface `egui` sans laisser le moindre code mort**, tout en conservant intacte la coque fenêtre `eframe` minimale dans `src/ui_v2/mod.rs` (qui sera remplacée par `tao` et retirée de `Cargo.toml` au **Lot E2**).

---

## 1. Périmètre exact et frontière E1 vs E2 vs A1

### Dans le périmètre de E1 (obligatoire)
1. Mise à jour des règles canoniques et de la documentation (fin de la règle de parité stricte 1:1 `egui`, UI v2 devient l'unique interface).
2. Bascule du point d'entrée `src/desktop_main.rs` sur `LaunchMode::UiV2` par défaut et suppression de `LaunchMode::LegacyEgui`, `--ui=egui`, `--gui-snapshot`, `--gui-dock-resize-check`.
3. Audit mécanique par `rg` de toutes les références à `crate::app::` et `egui` hors de `src/app/`.
4. Extraction vers `src/services/` des **seules** fonctions métier non-UI encore appelées par `src/ui_bridge/`, `src/agent_cli/`, `src/editing_studio/`, `src/sites/` ou les tests actifs (incluant les 4 ponts exacts déjà cartographiés en Section 3).
5. Suppression complète de `src/app.rs`, du dossier `src/app/`, et de tous les fichiers/méthodes d'interface `egui` orphelins (`ui_theme.rs`, `shell_icons.rs`, `gui_diagnostics*`, `work_panel.rs`, `bottom_panel.rs`, méthodes `ui(&mut egui::Ui, ...)` dans `hyperframes_studio.rs`, `sites/`, `terminal.rs`, dossier `resources/ui-v2/parity/`).
6. Nettoyage complet de tous les warnings `dead_code` / `unused_imports` induits par la suppression de `src/app/` afin que `cargo clippy --all-targets -- -D warnings` passe avec **0 avertissement**.
7. Rédaction de `docs/agent-first-evolution/LOT-E1-REPORT.md` incluant l'inventaire exact des occurrences restantes d'`eframe`/`egui` pour amorcer le Lot E2.

### Hors périmètre de E1 (NE PAS supprimer / modifier ici)
- **Réservé au Lot E2 :** ne **pas** modifier `Cargo.toml` (retrait d'`eframe`/`egui_extras` et ajout de `tao` se font en E2). Conserver l'hôte fenêtre minimal `UiV2HostApp` dans `src/ui_v2/mod.rs` et les signatures temporaires `eframe::Frame` / `egui::Context` / `egui::Rect` strictement nécessaires à `src/ui_v2/`, `src/webview_host.rs`, `src/sites/` et `src/hyperframes_studio.rs`.
- **Réservé au Lot A1 (NE JAMAIS SUPPRIMER) :** conserver intacts `src/agent_runtime/` (`mod.rs`, `actor.rs`, `contract.rs`, `store.rs`, `tests.rs`), `src/agent_cli/` (dont `desktop.rs`) et `src/editing_studio/native_playback/` (`engine.rs`, `metering.rs`, `audio.rs`, `video.rs`, `clock.rs`, `motion_cache.rs`, painters). Leur raccordement live à `UiV2HostApp` est le Lot A1.

---

## 2. Étape 1 — Mise à jour des règles canoniques et de la documentation

Mettre à jour les fichiers suivants pour refléter la décision définitive « UI v2 unique, API-First / Agent-First, zéro code mort `egui` » :

1. `memory/agents/07-logiciel-de-bureau.md` :
   - Remplacer la section « Migration UI v2 (`--ui=v2`) — Règle absolue de parité stricte 1:1 avec `egui` » par **« Interface unique UI v2 (WebView2 + Svelte 5) & Doctrine Agent-First »** :
     - UI v2 est l'unique interface Desktop (lancée par défaut sans flag).
     - `egui` est définitivement supprimé (aucune référence de parité 1:1 à maintenir).
     - Règle **API-First / Agent-First** : toute nouvelle capacité métier est exposée en Rust (CLI / JSON-RPC + événement WebSocket) avant ou en même temps que son exposition Svelte.
     - Règle **Zéro code mort** et synchronisation obligatoire `resources/ui-v2/src/` ↔ `resources/ui-v2/dist/index.html` via `pnpm` exclusivement.
2. `AGENTS.md`, `memory/agents/INDEX.md`, `.agents/skills/native-ui-ux-motion/SKILL.md` :
   - Mettre à jour les pointeurs qui mentionnaient la parité stricte 1:1 `egui` afin qu'ils pointent vers la nouvelle règle UI v2 unique & Agent-First dans `07-logiciel-de-bureau.md`.
3. `native/track-content-desktop/docs/ui-v2-migration.md` :
   - Marquer la migration `egui -> UI v2` comme **clôturée / remplacée** par `docs/agent-first-evolution/MASTER-PLAN.md`, documenter le lancement direct sans flag et supprimer la consigne de comparaison côte à côte `egui`.
4. `native/track-content-desktop/docs/ARCHITECTURE.md` et `native/track-content-desktop/docs/INDEX.md` :
   - Retirer la branche `Shell egui` du schéma d'architecture et des tableaux de modules (`src/app/*`, `shell_ui.rs`, `ui_theme.rs`, `shell_icons.rs`, `gui_diagnostics*`).
   - Ajouter `src/services/` et `docs/agent-first-evolution/MASTER-PLAN.md` dans `ARCHITECTURE.md` et `docs/INDEX.md`.
5. `scripts/bridge-watch.ps1` :
   - Mettre à jour le bloc qui génère `bridge-rules.md` pour remplacer la mention `REGLE ABSOLUE UI v2 ... migration stricte 1:1 de l'interface egui` par la règle **UI v2 unique, Agent-First, zéro code mort, sources `src/` synchronisées avec `dist/` via `pnpm`**.
   - **Contrainte stricte :** conserver `scripts/bridge-watch.ps1` en **ASCII pur** (`NonASCII = 0`, `ParseErrors = 0`).

---

## 3. Étape 2 — Audit mécanique & Extraction des helpers non-UI vers `src/services/`

Avant toute suppression, exécuter :
```powershell
rg -n "crate::app|super::app|mod app\b" native/track-content-desktop/src native/track-content-desktop/tests
```

### Dépendances déjà cartographiées lors de l'audit cloud (4 points exacts)
1. **`src/ui_bridge/studio_audio.rs`** importe :
   ```rust
   use crate::app::audacity_sources_support::{audacity_stdout_json, validate_audacity_project_path};
   ```
   -> Extraire dans `native/track-content-desktop/src/services/audacity.rs` (avec leurs helpers et tests unitaires purs, 0 dépendance `egui`).
2. **`src/ui_bridge/studio_comparison.rs`** importe :
   ```rust
   use crate::app::{ComparisonExampleTarget, ComparisonShareReceipt, share_comparison_bundle_sync};
   ```
   -> Extraire dans `native/track-content-desktop/src/services/context_share/comparison.rs` (depuis `src/app/agent_context_share/comparison.rs`, sans `egui`).
3. **`src/ui_bridge/studio_timeline_ops.rs`** appelle :
   ```rust
   crate::app::share_composition_selection_sync(...)
   ```
   -> Extraire dans `native/track-content-desktop/src/services/context_share/mod.rs` (depuis `src/app/agent_context_share.rs`, sans `egui`, en conservant `ShareReceipt` et ses helpers d'export de dossier/manifest/résumé/clipboard).
4. **`src/ui_bridge/studio_video_review.rs`** appelle :
   ```rust
   crate::app::share_review_instant_sync(...)
   ```
   -> Extraire également dans `native/track-content-desktop/src/services/context_share/mod.rs` (depuis `src/app/agent_context_share.rs`, sans `egui`).

Créer `native/track-content-desktop/src/services/mod.rs` exposant :
- `pub mod audacity;`
- `pub mod context_share;` (réexportant `ComparisonExampleTarget`, `ComparisonShareReceipt`, `share_comparison_bundle_sync`, `share_composition_selection_sync`, `share_review_instant_sync`).
- Tout autre sous-module pur (`< 200 Ko`) détecté par le `rg` ci-dessus dans `src/agent_cli/`, `src/editing_studio/`, `src/sites/`, `src/google_drive/`, `src/storage/` ou `tests/`.

**Règle stricte :** aucun fichier dans `src/services/` ne doit importer `egui` ou `eframe`, ni contenir de code mort (ne déplacer que les symboles réellement utilisés et leurs tests unitaires).

---

## 4. Étape 3 — Bascule de `src/desktop_main.rs` et suppression du mode `LegacyEgui`

Dans `native/track-content-desktop/src/desktop_main.rs` :
1. Retirer `mod app;`, `mod gui_diagnostics;`, `mod shell_icons;`, `mod ui_theme;`, `mod work_panel;`, `mod bottom_panel;` (après vérification que `bottom_panel` / `work_panel` n'ont plus aucun appelant hors `app/`).
2. Ajouter `mod services;`.
3. Simplifier `enum LaunchMode` :
   ```rust
   #[derive(Clone, Debug, PartialEq, Eq)]
   enum LaunchMode {
       UiV2 { dev_url: Option<String> },
       UiBridgeOnly { dev_url: Option<String> },
       Cli(Vec<String>),
   }
   ```
4. Mettre à jour `resolve_launch_mode(args: &[String])` :
   - Si `--ui=egui` ou `--ui-egui` est passé : afficher une erreur claire via `report_agent_cli_error(Some("launch"), "Le mode egui a été supprimé : lancez Track Content Desktop sans flag (UI v2 est l'interface unique).")` et quitter avec le code `2`.
   - Si `--ui-bridge-only` ou `--ui=v2-bridge` : `LaunchMode::UiBridgeOnly { dev_url }`.
   - Si `remaining.is_empty()` (avec ou sans `--ui=v2` / `--ui-v2` pour rétrocompatibilité des raccourcis existants) : **`LaunchMode::UiV2 { dev_url }`** (interface par défaut !).
   - Sinon : `LaunchMode::Cli(remaining)`.
5. Supprimer dans `main()` :
   - Les blocs `--gui-dock-resize-check` et `--gui-snapshot` (`gui_diagnostics`).
   - Le bloc `eframe::run_native(..., TrackContentApp::new())` en fin de `main()`.
6. Mettre à jour le test unitaire `egui_is_default_with_ui_v2_opt_in_and_cli_preserved` -> `ui_v2_is_default_with_cli_and_bridge_preserved` pour vérifier que `resolve_launch_mode(&[]) == LaunchMode::UiV2 { dev_url: None }` et `resolve_launch_mode(&["--ui=v2".to_owned()]) == LaunchMode::UiV2 { dev_url: None }`.

---

## 5. Étape 4 — Suppression complète des fichiers et méthodes UI `egui` (Zéro code mort)

### A. Fichiers et dossiers à supprimer entièrement
1. `native/track-content-desktop/src/app.rs` et **tout** le dossier `native/track-content-desktop/src/app/` (après extraction des helpers non-UI vers `src/services/`).
2. `native/track-content-desktop/src/ui_theme.rs` (dans `src/ui_v2/mod.rs`, remplacer `crate::ui_theme::error(ui)` par `egui::Color32::from_rgb(239, 68, 68)` temporairement jusqu'au Lot E2).
3. `native/track-content-desktop/src/shell_icons.rs`.
4. `native/track-content-desktop/src/gui_diagnostics.rs` et tout `native/track-content-desktop/src/gui_diagnostics/`.
5. `native/track-content-desktop/src/work_panel.rs` et `native/track-content-desktop/src/bottom_panel.rs` (si `read_listening_ports`/`parse_netstat_line` n'est utilisé par aucun RPC `ui_bridge`, supprimer entièrement ; sinon déplacer uniquement les fonctions pures dans `src/services/ports.rs`).
6. `native/track-content-desktop/resources/ui-v2/parity/` (si présent sur disque).

### B. Nettoyage des méthodes UI `egui` dans les modules conservés
Passer en revue chaque fichier restant contenant `egui::Ui` (`rg -l "egui::Ui" native/track-content-desktop/src`) :
1. **`src/hyperframes_studio.rs` :** supprimer `pub fn ui(&mut self, ui: &mut egui::Ui, ...)` dans `#[cfg(windows)]` et `#[cfg(not(windows))]`. Conserver `snapshot()`, `execute_*()`, `readiness()`, `set_active_project()`, `sync_browser()`, `stop_owned_previews()`, `is_ready_for_viewport()` et les tests unitaires.
2. **`src/sites.rs` et `src/sites/*` :**
   - Supprimer les fichiers purement `egui` : `src/sites/browser_tab_rail.rs`, `src/sites/favorites_panel.rs`, `src/sites/flow_browser/ui.rs`, `src/sites/dock_ui_tests.rs` (si une fonction pure non-UI est appelée par `ui_bridge/browser.rs` ou `sites/workspace_routing.rs`, la déplacer sans `egui` dans `src/sites/`).
   - Supprimer toute méthode `ui(&mut egui::Ui, ...)` / `show(&mut egui::Ui, ...)` dans `sites.rs`, `sites/bookmarks.rs`, `sites/flow_browser.rs`, etc.
   - Conserver intactes toutes les fonctions utilisées par `ui_v2/mod.rs` (`poll`, `execute_browser_ui_command`, `sync_browser`, `browser_snapshot`), `ui_bridge/browser.rs`, `ui_bridge/home.rs`, `ui_bridge/studio_assets.rs` et `agent_cli`.
3. **`src/terminal.rs` :**
   - Supprimer tout rendu `egui::Ui` (`show`, `ui`, etc.) et conserver uniquement le backend PTY (`Workspace`, `ManagedProcessHandle`, `start_managed_process_tab`, etc.) utilisé par `hyperframes_studio.rs` et les tests.
4. **Chasse systématique au code mort dans tout `src/` :**
   - Lancer `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets -- -D warnings`.
   - Supprimer **réellement** tout code mort `egui`-only dans `src/layout.rs` (ex. fonctions purement `egui`), `src/audio_preview.rs`, `src/demo_media.rs`, `src/project_coordinator.rs`, `src/editing_studio/workspace/*`, etc.
   - **Exception contrôlée Lot A1 uniquement :** ne **jamais** supprimer `src/agent_runtime/` ni `src/editing_studio/native_playback/` (ni `metering.rs`) qui seront raccordés en **Lot A1**. Si un symbole de ces 2 modules déclenche un warning `dead_code` uniquement parce que `src/app.rs` a été retiré avant le Lot A1, annoter ce symbole précisément avec `#[allow(dead_code)] // LOT-A1: pending UiV2HostApp wiring` et **lister exhaustivement chaque annotation `LOT-A1` dans `LOT-E1-REPORT.md`** pour suppression garantie au Lot A1. Interdiction absolue d'utiliser `#[allow(dead_code)]` ailleurs.
5. **Nettoyage métadonnées `egui` obsolètes dans `ui_bridge` / `ui-v2` :**
   - Dans `src/ui_bridge/handlers/shell_handlers.rs`, `resources/ui-v2/src/lib/types.ts` et les composants Settings qui liraient `backupBranch` / `backupCommit`, retirer les références obsolètes à `backup/pre-ui-v2-egui-2026-12-03` (et mettre à jour les sources Svelte/TS puis recompiler `dist/index.html` via `pnpm`).
   - Vérifier les tests et scripts `packaging/` (notamment `tests/no_unprotected_commands.rs` ou tout script appelant `--ui=egui` / `--gui-snapshot`) afin qu'aucune cible Cargo ne casse.

---

## 6. Critères d'Acceptation Bloquants (Portes de Validation Lot E1)

Exécuter **séquentiellement** (ne jamais paralléliser les commandes Cargo) :

1. `rg -n "egui::Ui|CentralPanel|TopBottomPanel|SidePanel|ScrollArea|egui::Grid|egui::Button" native/track-content-desktop/src` -> **0 occurrence** (hors éventuel fallback `init_error` minimal dans `src/ui_v2/mod.rs` qui disparaîtra en E2).
2. `native/track-content-desktop/src/app.rs`, `native/track-content-desktop/src/app/`, `src/ui_theme.rs`, `src/shell_icons.rs`, `src/gui_diagnostics*`, `src/work_panel.rs`, `src/bottom_panel.rs` n'existent plus.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0 (0 erreur)**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0 (100 % PASS)**.
6. `pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build` -> **code 0 (0 erreur)** et `dist/index.html` synchronisé.
7. `scripts/bridge-watch.ps1` : **ASCII pur strict** (`NonASCII = 0`, `ParseErrors = 0`).
8. **Rapport obligatoire :** créer `native/track-content-desktop/docs/agent-first-evolution/LOT-E1-REPORT.md` contenant :
   - Liste des fichiers supprimés et volume exact (nombre de fichiers + Ko retirés).
   - Liste des fichiers créés sous `src/services/` et leurs tests.
   - Liste exhaustive (vide si 0) des éventuelles annotations temporaires `// LOT-A1`.
   - Résultats exacts des 6 commandes de validation ci-dessus.
   - Inventaire exact (`rg -l "egui|eframe" native/track-content-desktop/src`) des fichiers résiduels dépendant encore de la coque fenêtre `eframe`/`egui` pour amorcer immédiatement le **Lot E2** (`tao` + retrait de `eframe`/`egui_extras` de `Cargo.toml`).
