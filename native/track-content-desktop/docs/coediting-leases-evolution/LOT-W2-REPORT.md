# LOT-W2-REPORT — Auto-Baux RAII, Centre de Tâches Global (`JobsTrayPopover`) & Annulation Groupée par Lot Agent

**Date :** 2026-12-14  
**Spécification :** `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W2-SPEC.md`  
**Statut :** **PASS (11/11 portes de validation à 0)**

---

## 1. Synthèse de l'Implémentation

1. **Garde RAII Auto-Bail & Ré-Entrance (`src/workspace_leases/scoped.rs`) :**
   - `ScopedZoneLease` avec `resolve_cli_owner`, acquisition ré-entrante (`owned_by_guard`), `heartbeat_if_due` avec détection `cancel_requested`, et libération automatique dans `Drop`.
2. **Checkpoints & Annulation Groupée (`src/workspace_leases/snapshots.rs`) :**
   - Table `lease_rollback_checkpoints` dans `workspace_leases.db` (0 octet dans `src/storage.rs`), déduplication par `(lease_id, composition_id)`, plafond à 20 checkpoints par `(account_id, project_id)`, et `rollback_checkpoint` avec vérification `confirm == true` et absence de verrou `TimelineAll`.
3. **Branchement Auto-Baux & CLI Headless :**
   - `render_controller.rs`, `voice_studio/queue.rs`, `studio_silence.rs`, `agent_cli/editing_studio/{timeline,text_audio,script_visuals}.rs`.
4. **Parité 100 % Agent-First :**
   - 2 nouvelles routes `workspace.lease.checkpoints` et `workspace.lease.rollback` (9 routes `workspace.lease.*` au total) avec parité 1:1 RPC / CLI / SSOT (`catalog_cli_workspace.rs`) et schéma `schemas/workspace-lease-rollback-request.v1.schema.json`.
5. **UI v2 (`JobsTrayPopover.svelte`, `Titlebar.svelte`, `App.svelte`, Occlusion CEF) :**
   - Store `workspaceLeases.svelte.ts` étendu (`jobsTrayOpen`, `checkpoints`, `loadCheckpoints`, `rollbackCheckpoint`).
   - `JobsTrayPopover.svelte` (100 % variables `tokens.css`), pilule `Titlebar.svelte`, montage & `Escape` dans `App.svelte`, et occlusion CEF dans `NavigatorWorkspace.svelte` et `HyperframesStudioWorkspace.svelte`.

---

## 2. Résultats des 11 Portes de Validation (`--jobs 2`)

| Porte | Commande | Résultat | Code retour |
| :--- | :--- | :--- | :--- |
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | 0 erreur (77 warnings préexistants) | `0` |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `dist/` reconstruit (95 fichiers) | `0` |
| 3 | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | 0 warning | `0` |
| 4 | `cargo test ... workspace_leases` | 22/22 PASS (14 W1 + 8 W2) | `0` |
| 5 | `cargo test ... voice_studio` | 26/26 PASS | `0` |
| 6 | `cargo test ... --test no_unprotected_commands --jobs 2` | 7/7 PASS | `0` |
| 7 | `cargo test ... parity_contract_tests` | 3/3 PASS | `0` |
| 8 | `cargo test ... agent_registry -- --test-threads=1` | 25/25 PASS | `0` |
| 9 | `cargo test ... schemas` | 25/25 PASS | `0` |
| 10 | Smoke tests CLI (`workspace lease checkpoints --limit 5`, `agent search "workspace lease rollback"`) | PASS | `0` |
| 11 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | PASS (`Rust >200KB: 0`, `UI v2 >45KB: 0`) | `0` |

---

## 3. Vérification des Fichiers Protégés (§0.1)

Aucun des 8 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `audio.svelte.ts`, `state.svelte.ts`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`) n'a été modifié.

---

## 4. Revalidation Post-Audit W2

Les 5 correctifs chirurgicaux de `LOT-W2-AUDIT.md` ont été appliqués et revalidés séquentiellement (`--jobs 2`) :

### 4.1 Portes de Validation Post-Audit (11/11 à `0`)

| Porte | Commande | Résultat | Code retour |
| :--- | :--- | :--- | :--- |
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | 0 erreur (77 warnings préexistants) | `0` |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `dist/` reconstruit (95 fichiers) | `0` |
| 3 | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | 0 warning | `0` |
| 4 | `cargo test ... workspace_leases` | **24/24 PASS** (14 W1 + 10 W2) | `0` |
| 5 | `cargo test ... voice_studio` | **26/26 PASS** | `0` |
| 6 | `cargo test ... --test no_unprotected_commands --jobs 2` | **7/7 PASS** | `0` |
| 7 | `cargo test ... parity_contract_tests` | **3/3 PASS** | `0` |
| 8 | `cargo test ... agent_registry -- --test-threads=1` | **25/25 PASS** | `0` |
| 9 | `cargo test ... schemas` | **25/25 PASS** | `0` |
| 10 | Smoke tests CLI debug réels | 3/3 PASS | `0` |
| 11 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS** (`Rust >200KB: 0`, `UI v2 >45KB: 0`) | `0` |

### 4.2 Sorties Réelles des Smoke Tests CLI (Porte 10)

- `track-content-desktop.exe workspace lease checkpoints --limit 5` (`code 0`) :
```json
{
  "checkpoints": []
}
```
- `track-content-desktop.exe workspace lease check proj_smoke timeline_all --owner-id agent_smoke` (`code 0`) :
```json
{
  "blockingLease": null,
  "retryAfterMs": 0,
  "writable": true
}
```
- `track-content-desktop.exe agent search "workspace lease rollback"` (`code 0`).

### 4.3 Tailles Exactes des Fichiers (en octets)

| Fichier | Taille (octets) |
| :--- | ---: |
| `src/workspace_leases/scoped.rs` | `10 772` |
| `src/workspace_leases/snapshots.rs` | `13 609` |
| `src/workspace_leases/tests_w2.rs` | `14 992` |
| `schemas/workspace-lease-rollback-request.v1.schema.json` | `635` |
| `resources/ui-v2/src/components/modals/JobsTrayPopover.svelte` | `14 762` |
| `src/ui_bridge/workspace_leases.rs` | `8 091` |
| `src/agent_cli/workspace_leases.rs` | `12 440` |
| `src/ui_bridge/render_controller.rs` | `15 501` |
| `src/ui_bridge/studio_silence.rs` | `32 142` |
| `src/editing_studio/voice_studio/queue.rs` | `27 021` |
| `resources/ui-v2/src/lib/workspaceLeases.svelte.ts` | `7 545` |
| `resources/ui-v2/src/components/Titlebar.svelte` | `22 093` |
| `resources/ui-v2/src/App.svelte` | `13 347` |
| `resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` | `26 215` |
| `resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` | `9 979` |
