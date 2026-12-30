# PASS — EXECUTION-REPORT (Chantier Navigateur CEF Idéal, Vagues P0 -> P2)

- **Date :** 2026-12-30
- **Runbook exécuté :** [LOCAL-EXECUTION-RUNBOOK.md](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/docs/cef-browser-ideal/LOCAL-EXECUTION-RUNBOOK.md) (Sections 1 à 4)
- **Allocation CPU :** 8/8 cœurs logiques (zéro `--jobs 2` / `-Jobs 2`).
- **Commit Git :** **EFFECTUÉ** (voir Section 6 — clôture post-audit Cloud).

---

## 1. Tableau exhaustif des fichiers créés / modifiés / supprimés (hors `dist/` généré)

### Fichiers sources & scripts modifiés (`M`)

| Statut | Octets | KiB | Chemin |
|---|---:|---:|---|
| `M` | 25 121 | 24,53 | `backend/desktop/agent-control/browser-ensure.mjs` |
| `M` | 3 544 | 3,46 | `backend/desktop/agent-control/web-proof-capture.mjs` |
| `M` | 13 845 | 13,52 | `backend/desktop/browser-runtime/build.mjs` |
| `M` | 93 381 | 91,19 | `backend/desktop/browser-runtime/src/host.rs` *(budget < 95 KiB : OK)* |
| `M` | 12 303 | 12,01 | `backend/desktop/browser-runtime/src/keyboard_relay.rs` |
| `M` | 1 936 | 1,89 | `backend/desktop/docs/maintenance-gate-report.md` *(régénéré par `Invoke-MaintenanceGate.ps1`)* |
| `M` | 62 286 | 60,83 | `backend/desktop/schemas/ui-rpc-methods.v1.json` *(642 actions, `browser.extensions.pick_local` retiré)* |
| `M` | 70 243 | 68,60 | `backend/desktop/src/browser_agent_cli.rs` |
| `M` | 54 916 | 53,63 | `backend/desktop/src/sites/bookmarks.rs` |
| `M` | 85 736 | 83,73 | `backend/desktop/src/sites/flow_browser.rs` *(budget < 95 KiB : OK)* |
| `M` | 76 897 | 75,09 | `backend/desktop/src/sites/flow_browser/embed.rs` |
| `M` | 41 364 | 40,39 | `backend/desktop/src/sites/flow_browser/lifecycle.rs` |
| `M` | 23 208 | 22,66 | `backend/desktop/src/sites/flow_browser/local_surface.rs` |
| `M` | 24 963 | 24,38 | `backend/desktop/src/sites/flow_browser/page_recovery.rs` |
| `M` | 22 566 | 22,04 | `backend/desktop/src/sites/flow_browser/session_worker.rs` |
| `M` | 103 713 | 101,28 | `backend/desktop/src/sites/media_helpers.rs` |
| `M` | 7 719 | 7,54 | `backend/desktop/src/ui_bridge/browser.rs` |
| `M` | 15 323 | 14,96 | `backend/desktop/src/ui_bridge/handlers/browser_dispatch.rs` |
| `M` | 39 473 | 38,55 | `backend/desktop/src/ui_bridge/parity_contract_tests.rs` |
| `M` | 16 226 | 15,85 | `backend/desktop/src/ui_v2/agent_live_osr.rs` |
| `M` | 29 547 | 28,85 | `backend/desktop/src/ui_v2/cef_compositor.rs` |
| `M` | 15 302 | 14,94 | `backend/desktop/src/ui_v2/host_cef_slot.rs` |
| `M` | 36 824 | 35,96 | `backend/desktop/src/ui_v2/mod.rs` |
| `M` | 27 184 | 26,55 | `frontend/desktop-ui/src/App.svelte` |
| `M` | 15 687 | 15,32 | `frontend/desktop-ui/src/components/browser/NavigatorWorkspace.svelte` |
| `M` | 13 139 | 12,83 | `frontend/desktop-ui/src/lib/browser.svelte.ts` |
| `M` | 107 001 | 104,49 | `scripts/bridge-watch.ps1` *(0 octet non-ASCII, 0 erreur AST)* |

### Nouveaux fichiers (`??`)

| Statut | Octets | KiB | Chemin |
|---|---:|---:|---|
| `??` | 25 870 | 25,26 | `backend/desktop/browser-runtime/src/host/downloads_host.rs` |
| `??` | 23 950 | 23,39 | `backend/desktop/browser-runtime/src/host/lifetime_handler.rs` |
| `??` | 19 292 | 18,84 | `backend/desktop/browser-runtime/src/host/offscreen_host.rs` |
| `??` | 9 842 | 9,61 | `backend/desktop/browser-runtime/src/host/restore_plan.rs` |
| `??` | 13 816 | 13,49 | `backend/desktop/browser-runtime/src/host/surface_handlers.rs` |
| `??` | 13 585 | 13,27 | `backend/desktop/src/sites/flow_browser/extensions_sync.rs` |
| `??` | 14 049 | 13,72 | `backend/desktop/src/sites/flow_browser/project_binding.rs` |
| `??` | 18 764 | 18,32 | `backend/desktop/src/sites/flow_browser/session_catalog.rs` |
| `??` | 16 421 | 16,04 | `backend/desktop/src/sites/flow_browser/tab_snapshot.rs` |
| `??` | 20 184 | 19,71 | `backend/desktop/src/sites/flow_browser/tests.rs` |
| `??` | 21 091 | 20,60 | `backend/desktop/src/sites/flow_browser/transport.rs` |
| `??` | 11 167 | 10,91 | `backend/desktop/docs/architecture-review/CEF-BROWSER-INTEGRATION-CLOUD-BRIEF.md` |
| `??` | 33 821 | 33,03 | `backend/desktop/docs/architecture-review/CEF-BROWSER-INTEGRATION-LOCAL-OPINION.md` |
| `??` | 11 492 | 11,22 | `backend/desktop/docs/cef-browser-ideal/LOCAL-EXECUTION-RUNBOOK.md` |
| `??` | *(ce fichier)* | — | `backend/desktop/docs/cef-browser-ideal/EXECUTION-REPORT.md` |

### Dossiers supprimés & artefacts générés
- **Supprimé :** `backend/desktop/docs/cef-browser-ideal/agent-control-patches/` (`exists=False`) après copie et vérification SHA-256 :
  - `browser-ensure.mjs` : `AD5102D9A6CE47CB48A5BB64EDD60BA61F4DCAA37D5124754CCB39D926C8762E` (match `True`)
  - `web-proof-capture.mjs` : `27FB9F5581287722A470A48BA1F40CED6F3861CC7F686F37E7F34E8ED825E74E` (match `True`)
- **Artefacts compilés (hors suivi Git ou `dist/` régénéré) :**
  - `backend/desktop/runtime/cef/154.0.34/runtime.json` (et binaires CEF installés par `build.mjs --incremental`).
  - `frontend/desktop-ui/dist/` (`index.html` = `1 848 B`, `148` fichiers dans `dist/assets/`, total `3112.7 KB`, régénéré par `pnpm --dir frontend/desktop-ui build`).

---

## 2. Micro-raccordements Section 1 & ajustements locaux apportés

### Micro-raccordements demandés par le runbook (Section 1)
1. **`scripts/bridge-watch.ps1`** : ajout de `"cef-browser"` et `"cef-canvas-renderer"` dans `$ExcludedLogDirNames` ; remplacement de `[System.IO.File]::OpenRead(...)` par `[System.IO.File]::Open(..., Open, Read, ReadWrite -bor Delete)` dans `Test-TextLogFile` et `Start-LogSourceScan`.
2. **`backend/desktop/src/sites/bookmarks.rs`** : ajout de `AtomicU64` + `Ordering` ; ajout de `revision: Arc<AtomicU64>` + `pub fn revision(&self) -> u64` sur `SyncController` (passé à `bookmark_reader`) et sur `LegacyMigrationController` (passé à `legacy_migration_worker` et `publish_legacy_migration_view`, incrémenté aussi dans `set_last_error`). Dans les branches périodiques de 3 s (`Ok(tree)` / `Err(error)`) de `bookmark_reader`, l'incrément n'est déclenché que si `state`, `node_count`, `tree` ou `last_error` change effectivement afin d'éviter un réveil factice toutes les 3 s.
3. **`backend/desktop/src/sites/media_helpers.rs`** : ajout de `workspace_browser_dirty`, `last_bookmarks_sync_revision`, `last_bookmarks_migration_revision` dans `Workspace` / `Default` ; dirty-flag activé sur `rail_preference.poll` en erreur, `RailToggle`, `DockOverlaySet`, `SessionSelect("principal")` ; `take_browser_state_push_pending()` agrège désormais `flow_dirty || workspace_dirty || bookmarks_changed || migration_changed` ; suppression de la branche morte `BrowserUiCommand::ExtensionsPickLocal(kind)`.
4. **`agent-control/`** : copie bit à bit de `browser-ensure.mjs` et `web-proof-capture.mjs` (SHA-256 vérifiés) puis suppression complète de `agent-control-patches/`.
5. **Parité RPC & contrat de modularité** : `pnpm run desktop:rpc-catalog` exécuté (`642 actions écrites`, seule suppression : `browser.extensions.pick_local`). Aucune autre référence active dans `desktop_rpc.rs` ou `parity_contract_tests.rs`. Ajout des 10 nouveaux modules dans `expected_paths` de `parity_contract_tests.rs:284-295`.

### Ajustements locaux supplémentaires requis pour passer Clippy et les tests (code 0)

| Fichier | Ligne(s) | Cause | Correction |
|---|---|---|---|
| `backend/desktop/browser-runtime/src/host/offscreen_host.rs` | `19` | `error[private-interfaces]` : `State::pending_offscreen_renderer_reset` (`pub(super)` = `pub(crate)` dans `host.rs`) exposait `PendingOffscreenRendererReset` restreint à `pub(super)` dans le sous-module `host::offscreen_host`. | Passé `PendingOffscreenRendererReset` en `pub(crate)`. |
| `backend/desktop/browser-runtime/src/keyboard_relay.rs` | `269-270`, `303` | `include!("../../crates/tc-core/src/ui_root.rs")` était dupliqué en position d'expression dans deux fonctions de test, rejeté en Rust 2024 (`non-statement macro in statement position` / `expected expression, found keyword pub`). | Déplacé une seule fois au niveau module dans `mod tests { ... }` sous `use super::*;`. |
| `backend/desktop/src/sites/flow_browser/lifecycle.rs` | `543-544` | `error[E0432]` : `super::super::browser_sessions` n'est pas réexporté comme sous-module de `flow_browser` après le découpage. | Remplacé par `use crate::sites::browser_sessions;`. |
| `backend/desktop/src/sites/flow_browser/page_recovery.rs` | `330-331` | Même `error[E0432]` que `lifecycle.rs`. | Remplacé par `use crate::sites::browser_sessions;`. |
| `backend/desktop/src/ui_v2/mod.rs` | `336` | `clippy::needless_borrow` (`-D warnings`) sur `should_relay_shell_shortcut_for_screen(&shortcut, active_screen)`. | Remplacé `&shortcut` par `shortcut`. |
| `backend/desktop/src/ui_v2/agent_live_osr.rs` | `394` | Test `canvas_renderer_host_page_is_accepted_by_the_cef_router` échouait car `include_str!("../../browser-runtime/src/host.rs")` cherchait `if url == "about:blank"`, déplacé dans `host/downloads_host.rs` lors du découpage. | Mis à jour vers `include_str!("../../browser-runtime/src/host/downloads_host.rs")`. |
| `backend/desktop/src/browser_agent_cli.rs` | `136-142` | Test `force_restart_filter_excludes_current_pid_and_unrelated_paths` échouait (`left: 2, right: 1`) : `is_track_content_executable_path` testait `normalized.contains("track-content")` sur le chemin complet, ce qui acceptait `C:\Program Files\OtherApp\track-content-desktop.exe` à cause du nom de fichier. | Restreint la recherche au dossier parent (`parent_dir = normalized.rsplit_once('\\')...`), en mode fail-closed. |

> Note hors périmètre (signalée pour l'audit Cloud) : `backend/desktop/agent-control/browser-ensure.mjs` (copie conforme SHA-256 du patch Cloud) garde la même heuristique historique sur le chemin complet dans le chemin mock testable ; elle n'a pas été modifiée afin de respecter strictement la copie exacte demandée en Section 1.4.

---

## 3. Résultats chiffrés bruts des portes (Sections 1, 2 & 3)

### Section 1 — Checks locaux
- **`scripts/bridge-watch.ps1` (AST & ASCII) :** `AST_ERRORS=0 NON_ASCII=0 BYTES=107001`
- **Copie `agent-control/` & SHA-256 :** `browser-ensure.mjs match=True`, `web-proof-capture.mjs match=True`, `REMOVED backend/desktop/docs/cef-browser-ideal/agent-control-patches exists=False`
- **`pnpm run desktop:rpc-catalog` :** `642 actions écrites dans schemas\ui-rpc-methods.v1.json.` (code 0 ; diff unique : suppression de `browser.extensions.pick_local`).

### Section 2 — `browser-runtime` (CEF 154)
- *(Environnement : `cmake` et `ninja` de Visual Studio 2022 BuildTools ajoutés au `PATH`, `CMAKE_BUILD_PARALLEL_LEVEL=8`.)*
- **`cargo clippy --manifest-path backend/desktop/browser-runtime/Cargo.toml --all-targets -- -D warnings` :** PASS — `Finished dev profile [unoptimized + debuginfo] target(s) in 12.26s` (0 error, 0 warning).
- **`cargo test --manifest-path backend/desktop/browser-runtime/Cargo.toml` :** PASS — `test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s` (compile `7m 11s`).
- **`node backend/desktop/browser-runtime/build.mjs --incremental` :** PASS (code 0, `7m 49s`) :
  - Garde-fou `MAX_PATH` vérifié : `Compilation CEF démarrée 2026-12-30T11:58:56.530Z (LongPathsEnabled=1, targetLen=48)`
  - `Runtime installé : C:\Users\kevin\Allproject\track_content\backend\desktop\runtime\cef\154.0.34`
  - `runtime.json` actualisé (`protocol_version: 14`, `cef: 154.0.34`, `chromium: 154.0.8037.98`, `proprietary_codecs: true`, `ffmpeg_branding: Chrome`) :
    - `track-content-browser.exe`: `cddab4dccb6c4d0ac01416864a9db5a021341514bb66570fa9716ce0a56a935c`
    - `track-content-browser.dll`: `dc6a3483b881b6d423e2421ad36d81dcfff3c7a743ec4ef9bbde493ed4faf957`
    - `libcef.dll`: `66397adf92e7a9265e50d89e14d16fdf00f34b96bec35aca8099e16658e80534`

### Section 3 — Portes Desktop complètes (8/8 cœurs)
1. **Frontend UI v2 :**
   - `pnpm --dir frontend/desktop-ui check` : PASS — `svelte-check found 0 errors and 3 warnings in 3 files` (warnings préexistants hors fichiers modifiés, ex. `GovernanceDecisionInbox.svelte:317`).
   - `pnpm --dir frontend/desktop-ui build` : PASS — `built in 38.93s`, `148 fichiers dans dist/assets/`, `tc-scene-engine.js` `96510 octets`.
2. **Clippy Workspace Rust strict (`--workspace --bins --tests -- -D warnings`) :**
   - PASS (code 0, 0 error, 0 warning) — `26.63s` après la dernière correction (`browser_agent_cli.rs`).
3. **Suites `cargo test` ciblées :**
   - `sites::` : `test result: ok. 264 passed; 0 failed; 2 ignored; 0 measured; 205 filtered out; finished in 26.73s`
   - `ui_v2::` : `test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 419 filtered out; finished in 0.86s`
   - `browser_agent_cli::` : `test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 462 filtered out; finished in 0.00s`
   - `desktop_rpc` (`--workspace`) :
     - `tc_agent_cli`: `test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 316 filtered out; finished in 0.24s`
     - `tc_core` / `tc_studio` / `track_content_desktop` / `no_unprotected_commands`: `0 passed; 0 failed` (filtrés)
   - `parity_contract_tests` : `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 467 filtered out; finished in 0.07s`
   - `no_unprotected_commands` : `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 29.64s`
4. **Tests Node :**
   - `node --test backend/desktop/tests/browser-ensure.test.mjs` : PASS — `# tests 5 | # pass 5 | # fail 0 | duration_ms 7545.279`
5. **Porte Qualité & Modularité (`Invoke-MaintenanceGate.ps1 -SkipTests`) :**
   - `Cargo jobs: 8 (all 8 logical CPUs (max-performance default))`
   - `[PASS] 1. Workspace Hygiene -- No residual artifacts or non-ASCII .ps1 issues. (5.5s)`
   - `[PASS] 2. Modularity Budget -- Rust >200KB: 0 | Rust 100-200KB: 16 | UI v2 >45KB: 0 (0.3s)`
   - `[PASS] 3. Cargo Check -- 0 compile errors (--workspace --bins --tests), proven by the clippy pass. (0.0s)`
   - `[PASS] 4. Cargo Clippy (-D warnings) -- 0 Clippy warnings/errors (--workspace --bins --tests). (2.8s)`
   - `[SKIP] 5. Cargo Test -- Skipped via -SkipTests. (0.0s)`
   - `[PASS] 6. UI v2 (pnpm check & build) -- 0 svelte-check errors, dist built (entry: 92.4 KB (limit 205 KB), largest: 183.1 KB, total: 3112.7 KB, 148 assets). (111.6s)`
   - Tailles vérifiées : `host.rs: 93381 B (91,19 KiB)` (< 95 KiB) | `flow_browser.rs: 85736 B (83,73 KiB)` (< 95 KiB).
6. **Build binaire debug (`cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop`) :**
   - PASS — `Finished dev profile [unoptimized + debuginfo] target(s) in 1m 16s` (code 0).

---

## 4. Contrôle des fichiers protégés & des motifs interdits

### Fichiers protégés (`git diff -- <fichier>` = 0 octet sur 15/15)
- `Cargo.toml` : `diff_len=0`
- `Cargo.lock` : `diff_len=0`
- `backend/desktop/Cargo.toml` : `diff_len=0`
- `backend/desktop/Cargo.lock` : `diff_len=0`
- `backend/desktop/browser-runtime/Cargo.toml` : `diff_len=0`
- `package.json` : `diff_len=0`
- `pnpm-lock.yaml` : `diff_len=0`
- `backend/desktop/src/storage/mod.rs` : `diff_len=0`
- `frontend/desktop-ui/src/lib/state.svelte.ts` : `diff_len=0`
- `frontend/desktop-ui/src/lib/studio.svelte.ts` : `diff_len=0`
- `backend/desktop/browser-runtime/src/native_window_guard.rs` : `diff_len=0`
- `backend/desktop/browser-runtime/src/native_viewport.rs` : `diff_len=0`
- `backend/desktop/src/ui_v2/browser_occlusion.rs` : `diff_len=0`
- `backend/desktop/src/ui_v2/cef_idle_reaper.rs` : `diff_len=0`
- `backend/desktop/src/sites/tab_suspender.rs` : `diff_len=0`

### Motifs interdits ajoutés (scan `git diff --unified=0` + 11 nouveaux modules `.rs` non suivis)
- `#[allow(dead_code)]` / `allow(dead_code)` ajouté : **0**
- `Command::new` brut ajouté : **0** *(confirmé aussi par `no_unprotected_commands` : 7/7 passés)*
- Couleur `#hex` / `rgba(` ajoutée dans `frontend/desktop-ui/src/` : **0**

---

## 5. État Git final
- Audit ligne par ligne Cloud validé (quasi-PASS) puis clôturé par la Section 6 ci-dessous.

---

## 6. Post-audit Cloud (3 micro-correctifs & clôture)

### Micro-correctifs appliqués
1. **`backend/desktop/src/sites/bookmarks.rs` (`bookmark_reader`)** : ajout de `explicit_trigger` (`first` ou `WorkerCommand::Retry`, faux sur `RecvTimeoutError::Timeout`) afin de ne basculer `state.state = "reading"` + `revision.fetch_add(1, Ordering::Release)` que sur déclenchement explicite (élimine le cycle `"reading" <-> "unavailable"` toutes les 3 s tant que `Default/Bookmarks` n'existe pas).
2. **`backend/desktop/src/sites/media_helpers.rs`** :
   - Autour de `self.rail_preference.poll(ctx, Database::open)` : mémorisation de `rail_before = self.rail_preference.collapsed()` et activation de `self.workspace_browser_dirty = true` si la valeur change.
   - Dans `try_browser_ui_command` (`SessionSelect("session", ...)`, `SessionCreate`, `SessionDelete`, `SessionDetach`) : `if std::mem::replace(&mut self.browser_principal_view, false) { self.workspace_browser_dirty = true; }` (et combiné en `&&` avec `delete_browser_session`).
3. **`backend/desktop/agent-control/browser-ensure.mjs` (`isTrackContentExecutablePath`)** : restriction du match `track_content` / `track-content` / `trackcontent` à `const parentDir = path.dirname(normalized);` (alignement fail-closed avec `browser_agent_cli.rs`).

### Revalidations post-audit (8/8 cœurs, code 0 partout)
- **`cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings`** : PASS (0 error, 0 warning, `37.03s`).
- **`cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop sites::`** : PASS (`264 passed; 0 failed; 2 ignored; 5.87s`).
- **`node --test backend/desktop/tests/browser-ensure.test.mjs`** : PASS (`5/5`, `7436.8148ms`).
- **`Invoke-MaintenanceGate.ps1 -SkipTests`** : PASS (`Rust >200KB: 0 | Rust 100-200KB: 16 | UI v2 >45KB: 0`, `UI v2: 0 svelte-check errors, entry 92.4 KB, largest 183.1 KB, total 3112.7 KB, 148 assets`).
- **`cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop`** : PASS (`41.08s`).

### Clôture Git
- 15/15 fichiers protégés vérifiés à `0` octet de diff, `0` `#[allow(dead_code)]`, `0` `Command::new` brut ajouté.
- Commit Git propre créé après cette revalidation couvrant Vagues P0–P2, `frontend/desktop-ui/dist/` à jour, `scripts/bridge-watch.ps1` et les rapports `backend/desktop/docs/{architecture-review,cef-browser-ideal}/`.
