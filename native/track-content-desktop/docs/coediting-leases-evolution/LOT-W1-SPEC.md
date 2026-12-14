# LOT-W1-SPEC — Co-Édition Multi-Agents & Verrouillage de Zones Isolé par Projet (`workspace_leases` + `ZoneLockShield`)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-14  
**Plan parent :** `native/track-content-desktop/docs/coediting-leases-evolution/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W1-REPORT.md`

---

## 0. Inventaire Exact, Fichiers Protégés & Budgets de Modularité

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(0 octet ajouté — table dédiée dans `workspace_leases.db`)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(42,3 Ko — NE PAS toucher ; poser `<ZoneLockShield>` depuis les vues parentes `StudioMontageView.svelte` et `StudioMotionWorkspace.svelte`)*
- `scripts/bridge-watch.ps1`

### 0.2 Garde-fous Techniques Obligatoires
1. **Zéro sous-processus non protégé :** 0 `std::process::Command::new` dans `src/workspace_leases/` et `src/ui_bridge/workspace_leases.rs` (`tests/no_unprotected_commands.rs` doit rester 100 % PASS). La détection de PID Windows utilise uniquement un appel FFI minimal `kernel32.dll` (`#[cfg(windows)]`), sans aucun spawn de processus.
2. **Budget de modularité strict :**
   - **0 fichier Rust > 200 Ko** (`204 800` octets).
   - **0 fichier UI v2 > 45 Ko** (`46 080` octets).
   - Plafonds ciblés pour ce lot :
     - `src/workspace_leases/mod.rs` < 14 Ko
     - `src/workspace_leases/store.rs` < 22 Ko
     - `src/workspace_leases/guard.rs` < 14 Ko
     - `src/workspace_leases/tests.rs` < 16 Ko
     - `src/ui_bridge/workspace_leases.rs` < 16 Ko
     - `src/agent_cli/workspace_leases.rs` < 16 Ko
     - `resources/ui-v2/src/lib/workspaceLeases.svelte.ts` < 14 Ko
     - `resources/ui-v2/src/components/studio/ZoneLockShield.svelte` < 12 Ko
     - `resources/ui-v2/src/components/Sidebar.svelte` < 26 Ko
     - `resources/ui-v2/src/components/studio/StudioMontageView.svelte` < 21 Ko
     - `resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte` < 14 Ko
     - `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` < 12 Ko
     - `resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte` < 14 Ko
     - `resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` < 22 Ko
     - `resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte` < 9 Ko
3. **Qualité & Thèmes :** 0 `#[allow(dead_code)]`, 0 warning `cargo clippy --bins --tests -- -D warnings`, 0 erreur `pnpm check`, `dist/` reconstruit via `pnpm build`, **100 % variables CSS issues de `tokens.css`** (compatibilité thèmes Clair & Sombre — aucune couleur hexadécimale en dur dans `ZoneLockShield.svelte`).
4. **Isolation absolue des tests :** tous les tests unitaires utilisent `WorkspaceLeaseStore::open_in_memory()` ou un dossier temporaire `std::env::temp_dir()` unique (nettoyé en fin de test) ; **aucun test ne doit écrire ni purger `workspace_leases.db` de l'utilisateur**.
5. **100 % API-First / Agent-First :** les 7 RPC `workspace.lease.*` ont chacun leur équivalent CLI 1:1 `workspace lease ...` et leur entrée SSOT dans `src/agent_registry/catalog_cli_workspace.rs` (0 exception ajoutée dans `ALLOWED_UNMAPPED_RPCS`).

### 0.3 Inventaire des Fichiers Créés & Modifiés

**Nouveaux fichiers (10) :**
1. `native/track-content-desktop/src/workspace_leases/mod.rs`
2. `native/track-content-desktop/src/workspace_leases/store.rs`
3. `native/track-content-desktop/src/workspace_leases/guard.rs`
4. `native/track-content-desktop/src/workspace_leases/tests.rs`
5. `native/track-content-desktop/src/ui_bridge/workspace_leases.rs`
6. `native/track-content-desktop/src/agent_cli/workspace_leases.rs`
7. `native/track-content-desktop/schemas/workspace-lease-acquire-request.v1.schema.json`
8. `native/track-content-desktop/schemas/workspace-lease-control-request.v1.schema.json`
9. `native/track-content-desktop/resources/ui-v2/src/lib/workspaceLeases.svelte.ts`
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/ZoneLockShield.svelte`

**Fichiers existants mis à jour chirurgicalement (15) :**
1. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod workspace_leases;`)*
2. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod workspace_leases;`)*
3. `native/track-content-desktop/src/ui_bridge/workspace_hub.rs` *(délégation 3 lignes de `workspace.lease.*` vers `super::workspace_leases::dispatch`)*
4. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(garde d'écriture centralisé `workspace_leases::guard::assert_ui_rpc_writable`)*
5. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod workspace_leases;`)*
6. `native/track-content-desktop/src/agent_cli/workspace.rs` *(délégation `[group, rest @ ..] if group == "lease" => super::workspace_leases::dispatch(rest)`)*
7. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer les 2 nouveaux schémas v1)*
8. `native/track-content-desktop/src/agent_registry/catalog_cli_workspace.rs` *(enregistrer les 7 nouvelles commandes `cli.workspace.lease.*`)*
9. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 10 nouveaux fichiers dans `expected_paths`)*
10. `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` *(init `workspaceLeases.init()` + pastille projet actif par agent)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioMontageView.svelte` *(poser `<ZoneLockShield scope="timeline_all">` sur timeline + inspecteur)*
12. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte` *(poser `<ZoneLockShield>` `timeline_all` sur timeline/inspecteur + `audio_voice_queue` sur panneau gauche)*
13. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` *(poser `<ZoneLockShield scope="timeline_all">` sur bas + inspecteur)*
14. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte` *(poser `<ZoneLockShield scope="script">` sur panneau script + `timeline_all` sur timeline/inspecteur)*
15. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` & `StudioCodeArtefactsView.svelte` *(poser `<ZoneLockShield scope="visuals">` sur galerie/placements, `timeline_all` sur timeline Visuels, et `scope="cleanup"` sur colonnes Code & Artefacts)*

---

## 1. Étape 1 — Modèle de Données & Matrice de Conflits (`src/workspace_leases/mod.rs`)

### 1.1 Constantes de Bail
```rust
pub const DEFAULT_LEASE_TTL_MS: i64 = 20_000;
pub const MIN_LEASE_TTL_MS: i64 = 5_000;
pub const MAX_LEASE_TTL_MS: i64 = 120_000;
pub const HUMAN_UI_LEASE_TTL_MS: i64 = 5_000;
pub const RECOMMENDED_HEARTBEAT_MS: i64 = 5_000;
pub const STALE_FORCE_UNLOCK_GRACE_MS: i64 = 10_000;
```

### 1.2 Énumérations & Types Canoniques
1. `LeaseScopeKind` (`#[serde(rename_all = "snake_case")]`) :
   - `TimelineAll` (`"timeline_all"`, `resource_id = composition_id` ou `"*"` pour tout le montage du projet)
   - `TimelineTrack` (`"timeline_track"`, `resource_id = "{composition_id}:{track_id}"`)
   - `Script` (`"script"`, `resource_id = project_id` ou `"*"`)
   - `AudioVoiceQueue` (`"audio_voice_queue"`, `resource_id = project_id` ou `"*"`)
   - `Visuals` (`"visuals"`, `resource_id = project_id` ou `"*"`)
   - `Render` (`"render"`, `resource_id = composition_id` ou `"*"`)
   - `Cleanup` (`"cleanup"`, `resource_id = project_id` ou `"*"`)
2. `LeaseOwnerKind` (`#[serde(rename_all = "snake_case")]`) :
   - `Agent` (`"agent"`)
   - `BackgroundJob` (`"background_job"`)
   - `HumanUi` (`"human_ui"`)
3. `LeaseMode` (`#[serde(rename_all = "snake_case")]`) :
   - `Exclusive` (`"exclusive"`, défaut)
   - `SharedRead` (`"shared_read"`)
4. `ResourceLease` (`#[serde(rename_all = "camelCase")]`) :
   - `lease_id: String` (`"wl_" + uuid::Uuid::new_v4().simple()`)
   - `account_id: String`
   - `project_id: String`
   - `scope_kind: LeaseScopeKind`
   - `resource_id: String` *(défaut `"*"` si non précisé)*
   - `owner_kind: LeaseOwnerKind`
   - `owner_id: String`
   - `owner_label: String` *(ex. `"Agent Audio"`, `"Script Timeline"`, `"Utilisateur"`)*
   - `owner_pid: Option<u32>`
   - `mode: LeaseMode`
   - `task_summary: String`
   - `progress_current: Option<u32>`
   - `progress_total: Option<u32>`
   - `cancel_requested: bool`
   - `cancel_requested_at_ms: Option<i64>`
   - `acquired_at_ms: i64`
   - `heartbeat_at_ms: i64`
   - `expires_at_ms: i64`
5. `LeaseError` + `LeaseErrorKind` :
   - `InvalidInput` (`"invalid_input"`)
   - `NotFound` (`"lease_not_found"`)
   - `Forbidden` (`"lease_forbidden"`)
   - `StoreError` (`"lease_store_error"`)
   - `LockedByUser { holder: Box<ResourceLease>, retry_after_ms: i64 }` (`code: "LOCK_HELD_BY_USER"`)
   - `Locked { holder: Box<ResourceLease>, retry_after_ms: i64 }` (`code: "RESOURCE_LOCKED"`)

### 1.3 Matrice Exacte de Conflits (`scopes_conflict`)
Implémenter `pub fn leases_conflict(existing: &ResourceLease, req_account: &str, req_project: &str, req_scope: LeaseScopeKind, req_resource: &str, req_mode: LeaseMode, req_owner_id: &str) -> bool` :
1. **Isolation stricte par compte et par projet :** si `existing.account_id != req_account` ou `existing.project_id != req_project` → **`false`** (un verrou sur Projet 1 ne bloque JAMAIS Projet 2).
2. **Ré-entrance même propriétaire :** si `existing.owner_id == req_owner_id` → **`false`** (le propriétaire peut renouveler ou étendre son propre bail).
3. **Deux lecteurs partagés :** si `existing.mode == SharedRead && req_mode == SharedRead` → **`false`**.
4. **Règles de recouvrement de portées dans le même projet :**
   - `match (existing.scope_kind, req_scope)` :
     - `(TimelineAll, TimelineAll)` → conflit si `same_or_wildcard(&existing.resource_id, req_resource)`
     - `(TimelineAll, TimelineTrack)` | `(TimelineTrack, TimelineAll)` → conflit si même préfixe `composition_id` (partie avant `:`) ou wildcard `"*"`
     - `(TimelineTrack, TimelineTrack)` → conflit uniquement si `existing.resource_id == req_resource` ou l'un est `"*"` *(deux pistes différentes sur la même composition peuvent être éditées en parallèle !)*
     - `(Render, TimelineAll | TimelineTrack | Render)` | `(TimelineAll | TimelineTrack, Render)` → conflit si même `composition_id` ou wildcard `"*"` *(un rendu en cours interdit les mutations timeline)*
     - `(Cleanup, _)` | `(_, Cleanup)` → conflit uniquement si `existing.scope_kind == Cleanup && req_scope == Cleanup` OU si `existing.scope_kind == Render` / `req_scope == Render` *(une purge disque ne bloque pas le projet 2, ni l'édition script, mais bloque une autre purge ou un rendu concurrent sur ce projet)*
     - `(s1, s2)` si `s1 == s2` → conflit si `same_or_wildcard(&existing.resource_id, req_resource)`
     - Tous les autres couples (ex. `Visuals` vs `AudioVoiceQueue`, `Script` vs `TimelineAll`, `Visuals` vs `Script`) → **`false`** (100 % parallèles !).

---

## 2. Étape 2 — Persistance SQLite WAL Atomique (`src/workspace_leases/store.rs`)

**Règle absolue : 0 octet ajouté dans `src/storage.rs`.**  
La base dédiée `workspace_leases.db` vit dans le dossier Desktop (`crate::desktop_data::root()` avec fallback `.track-content/TrackContent/Desktop`).

### 2.1 Pragmas & Schéma Auto-Initialisé
À chaque ouverture (`open()` et `open_at(path)`):
- `PRAGMA journal_mode = WAL;`
- `PRAGMA busy_timeout = 2000;`
- `PRAGMA synchronous = NORMAL;`
- Table `resource_leases` :
```sql
CREATE TABLE IF NOT EXISTS resource_leases (
    lease_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    scope_kind TEXT NOT NULL,
    resource_id TEXT NOT NULL,
    owner_kind TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    owner_label TEXT NOT NULL,
    owner_pid INTEGER,
    mode TEXT NOT NULL,
    task_summary TEXT NOT NULL,
    progress_current INTEGER,
    progress_total INTEGER,
    cancel_requested INTEGER NOT NULL DEFAULT 0,
    cancel_requested_at_ms INTEGER,
    acquired_at_ms INTEGER NOT NULL,
    heartbeat_at_ms INTEGER NOT NULL,
    expires_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_resource_leases_project
    ON resource_leases(account_id, project_id, expires_at_ms);
```

### 2.2 Opérations Atomiques (Transactions `TransactionBehavior::Immediate`)
Toutes les méthodes d'écriture purgent d'abord les baux expirés (`expires_at_ms <= now`) **et** les baux dont `owner_pid` est confirmé mort par `guard::is_pid_alive(pid) == false` (sauf en mode test si un `pid_checker` injecté est fourni — prévoir `purge_expired_with_pid_check` pour tester proprement la détection de PID mort sans tuer de vrai processus).

1. `acquire(&mut self, req: &LeaseAcquireRequest) -> LeaseResult<ResourceLease>` :
   - Valide `project_id` non vide, `owner_id` non vide, `owner_label` non vide (fallback `owner_id`).
   - Borne `ttl_ms`: si `owner_kind == HumanUi`, défaut `HUMAN_UI_LEASE_TTL_MS` (`5_000`), sinon `DEFAULT_LEASE_TTL_MS` (`20_000`), toujours borné `MIN_LEASE_TTL_MS..=MAX_LEASE_TTL_MS`.
   - Dans une transaction `IMMEDIATE` :
     - Purge expirés + PID morts.
     - Charge les baux actifs du `(account_id, project_id)`.
     - Si le même `(owner_id, scope_kind, resource_id)` existe déjà : le renouvelle en place (idempotent : met à jour `heartbeat_at_ms`, `expires_at_ms`, `task_summary`, `progress_*`, `owner_pid`, conserve `lease_id` et `cancel_requested`).
     - Sinon vérifie `leases_conflict` contre chaque bail actif :
       - Si conflit avec `holder.owner_kind == HumanUi` → renvoie `Err(LeaseError::locked_by_user(holder, retry_after_ms))` (`code = "LOCK_HELD_BY_USER"`).
       - Sinon → renvoie `Err(LeaseError::locked(holder, retry_after_ms))` (`code = "RESOURCE_LOCKED"`).
     - Insère le nouveau bail et commit.
2. `heartbeat(&mut self, req: &LeaseHeartbeatRequest) -> LeaseResult<ResourceLease>` :
   - Met à jour `heartbeat_at_ms = now`, `expires_at_ms = now + ttl_ms`, et optionnellement `task_summary`, `progress_current`, `progress_total`.
   - Retourne le `ResourceLease` à jour **incluant `cancel_requested`** afin que l'agent sache immédiatement si l'utilisateur a cliqué sur *Reprendre la main* !
3. `release(&mut self, lease_id: &str, owner_id: Option<&str>) -> LeaseResult<Option<ResourceLease>>` :
   - Si `owner_id` est fourni et ne correspond pas à `existing.owner_id` → `Err(LeaseError::forbidden(...))`.
   - Supprime la ligne et retourne le bail libéré.
4. `request_cancel(&mut self, lease_id: &str) -> LeaseResult<ResourceLease>` :
   - Met `cancel_requested = 1`, `cancel_requested_at_ms = COALESCE(cancel_requested_at_ms, now)`.
   - Ne détruit pas le bail brutalement : laisse l'agent finir son étape atomique et libérer proprement.
5. `force_unlock(&mut self, lease_id: &str, confirm: bool) -> LeaseResult<ResourceLease>` :
   - Exige `confirm == true` (sinon `InvalidInput`).
   - Supprime immédiatement le bail en SQLite et renvoie le bail déverrouillé.
6. `list_active(&mut self, account_id: &str, project_id: Option<&str>) -> LeaseResult<Vec<ResourceLease>>` :
   - Purge les baux expirés / PID morts puis retourne tous les baux actifs (filtrés par `project_id` si fourni), triés par `acquired_at_ms ASC`.
7. `check_access(&mut self, account_id: &str, project_id: &str, scope: LeaseScopeKind, resource_id: &str, mode: LeaseMode, owner_id: Option<&str>) -> LeaseResult<LeaseCheckResult>` :
   - Retourne `{ writable: bool, blockingLease: Option<ResourceLease>, retryAfterMs: i64 }`.

---

## 3. Étape 3 — Détection PID Windows Sans Shell & Garde Backend (`src/workspace_leases/guard.rs`)

### 3.1 Détection Native de Processus Mort (`is_pid_alive`)
- **0 `Command::new`** (respect strict de `tests/no_unprotected_commands.rs`).
- Sur `#[cfg(windows)]` : déclarer un bloc minimal `unsafe extern "system"` vers `kernel32` (`OpenProcess`, `GetExitCodeProcess`, `CloseHandle`, `GetLastError`) :
  - `OpenProcess(0x1000 /* PROCESS_QUERY_LIMITED_INFORMATION */, 0, pid)`.
  - Si handle nul : si `GetLastError() == 5 /* ERROR_ACCESS_DENIED */` → retourner `true` (processus vivant protégé), sinon `false`.
  - Si handle valide : appeler `GetExitCodeProcess(handle, &mut exit_code)`, fermer avec `CloseHandle(handle)`, et retourner `ok != 0 && exit_code == 259 /* STILL_ACTIVE */`.
- Sur `#[cfg(not(windows))]` : retourner `true` (fallback TTL pur).

### 3.2 Garde Centralisé d'Écriture UI v2 (`assert_ui_rpc_writable`)
Implémenter `pub fn map_ui_rpc_to_write_scope(method: &str, pid: &str, params: &Value) -> Option<(LeaseScopeKind, String)>` :
- Ne retourne `None` (toujours autorisé sans verrou) pour toutes les méthodes **lecture seule** (`*.status`, `*.list`, `*.show`, `*.get`, `*.scan`, `*.preview`, `*.export_status`, `*.catalog`, `*.plan`, `studio.audio.voice.preview_sample`, `studio.audio.voice.sessions.list`, `studio.audio.voice.retention.get`, `studio.player.*`, `studio.playback.*`, `studio.views.*`).
- Mappe explicitement les méthodes **d'écriture** :
  - `artifacts.purge` | `studio.code_artefacts.purge` → `(LeaseScopeKind::Cleanup, pid.to_owned())`
  - `studio.text_audio.*` (hors `show`/`check`/`capabilities`/`preview`) → `(LeaseScopeKind::Script, pid.to_owned())`
  - `studio.visuals.*` (hors `show`/`check`/`capabilities`/`list`) → `(LeaseScopeKind::Visuals, pid.to_owned())`
  - `studio.audio.voice.generate` | `studio.audio.voice.generate_batch` | `studio.audio.voice.session.resume` | `studio.audio.voice.batch.resume` → `(LeaseScopeKind::AudioVoiceQueue, pid.to_owned())`
  - `studio.composition.*` (hors `export_status`, `export_motion_scene_json`, `show`, `list`), `studio.timeline.*` (mutations), `studio.stage.*` (hors `show`, `world_list`), `studio.silence.apply`, `studio.media.pick_import`, `studio.audio.candidate_action`, `studio.audio.voice.insert_candidate`, `studio.audio.voice.insert_candidates_batch`, `studio.sequencer.create` → `(LeaseScopeKind::TimelineAll, composition_id_or_star(params))`
- Implémenter `pub fn assert_ui_rpc_writable(method: &str, pid: &str, params: &Value) -> Result<(), (&'static str, String)>` :
  - Si `pid.trim().is_empty()` ou `map_ui_rpc_to_write_scope` retourne `None` → `Ok(())`.
  - Ouvre `WorkspaceLeaseStore::open()` et appelle `check_access(&account_id, pid, scope, &resource_id, LeaseMode::Exclusive, Some("human_ui"))`.
  - Si un bail **non `HumanUi`** (`owner_kind != LeaseOwnerKind::HumanUi`) bloque : retourne `Err(("resource_locked", format!("Zone '{}' pilotée par {} ({}). Clique sur 'Reprendre la main' pour éditer.", scope.label_fr(), holder.owner_label, holder.task_summary)))`.
  - Appeler cette fonction **en tête de `src/ui_bridge/handlers/studio_dispatch.rs::dispatch()`** avant d'exécuter la mutation.

---

## 4. Étape 4 — Parité 100 % Agent-First : 7 RPC, 7 CLI, 7 SSOT & 2 Schémas JSON v1

### 4.1 Schémas JSON v1 (`additionalProperties: false`, Draft 2020-12)
Créer et enregistrer dans `src/agent_cli/schemas.rs` (`SCHEMAS`) :
1. `schemas/workspace-lease-acquire-request.v1.schema.json` :
   - Requis : `projectId`, `scopeKind`, `ownerId`
   - Propriétés : `projectId`, `scopeKind` (`timeline_all | timeline_track | script | audio_voice_queue | visuals | render | cleanup`), `resourceId?`, `ownerKind?` (`agent | background_job | human_ui`), `ownerId`, `ownerLabel?`, `ownerPid?`, `mode?` (`exclusive | shared_read`), `taskSummary?`, `ttlMs?` (`5000..=120000`), `progressCurrent?`, `progressTotal?`.
2. `schemas/workspace-lease-control-request.v1.schema.json` :
   - Requis : `leaseId`
   - Propriétés : `leaseId`, `ownerId?`, `ttlMs?` (`5000..=120000`), `taskSummary?`, `progressCurrent?`, `progressTotal?`, `confirm?`.

### 4.2 Table de Parité 1:1 (7 Nouvelles Commandes)

| RPC UI v2 (`src/ui_bridge/workspace_leases.rs`) | CLI (`workspace lease ...`, `src/agent_cli/workspace_leases.rs`) | Registre SSOT (`src/agent_registry/catalog_cli_workspace.rs`) |
| :--- | :--- | :--- |
| `workspace.lease.list` | `workspace lease list [--project-id <id>]` | `cli.workspace.lease.list` |
| `workspace.lease.acquire` | `workspace lease acquire <request.json>` | `cli.workspace.lease.acquire` |
| `workspace.lease.heartbeat` | `workspace lease heartbeat <lease-id> [--ttl-ms <n>] [--summary <txt>] [--progress <cur/tot>]` | `cli.workspace.lease.heartbeat` |
| `workspace.lease.release` | `workspace lease release <lease-id> [--owner-id <id>]` | `cli.workspace.lease.release` |
| `workspace.lease.request_cancel` | `workspace lease request-cancel <lease-id>` | `cli.workspace.lease.request_cancel` |
| `workspace.lease.force_unlock` | `workspace lease force-unlock <lease-id> --confirm` | `cli.workspace.lease.force_unlock` |
| `workspace.lease.check` | `workspace lease check <project-id> <scope> [--resource-id <id>] [--owner-id <id>]` | `cli.workspace.lease.check` |

### 4.3 Diffusion Temps Réel (`workspace.leases.changed`)
- **Côté RPC (`src/ui_bridge/workspace_leases.rs`) :** après `acquire`, `heartbeat`, `release`, `request_cancel`, `force_unlock`, pousser `PushEvent::new("workspace.leases.changed", json!({ "projectId": lease.project_id, "leaseId": lease.lease_id, "action": action }))`.
- **Côté CLI headless (`src/agent_cli/workspace_leases.rs`) :** après `acquire`, `heartbeat`, `release`, `request-cancel`, `force-unlock`, appeler `crate::ui_bridge::cli_notify::notify_event("workspace.leases.changed", json!({ "projectId": ..., "leaseId": ..., "action": ... }))`. Ainsi, **tout script headless lancé dans un terminal externe affiche instantanément le voile transparent dans la fenêtre UI v2 ouverte** !
- En cas de conflit (`Locked` / `LockedByUser`) côté CLI, retourner une erreur structurée claire incluant le code (`LOCK_HELD_BY_USER` ou `RESOURCE_LOCKED`), le détenteur (`ownerLabel`, `taskSummary`) et `retryAfterMs`.

---

## 5. Étape 5 — Store Svelte 5, Voile Transparent & Pastilles Multi-Projets (UI v2)

### 5.1 Store Dédié `resources/ui-v2/src/lib/workspaceLeases.svelte.ts` (< 14 Ko)
- État réactif Svelte 5 :
  - `leases = $state<ResourceLease[]>([])`
  - `loading = $state(false)`
  - `lastError = $state<string | null>(null)`
  - `hasActiveAgentLeases = $derived(this.leases.some((l) => l.ownerKind !== 'human_ui'))`
- `init()` (idempotent) :
  - S'abonne à `bridge.onEvent` sur `'workspace.leases.changed'` → appelle `void this.refresh()`.
  - Lance un `void this.refresh()` initial immédiat (gère l'ouverture tardive de la fenêtre alors qu'un agent headless travaille déjà).
  - Polling de secours toutes les `2 000 ms` **uniquement tant que `this.leases.length > 0`** (0 charge CPU/IPC au repos), avec un timer léger toutes les `10 000 ms` en veille si un événement interne a été manqué.
- Helpers de lecture **strictement isolés par `projectId`** :
  - `agentLeasesForProject(projectId: string): ResourceLease[]` → retourne uniquement les baux `ownerKind !== 'human_ui'` dont `lease.projectId === projectId`.
  - `blockingLeaseForZone(projectId: string, scope: LeaseScopeKind, resourceId?: string): ResourceLease | null` → applique exactement la même règle de recouvrement que Rust (`timeline_all` couvre aussi `timeline_track` ; `render` couvre `timeline_all` et `timeline_track` ; **ignore toujours `ownerKind === 'human_ui'`** pour ne jamais bloquer l'utilisateur sur sa propre action ; **renvoie toujours `null` si `projectId` ne correspond pas**).
- Actions RPC :
  - `refresh()` → `bridge.call('workspace.lease.list', {})`
  - `requestCancel(leaseId: string)` → `bridge.call('workspace.lease.request_cancel', { leaseId })` + `refresh()`
  - `forceUnlock(leaseId: string)` → `bridge.call('workspace.lease.force_unlock', { leaseId, confirm: true })` + `refresh()`
  - `touchHumanActivity(projectId: string, scope: LeaseScopeKind, resourceId = '*')` → throttlé à 1 appel toutes les `2 000 ms`, acquiert/renouvelle un micro-bail `ownerKind: 'human_ui'`, `ownerId: 'human_ui'`, `ownerLabel: 'Utilisateur'`, `ttlMs: 5000` (sans jamais afficher d'erreur bloquante en cas de refus).

### 5.2 Composant `resources/ui-v2/src/components/studio/ZoneLockShield.svelte` (< 12 Ko, 100 % `tokens.css`)
- Props :
  - `projectId: string`
  - `scope: LeaseScopeKind`
  - `resourceId?: string` *(défaut `'*'`)*
  - `zoneLabel?: string` *(ex. `'Timeline'`, `'Inspecteur'`, `'Script'`, `'Visuels'`, `'Nettoyage'`)*
- Comportement :
  - Calcule `const lease = $derived(workspaceLeases.blockingLeaseForZone(projectId, scope, resourceId));`.
  - Quand `lease === null` : ne rend **aucun DOM bloquant** (0 coût visuel, 0 impact pointeur).
  - Quand `lease !== null` :
    - Rend un voile couvrant le conteneur parent (`position: absolute; inset: 0; z-index: 45; pointer-events: all;`) avec :
      - Fond **très légèrement translucide** (`background: color-mix(in srgb, var(--bg-surface) 22%, transparent); backdrop-filter: blur(0.6px);`) + bordure animée discrète `2px solid var(--accent)` afin que l'utilisateur voie **en direct** l'agent travailler derrière le voile.
      - Badge compact ancré en haut à droite (`top: 8px; right: 8px;`) sur fond `var(--bg-surface)` / bordure `var(--separator)` / ombre `var(--shadow-popup)` :
        - Indicateur pulsant `var(--accent)`, `lease.ownerLabel`, `lease.taskSummary`, compteur de progression (`3/8`) s'il est renseigné, et temps écoulé (`12 s`).
        - Bouton **Reprendre la main** (désactivé avec libellé `Pause demandée…` une fois `lease.cancelRequested === true`).
        - Bouton **Forcer le déverrouillage** : affiché uniquement lorsque `lease.cancelRequested` est vrai depuis `>= 3 s` ou que `Date.now() - lease.heartbeatAtMs >= 10_000` (demande une confirmation inline sobre 2e clic `Confirmer` avant d'appeler `forceUnlock`).
    - Intercepte `onpointerdown`, `onclick` et `onkeydown` sur le voile pour éviter toute fuite d'événement vers la zone en dessous.

### 5.3 Câblage dans les Vues Studio & Pastilles Multi-Projets (`Sidebar.svelte`)
Dans chaque vue parente ci-dessous, ajouter `position: relative` sur le conteneur de zone et monter `<ZoneLockShield projectId={...} scope="..." resourceId={...} zoneLabel="..." />` (0 modification de `StudioTimelineStrip.svelte` !) :
1. **`StudioMontageView.svelte` :**
   - Zone timeline basse + zone inspecteur droit → `scope="timeline_all"`, `resourceId={studio.activeCompId || '*'}` *(laisser `StudioPreviewStage` libre pour lire/scrub en lecture seule)*.
2. **`StudioAudioView.svelte` :**
   - Zone `.aa-timeline` + `.aa-island-inspector` → `scope="timeline_all"`, `resourceId={studio.activeCompId || '*'}`.
   - Zone `.aa-island-left` → `scope="audio_voice_queue"`, `resourceId={activeProjectId || '*'}`.
3. **`StudioMotionWorkspace.svelte` :**
   - Zone timeline/dopesheet basse + panneau inspecteur droit → `scope="timeline_all"`, `resourceId={studio.activeCompId || '*'}`.
4. **`StudioTextAudioView.svelte` :**
   - Zone `.ta-island-script` → `scope="script"`, `resourceId={activeProjectId || '*'}`.
   - Zone `.ta-timeline` + `.ta-island-inspector` → `scope="timeline_all"`, `resourceId={studio.activeCompId || '*'}`.
5. **`StudioVisualsView.svelte` :**
   - Zone galerie/placements → `scope="visuals"`, `resourceId={activeProjectId || '*'}`.
   - Zone timeline basse → `scope="timeline_all"`, `resourceId={studio.activeCompId || '*'}`.
6. **`StudioCodeArtefactsView.svelte` :**
   - Zone `.ca-columns` → `scope="cleanup"`, `resourceId={activeProjectId || '*'}`.
7. **`Sidebar.svelte` :**
   - Appeler `workspaceLeases.init()` dans `onMount`.
   - Sur chaque ligne projet actif (`filteredActive`) et sur la pilule projet actif en vue Studio : si `workspaceLeases.agentLeasesForProject(project.project_id).length > 0`, afficher une pastille compacte `tokens.css` (ex. `⚡ 1` ou `⚡ Agent`, avec `title` listant les zones et agents actifs sur ce projet).

---

## 6. Étape 6 — Tests Unitaires Hors-Ligne (`src/workspace_leases/tests.rs`)

Écrire au minimum **12 tests unitaires déterministes (100 % isolés en mémoire / tempdir, 0 écriture dans le dossier utilisateur)** :
1. `project_isolation_allows_parallel_same_scope_on_different_projects` (Timeline Projet 1 verrouillée → Timeline Projet 2 100 % libre).
2. `disjoint_scopes_on_same_project_run_in_parallel` (`visuals` + `audio_voice_queue` + `script` simultanés sur Projet 1).
3. `timeline_all_blocks_timeline_track_on_same_composition` (et inversement `timeline_track` bloque `timeline_all`, mais 2 `timeline_track` distinctes `voiceover` vs `music` coexistent en parallèle !).
4. `render_blocks_timeline_mutations_on_same_composition` (`render` bloque `timeline_all` et `timeline_track`, mais laisse Projet 2 libre).
5. `reentrant_acquire_by_same_owner_renews_idempotently` (même `owner_id` renouvelle son bail sans conflit et conserve `lease_id`).
6. `human_ui_lease_returns_lock_held_by_user_to_agents` (un agent qui arrive pendant un micro-bail `human_ui` reçoit `LOCK_HELD_BY_USER` + `retryAfterMs > 0`).
7. `expired_lease_is_auto_purged_and_reacquirable` (TTL dépassé → purgé automatiquement au prochain `list_active`/`acquire`).
8. `dead_owner_pid_is_auto_purged_via_injected_checker` (PID confirmé mort → purgé avant même expiration du TTL).
9. `heartbeat_updates_progress_and_returns_cancel_requested_flag` (`request_cancel` passe `cancel_requested = true`, visible immédiatement dans le retour de `heartbeat`).
10. `release_enforces_owner_id_and_force_unlock_requires_confirm` (`release` refuse un autre `owner_id` ; `force_unlock` refuse `confirm = false` et libère avec `confirm = true`).
11. `ui_rpc_guard_blocks_write_but_allows_read_and_other_project` (`assert_ui_rpc_writable` bloque `studio.composition.update_clip` sur Projet 1 verrouillé par un agent, autorise `studio.audio.voice.status` sur Projet 1, et autorise `studio.composition.update_clip` sur Projet 2).
12. `v1_lease_schemas_validate_valid_and_reject_invalid_payloads` (valide les 2 schémas `workspace-lease-*-request.v1.schema.json` via `jsonschema`).

---

## 7. Étape 7 — Portes de Validation Obligatoires (Exécution Séquentielle `--jobs 2`)

Exécuter dans l'ordre exact et consigner tous les résultats (codes retour, compteurs, tailles fichiers) dans `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W1-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` → **100 % PASS (`>= 12` tests)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` → **100 % PASS (`7/7`)**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **100 % PASS (`3/3`)**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` → **100 % PASS (`25/25`, 0 RPC non mappé)**
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas` → **100 % PASS (`>= 26` schémas)**
9. Smoke tests CLI debug hors-ligne :
   - `workspace lease list`
   - `workspace lease acquire <tmp.json>` (sur un `projectId` fictif `proj_smoke_w1`) → vérifie `leaseId`
   - `workspace lease check proj_smoke_w1 timeline_all` → `writable: false`
   - `workspace lease check proj_smoke_w2 timeline_all` → `writable: true` (isolation prouvée !)
   - `workspace lease request-cancel <leaseId>` → `cancelRequested: true`
   - `workspace lease release <leaseId>` → libération propre
   - `agent search "workspace lease"` → confirme présence SSOT
10. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et vérification que les **8 fichiers protégés (§0.1)** sont strictement intacts.
