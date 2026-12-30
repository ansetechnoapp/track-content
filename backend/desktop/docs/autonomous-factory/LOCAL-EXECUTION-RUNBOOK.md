# Runbook d'Exécution & Validation Finale — Usine Autonome Multi-Chaînes + Mémoire Hybride (Lots 0 → 4)

- **Date :** 2026-12-30
- **Auteur :** Architecte Cloud (code livré en 5 bundles `code-only` via Auto-Bridge v3 : `tc_v1.261.0` → `tc_v1.265.0`)
- **Destinataire :** Agent local (compilation unique, correction éventuelle d'imports/contrats/parité, portes qualité et rapport final)
- **Rapport de sortie obligatoire :** `backend/desktop/docs/autonomous-factory/FINAL-VALIDATION-REPORT.md`

---

## 1. Inventaire Complet des 5 Lots Déjà Appliqués sur le Dépôt

1. **Lot 0 (`tc_v1.261.0`) — Socle Multi-Chaînes & Isolation Concurrence :**
   - `backend/desktop/src/sqlite_pragmas.rs` (`WAL`, `busy_timeout = 10 s`, `synchronous = NORMAL`, `foreign_keys = ON`)
   - `backend/desktop/src/execution_scope.rs` (`ExecutionScope` + `TC_EXECUTION_SCOPE`)
   - `backend/desktop/src/process_control.rs` (`ProcessGroup` Win32 Job Object `KILL_ON_JOB_CLOSE` déplacé dans `tc-core` et réutilisé par `local_chat/process_group.rs`)
   - `backend/desktop/src/text_normalize.rs` (normalisation FR/EN unifiée dans `tc-core`)
   - `backend/desktop/src/channel_plan/launch.rs` (`launch_item_for_scope`, zéro mutation de `active_project_id` UI)
   - `backend/desktop/src/active_planner/store.rs` (`current_step_readonly` mono-connexion)
   - `backend/desktop/src/storage/mod.rs` (`configure_sqlite_connection` + verrou `busy_timeout = 10 s`)

2. **Lot 1 (`tc_v1.262.0`) — Superviseur Événementiel, Zéro Polling & Kill-Switch :**
   - `backend/desktop/src/dispatch_supervisor/{mod,disk_guard,store,supervisor,tests}.rs` (`dispatch_jobs` SQLite `Immediate`, `Condvar`, reprise post-crash Option B `effect_indeterminate` + grâce 5 s, Disk Guard 25 Gio, baux CEF/UI vivants)
   - `backend/desktop/src/ui_bridge/dispatch.rs`, `handlers.rs`, `mod.rs` (RPC `dispatch.*` + inbox watchers sur `Condvar`)
   - `backend/desktop/src/agent_runtime/actor.rs` (heartbeat idle 2 s)
   - `frontend/desktop-ui/src/lib/{factorySupervisor,workspaceLeases}.svelte.ts`, `TitlebarFactoryPill.svelte`, `HomeScreen.svelte` (0 polling)

3. **Lots 2A + 2B (`tc_v1.263.0`) — Orchestrateur Usine, Quota Gate, CLI Éphémère & Idempotence YouTube :**
   - `backend/desktop/src/factory_orchestrator/{mod,step_profiles,quota_gate,circuit_breaker,ephemeral_cli,factory_planner,tests}.rs`
   - `backend/desktop/src/channel_publish/youtube_upload.rs` (`youtube_upload_ledger` + plafond `10 000 u./j`)
   - `backend/desktop/src/ui_v2/mod.rs` (`install_factory_executor`, `has_active_cef_jobs`, `has_active_ui_jobs`)

4. **Lots 3A + 3B (`tc_v1.264.0`) — Mémoire Hybride `memory_index.db` :**
   - `backend/desktop/src/memory_index/{mod,store,embeddings,verified_facts,query,indexer,tests}.rs`
   - `backend/desktop/src/editing_studio/intelli_search.rs` (basculé sur `memory_index.db`, fin du plafond `15 × 2`)
   - `backend/desktop/src/ui_bridge/memory.rs` (RPC `memory.*`)

5. **Lot 4 (`tc_v1.265.0`) — Mission Control UI v2 (« Calm Control ») :**
   - `frontend/desktop-ui/src/lib/memoryIndex.svelte.ts`
   - `frontend/desktop-ui/src/components/governance/GovernanceFactoryAndMemoryPanel.svelte`
   - `frontend/desktop-ui/src/components/governance/GovernanceScreen.svelte`
   - `frontend/desktop-ui/src/components/Titlebar.svelte`
   - `frontend/desktop-ui/src/components/modals/JobsTrayPopover.svelte`
   - `frontend/desktop-ui/src/components/studio/TabMedia.svelte`

---

## 2. Points d'Attention à Vérifier & Corriger si Nécessaire Lors de la Compilation

1. **Parité RPC / Registre Agent (`parity_contract_tests.rs` & `schemas/ui-rpc-methods.v1.json`) :**
   - Les nouvelles méthodes RPC `dispatch.*` (7 routes) et `memory.*` (7 routes) ont été ajoutées dans `ui_bridge/dispatch.rs` et `ui_bridge/memory.rs`.
   - Si `agent_full_coverage_contract` ou `parity_contract_tests` signale des RPC non mappés ou des nouveaux modules absents de la liste de modularité :
     - Mettre à jour `backend/desktop/schemas/ui-rpc-methods.v1.json` ;
     - Enregistrer les entrées CLI/RPC correspondantes dans `agent_registry` (ou les sous-commandes CLI `dispatch` / `memory` si nécessaire pour garder `0` nouvelle exception dans `ALLOWED_UNMAPPED_RPCS`) ;
     - Mettre à jour `parity_contract_tests.rs`.
2. **Warnings Clippy ou signatures internes :**
   - Corriger immédiatement tout import, signature de méthode (`StudioStore`, `ChannelPlanStore`, `AssistedGenerationStore`, `WorkspaceHubStore`, `WorkspaceLeaseStore`, `ActivePlannerStore`), warning `clippy -D warnings` ou erreur `svelte-check` sans jamais ajouter `#[allow(dead_code)]`, sans `std::process::Command::new`, et sans toucher aux fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `scripts/bridge-watch.ps1`).
3. **Budget de taille :**
   - Vérifier que **0** fichier `.rs` ne dépasse `204 800 o` (200 Ko) et **0** fichier UI v2 ne dépasse `46 080 o` (45 Ko).

---

## 3. Séquence de Validation Unique (Exécuter dans cet ordre exact)

1. Fermer toute instance de `track-content-desktop.exe` si active.
2. Frontend UI v2 (`frontend/desktop-ui/`) :
   - `pnpm check` → exigé **0 error, 0 warning**
   - `pnpm build` → reconstruit `dist/` proprement
3. Backend Rust (`backend/desktop/`) :
   - `cargo clippy --workspace --bins --tests --jobs 2 -- -D warnings` → **0 warning**
   - `cargo test --workspace --jobs 2` → **100 % PASS**, en vérifiant notamment :
     - `dispatch_supervisor::tests`
     - `factory_orchestrator::tests`
     - `memory_index::tests`
     - `youtube_ledger_persists_location_video_id_and_enforces_10k_daily_cap`
     - `intelli_search`
     - `agent_registry`, `parity_contract_tests`, `no_unprotected_commands`
4. Porte unifiée :
   - Exécuter `powershell -ExecutionPolicy Bypass -File packaging/Invoke-MaintenanceGate.ps1` → viser **PASS (FAIL: 0, WARN: 0)**.
5. Build debug du binaire final :
   - `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop --jobs 2`
6. **Ne pas faire de commit Git** avant l'audit final Cloud.
7. Écrire le compte-rendu complet dans `backend/desktop/docs/autonomous-factory/FINAL-VALIDATION-REPORT.md` (fichiers ajustés, résultats chiffrés de chaque porte, tailles des fichiers modifiés, et statut prêt à commit).
