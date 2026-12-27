# LOT-C3-AUDIT — Audit Architecte Cloud & 6 Correctifs Bloquants Post-C3

Date : 2026-12-09  
Périmètre audité : **25 fichiers** (`LOT-C3-REPORT.md`, `agent_live.rs`, `agent_live_studio.rs`, `agent_live_osr.rs`, `ui_v2/mod.rs`, `agentControlHandler.ts`, `shellPushHandlers.ts`, `App.svelte`, `ws.rs`, `handlers.rs`, `shell_handlers.rs`, `inspect.rs`, `inspect_heartbeat.rs`, `webview_host.rs`, `local_surface.rs`, `sites/media_helpers.rs`, `agent_cli.rs`, `motion_studio.rs`, `audio_ops.rs`, `projects.rs`, `shortcuts.rs`, `tool_catalog.rs`, `catalog_live.rs`, `agent_registry/tests.rs`, `parity_contract_tests.rs`).  
Verdict : **NON VALIDÉ — 6 CORRECTIFS CRITIQUES/BLOQUANTS REQUIS AVANT VALIDATION C3**

Points déjà validés (à conserver tels quels) :
- Fichiers protégés intacts : `Cargo.toml` (3 346 o), `Cargo.lock`, `studio.svelte.ts` (44 995 o), `state.svelte.ts` (31 917 o).
- `sites/media_helpers.rs::execute_agent_browser_command` corrige proprement les 4 bugs silencieux Navigateur (`open`, ordre `(url, browser_session_id)`, `switch_mode`, `BrowserControl` avec `Result`).
- `ws.rs` (`EventHub::client_count`), `handlers.rs` (`ui_live_acks` + `agent.live.ack`), `webview_host.rs` + `local_surface.rs` (`set_offscreen_renderer_authorization`), `inspect_heartbeat.rs::build_audio_block`, `tool_catalog.rs` et `catalog_live.rs` (`33/33 wired_live`) sont propres.

Appliquer **strictement et intégralement les 6 correctifs ci-dessous**, sans ajouter aucun `#[allow(dead_code)]` et sans toucher les fichiers protégés, puis exécuter toutes les portes séquentielles (Section 7) jusqu'au **code retour 0**.

---

## Correctif 1 (CRITIQUE — Régression CLI `editing-studio motion` + 8/9 ops Motion cassées)

### Bugs constatés
1. **`src/agent_cli.rs` :** le nouveau bras `[command, group, rest @ ..] if command == "editing-studio" && group == "motion"` placé **au-dessus** des bras `capabilities`, `validate` et `preview-frames` **masque et casse ces 3 commandes existantes** (elles renvoient maintenant `Err("Usage: ...")`).
2. **`src/agent_cli/editing_studio/motion_studio.rs` :**
   - `scene-export` sérialise la `Composition` brute au lieu d'appeler `crate::ui_bridge::studio_motion_ops::build_motion_scene_json(&comp)` (contrat `motion-scene-patch.v1`).
   - `bake-audio-reactive`, `camera-25d`, `import-svg`, `combine-graphics`, `align-clips` et `upsert-transform-group` appellent **toutes `apply_motion_scene_json`** au lieu de leurs vraies fonctions `apply_*` !
   - `batch-keyframes` passe **`&[], &[]`** (tableaux vides) à `apply_batch_update_keyframes`, donc n'applique jamais rien.

### Correction exacte
1. **`src/agent_cli.rs` :** déplacer le bras `[command, group, rest @ ..] if command == "editing-studio" && group == "motion"` **après** les 3 bras spécifiques (`capabilities`, `validate`, `preview-frames`) — ou router ces 3 sous-commandes explicitement en tête de `handle_motion_cli` et retirer les 3 bras dupliqués (en gardant `agent_cli.rs` < 69 632 o).
2. **`src/agent_cli/editing_studio/motion_studio.rs` :**
   - Mettre à jour `COMMANDS` avec les 9 nouvelles commandes.
   - Dans `handle_motion_cli`, câbler **chaque sous-commande sur sa vraie fonction `pub(crate)` de `crate::ui_bridge::studio_motion_ops`** (en acceptant snake_case et camelCase pour les clés JSON) :
     - `scene-export` → `build_motion_scene_json(&comp)`.
     - `scene-apply` → `apply_motion_scene_json(comp, req.get("patch").unwrap_or(req))`.
     - `bake-audio-reactive` → charge le `PeakProfile` via `peak_profile::load_or_build` puis appelle `apply_bake_audio_reactive(comp, target_clip_id, audio_clip_id, &profile, &opts)`.
     - `camera-25d` → construit `Camera25dOptions` depuis `req` et appelle `apply_camera_25d(comp, &opts)`.
     - `import-svg` → lit `svg_markup`/`svgMarkup` ou `svg_path`/`svgPath` (validé via `is_allowed_media_path`) et appelle `apply_import_svg_graphic(...)`.
     - `combine-graphics` → lit `clip_ids`/`clipIds` et `operation` (`merge`|`subtract`) et appelle `apply_combine_graphics(...)`.
     - `align-clips` → lit `clip_ids`/`clipIds`, `alignment`, `playhead_us`/`playheadUs` et appelle `apply_align_clips(...)`.
     - `upsert-transform-group` → lit `group_id`/`groupId`, `name`, `member_clip_ids`/`memberClipIds` et appelle `apply_upsert_transform_group(...)`.
     - `batch-keyframes` → lit `clip_id`/`clipId`, `remove` (array) et `upsert` (array) et appelle `apply_batch_update_keyframes(comp, clip_id, &remove, &upsert)`.
   - Vérifier `expected_revision` (obligatoire, refus `STALE_REVISION`) et `comp.validate()?` avant `store.save_composition(&comp)`.

---

## Correctif 2 (CRITIQUE — `agentControlHandler.ts` inactif + Deadlock FIFO & Fire-and-Forget dans `agent_live.rs`)

### Bugs constatés
1. **`resources/ui-v2/src/lib/agentControlHandler.ts` & `App.svelte` :**
   - `initAgentControlHandler()` est vide (`return () => {};`) et ne s'abonne **jamais** à `bridge.onEvent(...)`. Comme `shellPushHandlers.ts` a supprimé son ancien handler `agent.work_panel.command`, **100 % des commandes UI v2 sont désormais ignorées**.
   - `App.svelte` oublie d'appeler `unlistenAgentControl()` dans le `return () => { ... }` final de `onMount`.
   - `ack()` appelle `(app as ...).call(...)` qui est `undefined` (le client RPC est `bridge.call` dans `./ipc`).
   - `dispatchAgentControlEvent('agent.studio.control', data)` lit `data.kind` alors que Rust diffuse `{ request_id, command: { action: "studio_timeline", ... } }`.
   - `handleStudioTimeline` / `handleStudioTimelineAction` / `studio_panels` / `studio_review_control` / `studio_skills_control` / `open_dossier.active_document` / `open_artifact_preview` sont incomplets ou renvoient `{ status: 'forwarded' }`.
2. **`src/ui_v2/agent_live.rs` :**
   - `self.deferred_ui_request` n'est **jamais rempli**.
   - La ligne `if bridge.has_ws_clients() && matches!(cmd, Command::StudioSkillsControl { .. }) { return UiDecision::Deferred { request_id, blocks_queue: true }; }` **gèle définitivement la file FIFO** du `RuntimeActor` (aucun événement diffusé, aucune requête stockée dans `deferred_ui_request`, donc aucun ack ni timeout possible).
   - `Panel`, `WorkPanelControl`, `StudioChronology::Select`, `StudioTimeline`, `StudioTimelineAction` et `StudioPanels` restent en *fire-and-forget*.

### Correction exacte
1. **`resources/ui-v2/src/lib/agentControlHandler.ts` (< 12 288 o, sans toucher `studio.svelte.ts` ni `state.svelte.ts`) :**
   - Importer `bridge` depuis `./ipc`, `timelineViewport` depuis `./studio/timelineViewport.svelte`, `comparison` depuis `./comparison.svelte`.
   - Dans `initAgentControlHandler()` :
     ```ts
     export function initAgentControlHandler(): () => void {
       return bridge.onEvent((event, payload) => {
         void dispatchAgentControlEvent(event, payload);
       });
     }
     ```
   - Dans `App.svelte` : appeler `unlistenAgentControl();` dans le `return () => { ... }` final de `onMount`.
   - Dans `ack(...)` : appeler directement `void bridge.call('agent.live.ack', { requestId, ok, result: ok ? (result ?? { status: 'applied' }) : null, error: ok ? null : (error ?? 'Échec commande UI v2.') }).catch(() => undefined);`.
   - Dans `dispatchAgentControlEvent('agent.studio.control', data)` : extraire `const cmd = (data.command && typeof data.command === 'object' ? data.command : data) as Record<string, unknown>;` et `const action = String(cmd.action ?? data.kind ?? '');` puis exécuter réellement :
     - `studio_timeline` : `playhead_us`, `zoom` (`timelineViewport.setPxPerSec`), `selected_clip_ids` / `clip_id` (vérifiés dans `studio.allClips`, erreur si introuvable), `snap_enabled` (`studio.autoSnap`), `main_track_magnet_enabled`, `work_area` (`clear|mark_selected_clip|set_in|set_out|set|set_tracks`).
     - `studio_timeline_action` : lire `cmd.live_action` (chaîne ou objet `{ step_frames: { frames } }`, `{ step_seconds: { seconds } }`, `{ delete_selected: { ripple } }`), exécuter les méthodes réelles de `studio` (`undo`, `redo`, `togglePlay`, `seek`, `copySelectedClips`, `cutSelectedClips`, `pasteAtPlayhead`, `duplicateSelectedClips`, `deleteSelectedClips`, etc.) ; renvoyer `throw new Error(...)` si une précondition manque (jamais `{ status: 'forwarded' }`).
     - `studio_panels` : `composition_panel` (`studio.leftTab`), `workspace_panel_open` (`studio.timelineWorkspaceOpen`), `inspector_panel_open` (`studio.timelineInspectorOpen`).
     - `studio_review_control` : piloter `comparison` (`visible_count`, `focused_slot`, `montage_linked`, `mute_montage_on_example_audio`, `slot`/`linked`/`seek_us`/`loop_*`/`transport`).
     - `studio_skills_control` : `open_guide` (ouvre `studio.skillGuideModal` avec le skill trouvé ou erreur) / `close_guide` (`studio.skillGuideModal = null`).
   - Dans `handleWorkPanelCommand` : supporter `open_dossier` avec `active_document`, `select_document` (qui sélectionne réellement le document actif), `open_artifact_preview` (résolvant `artifact_id` via `bridge.call('home.artifact_preview', { artifactId })` ou erreur), `open_tab`, `close_tab`, `open_media`, `close_media` avec `normalizeWorkPanelTab`.
   - Dans `agent.studio.chronology` : vérifier que `compId` existe dans `studio.compositions` avant `await studio.selectComposition(compId)`.
2. **`src/ui_v2/agent_live.rs` :**
   - **Supprimer immédiatement** le `if bridge.has_ws_clients() && matches!(cmd, Command::StudioSkillsControl { .. })` qui créait un deadlock.
   - Ajouter un helper `defer_to_ui_v2(&mut self.deferred_ui_request, bridge, request, expires_at_ms, event_name, payload)` :
     - Si `!bridge.has_ws_clients()` → `UiDecision::Completed { request_id, outcome: Err(refusal_error("NO_UI_CLIENT", "Aucun client WebView2 connecté pour cette action interactive.", Some("desktop status"))), event: None }`.
     - Sinon : injecte `"request_id": request_id` dans `payload`, diffuse `PushEvent::new(event_name, payload)`, stocke `self.deferred_ui_request = Some((request, expires_at_ms))`, et retourne `UiDecision::Deferred { request_id, blocks_queue: true }`.
   - Passer par `defer_to_ui_v2` pour : `Panel`, `WorkPanelControl`, `StudioChronology::Select`, `StudioTimeline`, `StudioTimelineAction`, `StudioPanels`, `StudioSkillsControl::{OpenGuide, CloseGuide}`, `StudioScriptVisualsControl::Select`, et les sous-actions visuelles de `StudioReviewControl`.
   - Conserver en exécution Rust synchrone directe : `Navigate`, `SelectProject`, `StudioReveal`, `ShellPreferences`, `Message`, `Refresh`, `Snapshot`, `Browser*`, `CanvasRenderer*`, et toutes les opérations backend de `agent_live_studio.rs`.

---

## Correctif 3 (CRITIQUE — Gestionnaire de baux OSR `CanvasRenderer*` persistant & contrat d'URL strict)

### Bugs constatés
1. **`src/ui_v2/agent_live.rs` :** `poll()` ignore `_webview_host` / `_window`, et `execute_live_request()` crée `CanvasRendererLeaseManager::default()` et `EmbeddedWebViewHost::default()` **à chaque requête** — le bail acquis est immédiatement détruit et la surface `Surface::CanvasRenderer` n'est jamais préparée.
2. **`src/ui_v2/agent_live_osr.rs` :** `authorize()` vérifie seulement `starts_with("http://127.0.0.1:") || starts_with("http://localhost:")` au lieu du contrat strict `offscreen_renderer_contract::validate_offscreen_renderer_url_for_project`.

### Correction exacte
1. Ajouter `osr_leases: super::agent_live_osr::CanvasRendererLeaseManager` comme champ de `AgentLiveBridge` (initialisé une seule fois dans `AgentLiveBridge::new()`).
2. Passer `&mut self.osr_leases`, `webview_host` (`#[cfg(windows)]`), `window` (`#[cfg(windows)]`), `host_rect`, `pixels_per_point` et `wakeup` de `AgentLiveBridge::poll` vers `execute_live_request` puis vers `agent_live_osr::dispatch_osr_command`.
3. Dans `agent_live_osr.rs` :
   - `acquire(...)` : sous `#[cfg(windows)]`, quand `window: Option<&dyn wry::raw_window_handle::HasWindowHandle>` est `Some(win)`, préparer `Surface::CanvasRenderer` via `webview_host.prepare_cef(wakeup, win, Surface::CanvasRenderer, HostRect::from_min_size(0.0, 0.0, 1280.0, 720.0), pixels_per_point, "cef-canvas-renderer", "about:blank#track-content-offscreen-renderer-v1".to_owned(), osr_surface_policy())?` et retourner `"surface_ready": webview_host.has_view(Surface::CanvasRenderer)`.
   - `authorize(...)` : valider systématiquement via `crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project(url, project_id).map_err(|e| super::agent_live_studio::refusal_error("PRECONDITION_FAILED", &e, None))?`.

---

## Correctif 4 (CRITIQUE — Remplacer les stubs de `src/ui_v2/agent_live_studio.rs`)

Corriger les 6 handlers incomplets ou cassés dans `src/ui_v2/agent_live_studio.rs` (< 30 720 o) :
1. **`StudioAssembleBroll` :** appeler le vrai pipeline (`crate::editing_studio::discover_broll_sources`, `prepare_broll_assembly`, `CompositionEditorState::apply_broll_assembly` et `StudioStore::save_composition`) avec les paramètres réels (`target_track_id`, `source_media_paths`, `start_us`, `duration_us`, `strategy`, `scaling_mode`, `under_supply`) et diffuser `studio.composition.updated`.
2. **`dispatch_skills` (`Create` & `Update`) :** passer **tous** les champs de `skill: StudioSkillInput` (`nameFr`, `categoryFr`, `summaryFr`, `intentFr`, `useWhenFr`, `promptTemplateFr`, `markdownGuide`, et `id` pour `Update`) à `studio_assets::handle_skills_create` / `handle_skills_update`.
3. **`dispatch_silence` :**
   - `Analyze` : transmettre `minimumSilenceSeconds` et `edgePaddingSeconds` en plus de `thresholdDb`.
   - `SetRangeIncluded { index, included }` / `SetAllRangesIncluded { included }` / `Apply` / `Cancel` : résoudre le `jobId` actif depuis `context.silence_jobs.latest_summary_for_project(project_id)` (refus `PRECONDITION_FAILED` si `job_id` est `null`), recalculer `includedIndices` à partir des plages du résumé pour `status(...)` et `apply(...)`, et utiliser la clé exacte `"confirmFullClip": confirm_full_clip_removal` (NE PAS rejeter `confirm_full_clip_removal == false` avant d'appeler `silence_jobs.apply`, qui autorise les retraits partiels et retourne `full_clip_confirmation_required` uniquement si tout le clip est couvert).
4. **`dispatch_render` :**
   - `StartWorkAreaSubrender` : diffuser sur `hub` tous les `events` remplis par `handle_work_area_subrender` (et lire `in_us`/`out_us` depuis `context.ui_live_state.timeline.work_area` s'ils sont `None`).
   - `StopSubrender` : ajouter `RenderController::clear_subrender(&self, project_id: &str)` dans `render_controller.rs` et l'appeler avant de diffuser `studio.work_area.subrender_stopped`.
5. **`dispatch_review` (`Design.sync_composition == Some(true)`) :** après `require_current_approval`, exécuter réellement `crate::editing_studio::sync_composition_with_design_board` et sauvegarder la composition (avec diffusion `studio.composition.updated`).
6. **`dispatch_capcut` (`RunPreflight`) :** vérifier que le projet possède un `draft_id` lié dans le registre SQLite (sinon `PRECONDITION_FAILED` avec remédiation `capcut audit <project-id>`) et retourner le statut de précontrôle réel en lecture seule (`human_only_write: true`).

---

## Correctif 5 (CRITIQUE — Vrai archivage `projects.rs`, `audio_ops.rs` & plafond `inspect.rs < 30 720 o`)

1. **`src/agent_cli/projects.rs::set_archived` :** remplacer l'écriture factice `"project_archived_<id>"` par la vraie logique identique à `projects_handlers::handle_projects_set_archived` :
   - vérifier l'existence du projet dans le registre SQLite (`list_project_registry(false)` + `list_project_registry(true)`) ;
   - mettre à jour `UPDATE project_registry SET archived = ?2 WHERE project_id = ?1` et `projects.archived_at_ms` ;
   - mettre à jour `- Statut du projet : archivé|actif` dans `Info.md` sous `discover_canonical_project_root()` ;
   - notifier le pont UI v2 (`crate::ui_bridge::cli_notify`) d'un événement `"projects.updated"`.
2. **`src/agent_cli/editing_studio/audio_ops.rs` :**
   - `duck` : vérifier `expected_revision` (si fourni, refus `STALE_REVISION`), **appliquer chaque `edit`** retourné par `build_track_ducking_edits` via `comp.apply_timeline_edit(&edit)?`, valider `comp.validate()?`, puis sauvegarder.
   - `review-result` : appeler réellement `crate::editing_studio::record_project_audio_decision(...)` (comme `studio_audio::handle_audio_project_result_review`) au lieu de se limiter à un `any(...)` en lecture seule.
   - `track-flags` & `clip-update` : vérifier `expected_revision` (si fourni) et `comp.validate()?` avant `store.save_composition(&comp)`.
3. **`src/ui_bridge/inspect.rs` (31 586 o > plafond 30 720 o) & `shell_handlers.rs` :**
   - Déplacer `handle_settings_update_cli` hors de `src/ui_bridge/inspect.rs` vers `src/ui_bridge/inspect_heartbeat.rs` afin de ramener **`src/ui_bridge/inspect.rs` strictement sous 30 720 octets (≤ 29 500 o)**.
   - Dans `handle_settings_update_cli` : rejeter `args.is_empty()` et diffuser la mise à jour via `cli_notify` (`"settings.changed"`).
   - Dans `src/ui_bridge/handlers/shell_handlers.rs::build_bootstrap_payload` : ajouter `"editingStudioCompactLayout": read_setting_bool(&database, "editing_studio_compact_layout", false)` dans `"settings"`.

---

## Correctif 6 (HAUT — Purge finale `shortcuts.rs` & remplacement des 5 tests de façade)

1. **`src/agent_cli/shortcuts.rs` :**
   - Remplacer toutes les occurrences restantes de `!ctx.wants_keyboard_input()` par `"hors saisie texte active"`.
   - Nettoyer les commentaires obsolètes (`app/editing_studio_ui.rs`, `editing_studio_broll_ui.rs`, `shell_ui`, `skills_ui`, `workspace_screens_ui`).
   - Dans `no_egui_wording_in_shortcuts_or_tool_catalog`, vérifier l'absence de `egui`, `wants_keyboard_input` et `src/app/` sur la partie active de `shortcuts.rs` **ET** sur la partie active de `tool_catalog.rs`.
2. **Remplacer les 5 tests de façade par de vrais tests vérifiant le comportement réel :**
   - `agent_live_shell_preferences_persists_compact_layout` : exécuter `execute_live_request` avec `Command::ShellPreferences { preferences: ShellPreferences { editing_studio_compact_layout: Some(true), ..Default::default() } }` et vérifier `val["settings"]["editingStudioCompactLayout"] == true`.
   - `agent_live_ack_resolves_deferred_request` : tester le vrai RPC `handlers::dispatch("agent.live.ack", ...)` + `bridge.take_ui_live_ack(...)` + vérifier que `defer_to_ui_v2` refuse proprement avec `NO_UI_CLIENT` sans client WS et stocke `deferred_ui_request` avec client WS (`EventHub::subscribe`).
   - `agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict` : appeler réellement `mgr.acquire(...)`, tester le conflit d'un 2e `lease_id`, tester le rejet de `http://localhost:1234/` et d'un `projectId` incohérent via `validate_offscreen_renderer_url_for_project`, puis `release` et `quarantine`.
   - `agent_live_browser_commands_use_exact_open_url_and_session_order` : appeler réellement `sites.execute_agent_browser_command(...)` avec `ActivateTab { page_id: "invalid" }` (doit retourner `Err`) et `BrowserNavigate { url: "https://example.com/" }`.
   - `cli_motion_scene_export_and_apply_roundtrip` : exécuter un vrai roundtrip en mémoire `build_motion_scene_json` → `apply_motion_scene_json` + `apply_batch_update_keyframes` avec une keyframe non vide.
   - `cli_projects_archive_and_settings_update_persist_cleanly` : tester `handle_settings_update_cli` sur argument vide / invalide ET vérifier `update_info_md_archived_status` / mise à jour SQLite.

---

## 7. Portes de Revalidation Séquentielles Obligatoires (TOUTES à code retour 0)

1. Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` sont **intouchés**.
2. Vérifier les tailles exactes :
   - `src/ui_bridge/inspect.rs` **< 30 720 o**
   - `resources/ui-v2/src/lib/agentControlHandler.ts` **< 12 288 o**
   - `src/ui_v2/agent_live.rs` **< 35 840 o**, `agent_live_studio.rs` **< 30 720 o**, `agent_live_osr.rs` **< 15 360 o**
   - `src/agent_cli.rs` **< 69 632 o**
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (0 error)**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré)**.
5. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
6. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]`)**.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**.
8. **Smoke tests CLI réels** (tous **code 0**) :
   - `editing-studio motion capabilities` → **code 0** (preuve de non-régression sur `agent_cli.rs` !).
   - `agent index` → `wired_live: 33`, `unwired_live: 0`, `by_surface.cli >= 195`.
   - `agent shortcuts` → **0 occurrence** `egui` et **0 occurrence** `wants_keyboard_input`.
9. Ajouter `## 5. Revalidation post-audit C3` dans `native/track-content-desktop/docs/agent-control-evolution/LOT-C3-REPORT.md` avec toutes les nouvelles tailles exactes et les résultats des portes ci-dessus.
