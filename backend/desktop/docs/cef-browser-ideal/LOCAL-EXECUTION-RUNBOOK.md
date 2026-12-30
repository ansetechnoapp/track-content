# LOCAL-EXECUTION-RUNBOOK — Finalisation, Build & Portes du Chantier Navigateur CEF Idéal (Vagues P0 -> P2)

- **Date :** 2026-12-30
- **Destinataire :** Agent local d'exécution
- **Contexte :** 100 % du code principal des Vagues **P0**, **P1**, **P2-A** et **P2-B** a déjà été livré en mode `code-only` via Auto-Bridge v3 (`tc_v1.256.0` -> `tc_v1.259.0`).
- **Règle d'audit bloquant :** **NE FAIS AUCUN COMMIT GIT** à la fin de ce runbook. L'Architecte Cloud effectuera un audit minutieux ligne par ligne de l'intégralité de ton `git diff` et de ton rapport `EXECUTION-REPORT.md` avant tout commit.
- **Règle CPU :** utilise les **8/8 cœurs logiques** (zéro `--jobs 2` / `-Jobs 2`).
- **Fichiers protégés (0 diff autorisé) :** `Cargo.toml`, `Cargo.lock`, `backend/desktop/Cargo.toml`, `backend/desktop/Cargo.lock`, `backend/desktop/browser-runtime/Cargo.toml`, `package.json`, `pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs`, `frontend/desktop-ui/src/lib/state.svelte.ts`, `frontend/desktop-ui/src/lib/studio.svelte.ts`, `backend/desktop/browser-runtime/src/native_window_guard.rs`, `backend/desktop/browser-runtime/src/native_viewport.rs`, `backend/desktop/src/ui_v2/browser_occlusion.rs`, `backend/desktop/src/ui_v2/cef_idle_reaper.rs`, `backend/desktop/src/sites/tab_suspender.rs`.
- **Interdictions absolues :** zéro `#[allow(dead_code)]` ajouté, zéro `std::process::Command::new` brut ajouté (utiliser `crate::system_command::background_command`), zéro couleur `#hex`/`rgba(...)` ajoutée dans `frontend/desktop-ui/src/`.

---

## Section 1 — Les 4 micro-raccordements locaux obligatoires (hors périmètre bundle)

Applique ces 4 étapes dans l'ordre exact avant de compiler :

### 1.1 `scripts/bridge-watch.ps1` (ASCII pur strict : 0 caractère > 127)
1. Dans `$ExcludedLogDirNames` (autour de la ligne 112), ajoute `"cef-browser"` et `"cef-canvas-renderer"` :
   ```powershell
   $ExcludedLogDirNames = @(
       "ui-v2-webview", "EBWebView", "CEF", "cef-browser", "cef-canvas-renderer",
       "leveldb", "Local Storage", "Session Storage", "IndexedDB", "Cache",
       "Code Cache", "GPUCache", "Service Worker"
   )
   ```
2. Dans `Test-TextLogFile` (ligne ~985) **et** dans `Start-LogSourceScan` (ligne ~1069), remplace `[System.IO.File]::OpenRead(...)` par une ouverture partagée tolérant les écritures concurrentes :
   - Ligne ~985 :
     ```powershell
     $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
     ```
   - Ligne ~1069 :
     ```powershell
     $stream = [System.IO.File]::Open($file.FullName, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
     ```
3. Vérifie impérativement `scripts/bridge-watch.ps1` avec le parseur AST PowerShell (`[System.Management.Automation.Language.Parser]::ParseFile`) et contrôle **0 octet non-ASCII (> 127)**.

### 1.2 `backend/desktop/src/sites/bookmarks.rs` (compteurs de révision pour dirty flag 100 % événementiel)
Ajoute `AtomicU64` + `Ordering` dans les imports `std::sync::atomic` :
1. Sur `SyncController` :
   - Ajoute le champ `revision: Arc<AtomicU64>` (initialisé à `Arc::new(AtomicU64::new(0))`, cloné et passé à `bookmark_reader(...)`, et incrémenté via `revision.fetch_add(1, Ordering::Release)` chaque fois que `shared.write()` modifie `SyncSnapshot`).
   - Ajoute la méthode publique :
     ```rust
     pub fn revision(&self) -> u64 {
         self.revision.load(Ordering::Acquire)
     }
     ```
2. Sur `LegacyMigrationController` :
   - Ajoute le champ `revision: Arc<AtomicU64>` (initialisé à `Arc::new(AtomicU64::new(0))`, cloné et passé à `legacy_migration_worker(...)` et à `publish_legacy_migration_view(...)`, incrémenté via `revision.fetch_add(1, Ordering::Release)` dans `publish_legacy_migration_view` et `set_last_error`).
   - Ajoute la méthode publique :
     ```rust
     pub fn revision(&self) -> u64 {
         self.revision.load(Ordering::Acquire)
     }
     ```

### 1.3 `backend/desktop/src/sites/media_helpers.rs` (retrait `ExtensionsPickLocal` mort + dirty flag complet `Workspace`)
1. Dans `pub struct Workspace` et `impl Default for Workspace`, ajoute 3 champs :
   ```rust
   workspace_browser_dirty: bool,
   last_bookmarks_sync_revision: u64,
   last_bookmarks_migration_revision: u64,
   ```
   (initialisés à `false, 0, 0`).
2. Dans `Workspace::poll` : quand `self.rail_preference.poll(ctx, Database::open)` renvoie `Some(error)`, positionne `self.workspace_browser_dirty = true;`.
3. Dans `Workspace::take_browser_state_push_pending(&mut self) -> bool` :
   ```rust
   pub fn take_browser_state_push_pending(&mut self) -> bool {
       let bookmarks_rev = self.bookmarks_sync.revision();
       let bookmarks_changed = bookmarks_rev != self.last_bookmarks_sync_revision;
       self.last_bookmarks_sync_revision = bookmarks_rev;
       let migration_rev = self.legacy_bookmarks_migration.revision();
       let migration_changed = migration_rev != self.last_bookmarks_migration_revision;
       self.last_bookmarks_migration_revision = migration_rev;
       let workspace_dirty = std::mem::take(&mut self.workspace_browser_dirty);
       #[cfg(windows)]
       let flow_dirty = self.flow_browser.take_state_push_pending();
       #[cfg(not(windows))]
       let flow_dirty = false;
       flow_dirty || workspace_dirty || bookmarks_changed || migration_changed
   }
   ```
4. Dans `Workspace::try_browser_ui_command` :
   - Sur `BrowserUiCommand::RailToggle`, `BrowserUiCommand::DockOverlaySet(open)`, `BrowserUiCommand::SessionSelect` (branche `"principal"`), positionne `self.workspace_browser_dirty = true;`.
   - **Supprime** les 3 lignes mortes `BrowserUiCommand::ExtensionsPickLocal(kind) => { self.flow_browser.pick_and_install_local_extension(&kind, ctx) }` (la variante `ExtensionsPickLocal` et la méthode `pick_and_install_local_extension` ont été retirées en P2-B).

### 1.4 Copie des 2 façades `agent-control/` puis nettoyage du staging
1. Copie exactement :
   - `backend/desktop/docs/cef-browser-ideal/agent-control-patches/browser-ensure.mjs` -> `backend/desktop/agent-control/browser-ensure.mjs`
   - `backend/desktop/docs/cef-browser-ideal/agent-control-patches/web-proof-capture.mjs` -> `backend/desktop/agent-control/web-proof-capture.mjs`
2. Vérifie que les SHA-256 des destinations correspondent aux sources, puis **supprime entièrement** le dossier temporaire `backend/desktop/docs/cef-browser-ideal/agent-control-patches/`.

### 1.5 Parité RPC & tests de contrat
1. Exécute `pnpm run desktop:rpc-catalog` (ou `node backend/desktop/agent-control/rpc-catalog.mjs --write`) pour synchroniser `backend/desktop/schemas/ui-rpc-methods.v1.json` suite au retrait de `browser.extensions.pick_local`.
2. Si `backend/desktop/src/ui_bridge/parity_contract_tests.rs` ou `backend/desktop/src/agent_cli/desktop_rpc.rs` référence encore `browser.extensions.pick_local`, retire cette entrée morte. Ajoute aussi dans `expected_paths` de `parity_contract_tests.rs` les nouveaux modules créés :
   - `src/sites/flow_browser/transport.rs`
   - `src/sites/flow_browser/extensions_sync.rs`
   - `src/sites/flow_browser/session_catalog.rs`
   - `src/sites/flow_browser/project_binding.rs`
   - `src/sites/flow_browser/tab_snapshot.rs`
   - `browser-runtime/src/host/restore_plan.rs`
   - `browser-runtime/src/host/offscreen_host.rs`
   - `browser-runtime/src/host/downloads_host.rs`
   - `browser-runtime/src/host/surface_handlers.rs`
   - `browser-runtime/src/host/lifetime_handler.rs`

---

## Section 2 — Vérification & Rebuild de `browser-runtime` (CEF 154)

*(Ferme Track Content Desktop s'il tourne avant de lancer `build.mjs`.)*

1. `cargo clippy --manifest-path backend/desktop/browser-runtime/Cargo.toml --all-targets -- -D warnings` -> **code 0 (0 warning)** (corrige toute erreur de visibilité/import dans `browser-runtime/src/host/*.rs` ou `keyboard_relay.rs` si rencontrée, sans `#[allow(dead_code)]`).
2. `cargo test --manifest-path backend/desktop/browser-runtime/Cargo.toml` -> **100 % PASS (0 failed)**.
3. Recompile et republie le runtime CEF + `runtime.json` :
   ```powershell
   node backend/desktop/browser-runtime/build.mjs --incremental
   ```
   *(Si `--incremental` refuse car `.tmp/cef/release/track_content_browser.dll` est absent, lance `node backend/desktop/browser-runtime/build.mjs`.)*
   Confirme que le log affiche `LongPathsEnabled=...` (preuve du nouveau garde-fou `MAX_PATH`) et que `backend/desktop/runtime/cef/154.0.34/runtime.json` est actualisé avec les nouvelles empreintes SHA-256.

---

## Section 3 — Portes de Validation Desktop Complètes (8/8 cœurs)

Exécute dans l'ordre exact et corrige proprement toute erreur de compilation/lint/test jusqu'au **code retour 0** sur chaque porte :

1. **Frontend UI v2 :**
   - `pnpm --dir frontend/desktop-ui check` -> **0 error**
   - `pnpm --dir frontend/desktop-ui build` -> **code 0**
2. **Clippy Workspace Rust strict :**
   - `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings` -> **0 error, 0 warning**
3. **Suites `cargo test` ciblées :**
   - `cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop sites::`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop ui_v2::`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop browser_agent_cli::`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --workspace desktop_rpc`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop parity_contract_tests`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --test no_unprotected_commands`
4. **Tests Node :**
   - `node --test backend/desktop/tests/browser-ensure.test.mjs` -> **100 % PASS**
5. **Porte Qualité & Modularité :**
   - `powershell -ExecutionPolicy Bypass -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests` -> **PASS (`FAIL: 0, WARN: 0`)**, `Rust > 200 KB: 0`, `UI v2 > 45 KB: 0`.
   - Vérifie explicitement que `backend/desktop/browser-runtime/src/host.rs` **< 95 KiB** et `backend/desktop/src/sites/flow_browser.rs` **< 95 KiB**.
6. **Build binaire debug :**
   - `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop` -> **code 0**.

---

## Section 4 — Rapport Obligatoire (`EXECUTION-REPORT.md`)

Rédige `backend/desktop/docs/cef-browser-ideal/EXECUTION-REPORT.md` contenant :
1. **Verdict ligne 1** (`PASS` ou `ECHEC`).
2. **Tableau exhaustif de tous les fichiers créés / modifiés / supprimés** (avec leurs tailles exactes en octets et KiB).
3. **Liste exacte des ajustements locaux** éventuellement apportés pour corriger compilation, Clippy ou tests (fichier, ligne, cause, correction).
4. **Résultats chiffrés bruts** de toutes les portes des Sections 1, 2 et 3 (`browser-runtime` clippy/test/build, `pnpm check/build`, `cargo clippy --workspace`, chaque suite `cargo test`, `browser-ensure.test.mjs`, `Invoke-MaintenanceGate.ps1`, `cargo build`, contrôle ASCII/AST sur `scripts/bridge-watch.ps1`).
5. **Vérification 0 diff** sur tous les fichiers protégés et **0 `#[allow(dead_code)]` / 0 `Command::new` brut** ajouté.
6. **Rappel strict :** **aucun `git commit`** effectué (en attente de l'audit Cloud ligne par ligne).
