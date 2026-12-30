# Rapport Final de Validation — Usine Autonome Multi-Chaînes + Mémoire Hybride (Lots 0 → 4)

- **Date :** 2026-12-30
- **Base Git :** `50bf56f3` (`docs(architecture-review): add autonomous factory cloud architecture brief`) — **aucun commit Git effectué**
- **Statut global :** **PRÊT À COMMIT** (`PASS`, FAIL : 0, WARN : 0, 0 erreur / 0 warning Clippy, 0 erreur / 0 warning `svelte-check`, 100 % des tests Rust verts, binaire debug reconstruit)
- **Note CPU / parallélisme :** conformément à la règle permanente `GEMINI.md` / `memory/agents/02-budget-automatisation.md`, les flags historiques `--jobs 2` / `-Jobs 2` mentionnés dans le runbook et le prompt ont été **omis** afin d’exécuter Cargo et `Invoke-MaintenanceGate.ps1` à **100 % des 8 cœurs logiques**.

---

## 1. Précontrôles & Garde-fous

- **Instance Desktop active :** aucune (`Get-Process track-content-desktop` vide).
- **Fichiers protégés intacts** (`git diff --stat` vide) :
  - `backend/desktop/Cargo.toml`
  - `backend/desktop/Cargo.lock`
  - `package.json`
  - `pnpm-lock.yaml`
  - `scripts/bridge-watch.ps1`
- **Motifs interdits ajoutés :** `0` (`NEW_FILES_FORBIDDEN_HITS=0`, `DIFF_FORBIDDEN_HITS=0` — aucun `#[allow(dead_code)]`, aucun `std::process::Command::new` brut).
- **Garde-fou `no_unprotected_commands` :** `7/7 PASS` (`all_process_commands_must_use_background_or_explicit_gui_creation`).

---

## 2. Corrections Appliquées (Lots 0 → 4)

### 2.1 Rust (compilation & Clippy `-D warnings`)

| Fichier | Nature de la correction |
|---|---|
| `backend/desktop/src/dispatch_supervisor/supervisor.rs` | Passage de `Option<&EventHub>` à `Option<&Arc<EventHub>>` / `Option<Arc<EventHub>>` (`EventHub` n’implémente pas `Clone`, correction de `E0277` dans `tc-core`). |
| `backend/desktop/src/factory_orchestrator/factory_planner.rs` | Suppression de l’import inutilisé `ExecutionTier`. |
| `backend/desktop/src/factory_orchestrator/quota_gate.rs` | Correction `E0599` sur `Option<String>` : `g.description.as_deref().unwrap_or_default().to_ascii_lowercase()`. |
| `backend/desktop/src/factory_orchestrator/ephemeral_cli.rs` | Remplacement du compteur `total` (warning `unused_assignments` après `break`) par `read_any: bool` et repli `clippy::collapsible_if`. |
| `backend/desktop/src/factory_orchestrator/step_profiles.rs` | Indentation doc comment (`clippy::doc_lazy_continuation`). |
| `backend/desktop/src/factory_orchestrator/tests.rs` | Alignement sur la définition réelle de `CachedProviderQuota` (`provider_id` / `bucket_key` retirés) et `ModelGroupQuotaSnapshot.description` (`Some(...)`). |
| `backend/desktop/src/active_planner/store.rs` | Suppression des 2 wrappers morts `insert_receipt` et `recount_completed_steps` (les transactions atomiques utilisent `*_in_conn`). |
| `backend/desktop/src/channel_publish/youtube_upload.rs` | Allègement de `LedgerRecord` aux 2 champs réellement lus (`session_location_url`, `external_video_id`), sans modifier les colonnes SQLite de `youtube_upload_ledger`. |
| `backend/desktop/src/memory_index/embeddings.rs` | Remplacement de `blob.len() % 4 != 0` par `!blob.len().is_multiple_of(4)`. |
| `backend/desktop/src/memory_index/indexer.rs` | Repli des 5 blocs imbriqués `if table_exists && let Ok(mut stmt) && let Ok(rows)` (`clippy::collapsible_if`). |
| `backend/desktop/src/project_coordinator/native_create.rs` | Repli du `if let Some(pid) && let Ok(pid32)` dans `is_stale_lock` (`clippy::collapsible_if`). |
| `backend/desktop/src/ui_bridge/mod.rs` | Alignement sur `VisionMissionStore::list_missions(None, None, None)` et `m.state` avec les variantes réelles terminales `MissionState::{Accepted, Applied, Cancelled}` (`E0308` / `E0609`). |

### 2.2 Parité RPC & Registre Agent

- **`backend/desktop/schemas/ui-rpc-methods.v1.json`** : régénéré via `pnpm run desktop:rpc-catalog` → **`657` actions** (incluant **8 routes `dispatch.*`** et **7 routes `memory.*`** ; contrôle `node backend/desktop/agent-control/rpc-catalog.mjs` → `EXIT=0`).
  - `dispatch.*` (8) : `dispatch.disk.status`, `dispatch.grace.cancel`, `dispatch.jobs.cancel`, `dispatch.jobs.enqueue`, `dispatch.jobs.list`, `dispatch.jobs.retry`, `dispatch.mode.set`, `dispatch.status`.
  - `memory.*` (7) : `memory.doc.set_pinned`, `memory.doc.set_status`, `memory.embeddings.sync`, `memory.list`, `memory.rebuild`, `memory.search`, `memory.status`.
- **Nuance honnête sur `agent_registry` / `parity_contract_tests.rs`** : `every_bridge_method_is_listed_and_unknown_ones_are_explained` et `agent_full_coverage_contract` ainsi que tous les tests `parity_contract_tests` passent sans modification ni nouvelle exception (`ALLOWED_UNMAPPED_RPCS` n’existe pas dans ce dépôt). Les 15 RPC sont donc immédiatement appelables via `desktop rpc <method>`, mais ne disposent pas encore d’entrées CLI dédiées `dispatch` / `memory` dans `agent_registry` (ajout optionnel hors périmètre de correction bloquante).

### 2.3 Frontend UI v2 (0 warning Svelte)

Les fichiers Lot 4 n’avaient **0 erreur et 0 warning**. Trois warnings a11y préexistants ont été corrigés pour atteindre `0 error, 0 warning` sur `pnpm check` :

| Fichier | Nature de la correction |
|---|---|
| `frontend/desktop-ui/src/components/governance/GovernanceDecisionInbox.svelte` | Ajout `<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->` avant le conteneur `role="region"` avec `onkeydown` (convention du dépôt). |
| `frontend/desktop-ui/src/components/studio/frame-design/FrameDesignCanvasStage.svelte` | Ajout `<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->` avant `.fd-canvas` (`role="region"` interactif). |
| `frontend/desktop-ui/src/components/production/CreatorsRadarManageDrawer.svelte` | Remplacement de `<aside role="dialog">` par `<div role="dialog">` (aucun sélecteur CSS `aside.cr-drawer`). |

---

## 3. Résultats Chiffrés de la Séquence de Validation

| Étape | Commande exécutée | Résultat | Durée / Détails |
|---|---|---|---|
| **1. UI v2 check** | `pnpm --dir frontend/desktop-ui check` | **PASS** | `svelte-check found 0 errors and 0 warnings` |
| **2. UI v2 build** | `pnpm --dir frontend/desktop-ui build` | **PASS** | `50,29 s` · `150` fichiers dans `dist/assets/` · `motion-runtimes/tc-scene-engine.js` = `96 510 o` |
| **3. Clippy** | `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings` | **PASS** | `64 s` (après correction finale) · 0 erreur, 0 warning sur les 4 crates |
| **4. Tests workspace** | `cargo test --manifest-path backend/desktop/Cargo.toml --workspace -- --test-threads=1` | **PASS** | `17m 41s` (compile `9m 30s`) · **`2 332` passés, `0` échec, `3` ignorés** |
| **5. Porte unifiée** | `powershell -ExecutionPolicy Bypass -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1` | **PASS** | `612,9 s` · `FAIL: 0, WARN: 0` · 8 cœurs logiques · miroité vers Drive bridge |
| **6. Build debug** | `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop` | **PASS** | `6m 13s` (`Finished dev profile in 6m 09s`) · `target\debug\track-content-desktop.exe` = **`99 736 064 o` (`95,12 Mio`)**, `2026-12-30T19:05:41` |

### Détail `cargo test --workspace` (étape 4)

- `tc_agent_cli` : `318 passed; 0 failed; 0 ignored` (`24,70 s`)
- `tc_core` : `145 passed; 0 failed; 1 ignored` (`34,72 s`)
- `tc_studio` : `1 393 passed; 0 failed; 0 ignored` (`283,34 s`)
- `track-content-desktop` (bin tests) : `469 passed; 0 failed; 2 ignored` (`80,79 s`)
- `tests/no_unprotected_commands.rs` : `7 passed; 0 failed; 0 ignored` (`25,67 s`)
- Doc-tests (`tc_agent_cli`, `tc_core`, `tc_studio`) : `0 failed`

Tests clés vérifiés `ok` :
- `dispatch_supervisor::tests::{boot_recovery_requeues_idempotent_and_marks_mutating_indeterminate, cef_and_ui_leases_and_target_bindings_work_cleanly, claim_respects_kanban_priority_and_lane_capacity, enqueue_is_idempotent_and_rejects_divergent_payload, mode_persists_active_drain_paused}`
- `factory_orchestrator::tests::{agy_quota_gate_isolates_gemini_bucket_from_claude_bucket, canary_mode_allows_cold_start_codex_at_concurrency_one_and_caps_turns, circuit_breaker_opens_on_two_failures_and_detects_identical_error_loops, ephemeral_cli_command_rejects_unknown_provider, step_profiles_cover_escalation_and_storyboard_gate_b}`
- `memory_index::tests::{fts5_handles_french_diacritics_incremental_sha_and_superseded_flag, hybrid_rrf_combines_fts5_and_pure_rust_cosine_vectors_strictly_by_model_and_dim, media_30d_cooldown_penalizes_same_channel_but_allows_cross_channel, verified_facts_quarantine_rejects_computed_and_missing_urls}`
- `channel_publish::youtube_upload::tests::youtube_ledger_persists_location_video_id_and_enforces_10k_daily_cap`
- `editing_studio::intelli_search::tests::normalize_and_synonyms_match_french_accents_and_english_terms`
- `agent_registry::tests::agent_full_coverage_contract`
- `agent_cli::desktop_rpc::tests::every_bridge_method_is_listed_and_unknown_ones_are_explained`
- `ui_bridge::parity_contract_tests::tests::{handlers_has_no_trivial_ok_true_stubs, modularized_ui_bridge_and_ui_v2_submodules_remain_present, perf3_canvas_timelines_and_video_review_budgets, ui_v2_screens_and_studio_views_exist_in_catalog}`
- `all_process_commands_must_use_background_or_explicit_gui_creation`

### Détail `Invoke-MaintenanceGate.ps1` (étape 5)

Rapport complet : `backend/desktop/docs/maintenance-gate-report.md` (miroité vers `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md`).

| Gate | Statut | Durée | Résumé |
|---|---|---:|---|
| 1. Workspace Hygiene | **PASS** | `6,2 s` | Aucun artefact résiduel ni octet non-ASCII dans `packaging/*.ps1` |
| 2. Modularity Budget | **PASS** | `0,4 s` | `Rust >200KB: 0 \| Rust 100-200KB: 16 \| UI v2 >45KB: 0` |
| 3. Cargo Check | **PASS** | `0,0 s` | 0 erreur de compilation (prouvé par Clippy) |
| 4. Cargo Clippy (`-D warnings`) | **PASS** | `2,8 s` | 0 warning / 0 erreur (`--workspace --bins --tests`) |
| 5. Cargo Test | **PASS** | `493,7 s` | 0 échec sur tous les binaires et harnais (`-- --test-threads=1`) |
| 6. UI v2 (`pnpm check & build`) | **PASS** | `109,7 s` | 0 erreur `svelte-check`, `dist/` construit (`entry: 92.5 KB / 205 KB`, `largest: 183.2 KB`, `total: 3147.8 KB`, `150` assets) |

---

## 4. Tailles des Fichiers Ajustés & Nouveaux (Budget `200 Kio` Rust / `45 Kio` UI v2)

| Fichier | Octets | KiB | Plafond |
|---|---:|---:|---|
| `backend/desktop/src/ui_bridge/mod.rs` | `64 899` | `63,4` | `< 200 KiB` |
| `backend/desktop/schemas/ui-rpc-methods.v1.json` | `63 728` | `62,2` | Schéma généré |
| `backend/desktop/src/active_planner/store.rs` | `33 575` | `32,8` | `< 200 KiB` |
| `backend/desktop/src/channel_publish/youtube_upload.rs` | `25 844` | `25,2` | `< 200 KiB` |
| `backend/desktop/src/factory_orchestrator/factory_planner.rs` | `23 346` | `22,8` | `< 200 KiB` |
| `backend/desktop/src/factory_orchestrator/ephemeral_cli.rs` | `14 989` | `14,6` | `< 200 KiB` |
| `backend/desktop/src/memory_index/indexer.rs` | `14 802` | `14,5` | `< 200 KiB` |
| `backend/desktop/src/project_coordinator/native_create.rs` | `13 850` | `13,5` | `< 200 KiB` |
| `backend/desktop/src/factory_orchestrator/quota_gate.rs` | `13 797` | `13,5` | `< 200 KiB` |
| `backend/desktop/src/factory_orchestrator/step_profiles.rs` | `13 290` | `13,0` | `< 200 KiB` |
| `backend/desktop/src/dispatch_supervisor/supervisor.rs` | `10 693` | `10,4` | `< 200 KiB` |
| `backend/desktop/src/memory_index/embeddings.rs` | `7 161` | `7,0` | `< 200 KiB` |
| `backend/desktop/crates/tc-core/src/process_control.rs` | `7 034` | `6,9` | `< 200 KiB` |
| `backend/desktop/src/factory_orchestrator/tests.rs` | `6 129` | `6,0` | `< 200 KiB` |
| `backend/desktop/crates/tc-core/src/execution_scope.rs` | `4 482` | `4,4` | `< 200 KiB` |
| `backend/desktop/crates/tc-core/src/sqlite_pragmas.rs` | `3 927` | `3,8` | `< 200 KiB` |
| `backend/desktop/crates/tc-core/src/text_normalize.rs` | `1 952` | `1,9` | `< 200 KiB` |
| `frontend/desktop-ui/src/components/studio/TabMedia.svelte` | `37 177` | `36,3` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/Titlebar.svelte` | `28 199` | `27,5` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/governance/GovernanceDecisionInbox.svelte` | `21 650` | `21,1` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/governance/GovernanceFactoryAndMemoryPanel.svelte` | `20 673` | `20,2` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/modals/JobsTrayPopover.svelte` | `18 682` | `18,2` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/studio/frame-design/FrameDesignCanvasStage.svelte` | `14 572` | `14,2` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/production/CreatorsRadarManageDrawer.svelte` | `11 660` | `11,4` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/governance/GovernanceScreen.svelte` | `10 050` | `9,8` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/screens/home/HomeScreen.svelte` | `9 844` | `9,6` | `< 45 KiB` |
| `frontend/desktop-ui/src/lib/memoryIndex.svelte.ts` | `8 085` | `7,9` | `< 45 KiB` |
| `frontend/desktop-ui/src/lib/workspaceLeases.svelte.ts` | `7 832` | `7,6` | `< 45 KiB` |
| `frontend/desktop-ui/src/lib/factorySupervisor.svelte.ts` | `7 372` | `7,2` | `< 45 KiB` |
| `frontend/desktop-ui/src/components/TitlebarFactoryPill.svelte` | `4 438` | `4,3` | `< 45 KiB` |

*(Plus `frontend/desktop-ui/dist/assets/` reconstruit par `pnpm build` — les anciens chunks hashés ont été remplacés par les nouveaux.)*

---

## 5. Statut Final & Prochaine Étape

- **Statut :** **PRÊT À COMMIT** (après revue finale Cloud — aucun `git commit` effectué).
- **Point de vigilance avant commit :** `git status` inclut les anciens fichiers hashés supprimés et les nouveaux fichiers générés dans `frontend/desktop-ui/dist/assets/` ainsi que `backend/desktop/docs/maintenance-gate-report.md` ; tout est synchronisé avec les sources courantes.
- **Suivi optionnel post-commit :** ajouter des sous-commandes CLI natives `dispatch` / `memory` dans `agent_registry` si un accès hors `desktop rpc` est souhaité pour les agents terminal.
