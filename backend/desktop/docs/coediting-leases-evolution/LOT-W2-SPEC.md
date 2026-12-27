# LOT-W2-SPEC — Auto-Baux RAII, Centre de Tâches Global (`JobsTrayPopover`) & Annulation Groupée par Lot Agent

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-14  
**Plan parent :** `native/track-content-desktop/docs/coediting-leases-evolution/MASTER-PLAN.md`  
**Prérequis validé :** Lot W1 (`src/workspace_leases/{mod,store,guard,tests}.rs`, `ZoneLockShield.svelte`, `workspaceLeases.svelte.ts`)  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W2-REPORT.md`

---

## 0. Inventaire Exact, Fichiers Protégés & Budgets de Modularité

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(0 octet ajouté — les checkpoints vivent dans `workspace_leases.db`)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
- `scripts/bridge-watch.ps1`

### 0.2 Garde-fous Techniques Obligatoires
1. **Zéro sous-processus non protégé :** 0 `std::process::Command::new` (`tests/no_unprotected_commands.rs` 7/7 PASS).
2. **Budget de modularité strict :**
   - **0 fichier Rust > 200 Ko** (`204 800` octets).
   - **0 fichier UI v2 > 45 Ko** (`46 080` octets).
   - Plafonds ciblés pour ce lot :
     - `src/workspace_leases/scoped.rs` (nouveau) < 12 Ko
     - `src/workspace_leases/snapshots.rs` (nouveau) < 16 Ko
     - `src/workspace_leases/tests_w2.rs` (nouveau) < 18 Ko *(garder `tests.rs` < 16 Ko)*
     - `src/ui_bridge/workspace_leases.rs` < 16 Ko
     - `src/agent_cli/workspace_leases.rs` < 16 Ko
     - `src/ui_bridge/render_controller.rs` < 17 Ko
     - `src/ui_bridge/studio_silence.rs` < 33 Ko
     - `src/editing_studio/voice_studio/queue.rs` < 27 Ko
     - `resources/ui-v2/src/lib/workspaceLeases.svelte.ts` < 16 Ko
     - `resources/ui-v2/src/components/modals/JobsTrayPopover.svelte` (nouveau) < 18 Ko
     - `resources/ui-v2/src/components/Titlebar.svelte` < 24 Ko
3. **Qualité & Thèmes :** 0 `#[allow(dead_code)]`, 0 warning `cargo clippy --bins --tests -- -D warnings`, 0 erreur `pnpm check`, `dist/` reconstruit via `pnpm build`, **100 % variables CSS issues de `tokens.css`** (Clair & Sombre, 0 couleur hexadécimale dans `JobsTrayPopover.svelte`).
4. **Occlusion CEF obligatoire :** `workspaceLeases.jobsTrayOpen` doit être ajouté aux conditions d'occlusion CEF dans `NavigatorWorkspace.svelte` et `HyperframesStudioWorkspace.svelte` afin que le popover Jobs Tray ne passe jamais derrière une surface CEF.
5. **Isolation absolue des tests :** aucun test unitaire ne doit ouvrir ni modifier `workspace_leases.db` du profil utilisateur (`ScopedZoneLease::acquire_auto` doit rester no-op ou injectable sous `#[cfg(test)]` et tous les tests W2 doivent tourner en mémoire / `temp_dir`).
6. **Parité 100 % Agent-First :** les 2 nouvelles routes `workspace.lease.checkpoints` et `workspace.lease.rollback` ont chacune leur CLI 1:1 et leur entrée SSOT dans `catalog_cli_workspace.rs` (0 nouvelle exception `ALLOWED_UNMAPPED_RPCS`).

### 0.3 Inventaire des Fichiers Créés & Modifiés

**Nouveaux fichiers (5) :**
1. `native/track-content-desktop/src/workspace_leases/scoped.rs`
2. `native/track-content-desktop/src/workspace_leases/snapshots.rs`
3. `native/track-content-desktop/src/workspace_leases/tests_w2.rs`
4. `native/track-content-desktop/schemas/workspace-lease-rollback-request.v1.schema.json`
5. `native/track-content-desktop/resources/ui-v2/src/components/modals/JobsTrayPopover.svelte`

**Fichiers existants mis à jour chirurgicalement (17) :**
1. `native/track-content-desktop/src/workspace_leases/mod.rs` *(exporter `pub mod scoped; pub mod snapshots;` et `#[cfg(test)] mod tests_w2;`)*
2. `native/track-content-desktop/src/ui_bridge/workspace_leases.rs` *(+2 RPC : `checkpoints`, `rollback`)*
3. `native/track-content-desktop/src/agent_cli/workspace_leases.rs` *(+2 CLI : `checkpoints`, `rollback`)*
4. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `workspace-lease-rollback-request.v1.schema.json`)*
5. `native/track-content-desktop/src/agent_registry/catalog_cli_workspace.rs` *(+2 entrées SSOT : `cli.workspace.lease.checkpoints`, `cli.workspace.lease.rollback`)*
6. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 5 nouveaux fichiers dans `expected_paths`)*
7. `native/track-content-desktop/src/ui_bridge/render_controller.rs` *(auto-bail `Render` + heartbeat `%` + annulation sur `cancel_requested`)*
8. `native/track-content-desktop/src/ui_bridge/studio_silence.rs` *(auto-bail `TimelineAll` sur `apply`)*
9. `native/track-content-desktop/src/editing_studio/voice_studio/queue.rs` *(auto-bail `AudioVoiceQueue` sur `run_prepared_batch` + arrêt sur `cancel_requested`)*
10. `native/track-content-desktop/src/agent_cli/editing_studio/timeline.rs` *(auto-bail `TimelineAll` + checkpoint avant mutation sur `edit`/`sequence`/`insert-media`/`rename`)*
11. `native/track-content-desktop/src/agent_cli/editing_studio/text_audio.rs` *(auto-bail `Script` sur `edit`)*
12. `native/track-content-desktop/src/agent_cli/editing_studio/script_visuals.rs` *(auto-bail `Visuals` sur `import`/`edit`/`transfer`/`transfer-all`)*
13. `native/track-content-desktop/resources/ui-v2/src/lib/workspaceLeases.svelte.ts` *(état `jobsTrayOpen`, `checkpoints`, `loadCheckpoints`, `rollbackCheckpoint`)*
14. `native/track-content-desktop/resources/ui-v2/src/components/Titlebar.svelte` *(pilule compacte Jobs Tray ouvrant `<JobsTrayPopover />`)*
15. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(monter `<JobsTrayPopover />` + fermeture sur `Escape`)*
16. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` *(ajouter `workspaceLeases.jobsTrayOpen` dans `externalOverlayActive` + `$effect`)*
17. `native/track-content-desktop/resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` *(ajouter `workspaceLeases.jobsTrayOpen` dans `overlayOccluding` + `$effect`)*

---

## 1. Étape 1 — Garde RAII Auto-Bail & Ré-Entrance Agent (`src/workspace_leases/scoped.rs`)

### 1.1 Identité Agent Externe Ré-Entrante (`resolve_cli_owner`)
Ajouter dans `scoped.rs` :
- `pub fn resolve_cli_owner(default_id: &str, default_label: &str) -> (String, String)` :
  - Lit `std::env::var("TC_AGENT_OWNER_ID")` (non vide) sinon `default_id`.
  - Lit `std::env::var("TC_AGENT_OWNER_LABEL")` (non vide) sinon `default_label`.
  - **Règle clé de ré-entrance :** si un agent externe a déjà acquis un bail parent sur la même `(account_id, project_id, scope_kind, resource_id)` avec le même `owner_id` (ex. `TC_AGENT_OWNER_ID=agent_codex`), `ScopedZoneLease::acquire` **détecte que le bail préexistait** (`owned_by_guard = false`) : il renouvelle le heartbeat pendant l'exécution de la sous-commande, mais **ne libère PAS le bail parent dans `Drop`** ! Si le bail a été créé par le garde lui-même (`owned_by_guard = true`), `Drop` libère immédiatement le bail.

### 1.2 Structure `ScopedZoneLease`
```rust
pub struct ScopedZoneLease {
    lease: Option<ResourceLease>,
    owned_by_guard: bool,
    hub: Option<Arc<EventHub>>,
    notify_cli: bool,
    last_heartbeat_at: Instant,
}
```
Méthodes publiques :
1. `pub fn acquire(req: LeaseAcquireRequest, hub: Option<Arc<EventHub>>, notify_cli: bool) -> LeaseResult<Self>` :
   - Sur `#[cfg(test)]`, expose `acquire_in_store(store: &mut WorkspaceLeaseStore, req: &LeaseAcquireRequest)` pour tester sans jamais toucher la base utilisateur ; en production (`#[cfg(not(test))]`), ouvre `WorkspaceLeaseStore::open()`, vérifie si un bail identique `(owner_id, scope_kind, resource_id)` existait déjà pour positionner `owned_by_guard`, appelle `store.acquire(&req)`, puis diffuse `"workspace.leases.changed"` (via `hub.broadcast(...)` si présent, et `cli_notify::notify_event(...)` si `notify_cli`).
2. `pub fn acquire_best_effort(...) -> Option<Self>` : variante pour les jobs internes non bloquants (ex. file vocale sans projet) ; pour les mutations CLI / Render / Silence, utiliser `acquire(...)` qui **échoue proprement** en cas de conflit `LOCK_HELD_BY_USER` ou `RESOURCE_LOCKED` !
3. `pub fn lease_id(&self) -> Option<&str>` et `pub fn owner_label(&self) -> Option<&str>`.
4. `pub fn heartbeat_if_due(&mut self, min_interval_ms: u64, progress_current: Option<u32>, progress_total: Option<u32>, summary: Option<&str>) -> bool` :
   - Si `last_heartbeat_at.elapsed() < Duration::from_millis(min_interval_ms)` → retourne `false` (pas de pression SQLite).
   - Sinon appelle `store.heartbeat(...)`, diffuse `"workspace.leases.changed"` uniquement si `progress` ou `summary` a changé, met à jour `last_heartbeat_at`, et **retourne `updated.cancel_requested`**.
5. `pub fn is_cancel_requested(&self) -> bool` : lecture rapide d'état `cancel_requested` (pour boucle courte).
6. `pub fn release_now(&mut self)` + `impl Drop for ScopedZoneLease` :
   - Si `owned_by_guard` et `let Some(lease) = self.lease.take()` : appelle `store.release(&lease.lease_id, Some(&lease.owner_id))` et diffuse `"workspace.leases.changed"` (`action: "release"`).

---

## 2. Étape 2 — Checkpoints & Annulation Groupée par Lot Agent (`src/workspace_leases/snapshots.rs`)

**Règle absolue : 0 octet ajouté dans `src/storage.rs`.**  
La table `lease_rollback_checkpoints` vit dans `workspace_leases.db` (auto-initialisée via `CREATE TABLE IF NOT EXISTS` à l'ouverture, plafonnée à **20 checkpoints max par `(account_id, project_id)`**).

### 2.1 Schéma SQLite & DTO (`camelCase`)
```sql
CREATE TABLE IF NOT EXISTS lease_rollback_checkpoints (
    checkpoint_id TEXT PRIMARY KEY,
    lease_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    composition_id TEXT NOT NULL,
    owner_id TEXT NOT NULL,
    owner_label TEXT NOT NULL,
    task_summary TEXT NOT NULL,
    before_revision INTEGER NOT NULL,
    after_revision INTEGER NOT NULL,
    before_payload_json TEXT NOT NULL,
    rolled_back INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_lease_checkpoints_project
    ON lease_rollback_checkpoints(account_id, project_id, created_at_ms DESC);
```
Structure publique résumée `LeaseRollbackCheckpointSummary` (sans `before_payload_json` dans la liste JSON !) :
- `checkpoint_id`, `lease_id`, `project_id`, `composition_id`, `owner_id`, `owner_label`, `task_summary`, `before_revision`, `after_revision`, `rolled_back`, `created_at_ms`.

### 2.2 Opérations Atomiques
1. `record_composition_checkpoint(store_path_or_default, lease_id, account_id, project_id, composition: &Composition, owner_id, owner_label, task_summary) -> LeaseResult<String>` :
   - **Regroupement par `lease_id` :** si un checkpoint existe déjà pour `(lease_id, composition_id)` avec `rolled_back == 0`, ne recrée pas un deuxième snapshot : conserve le `before_payload_json` initial du lot ! Ainsi, si un agent enchaîne 8 mutations sous le même bail, **1 seul checkpoint capture tout le lot** !
   - Garde taille max : refuse de stocker un `before_payload_json` > 16 Mio (retourne simplement `Ok(String::new())` sans bloquer l'édition).
   - Purge automatiquement les plus anciens au-delà de **20 checkpoints par `(account_id, project_id)`**.
2. `finalize_checkpoint_after_revision(lease_id, composition_id, after_revision)` : met à jour `after_revision` après commit réussi.
3. `list_checkpoints(account_id, project_id: Option<&str>, limit: usize) -> LeaseResult<Vec<LeaseRollbackCheckpointSummary>>` (défaut `limit = 20`, max `50`, `rolled_back = 0` d'abord ou tous avec flag).
4. `rollback_checkpoint(account_id, checkpoint_id, confirm: bool) -> LeaseResult<Value>` :
   - Exige `confirm == true` (sinon `InvalidInput`).
   - Charge le checkpoint (vérifie `account_id`, refuse si déjà `rolled_back == 1`).
   - Vérifie qu'aucun bail agent actif ne verrouille `TimelineAll` sur `(project_id, composition_id)` (sinon renvoie `RESOURCE_LOCKED`).
   - Désérialise `before_payload_json` en `Composition`, charge la composition courante dans `StudioStore::open()` pour obtenir sa `revision` actuelle (afin de passer la vérification optimiste de `save_composition` en incrémentant proprement la révision sans écraser l'ID), sauvegarde via `studio.save_composition(&restored)`, marque `rolled_back = 1` dans `lease_rollback_checkpoints`, et renvoie `{ ok: true, checkpointId, projectId, compositionId, restoredFromRevision, newRevision }`.

---

## 3. Étape 3 — Branchement Auto-Baux sur Commandes Longues & CLI Headless

### 3.1 `src/ui_bridge/render_controller.rs` (< 17 Ko)
- Dans `render_worker_loop` :
  - Maintenir `let mut active_lease: Option<ScopedZoneLease> = None;`.
  - Au démarrage réussi (`start_on_workspace` OK) : acquérir `ScopedZoneLease::acquire(...)` sur `LeaseScopeKind::Render`, `resource_id = composition_id`, `owner_kind = BackgroundJob`, `owner_id = "render_worker"`, `owner_label = "Export vidéo"`, `task_summary = "Rendu de la composition"`, `hub = hub.clone()`, `notify_cli = false`. *(En cas de conflit `RESOURCE_LOCKED` / `LOCK_HELD_BY_USER`, annuler immédiatement `workspace.cancel_composition_render()` et retourner l'erreur structurée au client !)*
  - Dans la boucle de tick (`160 ms`) tant que `workspace.composition_render.running()` :
    - Appeler `active_lease.heartbeat_if_due(4_000, Some(pct), Some(100), Some(&msg))`.
    - Si cela retourne `true` (`cancel_requested`) : appeler `workspace.cancel_composition_render()` et diffuser le statut annulé !
  - Dès que le rendu passe à `!running()` (terminé, erreur ou annulé) : `active_lease = None;` (libération RAII immédiate + broadcast `"workspace.leases.changed"`).

### 3.2 `src/editing_studio/voice_studio/queue.rs` (< 27 Ko)
- Dans `run_prepared_batch` :
  - Si `!batch.project_id.trim().is_empty()` et `#[cfg(not(test))]` : acquérir `ScopedZoneLease::acquire_best_effort(...)` sur `LeaseScopeKind::AudioVoiceQueue`, `resource_id = batch.project_id`, `owner_kind = BackgroundJob`, `owner_id = format!("voice_batch_{}", batch.batch_id)`, `owner_label = "File Vocale"`, `task_summary = format!("Génération {} voix", batch.total_items)`, `notify_cli = true`.
  - Entre chaque voix dans `run_gemini_worker` (et dans la boucle `run_edge_worker` via un `Arc<Mutex<Option<ScopedZoneLease>>>` partagé) : appeler `heartbeat_if_due(4_000, Some(completed), Some(total), None)`. Si `cancel_requested == true`, appeler `request_cancel(&batch_id)` pour arrêter proprement la file !
  - À la sortie de `run_prepared_batch` : drop automatique du `ScopedZoneLease` (libération immédiate).

### 3.3 `src/ui_bridge/studio_silence.rs` (< 33 Ko)
- Dans `SilenceJobManager::apply` :
  - Acquérir un `ScopedZoneLease` sur `LeaseScopeKind::TimelineAll`, `resource_id = job.composition.composition_id`, `owner_kind = BackgroundJob`, `owner_id = format!("silence_{}", job.id)`, `owner_label = "Nettoyage silences"`, `task_summary = "Suppression des silences"`, `hub = self.hub.clone()`, `notify_cli = false` juste avant `mutate_composition(...)` (sauté sous `#[cfg(test)]`).
  - En cas de conflit, retourner `Err(("resource_locked", err.message))`.
  - Libération automatique en sortie de `apply`.

### 3.4 Commandes CLI Headless (`timeline.rs`, `text_audio.rs`, `script_visuals.rs`)
Pour chaque commande d'écriture ci-dessous (sous `#[cfg(not(test))]`), résoudre `(owner_id, owner_label) = scoped::resolve_cli_owner(...)`, acquérir un `ScopedZoneLease` avec `owner_kind = Agent`, `owner_pid = Some(std::process::id())`, `notify_cli = true` :
1. **`src/agent_cli/editing_studio/timeline.rs`** (`edit`, `sequence`, `insert_media`, `rename_composition`) :
   - Scope : `LeaseScopeKind::TimelineAll`, `resource_id = composition_id`, défaut `("cli_timeline", "Agent Timeline")`.
   - **Capture checkpoint automatique :** juste après chargement de la `Composition` avant mutation, appeler `snapshots::record_composition_checkpoint(...)` avec le `lease_id` courant ; après sauvegarde réussie, appeler `snapshots::finalize_checkpoint_after_revision(...)`.
2. **`src/agent_cli/editing_studio/text_audio.rs`** (`edit`) :
   - Scope : `LeaseScopeKind::Script`, `resource_id = project_id`, défaut `("cli_text_audio", "Agent Script")`.
3. **`src/agent_cli/editing_studio/script_visuals.rs`** (`import`, `edit`, `transfer`, `transfer_all`) :
   - Scope : `LeaseScopeKind::Visuals`, `resource_id = project_id`, défaut `("cli_visuals", "Agent Visuels")` (et sur `transfer`/`transfer_all`, acquérir aussi `TimelineAll` sur `composition_id` car cela écrit dans le montage !).

---

## 4. Étape 4 — Parité 100 % Agent-First : +2 RPC / CLI / SSOT & +1 Schéma JSON v1

### 4.1 Nouveau Schéma JSON v1 (`additionalProperties: false`, Draft 2020-12)
Créer et enregistrer dans `src/agent_cli/schemas.rs` :
- `schemas/workspace-lease-rollback-request.v1.schema.json` :
  - Requis : `checkpointId`, `confirm`
  - Propriétés : `checkpointId` (`string`, `minLength: 1`), `confirm` (`boolean`), `accountId?` (`string`).

### 4.2 Table de Parité 1:1 (Total 9 Commandes `workspace.lease.*`)

| RPC UI v2 (`src/ui_bridge/workspace_leases.rs`) | CLI (`src/agent_cli/workspace_leases.rs`) | Registre SSOT (`catalog_cli_workspace.rs`) |
| :--- | :--- | :--- |
| `workspace.lease.checkpoints` | `workspace lease checkpoints [--project-id <id>] [--limit <n>]` | `cli.workspace.lease.checkpoints` |
| `workspace.lease.rollback` | `workspace lease rollback <checkpoint-id> --confirm` | `cli.workspace.lease.rollback` |

- Après `rollback` réussi :
  - Côté RPC : pousser `PushEvent::new("studio.composition.updated", json!({ "projectId": ..., "compositionId": ..., "revision": new_rev }))` et `PushEvent::new("workspace.leases.changed", json!({ "projectId": ..., "action": "rollback" }))`.
  - Côté CLI : appeler `notify_composition_changed(...)` et `notify_event("workspace.leases.changed", ...)`.

---

## 5. Étape 5 — Centre de Tâches Global (`JobsTrayPopover.svelte`) & Pilule `Titlebar.svelte`

### 5.1 Extension du Store `resources/ui-v2/src/lib/workspaceLeases.svelte.ts` (< 16 Ko)
Ajouter :
- `jobsTrayOpen = $state(false)` + `toggleJobsTray()` / `closeJobsTray()`
- `checkpoints = $state<LeaseRollbackCheckpointSummary[]>([])`
- `totalActiveAgentLeases = $derived(this.leases.filter((l) => l.ownerKind !== 'human_ui').length)`
- `async loadCheckpoints(projectId?: string)` → `bridge.call('workspace.lease.checkpoints', { projectId, limit: 15 })`
- `async rollbackCheckpoint(checkpointId: string)` → `bridge.call('workspace.lease.rollback', { checkpointId, confirm: true })`, puis recharge `checkpoints` et retourne le résultat.

### 5.2 Composant `resources/ui-v2/src/components/modals/JobsTrayPopover.svelte` (< 18 Ko, 100 % `tokens.css`)
Affiché quand `workspaceLeases.jobsTrayOpen === true` (panneau ancré en haut à droite sous la Titlebar, `z-index: 160`, backdrop transparent cliquable pour fermer) :
1. **En-tête :** titre *Centre de tâches & Agents*, bouton `Actualiser`, bouton `Fermer` (`×`).
2. **Section 1 — Zones & Agents actifs (tous projets) :**
   - Regroupe ou liste chaque bail actif (`ownerKind !== 'human_ui'`) :
     - Badge projet (résolu via `app.activeProjects` : `folder_id · title`, ou `projectId` en repli) + bouton **Aller au projet** (si différent du projet actif, appelle `app.activateProject(lease.projectId)` + ferme le tray).
     - `ownerLabel`, badge de portée (`Timeline`, `Rendu`, `File audio`, `Script`, `Visuels`, `Nettoyage`), `taskSummary`, jauge de progression (`progressCurrent / progressTotal`), temps écoulé.
     - Actions directes : **Reprendre la main** (`requestCancel`) et **Forcer** (si stale/demandé, confirmation 2e clic → `forceUnlock`).
   - État vide propre si aucun agent actif : *"Aucun agent ni tâche de fond en cours."*
3. **Section 2 — Files vocales actives (`voiceStudio.sessions` en `queued | running | paused_quota | interrupted`) :**
   - Affiche la voix, le statut, progression chunks, bouton **Reprendre** ou **Annuler**.
4. **Section 3 — Derniers lots agent annulables (projet actif) :**
   - Charge `workspaceLeases.loadCheckpoints(app.activeProject.projectId)` à l'ouverture du tray.
   - Liste les checkpoints non annulés (`!cp.rolledBack`) avec `ownerLabel`, `taskSummary`, révision `r{beforeRevision} → r{afterRevision}`, horodatage relatif, et bouton **Annuler ce lot** (confirmation inline 2e clic → `rollbackCheckpoint` + `studio.refresh()`).

### 5.3 Pilule Compacte dans `Titlebar.svelte` (< 24 Ko), `App.svelte` & Occlusion CEF
1. **`Titlebar.svelte` :**
   - Importer `workspaceLeases` et `voiceStudio`.
   - Calculer `const activeTasksCount = $derived(workspaceLeases.totalActiveAgentLeases + voiceStudio.activeSessionIds.length + (app.renderStatus.running ? 1 : 0));` (éviter le double comptage si le rendu tient déjà un bail `render` en filtrant `lease.scopeKind !== 'render'` quand `app.renderStatus.running`, ou en comptant par ID distinct).
   - Ajouter un bouton compact dans `.tb-right` (juste avant le bouton Copilote ou à sa gauche) : icône `layers` ou `sparkles` + pastille `activeTasksCount` (avec animation discrète `tokens.css` quand `activeTasksCount > 0`), `onclick={() => workspaceLeases.toggleJobsTray()}`.
2. **`App.svelte` :**
   - Monter `<JobsTrayPopover />` et fermer `workspaceLeases.closeJobsTray()` sur `Escape`.
3. **Occlusion CEF obligatoire :**
   - Ajouter `workspaceLeases.jobsTrayOpen` dans `externalOverlayActive` + `$effect` de `NavigatorWorkspace.svelte`, et dans `overlayOccluding` + `$effect` de `HyperframesStudioWorkspace.svelte`.

---

## 6. Étape 6 — Tests Unitaires Hors-Ligne (`src/workspace_leases/tests_w2.rs`)

Écrire au minimum **8 nouveaux tests unitaires déterministes (100 % en mémoire / tempdir, 0 accès au profil utilisateur)** :
1. `scoped_lease_auto_acquires_heartbeats_and_releases_on_drop` (vérifie acquisition, `heartbeat` + détection `cancel_requested`, et suppression automatique au `drop`).
2. `scoped_lease_reentrant_does_not_release_outer_agent_lease` (simule un agent externe ayant acquis un bail parent puis exécutant une sous-commande avec le même `owner_id` : le `Drop` interne ne doit PAS libérer le bail parent !).
3. `scoped_lease_respects_human_ui_lock_with_lock_held_by_user` (un `ScopedZoneLease` agent échoue proprement avec `LOCK_HELD_BY_USER` si `human_ui` tient la zone).
4. `checkpoint_deduplicates_per_lease_and_prunes_beyond_20` (plusieurs écritures sous le même `lease_id` conservent le premier `before_payload_json` ; 25 checkpoints sur un projet sont bornés à 20).
5. `rollback_checkpoint_restores_composition_and_marks_rolled_back` (crée une composition dans un `temp_dir`, enregistre le checkpoint avant modif, modifie la composition, exécute le rollback avec `confirm: true`, vérifie l'état restauré + révision incrémentée + refus d'un second rollback).
6. `rollback_checkpoint_requires_confirm_and_blocks_if_timeline_locked` (refuse `confirm: false` et refuse si un agent tient `TimelineAll` sur la même composition).
7. `resolve_cli_owner_prefers_env_override_and_falls_back_cleanly` (vérifie l'helper pur sur options env).
8. `rollback_v1_schema_validates_valid_and_rejects_invalid_payloads` (valide `workspace-lease-rollback-request.v1.schema.json` via `jsonschema`).

---

## 7. Étape 7 — Portes de Validation Obligatoires (Exécution Séquentielle `--jobs 2`)

Exécuter dans l'ordre exact et consigner tous les résultats (codes retour, compteurs, tailles fichiers) dans `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W2-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit avec `JobsTrayPopover`)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` → **100 % PASS (`>= 22` tests : 14 W1 + 8 W2)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 voice_studio` → **100 % PASS (`26/26`)**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` → **7/7 PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **3/3 PASS**
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` → **25/25 PASS (0 RPC non mappé)**
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas` → **100 % PASS (`>= 26` schémas)**
10. Smoke tests CLI debug hors-ligne :
    - `workspace lease checkpoints --limit 5`
    - `agent search "workspace lease rollback"` (confirmer présence SSOT)
11. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et vérification que les **8 fichiers protégés (§0.1)** sont strictement intacts.
