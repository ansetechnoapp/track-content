# LOT-C3-SPEC — Parité 100 % Actionnable & Fiabilité Live (« Tout actionner ») : 33/33 Actions Live Câblées, Protocole d'Acquittement Réel UI v2, Correctifs Navigateur/OSR, Parité CLI Motion/Audio/Projets/Settings & Purge `egui`

Date : 2026-12-09  
Dépendances : Lots C1 & C2 validés (288 entrées SSOT, observabilité live+headless complète, 1 309 tests PASS)  
Objectif : **Fermer à 100 % l'écart d'exécution entre UI v2, le contrat live (`desktop command`) et la CLI**, éliminer tout *fire-and-forget* silencieux et les 4 bugs silencieux Navigateur, porter le registre à **`33/33` actions live câblées (`unwired_live: 0`)**, combler les écarts RPC ↔ CLI (`projects archive/unarchive`, `settings update`, 9 ops `studio_motion_ops`, `editing-studio audio *`), et purger les reliquats textuels `egui`.

---

## 1. Garde-fous Stricts de Périmètre, Modularité & Frontières Humaines

- **NE PAS modifier** `Cargo.toml` ni `Cargo.lock`.
- **NE PAS grossir** `resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o) ni `resources/ui-v2/src/lib/state.svelte.ts` (31 917 o) : créer un module dédié `resources/ui-v2/src/lib/agentControlHandler.ts` (< 12 Ko) branché depuis `App.svelte` / `shellPushHandlers.ts`.
- **NE PAS faire grossir `src/ui_v2/agent_live.rs` au-delà de 35 Ko :** découper les nouveaux handlers en sous-modules propres :
  - `native/track-content-desktop/src/ui_v2/agent_live_studio.rs` (< 30 Ko) — dispatch des actions Studio (`StudioRenderControl`, `StudioSilenceControl`, `StudioSkillsControl`, `StudioVideoCaptureControl`, `StudioScriptVisualsControl`, `StudioAssembleBroll`, `StudioReviewControl`, `StudioAudioTts`, `StudioSpeechControl`, `StudioCapcutControl`, `StudioPreview`, `StudioProposalPreview`),
  - `native/track-content-desktop/src/ui_v2/agent_live_osr.rs` (< 15 Ko) — cycle de vie et baux `CanvasRendererAcquire` / `Authorize` / `Release` / `Quarantine`.
- **NE PAS dépasser 68 Ko sur `src/agent_cli.rs` (66 225 o actuels) :** déléguer les nouveaux groupes (`settings`, `projects archive/unarchive`, `editing-studio motion *`, `editing-studio audio *`) vers leurs sous-modules dédiés (`src/agent_cli/editing_studio/motion_studio.rs`, `src/agent_cli/editing_studio/audio_ops.rs`, `src/agent_cli/projects.rs`).
- **Zéro code mort :** 0 `#[allow(dead_code)]` ajouté, 0 warning `cargo clippy --all-targets -- -D warnings`.
- **Frontières d'autorité humaine strictement intouchées :**
  - Jamais d'approbation automatique du Design Board ni de résolution de commentaires humains.
  - Jamais d'écriture automatique dans un brouillon CapCut externe (`capcut.caption-conversion-apply` reste Human-Only UI).
  - Jamais de contournement de `authorization == "demande-explicite"` sur `GenerateGemini`, ni de `--confirm` / `confirm: true` sur `HardDelete`, `Purge` ou `confirm_full_clip_removal`.
  - Jamais d'écriture sur `users.md`.

---

## 2. Étape 1 — Protocole d'Acquittement Réel UI v2 (Fin des *Fire-and-Forget*)

### 2.1 Promouvoir `UiDecision::Deferred` dans `src/agent_runtime/actor.rs`
1. Retirer `#[cfg(test)]` devant la variante `UiDecision::Deferred { request_id: String, blocks_queue: bool }` et devant son bras `match` dans `ActorState::handle_decision`.
2. Aucune autre modification structurelle dans `actor.rs` : le blocage FIFO par `blocked_request_id` et la reprise atomique via `poll(..., pending_completion)` sont déjà testés et opérationnels.

### 2.2 File d'acquittement `pending_ui_acks` & RPC `agent.live.ack` (`src/ui_bridge/handlers.rs` & `src/ui_v2/agent_live.rs`)
1. Dans `src/ui_bridge/handlers.rs`, ajouter sur `BridgeContext` :
   ```rust
   pub ui_live_acks: Mutex<std::collections::HashMap<String, Result<Value, String>>>,
   ```
   et la route RPC `"agent.live.ack"` dans `handlers::dispatch` :
   - Paramètres : `{ "requestId": string, "ok": bool, "result": any, "error": string | null }`.
   - Enregistre `if ok { Ok(result) } else { Err(error) }` dans `context.ui_live_acks` sous `requestId` (ne diffuse aucun `PushEvent`).
   - Retourne `Ok(json!({ "accepted": true }))`.
2. Sur `UiBridgeServer` (`src/ui_bridge/mod.rs`), exposer :
   - `pub fn take_ui_live_ack(&self, request_id: &str) -> Option<Result<Value, String>>`
   - `pub fn has_ws_clients(&self) -> bool` (délégué à `EventHub::client_count() > 0` dans `src/ui_bridge/ws.rs`) pour refuser immédiatement avec un code clair (`NO_UI_CLIENT`) plutôt que de timeout silencieusement si aucune WebView2 n'est encore connectée (tout en permettant aux tests unitaires sans WebSocket de continuer à tester les routes purement Rust).
3. Dans `AgentLiveBridge` (`src/ui_v2/agent_live.rs`) :
   - Ajouter `deferred_ui_request: Option<(PendingRequest, i64)>` (requête en attente d'acquittement UI v2 + `expires_at_ms`).
   - À chaque `poll(...)`, si `deferred_ui_request` est présent :
     - Si `bridge.take_ui_live_ack(&req.request_id)` retourne `Some(outcome)` → placer `(req, outcome)` dans `self.workspace.pending_completion` pour débloquer immédiatement `RuntimeActor`.
     - Sinon si `now_ms() > expires_at_ms` → placer `(req, Err(structured_refusal("UI_ACK_TIMEOUT", "La fenêtre UI v2 n'a pas acquitté la commande dans le délai imparti.", Some("desktop status"))))` dans `self.workspace.pending_completion`.
   - Quand une commande live nécessite réellement le WebView2 (`StudioTimeline`, `StudioTimelineAction`, `StudioPanels`, `StudioChronology::Select`, `Panel`, `WorkPanelControl`, sous-actions UI de `StudioReviewControl` / `StudioSkillsControl::OpenGuide|CloseGuide` / `StudioScriptVisualsControl::Select`), diffuser le `PushEvent` avec `"request_id": request_id` et :
     - si `bridge.has_ws_clients()` est `true`, stocker `deferred_ui_request = Some((request, expires_at_ms))` et retourner `UiDecision::Deferred { request_id, blocks_queue: true }` ;
     - si aucun client WS n'est connecté (`!bridge.has_ws_clients()`), retourner `UiDecision::Completed` avec `Err(structured_refusal("PRECONDITION_FAILED", "Aucun client WebView2 connecté au pont UI v2 pour exécuter cette commande interactive.", Some("desktop status")))`.
   - *(Note compatibilité tests existants : `navigate_and_message_commands_emit_push_events_and_complete` et `shell_preferences_maps_to_settings_and_layout_rpcs` n'utilisent pas ces routes UI-only et continuent de passer directement.)*

### 2.3 Contrôleur UI v2 avec acquittement réel (`agentControlHandler.ts` & `shellPushHandlers.ts`)
1. Créer **`native/track-content-desktop/resources/ui-v2/src/lib/agentControlHandler.ts`** (< 12 Ko) — NE PAS grossir `studio.svelte.ts` ni `state.svelte.ts` :
   - Écoute sur `bridge.onEvent` (initialisé une seule fois dans `App.svelte::onMount`) les événements :
     - `agent.studio.control` : exécute réellement sur `studio`, `timelineViewport`, `comparison`, `app`, `frameReview` et `videoReview` :
       - `studio_timeline` (`playhead_us`, `zoom` via `timelineViewport.setPxPerSec`, `selected_clip_ids` / `clip_id` en vérifiant que chaque clip existe dans `studio.allClips`, `snap_enabled`, `main_track_magnet_enabled`, `work_area` `clear|mark_selected_clip|set_in|set_out|set|set_tracks`),
       - `studio_timeline_action` (`undo`, `redo`, `play`, `pause`, `toggle_play`, `seek_start`, `seek_end`, `step_frames`, `step_seconds`, `copy_selected`, `cut_selected`, `paste_at_playhead`, `duplicate_selected`, `copy_attributes`, `paste_attributes`, `group_selected`, `ungroup_selected`, `delete_selected`, `delete_left_of_playhead`, `delete_right_of_playhead`),
       - `studio_panels` (`composition_panel`, `workspace_panel_open`, `inspector_panel_open`, `view_visibility`),
       - `studio_review_control` (`comparison` slots 1-4 / `visible_count` / `focused_slot` / `linked` / `montage_linked` / `solo_audio` / `seek_us` / `loop_*` / `transport`, `video` / `design` navigation),
       - `studio_skills_control` (`open_guide` / `close_guide`).
     - `agent.studio.chronology` : vérifie que `compositionId` existe dans `studio.compositions`, appelle `studio.selectComposition(compositionId)`, puis acquitte.
     - `agent.work_panel.command` : exécute **toutes** les opérations (`open_tab`, `close_tab`, `open_dossier` + `active_document`, `select_document`, `open_media`, `open_artifact_preview`, `close_media`) avec normalisation canonique d'onglet (`agents -> home`, `media-viewer -> media_viewer`, `artifact-preview -> artifact_preview`) puis acquitte.
   - Pour chaque commande traitée, appelle systématiquement :
     `bridge.call('agent.live.ack', { requestId, ok, result, error }).catch(() => undefined)`.
   - En cas de précondition non satisfaite (ex. clip inexistant, sélection vide, rien à annuler), renvoie `ok: false, error: "..."` (zéro faux positif `"applied"`).
2. Mettre à jour **`resources/ui-v2/src/lib/state/shellPushHandlers.ts`** :
   - Normaliser les noms d'onglets (`normalizeWorkPanelTab`: `'agents' -> 'home'`, `'media-viewer' -> 'media_viewer'`, `'artifact-preview' -> 'artifact_preview'`).
   - Supprimer la gestion partielle/dupliquée de `agent.work_panel.command` ou la déléguer proprement à `agentControlHandler.ts` afin d'éviter toute double exécution.
   - Enregistrer `"resources/ui-v2/src/lib/agentControlHandler.ts"` dans `src/ui_bridge/parity_contract_tests.rs`.

---

## 3. Étape 2 — Correction des 4 Bugs Silencieux Navigateur & Câblage OSR `CanvasRenderer*`

### 3.1 Méthodes retournant `Result<Value, String>` sur `sites::Workspace` (`src/sites/media_helpers.rs` & `src/sites/flow_browser.rs`)
Ajouter sur `crate::sites::Workspace` une méthode dédiée au pilotage agent `pub fn execute_agent_browser_command(...) -> Result<Value, String>` (ou méthodes typées explicites) qui corrige les 4 bugs silencieux audités :
1. **`BrowserNavigate { url }` :** appelle `self.flow_browser.open(&url, false)` (et NON `Nav("go", ...)` qui échouait en silence).
2. **`BrowserNavigateInSession { url, browser_session_id }` :** appelle `self.flow_browser.open_page_in_session(&url, &browser_session_id)` avec les arguments dans le **bon ordre** (`(url, session_id)`, plus d'inversion !).
3. **`BrowserMode { controlled }` :** appelle `self.flow_browser.switch_mode(controlled)` (et NON `SurfaceSelect("flow"|"browser")` qui était un no-op total).
4. **`BrowserControl` :**
   - `SwitchSession { session_id }` : passe `self.flow_browser.switch_browser_session(&session_id)` (plus de `SessionSelect(session_id, None)` ignoré).
   - `NewTab`, `ActivateTab`, `CloseTab`, `Navigation(Back|Forward|Reload)`, `CreateSession`, `RenameSession` : propagent toutes leur `Result` réel (au lieu de `let _ = ...; Ok("applied")`).
   - `FocusAddress` : envoie `Command::FocusAddress` sur la session CEF active (ou erreur claire si aucune session ouverte).
   - `EnsureBookmarkFolder { request_id }` : appelle `self.flow_browser.ensure_site_content_folder(request_id)` (en vérifiant la session par défaut et `chrome://bookmarks/`).

### 3.2 Câblage des 4 actions `CanvasRenderer*` (`src/ui_v2/agent_live_osr.rs` + `src/webview_host.rs` + `src/sites/flow_browser/local_surface.rs`)
1. Dans `src/sites/flow_browser/local_surface.rs`, ajouter sur `CefLocalSurface` :
   ```rust
   pub fn set_offscreen_renderer_authorization(
       &self,
       request_id: String,
       lease_id: String,
       owner_run_id: String,
       url: Option<String>,
   ) -> Result<(), String> {
       let component = self
           .component
           .as_ref()
           .ok_or_else(|| "La surface CanvasRenderer n'est pas encore démarrée.".to_owned())?;
       component.send(embed::protocol::Command::SetOffscreenRendererAuthorization {
           request_id,
           lease_id,
           owner_run_id,
           url,
       })
   }
   ```
2. Dans `src/webview_host.rs`, exposer `EmbeddedWebViewHost::set_offscreen_renderer_authorization(...)` sur `Surface::CanvasRenderer`.
3. Créer **`native/track-content-desktop/src/ui_v2/agent_live_osr.rs`** (< 15 Ko) gérant un `CanvasRendererLeaseManager` (TTL 120 000 ms) :
   - `CanvasRendererAcquire { project_id, lease_id, owner_run_id }` : acquiert ou renouvelle idempotemment le bail (refuse si un autre `lease_id` actif non expiré détient le verrou), prépare `Surface::CanvasRenderer` via `webview_host.prepare_cef(...)` sur le profil isolé `"cef-canvas-renderer"` avec `about:blank#track-content-offscreen-renderer-v1` (sous `#[cfg(windows)]` ; renvoie un état cohérent hors Windows), retourne `{ lease_id, owner_run_id, project_id, ttl_ms: 120000, surface_ready }`.
   - `CanvasRendererAuthorize { project_id, lease_id, owner_run_id, url }` : valide le bail actif, appelle `crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project(&url, &project_id)?`, puis appelle `webview_host.set_offscreen_renderer_authorization(...)`.
   - `CanvasRendererRelease { project_id, lease_id, owner_run_id }` : valide le bail, efface l'autorisation (`url: None`) et libère le bail en laissant la surface CEF chaude.
   - `CanvasRendererQuarantine { project_id, lease_id, owner_run_id }` : ferme `Surface::CanvasRenderer` (`webview_host.close_cef(Surface::CanvasRenderer)`) et libère le bail.
4. Passer `&mut self.webview_host` et `window` (sous `#[cfg(windows)]`) depuis `UiV2HostApp::tick()` (`src/ui_v2/mod.rs`) vers `self.agent_live.poll(...)`.

---

## 4. Étape 3 — Recâblage des 12 Autres Actions Live Studio (`src/ui_v2/agent_live_studio.rs`) + `editing_studio_compact_layout`

Créer **`native/track-content-desktop/src/ui_v2/agent_live_studio.rs`** (< 30 Ko) et y router **toutes** les actions Studio restantes afin qu'il n'y ait **plus aucune branche `_ => Err("Commande non câblée...")`** dans `agent_live.rs` :

1. **`ShellPreferences.editing_studio_compact_layout`** (dans `agent_live.rs` + `shell_handlers.rs::handle_settings_update`) :
   - Accepter `"editingStudioCompactLayout"` dans `handle_settings_update`, le persister sous `"editing_studio_compact_layout"` dans SQLite et l'inclure dans le `PushEvent("settings.changed")` et la réponse JSON.
   - Transmettre `preferences.editing_studio_compact_layout` depuis `agent_live.rs`.
2. **`StudioRenderControl`** :
   - `StartFullExport { composition_id, expected_revision }` : charge la composition dans `StudioStore`, vérifie `composition.revision == expected_revision` (sinon refus `STALE_REVISION`) + contenu rendable non vide, puis appelle `context.render_controller.start_render(&project_id, &composition_id)`.
   - `CancelExport` : vérifie qu'un rendu est actif puis appelle `context.render_controller.cancel_render()`.
   - `StartWorkAreaSubrender { composition_id, expected_revision, in_us, out_us }` : vérifie `expected_revision`, résout `(in_us, out_us)` (ou depuis `ui_live_state.timeline.work_area`), appelle `render_controller::handle_work_area_subrender`.
   - `StopSubrender` : réinitialise l'état `subrender_preview` dans `RenderController` et diffuse `studio.work_area.subrender_stopped`.
3. **`StudioSilenceControl`** :
   - `Analyze` → délègue à `context.silence_jobs.analyze(&project_id, ...)` ;
   - `SetRangeIncluded` / `SetAllRangesIncluded` → lit le dernier job actif de `context.silence_jobs` et appelle `context.silence_jobs.status(&project_id, ...)` avec les nouveaux `includedIndices` ;
   - `Apply { composition_id, expected_revision, confirm_full_clip_removal }` → vérifie `expected_revision` puis appelle `context.silence_jobs.apply(...)` ;
   - `Cancel` → appelle `context.silence_jobs.cancel(...)`.
4. **`StudioSkillsControl`** :
   - `Create`, `Update`, `SetSoftDeleted`, `RestoreAll` → délèguent directement à `studio_assets::handle_skills_*` ;
   - `HardDelete { section, id, confirm }` → exige `confirm == true` (sinon `HUMAN_GATE_REQUIRED`) puis appelle `studio_assets::handle_skills_hard_delete` ;
   - `OpenGuide` / `CloseGuide` → routés via acquittement UI v2 (`agentControlHandler.ts`).
5. **`StudioVideoCaptureControl`** :
   - `SelectVideo` / `SetMode` / `SelectFrame` / `StepFrame` → mémorisés dans un état `capture_state` léger sur `BridgeContext` + synchronisés avec l'UI v2 ;
   - `Extract` → délègue à `studio_frame_review::handle_capture_extract` ;
   - `Purge { confirm }` → si `!confirm`, retourne un aperçu dry-run (compteur sans suppression) ; si `confirm == true`, appelle `studio_frame_review::handle_capture_purge`.
6. **`StudioScriptVisualsControl`** :
   - `Select` → routé via acquittement UI v2 ;
   - `ReloadDocument { confirm_discard_dirty }` → recharge `studio_visuals::handle_visuals_state` ;
   - `SaveDraft` → vérifie la révision courante et retourne le document validé.
7. **`StudioAssembleBroll`** :
   - Délègue directement au pipeline `discover_broll_sources` + `prepare_broll_assembly` + `CompositionEditorState::apply_broll_assembly` + `StudioStore::save_composition` (comme `studio_rhythm.rs::broll_apply`) et diffuse `studio.composition.updated`.
8. **`StudioReviewControl`** :
   - `Design { sync_composition: Some(true), .. }` → vérifie l'approbation via `DesignStore::require_current_approval(&project_id)` (sinon `HUMAN_GATE_REQUIRED`) et appelle `sync_composition_with_design_board` ; les réglages visuels (`revision_id`, `anchor_mode`, `zoom`, `fit`, `compare`, `pan`) passent par acquittement UI v2.
   - `Comparison` & `Video` → `refresh_catalog` délègue à `studio_comparison::handle_comparison_catalog` ; les contrôles transport/slots passent par acquittement UI v2 (`agentControlHandler.ts`).
9. **`StudioAudioTts`** :
   - `RefreshProjectResults` → `studio_audio::handle_audio_project_results_refresh(&project_id)` ;
   - `ReviewProjectResult { request_id, composition_id, review_status }` → `studio_audio::handle_audio_project_result_review` ;
   - `Open` / `Generate` / `Approve` / `Insert` / `Close` / `*Gemini` / `RegenerateCandidate` → validés par `contract::Request::validate()` (y compris `authorization == "demande-explicite"` et voix interdites) puis délivrés au runtime de scripts / état session audio dédié (sans jamais contourner l'approbation Desktop sur écriture/génération).
10. **`StudioSpeechControl`** :
    - `Analyze` / `SetCategory` / `Apply` / `Cancel` / `Reset` → connectés à un contrôleur mémoire léger sur `BridgeContext` / `crate::speech` avec vérification `expected_revision` sur `Apply`.
11. **`StudioCapcutControl`** :
    - `RunPreflight` → exécute le précontrôle en lecture seule (`capcut.caption-conversion-preflight` / `crate::agent_cli::capcut::audit`) en vérifiant la liaison CapCut active ;
    - `ImportCaptions` / `RetryConversion` / `SetTransitionWorkspace` → vérifient `linked_capcut_draft` et préservent strictement la frontière Human-Only UI pour toute écriture externe CapCut.
12. **`StudioPreview` & `StudioProposalPreview`** :
    - Vérifient `expected_revision` contre `StudioStore` (sinon `STALE_REVISION`) et enregistrent/retournent le plan de preview révisionné (en réutilisant les gardes de plage de `contract.rs`).

### Mise à jour SSOT `src/agent_registry/catalog_live.rs`
- Passer **`ui_v2_wired: true`** sur les 16 actions live nouvellement câblées : `agent index` doit désormais rapporter **`wired_live: 33, unwired_live: 0`**.
- Mettre à jour `registry_live_actions_match_contract_capabilities` dans `src/agent_registry/tests.rs` : `assert_eq!(wired_count, 33); assert_eq!(unwired_count, 0);`.

---

## 5. Étape 4 — Parité CLI Complète (Projets, Settings, 9 Ops Motion, Audio) & Refus Structurés

1. **Projets (`src/agent_cli/projects.rs` + `src/agent_cli.rs` + `catalog_cli.rs`) :**
   - Ajouter `projects archive <project-id>` et `projects unarchive <project-id>` (partageant exactement la même logique SQLite + mise à jour `Info.md` + notification CLI `projects.updated` que `projects_handlers::handle_projects_set_archived`).
2. **Réglages (`src/agent_cli.rs` + `src/ui_bridge/inspect.rs` + `catalog_cli.rs`) :**
   - Ajouter `settings update [--appearance light|dark|auto] [--density standard|compact] [--browser-restore-tabs true|false] [--compact-layout true|false]` (avec validation stricte des enums et persistance SQLite + `cli_notify` `"settings.changed"`).
3. **9 Opérations Motion & Vector (`src/agent_cli/editing_studio/motion_studio.rs` + `editing_studio.rs` + `agent_cli.rs` + `catalog_cli_studio_ext.rs`) :**
   Exposer en CLI les 9 fonctions `pub(crate) fn apply_*` déjà testées dans `src/ui_bridge/studio_motion_ops.rs` (avec contrôle `expected_revision` et `cli_notify::notify_composition_updated`) :
   - `editing-studio motion scene-export <project-id> <composition-id>`
   - `editing-studio motion scene-apply <request.json>`
   - `editing-studio motion bake-audio-reactive <request.json>`
   - `editing-studio motion camera-25d <request.json>`
   - `editing-studio motion import-svg <request.json>`
   - `editing-studio motion combine-graphics <request.json>`
   - `editing-studio motion align-clips <request.json>`
   - `editing-studio motion upsert-transform-group <request.json>`
   - `editing-studio motion batch-keyframes <request.json>`
4. **Atelier Audio CLI (`src/agent_cli/editing_studio/audio_ops.rs` < 15 Ko + `editing_studio.rs` + `agent_cli.rs` + `catalog_cli_studio_ext.rs`) :**
   - `editing-studio audio duck <request.json>` (`build_track_ducking_edits`)
   - `editing-studio audio track-flags <request.json>` (`muted`/`solo`/`locked`)
   - `editing-studio audio clip-update <request.json>` (`gain`/`start_us`/`duration_us`/`fade_in_us`/`fade_out_us`/`envelope`/`anchor`)
   - `editing-studio audio results <project-id>` (`load_project_audio_results`)
   - `editing-studio audio review-result <request.json>` (`record_project_audio_decision`)
5. **Codes de refus actionnables standardisés :**
   - Créer un helper partagé `pub fn refusal_error(code: &str, message: &str, remediation_command: Option<&str>) -> String` utilisé dans `agent_live*.rs` pour émettre des refus structurés lisibles (`PRECONDITION_FAILED`, `HUMAN_GATE_REQUIRED`, `STALE_REVISION`, `UI_ACK_TIMEOUT`, `NO_UI_CLIENT`) incluant la commande de remédiation.
6. **Micro-polish C2 (`src/ui_bridge/inspect_heartbeat.rs::build_audio_block`) :**
   - Remplacer `buses_count: 4` codé en dur par `comp.text_audio.buses.len()` (depuis la composition active) et remplacer `db.project_result_counts` par `crate::editing_studio::load_project_audio_results(project_id).map(|v| v.len()).unwrap_or(0)`.

---

## 6. Étape 5 — Purge des Reliquats Textuels `egui` (Sans Casser la Compatibilité)

Nettoyer les chaînes utilisateur obsolètes mentionnant `egui` ou `src/app/` (en mettant à jour les tests unitaires associés) :
1. **`src/agent_cli/shortcuts.rs` :** remplacer `src/app/`, `aucun widget egui focalisé`, `!ctx.wants_keyboard_input()` par les gardes UI v2 réels (`aucun champ texte focalisé dans UI v2`, `hors saisie texte active`, `src/components/studio/`).
2. **`src/agent_runtime/contract.rs` :** dans `capabilities()` et les messages d'erreur, remplacer `egui_points` / `egui_framebuffer` / `native_egui_controls` / `points egui` par `ui_v2_logical_points` / `ui_v2_structured_state` / `ui_v2_structured_commands` (tout en gardant la désérialisation de `Command::Input` intacte pour la compatibilité de schéma).
3. **`src/tool_catalog.rs` :**
   - Module `"reuse"` : remplacer `source_component: "native/track-content-desktop/src/app/editing_studio_capcut_ui.rs"` par `"native/track-content-desktop/resources/ui-v2/src/components/studio/text/CapcutCaptionsTab.svelte"` (et mettre à jour l'assertion dans `tool_catalog::tests`).
   - Module `"hyperframes"` : remplacer `"formulaires egui allowlistés"` par `"formulaires UI v2 allowlistés"` (et mettre à jour l'assertion dans `tool_catalog::tests`).

---

## 7. Tests Obligatoires & Portes Séquentielles (`LOT-C3-REPORT.md`)

### Tests unitaires et d'intégration à ajouter (minimum 10 nouveaux tests)
1. `registry_live_actions_match_contract_capabilities` passe à **`wired_count == 33, unwired_count == 0`**.
2. `agent_live_ack_resolves_deferred_request` : vérifie le cycle `UiDecision::Deferred` → `agent.live.ack` → complétion de la requête dans `AgentLiveBridge` sans *fire-and-forget*.
3. `agent_live_shell_preferences_persists_compact_layout` : vérifie que `ShellPreferences { editing_studio_compact_layout: Some(true), .. }` écrit bien `"editing_studio_compact_layout"` en SQLite.
4. `agent_live_studio_render_and_silence_controls_enforce_revision_and_human_gates` : vérifie `STALE_REVISION` et `confirm_full_clip_removal`.
5. `agent_live_studio_skills_hard_delete_requires_confirm_true` : vérifie le blocage `HUMAN_GATE_REQUIRED` quand `confirm: false`.
6. `agent_live_browser_commands_use_exact_open_url_and_session_order` : vérifie que `BrowserNavigate`, `BrowserNavigateInSession`, `BrowserMode` et `SwitchSession` ne sont plus des no-ops / arguments inversés.
7. `agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict` : vérifie les 4 opérations `CanvasRenderer*`, le rejet d'un second `lease_id` concurrent et la validation d'URL loopback.
8. `cli_motion_scene_export_and_apply_roundtrip` : vérifie le roundtrip CLI `editing-studio motion scene-export` / `scene-apply` avec contrôle `expected_revision`.
9. `cli_projects_archive_and_settings_update_persist_cleanly` : vérifie `projects archive`/`unarchive` et `settings update`.
10. `no_egui_wording_in_shortcuts_or_tool_catalog` : vérifie qu'aucune chaîne active de `shortcuts.rs` ou `tool_catalog.rs` ne mentionne `egui` ni `src/app/`.

### Portes de validation séquentielles (TOUTES à code retour 0, ne jamais paralléliser Cargo)
1. Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` sont **intouchés**.
2. Vérifier les tailles exactes en octets :
   - `resources/ui-v2/src/lib/agentControlHandler.ts` < 12 288 o,
   - `src/ui_v2/agent_live.rs` < 35 840 o, `agent_live_studio.rs` < 30 720 o, `agent_live_osr.rs` < 15 360 o,
   - `src/agent_cli.rs` < 69 632 o,
   - 0 fichier UI v2 > 46 080 o, 0 fichier `.rs` > 204 800 o.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (0 error)**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré)**.
5. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
6. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]`)**.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**.
8. **Smoke tests CLI réels** (tous **code 0**) :
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent index` → vérifier **`wired_live: 33`**, **`unwired_live: 0`**, **`by_surface.cli >= 195`**, **`total >= 304`**.
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent shortcuts` → vérifier **0 occurrence `egui`**.
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact settings show` → code 0.
9. Rédiger **`native/track-content-desktop/docs/agent-control-evolution/LOT-C3-REPORT.md`** avec les tailles exactes de tous les fichiers créés/modifiés, les sorties exactes des 8 portes ci-dessus, et les observations utiles pour le **Lot C4** (test CI `agent_full_coverage_contract`, palette `Ctrl+K` branchée sur `agent.registry.search`, synchro docs et `Invoke-MaintenanceGate.ps1` 6/6 PASS).
