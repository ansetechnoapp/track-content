# LOT-W2-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-W2

Date : 2026-12-14  
Périmètre audité : **21 fichiers** (`LOT-W2-REPORT.md`, `maintenance-gate-report.md`, `src/workspace_leases/{mod,scoped,snapshots,tests_w2}.rs`, `src/ui_bridge/{workspace_leases,render_controller,studio_silence}.rs`, `src/agent_cli/workspace_leases.rs`, `src/agent_cli/editing_studio/{timeline,text_audio,script_visuals}.rs`, `src/agent_registry/catalog_cli_workspace.rs`, `src/editing_studio/{store,voice_studio/queue}.rs`, `schemas/workspace-lease-rollback-request.v1.schema.json`, `workspaceLeases.svelte.ts`, `JobsTrayPopover.svelte`, `Titlebar.svelte`, `App.svelte`, `NavigatorWorkspace.svelte`, `HyperframesStudioWorkspace.svelte`, `tokens.css`)  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 critiques, 2 hauts) avant clôture finale du Lot W2.**

---

## 0. Garde-fous Absolus Pendant les Corrections

- **8 fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/audio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Sécurité & hygiène :** `0 #[allow(dead_code)]`, `0 std::process::Command::new` (`tests/no_unprotected_commands.rs` 7/7 PASS), `0` couleur hexadécimale dans `JobsTrayPopover.svelte`.
- **Plafonds stricts :** `0` fichier Rust > `204 800` o, `0` fichier UI v2 > `46 080` o (et tous les plafonds ciblés de `LOT-W2-SPEC.md` §0.2).

---

## Correctif 1 (CRITIQUE — Parsing CLI Multi-Options Cassé sur `checkpoints` & `check`) — `src/agent_cli/workspace_leases.rs`

### Problème constaté
`option_value(args, name)` rejette tout argument différent de `name` (`return Err("Option ou argument inattendu : ...")`). Or :
- `checkpoints(args)` appelle `option_value(args, "--project-id")?` avant `option_value(args, "--limit")?` : **la commande `workspace lease checkpoints --limit 5` échoue immédiatement** avec `Option ou argument inattendu : --limit` (et toute combinaison `--project-id <id> --limit <n>` échoue également).
- `check(project_id, scope, args)` appelle `option_value(args, "--resource-id")?` avant `option_value(args, "--owner-id")?` : **`workspace lease check <pid> timeline_all --owner-id <id>` échoue immédiatement** avec `Option ou argument inattendu : --owner-id`.
- Le commentaire d'en-tête du fichier indique encore `7 RPC` au lieu de `9 RPC`.

### Correction exacte
Dans `src/agent_cli/workspace_leases.rs` :
1. Remplacer les doubles appels à `option_value(...)` dans `checkpoints` et `check` par deux helpers purs dédiés (ex. `pub(crate) fn parse_checkpoints_options(args: &[String]) -> Result<(Option<String>, usize), String>` et `pub(crate) fn parse_check_options(args: &[String]) -> Result<(String, Option<String>), String>`) utilisant une boucle `match args[index].as_str()` (comme dans `heartbeat`) qui :
   - accepte les options dans n'importe quel ordre (`--project-id` + `--limit` ; `--resource-id` + `--owner-id`),
   - refuse les doublons de la même option et toute option/argument inconnu,
   - borne `limit` (`1..=50`, défaut `20`) et `resource_id` (défaut `"*"`).
2. Mettre à jour le commentaire d'en-tête (`9 RPC`).

---

## Correctif 2 (CRITIQUE — Bail `TimelineAll` Libéré Avant la Mutation Asynchrone) — `src/ui_bridge/studio_silence.rs`

### Problème constaté
Dans `SilenceJobManager::apply` (ligne ~335), `let _lease = ScopedZoneLease::acquire(...)` reste local à la fonction `apply()`, qui retourne immédiatement après avoir démarré le thread `ui-v2-silence-apply`. Conséquence : `_lease` est détruit au retour d'`apply()` (~1 ms), **libérant le verrou `TimelineAll` avant même que `apply_ranges()` n'ait terminé de modifier la composition** !

### Correction exacte
Dans `src/ui_bridge/studio_silence.rs::apply` :
1. Stocker le bail dans une variable nommée `let apply_lease = ...` (ou `Option<ScopedZoneLease>` sous `#[cfg(test)]` pour garder un code uniforme sans warning).
2. **Déplacer (`move`) `apply_lease` à l'intérieur du thread `ui-v2-silence-apply`** (`let _worker_lease = apply_lease;`) afin que le bail reste actif pendant toute la durée de `apply_ranges(&worker_job, &ranges)` et ne soit libéré qu'à la fin réelle de la mutation (si `thread::Builder::spawn` échoue, le `Drop` immédiat libère proprement le bail).

---

## Correctif 3 (CRITIQUE — Occlusion CEF `$effect` Manquante) — `NavigatorWorkspace.svelte` & `HyperframesStudioWorkspace.svelte`

### Problème constaté
Bien que `workspaceLeases.jobsTrayOpen` figure dans `externalOverlayActive` (`NavigatorWorkspace.svelte:55`) et `overlayOccluding` (`HyperframesStudioWorkspace.svelte:36`), **il est totalement absent des blocs `$effect(() => { ... requestAnimationFrame(syncViewport); })`** dans les deux fichiers (lignes 152–171 de `NavigatorWorkspace.svelte` et lignes 67–84 de `HyperframesStudioWorkspace.svelte`, qui omet aussi `voiceStudio.labOpen;`). Conséquence : ouvrir le Centre de tâches global lorsque le Navigateur intégré ou HyperFrames Studio est affiché ne relance jamais `syncViewport()` — la fenêtre native Win32 CEF reste peinte par-dessus `JobsTrayPopover.svelte`.

### Correction exacte
1. Dans `resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` (bloc `$effect` autour de la ligne 152) : ajouter `workspaceLeases.jobsTrayOpen;`.
2. Dans `resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` (bloc `$effect` autour de la ligne 67) : ajouter `workspaceLeases.jobsTrayOpen;` et `voiceStudio.labOpen;`.

---

## Correctif 4 (HAUT — Isolement Projet après Rollback, UX Jobs Tray & Double Comptage Titlebar) — `workspaceLeases.svelte.ts`, `JobsTrayPopover.svelte`, `Titlebar.svelte`

### Problèmes constatés
1. `workspaceLeases.svelte.ts::rollbackCheckpoint(checkpointId)` recharge `this.loadCheckpoints()` **sans `projectId`** : après un rollback, les checkpoints de tous les autres projets envahissent la section *« Derniers lots agent annulables »* du projet actif.
2. Dans `JobsTrayPopover.svelte` :
   - Le bouton **Reprendre la main** ne se désactive pas quand `lease.cancelRequested` est déjà `true` (et n'affiche pas `Pause demandée…`).
   - Le bouton **Forcer** est visible en permanence dès la 1re seconde sur un agent sain, contrairement à la garde de sécurité de `ZoneLockShield.svelte` (`cancelRequested` depuis >= 3 s ou heartbeat inactif >= 10 s).
   - `elapsed(ms)` appelle `Date.now()` sans signal réactif : les durées restent figées tant que le popover reste ouvert.
   - `.tray-btn` déclare deux fois `color:` (`color: var(--text-secondary);` écrasé 2 lignes plus bas par `color: var(--text-primary);`).
3. Dans `Titlebar.svelte` : `activeTasksCount` évite le double comptage pour `render`, mais additionne encore `agentLeases` (`audio_voice_queue`) + `voiceStudio.activeSessionIds.length` lorsqu'un lot vocal détient son auto-bail.

### Correction exacte
1. Dans `workspaceLeases.svelte.ts` : changer la signature en `async rollbackCheckpoint(checkpointId: string, projectId?: string): Promise<unknown>` et appeler `this.loadCheckpoints(projectId)`.
2. Dans `JobsTrayPopover.svelte` :
   - Ajouter `let nowMs = $state(Date.now());` mis à jour toutes les 1 000 ms dans un `$effect` actif **uniquement** quand `workspaceLeases.jobsTrayOpen` est vrai, et passer `nowMs` à `elapsed(ms, nowMs)` ainsi qu'à `canForceUnlock(lease, nowMs)`.
   - Désactiver **Reprendre la main** si `lease.cancelRequested` (libellé `{lease.cancelRequested ? 'Pause demandée…' : 'Reprendre la main'}`).
   - N'afficher **Forcer** que lorsque `canForceUnlock(lease, nowMs)` est vrai (`(lease.cancelRequested && lease.cancelRequestedAtMs != null && nowMs - lease.cancelRequestedAtMs >= 3_000) || nowMs - lease.heartbeatAtMs >= 10_000`).
   - Passer `activeProjectId || undefined` à `workspaceLeases.rollbackCheckpoint(checkpointId, activeProjectId || undefined)`.
   - Retirer la ligne redondante `color: var(--text-secondary);` de `.tray-btn`.
3. Dans `Titlebar.svelte` : dans `activeTasksCount`, filtrer aussi `!(voiceStudio.activeSessionIds.length > 0 && l.scopeKind === 'audio_voice_queue')` pour éviter le double comptage d'un lot vocal actif.

---

## Correctif 5 (HAUT — Ordre Bail/Rendu, Préservation `task_summary`, Multi-Compte `scoped.rs` & Tests) — `render_controller.rs`, `scoped.rs`, `tests_w2.rs`

### Problèmes constatés
1. Dans `src/ui_bridge/render_controller.rs` :
   - `start_on_workspace(...)` lance le rendu **avant** l'acquisition de `ScopedZoneLease` (`LeaseScopeKind::Render`), puis doit l'annuler en cas de conflit.
   - `if !workspace.composition_render.running() { active_lease = None; }` s'exécute **avant** `workspace.poll_composition_render(...)`, retardant la libération du bail jusqu'au tour de boucle suivant (500 ms).
   - Quand `status.message` est vide (`""`), `heartbeat_if_due` envoie `Some("")` et écrase `"Rendu de la composition"` dans SQLite.
2. Dans `src/workspace_leases/scoped.rs` :
   - `acquire_with_store` calcule `account_id = request_account(&request)` pour `list_active`, mais passe `request` (où `request.account_id` peut être `None`) à `store.acquire(&request)`, créant un risque de désalignement sur un compte secondaire.
   - `heartbeat_if_due` transmet `summary.map(str::to_owned)` sans filtrer les chaînes vides.

### Correction exacte
1. Dans `src/workspace_leases/scoped.rs` :
   - Dans `acquire_with_store`, affecter `request.account_id = Some(account_id.clone());` avant `store.acquire(&request)`.
   - Dans `heartbeat_if_due`, utiliser `task_summary: summary.map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned)`.
2. Dans `src/ui_bridge/render_controller.rs` :
   - Dans `RenderCommand::Start`, acquérir `ScopedZoneLease::acquire(...)` **avant** d'appeler `start_on_workspace(...)` ; si `start_on_workspace` échoue, remettre `active_lease = None;` immédiatement.
   - Déplacer la vérification `if !workspace.composition_render.running() { active_lease = None; }` **après** `workspace.poll_composition_render(&headless_ctx)` afin que le bail soit libéré instantanément à la fin du rendu.
3. Dans `src/workspace_leases/tests_w2.rs` : ajouter **2 nouveaux tests unitaires** (total `>= 24` tests `workspace_leases` : 14 W1 + 10 W2) :
   - `cli_checkpoints_and_check_accept_multi_option_combinations` (teste `parse_checkpoints_options` avec `["--limit", "5"]` et `["--project-id", "p1", "--limit", "5"]` et `parse_check_options` avec `["--owner-id", "agent_a"]` et `["--resource-id", "c1", "--owner-id", "agent_a"]`, plus rejet d'option inconnue/doublon).
   - `scoped_lease_heartbeat_blank_summary_preserves_existing_task_summary` (vérifie qu'un heartbeat avec résumé vide conserve `"Rendu de la composition"`).

---

## Validation Obligatoire Post-Audit (Séquentielle `--jobs 2`)

Exécuter toutes les portes ci-dessous et ajouter **`## 4. Revalidation Post-Audit W2`** (incluant les sorties réelles des smoke tests CLI et les tailles exactes en octets de tous les fichiers créés/modifiés) dans `native/track-content-desktop/docs/coediting-leases-evolution/LOT-W2-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` → **100 % PASS (`>= 24` tests : 14 W1 + 10 W2)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 voice_studio` → **26/26 PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` → **7/7 PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **3/3 PASS**
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` → **25/25 PASS**
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas` → **25/25+ PASS**
10. Smoke tests CLI debug réels :
    - `workspace lease checkpoints --limit 5` → code `0`, JSON `{ "checkpoints": [...] }`
    - `workspace lease check proj_smoke timeline_all --owner-id agent_smoke` → code `0`, JSON `{ "writable": true, ... }`
    - `agent search "workspace lease rollback"` → code `0`, confirme présence SSOT
11. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et les **8 fichiers protégés (§0)** strictement intacts.
