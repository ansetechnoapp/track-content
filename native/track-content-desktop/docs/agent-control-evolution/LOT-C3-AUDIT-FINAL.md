# LOT-C3-AUDIT-FINAL — Audit Final (Passe 2) & 5 Correctifs Résiduels pour Validation Lot C3

Date : 2026-12-09  
Périmètre re-audité : **17 fichiers** (`LOT-C3-REPORT.md`, `agent_live.rs`, `agent_live_studio.rs`, `agent_live_osr.rs`, `agentControlHandler.ts`, `App.svelte`, `render_controller.rs`, `inspect_heartbeat.rs`, `inspect.rs`, `shell_handlers.rs`, `agent_cli.rs`, `motion_studio.rs`, `audio_ops.rs`, `projects.rs`, `shortcuts.rs`, `projects_handlers.rs`, `offscreen_renderer_contract.rs`).  
Statut : **PRESQUE PRÊT — 5 CORRECTIFS RÉSIDUELS BLOQUANTS AVANT VALIDATION DÉFINITIVE C3**

Points déjà validés (à conserver tels quels) :
- Fichiers protégés intacts : `Cargo.toml` (3 346 o), `Cargo.lock`, `studio.svelte.ts` (44 995 o), `state.svelte.ts` (31 917 o).
- `src/ui_bridge/inspect.rs` = **29 159 o** (< 30 720 o), `src/agent_cli.rs` = **67 098 o** (< 69 632 o), bras `editing-studio motion` replacé après `capabilities`/`validate`/`preview-frames`, `audio_ops.rs` (`duck`, `review-result`, `track-flags`, `clip-update` avec `expected_revision` et `validate`), `shell_handlers.rs` (`editingStudioCompactLayout` exposé dans `build_bootstrap_payload`), `shortcuts.rs` purgé (`egui_count=0`, `wants_count=0`), `App.svelte` (`unlistenAgentControl()`), `render_controller.rs::clear_subrender`, et `agent_live_studio.rs` (`StudioAssembleBroll`, `dispatch_skills`, `dispatch_silence`, `Design.sync_composition`, `Capcut.RunPreflight`).

Appliquer **strictement dans l'ordre les 5 correctifs ci-dessous**, sans modifier `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` ni `state.svelte.ts`, sans ajouter aucun `#[allow(dead_code)]`, puis exécuter toutes les portes séquentielles (Section 6) jusqu'au **code retour 0**.

---

## Correctif 1 (CRITIQUE) — Vrai archivage SQLite + chemin `Info.md` + contrat `cli_notify` (`projects.rs` & `inspect_heartbeat.rs`)

### Bugs constatés
1. **`src/agent_cli/projects.rs::set_archived` :**
   - Écrit une clé setting factice `"projects.archived_at_ms"` (qui écrase en plus la map entière) au lieu de mettre à jour les vraies tables SQLite `project_registry` et `projects` comme `projects_handlers.rs::handle_projects_set_archived`.
   - Construit un faux double chemin `root.join("project").join(&entry.folder_id).join("Info.md")` alors que `discover_canonical_project_root()` retourne déjà le dossier `project/`. De plus, la ligne `- Statut du projet : ...` n'est pas ajoutée si elle manque dans `Info.md`.
   - Envoie `cli_notify::notify_event("projects.updated", json!({ "projectId": ..., "archived": ... }))`, mais `shellPushHandlers.ts` fait `target.data = payload as BootstrapData` sur `"projects.updated"`, ce qui corrompt tout l'état `app.data` si UI v2 est ouvert !
2. **`src/ui_bridge/inspect_heartbeat.rs::handle_settings_update_cli` :**
   - Envoie `cli_notify::notify_event("settings.changed", updated.clone())`, où `updated` est la structure complète `{ schema_version, settings: { ... }, layout, ... }` (snake_case), alors que `shellPushHandlers.ts` affecte directement `target.data.settings = payload` (camelCase plat).

### Correction exacte
1. **`src/agent_cli/projects.rs::set_archived` :**
   - Extraire un petit helper pur `update_info_md_archived_status(content: &str, archived: bool) -> String` (identique à `projects_handlers.rs` : remplace `- Statut du projet : ...` ou l'ajoute à la fin si absente, en préservant le saut de ligne final).
   - Remplacer `database.set_setting_value("projects.archived_at_ms", ...)` par les vraies requêtes SQLite :
     ```rust
     let archived_flag: i64 = if archived { 1 } else { 0 };
     database
         .connection
         .execute(
             "UPDATE project_registry SET archived = ?2 WHERE project_id = ?1",
             rusqlite::params![project_id, archived_flag],
         )
         .map_err(|error| error.to_string())?;
     let now_ms = std::time::SystemTime::now()
         .duration_since(std::time::UNIX_EPOCH)
         .map(|d| d.as_millis() as i64)
         .unwrap_or(0);
     if archived {
         let _ = database.connection.execute(
             "UPDATE projects SET archived_at_ms = COALESCE(archived_at_ms, ?2) WHERE project_id = ?1",
             rusqlite::params![project_id, now_ms],
         );
     } else {
         let _ = database.connection.execute(
             "UPDATE projects SET archived_at_ms = NULL WHERE project_id = ?1",
             rusqlite::params![project_id],
         );
     }
     ```
   - Corriger le chemin `Info.md` en `let info_path = root.join(&entry.folder_id).join("Info.md");` et appliquer `update_info_md_archived_status(&content, archived)`.
   - Remplacer la notification par :
     ```rust
     crate::ui_bridge::cli_notify::notify_event(
         "app.refresh_requested",
         serde_json::json!({ "source": "cli", "reason": "projects.set_archived", "projectId": project_id }),
     );
     ```
2. **`src/ui_bridge/inspect_heartbeat.rs::handle_settings_update_cli` :**
   - Remplacer `notify_event("settings.changed", updated.clone())` par :
     ```rust
     crate::ui_bridge::cli_notify::notify_event(
         "app.refresh_requested",
         serde_json::json!({ "source": "cli", "reason": "settings.update" }),
     );
     ```
     (`shellPushHandlers.ts` réagit à `"app.refresh_requested"` en appelant `target.bootstrap()`, ce qui resynchronise proprement `app.data` et `app.data.settings` sans jamais écraser le format camelCase.)

---

## Correctif 2 (CRITIQUE) — Alignement des clés `start_us` / `end_us` dans `StartWorkAreaSubrender` (`agent_live_studio.rs` & `render_controller.rs`)

### Bug constaté
`agent_live_studio.rs::dispatch_render` passe `json!({ "compositionId": composition_id, "inUs": eff_in, "outUs": eff_out })`, alors que `render_controller.rs::handle_work_area_subrender` lit uniquement `params.get("start_us")` et `params.get("end_us")`. Les bornes enregistrées valent donc toujours `0..0`.

### Correction exacte
1. **`src/ui_bridge/render_controller.rs::handle_work_area_subrender` :**
   ```rust
   let start_us = params
       .get("start_us")
       .or_else(|| params.get("inUs"))
       .or_else(|| params.get("in_us"))
       .and_then(|v| v.as_i64())
       .unwrap_or(0);
   let end_us = params
       .get("end_us")
       .or_else(|| params.get("outUs"))
       .or_else(|| params.get("out_us"))
       .and_then(|v| v.as_i64())
       .unwrap_or(0);
   ```
2. **`src/ui_v2/agent_live_studio.rs::dispatch_render` (`StartWorkAreaSubrender`) :**
   Passer `"start_us": eff_in` et `"end_us": eff_out` (en plus de `"compositionId": composition_id`).

---

## Correctif 3 (CRITIQUE) — Validation URL OSR stricte (`src/ui_v2/agent_live_osr.rs`)

### Bug constaté
`agent_live_osr.rs::authorize` utilise encore `(!url.starts_with("http://127.0.0.1:") && !url.starts_with("http://localhost:")) || !url.contains(&format!("projectId={project_id}"))` (contournable par préfixe `projectId=proj_10`, `localhost`, absence de `token` 48 hex, `renderMode=cef_osr`, `tcRenderer=1`, fragment ou clés dupliquées).

### Correction exacte
Dans `src/ui_v2/agent_live_osr.rs::authorize`, remplacer ce `if` par l'appel strict au contrat partagé :
```rust
let claims = crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project(
    url,
    project_id,
)
.map_err(|e| super::agent_live_studio::refusal_error("PRECONDITION_FAILED", &e, None))?;
```
Puis passer `Some(claims.canonical_url.clone())` à `webview_host.set_offscreen_renderer_authorization(...)` et retourner `"url": claims.canonical_url` dans le JSON de succès.

---

## Correctif 4 (CRITIQUE) — Contrats JSON `agentControlHandler.ts`, plafond `agent_live.rs < 35 840 o` & `motion_studio.rs::camera-25d`

### Bugs constatés
1. **`resources/ui-v2/src/lib/agentControlHandler.ts` :**
   - `handleStudioSkillsControl` lit `cmd.sub_action ?? cmd.action_kind ?? cmd.action` (`"studio_skills_control"`) au lieu de `cmd.operation.action` (`"open_guide"` / `"close_guide"`) et `cmd.operation.skill_id`. Tout `OpenGuide` / `CloseGuide` échoue donc avec `Action skills inconnue: studio_skills_control`.
   - `dispatchAgentControlEvent('agent.studio.control')` ne gère pas `action === 'studio_script_visuals_control'` alors que `agent_live.rs` le diffère sur `agent.studio.control`.
   - `handleWorkPanelCommand` (`select_document`) lit `cmd.document` alors que `WorkPanelOperation::SelectDocument` sérialise `active_document`.
2. **`src/ui_v2/agent_live.rs` :** taille actuelle = **36 030 octets** (au-dessus du plafond de **35 840 octets** / 35 KiB).
3. **`src/agent_cli/editing_studio/motion_studio.rs` (`camera-25d`) :** passe `clip_ids: Some(get_str_vec(...))` (soit `Some(vec![])` quand `clip_ids` est absent) et laisse `track_depths: Default::default()`.

### Correction exacte
1. **`resources/ui-v2/src/lib/agentControlHandler.ts` (conserver strictement < 12 288 o) :**
   - Dans `handleWorkPanelCommand` (`select_document`) :
     ```ts
     const doc =
       typeof cmd.active_document === 'string'
         ? cmd.active_document.trim()
         : typeof cmd.document === 'string'
           ? cmd.document.trim()
           : '';
     ```
   - Dans `handleStudioSkillsControl` :
     ```ts
     function handleStudioSkillsControl(cmd: Record<string, unknown>) {
       const op = (
         cmd.operation && typeof cmd.operation === 'object' ? cmd.operation : cmd
       ) as Record<string, unknown>;
       const sub = String(op.action ?? cmd.sub_action ?? '');
       if (sub === 'close_guide') {
         studio.skillGuideModal = null;
         return { closed: true };
       }
       if (sub === 'open_guide') {
         const skillId = typeof op.skill_id === 'string' ? op.skill_id : '';
         if (!skillId) throw new Error('skill_id manquant pour open_guide.');
         studio.leftTab = 'skills';
         return { skill_id: skillId };
       }
       throw new Error(`Action skills inconnue: ${sub}`);
     }
     ```
   - Dans `dispatchAgentControlEvent` (`agent.studio.control`), ajouter :
     ```ts
     else if (action === 'studio_script_visuals_control') {
       res = { status: 'applied' };
     }
     ```
2. **`src/ui_v2/agent_live.rs` :** factoriser le boilerplate répété des appels `execute_live_request(...)` dans `mod tests` via une petite fonction helper `test_exec(req, future, &snapshot, &bridge, &mut sites, &wakeup)` afin de ramener **`src/ui_v2/agent_live.rs` strictement sous 35 840 octets** (≤ 35 200 o).
3. **`src/agent_cli/editing_studio/motion_studio.rs` (`camera-25d`) :**
   - Passer `clip_ids: { let v = get_str_vec(req, "clip_ids", "clipIds"); (!v.is_empty()).then_some(v) }`.
   - Parser `track_depths` depuis `req.get("track_depths").or_else(|| req.get("trackDepths"))` si c'est un objet JSON `{ track_id: f64 }`.

---

## Correctif 5 (HAUT) — Remplacer les 4 tests de façade restants par de vrais tests comportementaux

Remplacer intégralement les 4 tests de façade restants :
1. **`src/ui_v2/agent_live.rs` (`mod tests`)** *(déplacer ou remplacer les stubs correspondants dans `agent_live_studio.rs`)* :
   - `agent_live_shell_preferences_persists_compact_layout` : exécuter `execute_live_request` avec `Command::ShellPreferences { preferences: ShellPreferences { editing_studio_compact_layout: Some(true), ..Default::default() } }` et vérifier `val["settings"]["editingStudioCompactLayout"] == true`.
   - `agent_live_ack_resolves_deferred_request` :
     1. Appeler `execute_live_request` avec `Command::Panel { tab: "home".into() }` **sans** client WS → vérifier `UiDecision::Completed { outcome: Err(msg), .. }` avec `msg.contains("NO_UI_CLIENT")`.
     2. Souscrire `let _rx = bridge.hub().subscribe();` puis rappeler `execute_live_request` avec un `deferred: Option<_> = None` → vérifier `UiDecision::Deferred { blocks_queue: true, .. }` et `deferred.is_some()`.
     3. Appeler `handlers::dispatch(&RpcRequest { id: "ack".into(), method: "agent.live.ack".into(), params: json!({ "requestId": "req-panel-2", "ok": true, "result": { "tab": "home" } }) }, &bridge.context())` et vérifier `bridge.take_ui_live_ack("req-panel-2").unwrap().is_ok()`.
   - `agent_live_browser_commands_use_exact_open_url_and_session_order` : appeler réellement `sites.execute_agent_browser_command(&wakeup, &Command::BrowserControl { operation: BrowserControlOperation::ActivateTab { page_id: "not-a-number".into() } })` et vérifier `is_err()`.
2. **`src/ui_v2/agent_live_osr.rs` (`mod tests`) :**
   - `agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict` : appeler réellement `mgr.acquire("proj_1", "lease_1", "run_1", ...)` (vérifier `is_ok()`), tester le conflit sur `mgr.acquire("proj_1", "lease_2", "run_2", ...)` (`is_err()`), tester `mgr.authorize` sur `"http://localhost:17384/?projectId=proj_1"` (`is_err()`), tester `mgr.authorize` sur une URL canonique d'un autre projet (`projectId=proj_2`, `is_err()`), puis tester `mgr.release(...)` (`is_ok()` et `mgr.active.is_none()`) et `mgr.acquire` + `mgr.quarantine(...)` (`is_ok()` et `mgr.active.is_none()`).
3. **`src/agent_cli/projects.rs` (`mod c3_tests`) :**
   - `cli_projects_archive_and_settings_update_persist_cleanly` : vérifier que `handle_settings_update_cli(&[])` retourne `Err` (`Usage:`), que `--appearance invalid_mode` retourne `Err` (`Apparence invalide`), et tester `update_info_md_archived_status` sur `actif` → `archivé` → `actif` ainsi que sur un `Info.md` sans ligne `- Statut du projet :`.

---

## 6. Portes de Revalidation Finale Obligatoires (TOUTES à code retour 0)

1. Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` sont **intouchés**.
2. Vérifier les tailles exactes :
   - `src/ui_v2/agent_live.rs` **< 35 840 o**
   - `src/ui_bridge/inspect.rs` **< 30 720 o**
   - `resources/ui-v2/src/lib/agentControlHandler.ts` **< 12 288 o**
   - `src/ui_v2/agent_live_studio.rs` **< 30 720 o**, `src/ui_v2/agent_live_osr.rs` **< 15 360 o**, `src/agent_cli.rs` **< 69 632 o**
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (0 error)**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré)**.
5. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
6. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]`)**.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**.
8. Ajouter `## 6. Revalidation finale C3` dans `native/track-content-desktop/docs/agent-control-evolution/LOT-C3-REPORT.md` avec toutes les tailles exactes et les résultats des portes ci-dessus.
