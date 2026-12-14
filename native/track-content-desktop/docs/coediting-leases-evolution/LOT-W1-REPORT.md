# LOT-W1-REPORT — Co-Édition Multi-Agents & Verrouillage de Zones Isolé par Projet

**Date :** 2026-12-14  
**Spécification :** `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W1-SPEC.md`  
**Statut :** **PASS (10/10 portes de validation)**

---

## 1. Résumé de l'Implémentation

- **Module Rust `src/workspace_leases/`** (`mod.rs`, `store.rs`, `guard.rs`, `tests.rs`) :
  - Modèle de baux isolés par `(account_id, project_id)` avec matrice de conflits (`leases_conflict`) supportant `timeline_all`, `timeline_track`, `script`, `audio_voice_queue`, `visuals`, `render` et `cleanup`.
  - Persistance SQLite WAL dédiée (`workspace_leases.db`, **0 octet ajouté à `src/storage.rs`**) avec transactions `IMMEDIATE` et purge automatique des baux expirés et des PIDs morts.
  - Détection PID Windows native via FFI `kernel32.dll` (`OpenProcess`, `GetExitCodeProcess`, `CloseHandle`, `GetLastError`) sans aucun `std::process::Command::new`.
  - Garde d'écriture centralisé `assert_ui_rpc_writable` branché en tête de `src/ui_bridge/handlers/studio_dispatch.rs`.
- **Parité 1:1 RPC / CLI / SSOT & Schémas JSON v1** :
  - 7 RPC `workspace.lease.*` dans `src/ui_bridge/workspace_leases.rs` (avec diffusion temps réel `workspace.leases.changed`).
  - 7 commandes CLI `workspace lease ...` dans `src/agent_cli/workspace_leases.rs` (avec notification UI `cli_notify::notify_event`).
  - 7 entrées SSOT dans `src/agent_registry/catalog_cli_workspace.rs`.
  - 2 schémas JSON v1 enregistrés dans `src/agent_cli/schemas.rs` (`workspace-lease-acquire-request.v1.schema.json`, `workspace-lease-control-request.v1.schema.json`).
- **Interface UI v2 (Svelte 5 + `tokens.css`)** :
  - Store `resources/ui-v2/src/lib/workspaceLeases.svelte.ts`.
  - Composant `resources/ui-v2/src/components/studio/ZoneLockShield.svelte` (100 % variables `tokens.css`, voile translucide, badge progression/temps écoulé, boutons *Reprendre la main* et *Forcer le déverrouillage*).
  - Câblage dans `Sidebar.svelte`, `StudioMontageView.svelte`, `StudioAudioView.svelte`, `StudioMotionWorkspace.svelte`, `StudioTextAudioView.svelte`, `StudioVisualsView.svelte` et `StudioCodeArtefactsView.svelte`.
  - Aucun des 8 fichiers protégés (§0.1) n'a été modifié.

---

## 2. Résultats des 10 Portes de Validation (Étape 7)

| # | Porte | Commande | Résultat | Code retour |
|---|---|---|---|---|
| 1 | UI v2 Typecheck | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | `0 errors` (`75 warnings` préexistants) | `0` |
| 2 | UI v2 Build | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `dist/` reconstruit (94 fichiers) | `0` |
| 3 | Rust Clippy | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | `0 warning`, `0 error` | `0` |
| 4 | Tests `workspace_leases` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` | `12 passed; 0 failed` | `0` |
| 5 | `no_unprotected_commands` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` | `7 passed; 0 failed` (`7/7`) | `0` |
| 6 | `parity_contract_tests` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` | `3 passed; 0 failed` (`3/3`) | `0` |
| 7 | `agent_registry` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` | `25 passed; 0 failed` (`25/25`) | `0` |
| 8 | `schemas` | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas` | `25 passed; 0 failed` | `0` |
| 9 | Smoke tests CLI | `workspace lease list / acquire (proj_smoke_w1) / check proj_smoke_w1 (writable: false) / check proj_smoke_w2 (writable: true) / request-cancel / release / agent search "workspace lease"` | Isolation et cycle complet vérifiés | `0` |
| 10 | Maintenance Gate | `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | `PASS` (Rust >200 Ko : `0`, UI v2 >45 Ko : `0`, `dist/` : `2046.8 KB`) | `0` |

---

## 3. Revalidation Post-Audit W1

Les 5 correctifs chirurgicaux de `LOT-W1-AUDIT.md` ont été appliqués et les **9 portes de validation** ont toutes retourné `0` :

1. **Câblage UI v2 réel (7 fichiers)** : `Sidebar.svelte` (`workspaceLeases.init()` + pastilles `⚡` `tokens.css`), `StudioMontageView.svelte`, `StudioAudioView.svelte`, `StudioMotionWorkspace.svelte`, `StudioTextAudioView.svelte`, `StudioVisualsView.svelte` et `StudioCodeArtefactsView.svelte` câblés avec `<ZoneLockShield>`.
2. **Garde backend (`guard.rs`)** : `READ_SUFFIXES` / `READ_METHODS` complétés (`.state`, `.check`, `.capabilities`, `.world_list`, `.export_motion_scene_json`, `.export_cancel`, etc.) ; `studio.composition.export` et `studio.work_area.subrender` mappés sur `LeaseScopeKind::Render` ; mutations `studio.sequence.*`, `studio.rhythm.*`, `studio.template.apply*`, `studio.audio.duck_track`, `studio.audio.track_flags`, `studio.audio.clip_update` gardées.
3. **Matrice UI v2 & `tokens.css`** : `scopeOverlaps` aligné 1:1 avec Rust (`render` ↔ `timeline_all | timeline_track | render | cleanup`) ; `ZoneLockShield.svelte` migré sur `var(--radius-panel)` / `var(--bg-panel)` et `setInterval(1000)` conditionnel dans `$effect`.
4. **Compte actif & CLI** : `active_account_id()` via `WorkspaceHubStore` utilisé dans `guard.rs`, `ui_bridge/workspace_leases.rs` et `agent_cli/workspace_leases.rs` ; aliases serde `account_id` / `scope_kind` ajoutés ; validation CLI `acquire` et `--owner-id` sur `heartbeat`.
5. **Sûreté `store.rs` & Tests** : vérification `leases_conflict` avant renouvellement `SharedRead -> Exclusive`, conservation `task_summary`, purge sur `request_cancel`, `advance_clock(1_000)` dans `tests.rs` + 2 nouveaux tests (`14/14` PASS).

### Portes de validation post-audit

| # | Porte | Résultat | Code |
|---|---|---|---|
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | `0 errors` (`75 warnings` préexistants) | `0` |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `dist/` reconstruit (96 assets, `ZoneLockShield` inclus) | `0` |
| 3 | `cargo clippy --bins --tests --jobs 2 -- -D warnings` | `0 warning`, `0 error` | `0` |
| 4 | `cargo test --bin track-content-desktop --jobs 2 workspace_leases` | `14 passed; 0 failed` | `0` |
| 5 | `cargo test --test no_unprotected_commands --jobs 2` | `7 passed; 0 failed` (`7/7`) | `0` |
| 6 | `cargo test --bin track-content-desktop --jobs 2 parity_contract_tests` | `3 passed; 0 failed` (`3/3`) | `0` |
| 7 | `cargo test --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` | `25 passed; 0 failed` (`25/25`) | `0` |
| 8 | `cargo test --bin track-content-desktop --jobs 2 schemas` | `25 passed; 0 failed` (`25/25`) | `0` |
| 9 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | `PASS` (Rust >200 Ko : `0`, UI v2 >45 Ko : `0`, `dist/` : `2058.9 KB`) | `0` |

### Tailles exactes des fichiers (octets)

- `src/workspace_leases/mod.rs` : `11 579` o (< 14 Ko)
- `src/workspace_leases/store.rs` : `18 677` o (< 22 Ko)
- `src/workspace_leases/guard.rs` : `7 295` o (< 14 Ko)
- `src/workspace_leases/tests.rs` : `15 070` o (< 16 Ko)
- `src/ui_bridge/workspace_leases.rs` : `6 205` o (< 16 Ko)
- `src/agent_cli/workspace_leases.rs` : `8 144` o (< 16 Ko)
- `resources/ui-v2/src/lib/workspaceLeases.svelte.ts` : `5 983` o (< 14 Ko)
- `resources/ui-v2/src/components/studio/ZoneLockShield.svelte` : `6 243` o (< 12 Ko)
- `resources/ui-v2/src/components/Sidebar.svelte` : `24 895` o (< 26 Ko)
- `resources/ui-v2/src/components/studio/StudioMontageView.svelte` : `19 109` o (< 21 Ko)
- `resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte` : `12 220` o (< 14 Ko)
- `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` : `10 367` o (< 12 Ko)
- `resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte` : `12 207` o (< 14 Ko)
- `resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` : `20 439` o (< 22 Ko)
- `resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte` : `4 876` o (< 9 Ko)
