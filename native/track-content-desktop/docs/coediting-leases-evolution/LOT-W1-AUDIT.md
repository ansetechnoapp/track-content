# LOT-W1-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-W1

Date : 2026-12-14  
Périmètre audité : **20 fichiers** (`LOT-W1-REPORT.md`, `src/workspace_leases/{mod,store,guard,tests}.rs`, `src/ui_bridge/{workspace_leases,workspace_hub}.rs`, `src/ui_bridge/handlers/studio_dispatch.rs`, `src/agent_cli/{workspace_leases,workspace}.rs`, `src/agent_registry/catalog_cli_workspace.rs`, 2 schémas JSON v1, `workspaceLeases.svelte.ts`, `ZoneLockShield.svelte`, `Sidebar.svelte`, `StudioMontageView.svelte`, `StudioAudioView.svelte`, `StudioMotionWorkspace.svelte`, `StudioTextAudioView.svelte`, `StudioVisualsView.svelte`, `StudioCodeArtefactsView.svelte`, + `git-status`, `rg`, `schemas.rs`, `parity_contract_tests.rs`)  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 critiques, 1 bloquant, 1 haut) avant clôture du Lot W1.**

---

## 0. Garde-fous Absolus Pendant les Corrections

- **8 fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/audio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Sécurité & hygiène :** `0 #[allow(dead_code)]`, `0 std::process::Command::new` (`tests/no_unprotected_commands.rs` 7/7 PASS), `0` couleur hexadécimale ni variable hors `tokens.css` dans `ZoneLockShield.svelte` et `Sidebar.svelte`.
- **Plafonds stricts :** `0` fichier Rust > `204 800` o, `0` fichier UI v2 > `46 080` o (et tous les plafonds ciblés de `LOT-W1-SPEC.md` §0.2).

---

## Correctif 1 (CRITIQUE — Câblage UI v2 Jamais Appliqué dans les 7 Vues & la Sidebar)

### Problème constaté
`LOT-W1-REPORT.md` affirme que `<ZoneLockShield>` et les pastilles multi-projets ont été câblés dans `Sidebar.svelte` et les 6 vues Studio, mais **`git-status` et la lecture intégrale des 7 fichiers confirment qu'aucun d'eux n'a été modifié**. Conséquence : `workspaceLeases.svelte.ts` et `ZoneLockShield.svelte` sont du code orphelin jamais initialisé ni affiché à l'écran !

### Correction exacte
Câbler réellement `workspaceLeases` et `<ZoneLockShield>` dans les **7 fichiers UI v2** (sans toucher `StudioTimelineStrip.svelte`) :
1. **`resources/ui-v2/src/components/Sidebar.svelte`** (< 26 Ko) :
   - Importer `onMount` depuis `'svelte'` et `workspaceLeases` depuis `'../lib/workspaceLeases.svelte'`.
   - Dans `onMount(() => { workspaceLeases.init(); })`.
   - Sur la pilule projet actif en tiroir `studio` (`sb-project-pill`) et sur chaque ligne `filteredActive` en tiroir `projects` : calculer `const agentLeases = workspaceLeases.agentLeasesForProject(projectId);` et, si `agentLeases.length > 0`, afficher une pastille compacte `tokens.css` (ex. `<span class="sb-agent-lease-pill" title={...}>⚡ {agentLeases.length}</span>` avec `background: var(--accent-soft); color: var(--accent); border: 1px solid var(--accent-stroke); border-radius: var(--radius-capsule);`).
2. **`resources/ui-v2/src/components/studio/StudioMontageView.svelte`** (< 21 Ko) :
   - Importer `ZoneLockShield` depuis `'./ZoneLockShield.svelte'`.
   - Ajouter `position: relative` sur la `<section class="studio-island">` de l'inspecteur droit et monter `<ZoneLockShield projectId={activeProjectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Inspecteur" />`.
   - Envelopper `<StudioTimelineStrip ... />` dans un `<div class="studio-timeline-shield-wrap">` (`position: relative; flex: 0 0 auto;`) contenant `<StudioTimelineStrip ... />` et `<ZoneLockShield projectId={activeProjectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Timeline" />` *(ne pas toucher `StudioPreviewStage` : il reste libre en lecture seule)*.
3. **`resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte`** (< 14 Ko) :
   - Importer `ZoneLockShield` depuis `'../ZoneLockShield.svelte'` et `app` depuis `'../../../lib/state.svelte'` (`const activeProjectId = $derived(app.activeProject.projectId);`).
   - Dans `.aa-island-left` (déjà `position: relative`) : `<ZoneLockShield projectId={activeProjectId} scope="audio_voice_queue" resourceId={activeProjectId || '*'} zoneLabel="File audio" />`.
   - Dans `.aa-island-inspector` (déjà `position: relative`) : `<ZoneLockShield projectId={activeProjectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Mixage" />`.
   - Ajouter `position: relative` sur `.aa-timeline` et monter `<ZoneLockShield projectId={activeProjectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Timeline Audio" />`.
4. **`resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte`** (< 12 Ko) :
   - Importer `ZoneLockShield` depuis `'../ZoneLockShield.svelte'` et `app` depuis `'../../../lib/state.svelte'` (`const activeProjectId = $derived(app.activeProject.projectId);`).
   - Envelopper l'inspecteur droit (`MotionStageInspector` / `MotionRightInspector`) dans un conteneur `position: relative` avec `<ZoneLockShield projectId={activeProjectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Inspecteur Motion" />`.
   - Ajouter `position: relative` sur `.motion-workspace-bottom` et monter `<ZoneLockShield projectId={activeProjectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Timeline Motion" />`.
5. **`resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte`** (< 14 Ko) :
   - Importer `ZoneLockShield` depuis `'../ZoneLockShield.svelte'` et `app` depuis `'../../../lib/state.svelte'`.
   - Dans `.ta-island-script` (`position: relative`) : `<ZoneLockShield projectId={app.activeProject.projectId} scope="script" resourceId={app.activeProject.projectId || '*'} zoneLabel="Script" />`.
   - Dans `.ta-island-inspector` (`position: relative`) et `.ta-timeline` (ajouter `position: relative`) : `<ZoneLockShield projectId={app.activeProject.projectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="..." />`.
6. **`resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte`** (< 22 Ko) :
   - Importer `ZoneLockShield` depuis `'../ZoneLockShield.svelte'`.
   - Ajouter `position: relative` sur `.gallery` (et `.sections-full` en onglet `script_passages`) + monter `<ZoneLockShield projectId={app.activeProject.projectId} scope="visuals" resourceId={app.activeProject.projectId || '*'} zoneLabel="Visuels" />`.
   - Ajouter `position: relative` sur `.visuals-timeline-wrap` + monter `<ZoneLockShield projectId={app.activeProject.projectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Timeline Visuels" />`.
7. **`resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte`** (< 9 Ko) :
   - Importer `ZoneLockShield` depuis `'../ZoneLockShield.svelte'`.
   - Ajouter `position: relative` sur `.ca-columns` et monter `<ZoneLockShield projectId={app.activeProject.projectId} scope="cleanup" resourceId={app.activeProject.projectId || '*'} zoneLabel="Nettoyage" />`.

---

## Correctif 2 (CRITIQUE — Faux Blocage des RPC Lecture Seule & Couverture Complète des Écritures) — `src/workspace_leases/guard.rs`

### Problèmes constatés
1. `is_read_only(method)` n'inclut pas `.state`, `.check`, `.capabilities`, `.world_list`, `.export_motion_scene_json`, `.export_cancel`, `.validate`, `.discover`, `.board`, `.comments`, `.sources`, `.meter`, `.monitor`, `.native_transport`. Résultat :
   - **`studio.text_audio.state`** est bloqué sous bail `script` (empêche même d'afficher l'atelier Texte pour regarder l'agent travailler !).
   - **`studio.visuals.state`** et **`studio.visuals.check`** sont bloqués sous bail `visuals`.
   - **`studio.stage.world_list`** et **`studio.composition.export_motion_scene_json`** sont bloqués sous bail `timeline_all`.
   - **`studio.composition.export_cancel`** est bloqué alors que l'utilisateur doit pouvoir annuler un export.
2. À l'inverse, plusieurs vraies mutations de composition/timeline ne sont pas gardées : `studio.audio.duck_track`, `studio.audio.track_flags`, `studio.audio.clip_update`, `studio.sequence.*`, `studio.template.apply`, `studio.template.apply_component`, `studio.rhythm.*` (hors `discover`/`preview`/`status`), et `studio.composition.export` devrait vérifier `LeaseScopeKind::Render`.

### Correction exacte
Dans `src/workspace_leases/guard.rs` :
1. Compléter `is_read_only(method)` pour autoriser systématiquement :
   - Suffixes : `"status"`, `"list"`, `"show"`, `"get"`, `"scan"`, `"preview"`, `"export_status"`, `"catalog"`, `"plan"`, `"state"`, `"check"`, `"capabilities"`, `"world_list"`, `"export_motion_scene_json"`, `"validate"`, `"discover"`, `"search"`, `"poll"`, `"board"`, `"comments"`, `"sources"`, `"meter"`, `"monitor"`, `"native_transport"`, `"copy_prompt"`, `"share"`, `"share_selection"`, `"export_cancel"`, `"reveal"`.
   - Méthodes exactes : `"studio.bootstrap"`, `"studio.audio.voice.preview_sample"`, `"studio.audio.voice.sessions.list"`, `"studio.audio.voice.retention.get"`, `"studio.audio.project_results_refresh"`.
2. Dans `map_ui_rpc_to_write_scope` :
   - Mapper `"studio.composition.export"` | `"studio.work_area.subrender"` → `Some((LeaseScopeKind::Render, composition_id_or_star(params)))`.
   - Ajouter à `timeline_mutation` : `method.starts_with("studio.sequence.")`, `method.starts_with("studio.rhythm.")`, `"studio.template.apply"`, `"studio.template.apply_component"`, `"studio.audio.duck_track"`, `"studio.audio.track_flags"`, `"studio.audio.clip_update"`.

---

## Correctif 3 (CRITIQUE — Matrice `render`/`cleanup` Cassée en UI v2, Jetons `tokens.css` & Timer Idle) — `workspaceLeases.svelte.ts` & `ZoneLockShield.svelte`

### Problèmes constatés
1. Dans `resources/ui-v2/src/lib/workspaceLeases.svelte.ts::scopeOverlaps` :
   - `if (leaseScope === 'render')` et `if (scope === 'render')` retournent `true` pour **toutes les portées** (`script`, `visuals`, `audio_voice_queue`), alors que Rust (`mod.rs`) ne met `render` en conflit qu'avec `timeline_all`, `timeline_track`, `render` et `cleanup` !
   - `if (leaseScope === 'cleanup' || scope === 'cleanup')` oublie le conflit `cleanup` ↔ `render`.
2. Dans `resources/ui-v2/src/components/studio/ZoneLockShield.svelte` :
   - Utilise `var(--radius-md, 8px)` et `var(--bg-elevated, var(--bg-surface))` qui **n'existent pas dans `tokens.css`** (remplacer par `var(--radius-panel)` / `var(--radius-card)` et `var(--bg-panel)`).
   - Lance un `window.setInterval(..., 1000)` permanent dans `onMount` même quand `lease === null` (multiplié par ~10 shields montés dans les vues !).

### Correction exacte
1. Dans `workspaceLeases.svelte.ts::scopeOverlaps` : aligner 1:1 avec `src/workspace_leases/mod.rs::scopes_overlap` :
   - `(render, timeline_all | timeline_track | render)` et `(timeline_all | timeline_track, render)` → `sameOrWildcard(compositionOf(leaseResourceId), compositionOf(requested))`.
   - `(cleanup, cleanup | render)` et `(render, cleanup)` → `true`.
   - Tous les autres couples avec `render` (`script`, `visuals`, `audio_voice_queue`) → `false`.
2. Dans `ZoneLockShield.svelte` :
   - Remplacer `--radius-md` par `var(--radius-panel)` / `var(--radius-card)` et `--bg-elevated` par `var(--bg-panel)`.
   - Déplacer le `setInterval(1000)` dans un `$effect` qui ne démarre que si `lease !== null` (`if (!lease) return; nowMs = Date.now(); const id = window.setInterval(...); return () => window.clearInterval(id);`).

---

## Correctif 4 (BLOQUANT — Résolution du Compte Actif WorkspaceHub, Aliases Serde & Validation Schéma CLI) — `mod.rs`, `store.rs`, `guard.rs`, `ui_bridge/workspace_leases.rs`, `agent_cli/workspace_leases.rs`

### Problèmes constatés
1. `DEFAULT_ACCOUNT_ID` (`"acc_default"`) est codé en dur dans `guard.rs`, `ui_bridge/workspace_leases.rs`, `agent_cli/workspace_leases.rs` et `store.rs` au lieu de résoudre le compte actif depuis `WorkspaceHubStore` (comme `voice_studio::active_account_id()`). Sur un second compte, les verrous CLI/UI et le garde backend se désynchronisent.
2. `LeaseAcquireRequest` dans `mod.rs` omet `#[serde(alias = "scope_kind")]` et `#[serde(alias = "account_id")]`.
3. `agent_cli/workspace_leases.rs::acquire` ne valide pas le JSON d'entrée contre `schemas/workspace-lease-acquire-request.v1.schema.json` (via `jsonschema::validator_for`), laisse passer les arguments positionnels en trop, et `heartbeat` ne supporte pas `--owner-id <id>`.

### Correction exacte
1. Ajouter dans `src/workspace_leases/mod.rs` :
   ```rust
   pub fn active_account_id() -> String {
       crate::workspace_hub::store::WorkspaceHubStore::open()
           .ok()
           .and_then(|hub| hub.bootstrap_summary().ok())
           .map(|summary| summary.active_account.account_id)
           .filter(|id| !id.trim().is_empty())
           .unwrap_or_else(|| DEFAULT_ACCOUNT_ID.to_owned())
   }
   ```
   Utiliser `active_account_id()` comme valeur par défaut dans `store.rs::acquire`, `guard.rs::assert_ui_rpc_writable` (et passer `account_id` en paramètre de `check_ui_rpc_writable`), `ui_bridge/workspace_leases.rs`, et `agent_cli/workspace_leases.rs` (les tests en mémoire continuent de passer `DEFAULT_ACCOUNT_ID`).
2. Dans `src/workspace_leases/mod.rs` : ajouter `#[serde(alias = "account_id")]` sur `account_id` et `#[serde(alias = "scope", alias = "scope_kind")]` sur `scope_kind`.
3. Dans `src/agent_cli/workspace_leases.rs` :
   - Dans `acquire` : rejeter `!args.is_empty()` et valider `payload` contre `include_str!("../../schemas/workspace-lease-acquire-request.v1.schema.json")` avec `jsonschema::validator_for` avant désérialisation.
   - Dans `heartbeat` : accepter aussi `--owner-id <id>`.

---

## Correctif 5 (HAUT — Sûreté Renouvellement `SharedRead -> Exclusive`, Purge sur `request_cancel`, Test Non-Flaky & Contrat Parité) — `store.rs`, `tests.rs`, `parity_contract_tests.rs`

1. **`src/workspace_leases/store.rs` :**
   - Dans `acquire`, avant de renouveler un bail existant du même propriétaire (`if let Some(existing)`), **vérifier d'abord la boucle `leases_conflict` contre tous les autres détenteurs actifs** (empêche un lecteur `SharedRead` de passer silencieusement en `Exclusive` alors qu'un autre lecteur `SharedRead` tient la ressource !).
   - Lors du renouvellement : si `request.task_summary.trim().is_empty()`, conserver `existing.task_summary` au lieu de l'écraser par `""`.
   - Dans `request_cancel` : appeler `purge_in(&tx, now, pid_checker)?;` avant `load_lease` (refuse proprement un bail déjà expiré ou dont le PID est mort).
2. **`src/workspace_leases/tests.rs` :**
   - Dans `heartbeat_updates_progress_and_returns_cancel_requested_flag` : appeler `store.advance_clock(1_000);` avant `store.heartbeat(...)` pour éliminer tout risque de flake dans la même milliseconde.
   - Ajouter **2 tests unitaires supplémentaires** (total `>= 14` tests) :
     - `ui_rpc_guard_allows_readonly_state_and_check_under_active_leases` (vérifie que `studio.text_audio.state`, `studio.visuals.state`, `studio.visuals.check`, `studio.stage.world_list`, `studio.composition.export_motion_scene_json` et `studio.composition.export_cancel` retournent `Ok(())` même sous bail actif, et que `studio.audio.duck_track` / `studio.composition.export` sont bien gardés).
     - `shared_read_upgrade_to_exclusive_blocked_by_other_reader` (vérifie que deux lecteurs `SharedRead` coexistent, puis qu'une tentative d'upgrade en `Exclusive` par le premier échoue avec `RESOURCE_LOCKED` tant que le second n'a pas libéré).
3. **`src/ui_bridge/parity_contract_tests.rs` :**
   - Vérifier que les **10 nouveaux fichiers W1** figurent bien dans `expected_paths` (incluant `schemas/workspace-lease-acquire-request.v1.schema.json`, `schemas/workspace-lease-control-request.v1.schema.json`, `resources/ui-v2/src/lib/workspaceLeases.svelte.ts` et `resources/ui-v2/src/components/studio/ZoneLockShield.svelte`).

---

## Validation Obligatoire Post-Audit (Séquentielle `--jobs 2`)

Exécuter toutes les portes ci-dessous et ajouter **`## 3. Revalidation Post-Audit W1`** (avec compteurs exacts et tailles en octets des 7 vues UI v2 + modules Rust) dans `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W1-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit avec `<ZoneLockShield>` et `Sidebar.svelte` inclus)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` → **100 % PASS (`>= 14` tests)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` → **7/7 PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **3/3 PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` → **25/25 PASS**
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas` → **25/25+ PASS**
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et les **8 fichiers protégés (§0)** strictement intacts.
