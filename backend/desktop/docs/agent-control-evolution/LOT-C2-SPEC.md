# LOT-C2-SPEC — Observabilité Exhaustive (« Tout voir sans deviner ») : `desktop inspect --depth summary|full`, `desktop status` Complet, Synchro État UI v2, Préconditions Réelles & `settings show`

Date : 2026-12-09  
Dépendances : Lot C1 validé (`src/agent_registry/`, 287 entrées SSOT, 1 300 tests PASS)  
Objectif : **Éliminer 100 % des angles morts de lecture dans Track Content Desktop** afin que n'importe quel agent puisse inspecter en JSON structuré, sans deviner et sans aucun effet de bord, l'état exact de la fenêtre UI v2, des panneaux, de la composition et de la timeline, des 10 ateliers Studio, du navigateur CEF, de Google Drive, des scripts, des réglages, des frontières d'autorité humaine (`human_gates[]`) et des actions immédiatement disponibles ou bloquées (`available_actions[]` / `blocked_actions[]`).

---

## 1. Règles Non Négociables & Garde-fous du Lot C2

### Règle d'or « Zéro effet de bord & Zéro blocage sur lecture »
Aucune fonction appelée par `desktop inspect`, `desktop status` (`build_live_state_snapshot`) ou `settings show` ne doit :
1. **Lancer un sous-processus Node.js :** interdiction absolue d'appeler `context.script_bridge()` / `context.script_router()` ou `handle_audacity_status` depuis `inspect` ou `agent_live.rs`. Pour vérifier si le pont de scripts est déjà démarré, utiliser uniquement `context.script_bridge.lock()...is_some()`.
2. **Lancer FFmpeg ou scanner des médias lourds :** interdiction d'appeler `handle_frame_index`, `broll_discover` ou `handle_artifacts_scan` dans `summary` ou `build_live_state_snapshot()`.
3. **Écrire dans SQLite :** pour `script_visuals`, utiliser **strictement** `store.load_script_visual_document_for_composition(project_id, composition_id)` (lecture seule, `exists: false` si `None`) — **JAMAIS** `load_or_create_document()`.
4. **Bloquer le heartbeat 250 ms sur un canal `mpsc` :** `RenderController` doit exposer un cache mémoire O(1) (`cached_status_snapshot` + `subrender_snapshot`).

### Contraintes strictes de périmètre et de modularité
- **NE PAS modifier** `Cargo.toml` ni `Cargo.lock`.
- **NE PAS grossir** `resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o, proche du plafond 45 Ko) ni `resources/ui-v2/src/lib/state.svelte.ts` (31 917 o) : placer la synchronisation d'état UI v2 dans un nouveau module dédié `resources/ui-v2/src/lib/uiStateSync.svelte.ts` (< 6 Ko) monté depuis `App.svelte`.
- **NE PAS ajouter** de `#[allow(dead_code)]`.
- **NE PAS casser** les champs existants de `desktop.inspect` consommés par `SettingsAgentHealthCard.svelte` (`schema_version`, `ui_host`, `pid`, `bridge_port`, `active_screen`, `active_studio_view`, `active_project`, `active_composition`, `agent_runtime`, `native_audio`, `browser`, `hyperframes`) ni les tests existants (`desktop_inspect_rpc_returns_structured_host_state`, `live_state_snapshot_satisfies_agent_control_contract`, `agent_context_*`).
- **Tailles plafonds :** `src/ui_bridge/inspect.rs` < 30 Ko, `src/agent_cli.rs` < 68 Ko, 0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko.
- **UI v2 :** toujours exécuter `pnpm check` ET `pnpm build` pour synchroniser `resources/ui-v2/dist/index.html`.

---

## 2. Étape 1 — Prérequis Backend Rust O(1) & Correction des 2 Stubs Audio

### 2.1 Cache O(1) & suivi `subrender_preview` dans `src/ui_bridge/render_controller.rs`
1. Ajouter sur `RenderController` :
   - `cached_status: Arc<Mutex<Value>>` (initialisé à `idle_status_json("")`),
   - `subrender_state: Arc<Mutex<Value>>` (initialisé à `json!({ "pending": false, "active": false, "asset": Value::Null })`).
2. Dans `render_worker_loop(...)`, mettre à jour `cached_status` à chaque changement de statut (en parallèle du `broadcast_if_changed`).
3. Exposer :
   - `pub fn cached_status_snapshot(&self, project_id: &str) -> Value` : lecture O(1) sous lock (si le cache porte un autre `projectId` et `running == false`, renvoyer `idle_status_json(project_id)`). Utilisée par `desktop.inspect` et `build_live_state_snapshot()` au lieu du `mpsc` bloquant.
   - `pub fn record_subrender_request(&self, project_id: &str, start_us: i64, end_us: i64)` et `pub fn subrender_snapshot(&self, project_id: &str) -> Value` : met à jour / lit l'état `subrender_preview` en O(1).
4. Dans `handle_work_area_subrender` (appelé depuis `src/ui_bridge/handlers/studio_dispatch.rs`), passer `context: &BridgeContext` et appeler `context.render_controller.record_subrender_request(pid, start_us, end_us)`.

### 2.2 Résumé O(1) des silences dans `src/ui_bridge/studio_silence.rs`
Ajouter sur `SilenceJobManager` :
- `pub fn latest_summary_for_project(&self, project_id: &str) -> Value` :
  - Lecture mémoire O(1) sur `self.jobs` filtrée sur `job.project_id == project_id`.
  - Privilégie un job non-terminal (`analyzing`, `cancelling`, `ready`, `applying`), sinon retourne le dernier snapshot ou un état idle normalisé aligné sur `docs/agent-first/live-control.md` :
    ```json
    {
      "running": false,
      "cancelling": false,
      "status": "idle",
      "job_id": null,
      "composition_id": null,
      "linked_clip_id": null,
      "threshold_db": -36.0,
      "minimum_silence_seconds": 0.6,
      "edge_padding_seconds": 0.12,
      "result_current": false,
      "full_clip_removal_requires_confirmation": false,
      "selected_total_us": 0,
      "ranges_count": 0,
      "ranges": [],
      "blockers": [],
      "error": null
    }
    ```
  - Lorsqu'un job existe, publier ces mêmes champs remplis à partir de `self.snapshot(job)` (avec `running: status == "analyzing" || status == "applying"`, `cancelling: status == "cancelling"`, `ranges_count: ranges.len()`).

### 2.3 Correction des 2 incohérences d'observabilité dans `src/ui_bridge/studio_audio.rs`
Dans `audio_state_json(context, composition)` :
1. Remplacer le bloc statique `"meter": { "available": false, ... }` par la vraie lecture `context.native_audio.lock().unwrap_or_else(std::sync::PoisonError::into_inner).meter_snapshot()`.
2. Remplacer le bloc `"audacity": { "available": false, ... }` par `"audacity": { "available": true, "notice": "Liaison Audacity (.aup3) exposée via studio.audio.audacity.*." }` (les 4 handlers `status`/`validate`/`plan`/`run` sont déjà actifs dans ce même fichier).

### 2.4 Stockage `ui_live_state` & RPC `desktop.ui_state.sync` + `settings.show` dans `src/ui_bridge/handlers.rs`
1. Ajouter sur `BridgeContext` :
   - `pub ui_live_state: Arc<Mutex<Value>>` (initialisé à `json!({})`).
2. Dans `handlers::dispatch`, ajouter 2 routes RPC :
   - `"desktop.ui_state.sync"` -> `super::inspect::handle_ui_state_sync(&request.params, context)` :
     - Valide que `params` est un objet JSON de taille sérialisée `<= 64 * 1024` octets (sinon `("invalid_params", ...)`).
     - Enregistre le snapshot dans `context.ui_live_state`.
     - **Ne diffuse aucun `PushEvent`** (évite toute boucle WebSocket).
     - Retourne `Ok(json!({ "ok": true }))`.
   - `"settings.show"` -> `super::inspect::handle_settings_show()` :
     - Lit en lecture seule depuis SQLite : `ui_appearance`, `ui_density`, `sites_browser_restore_tabs_v1`, `LayoutPreferences` (`panel_visible`, `panel_dock`, `panel_expanded`, `panel_width`, `panel_height`), `ActivityBarPreferences`, `ui_v2_studio_view_visibility_v1`, `editing_studio_compact_layout`, et `drive` (`config` + `detection`).
3. Rerouter `"desktop.inspect"` dans `handlers::dispatch` vers `super::inspect::handle_desktop_inspect(&request.params, context)` (et supprimer l'ancienne fonction `handle_desktop_inspect` de `shell_handlers.rs` pour zéro code mort).
4. Exposer sur `UiBridgeServer` (`src/ui_bridge/mod.rs`) un accesseur `pub fn ui_live_state_snapshot(&self) -> serde_json::Value` (lecture O(1) clonée de `self.context.ui_live_state`).

---

## 3. Étape 2 — Synchronisation légère État Éphémère UI v2 → Rust (`uiStateSync.svelte.ts`)

### 3.1 Créer `native/track-content-desktop/resources/ui-v2/src/lib/uiStateSync.svelte.ts` (< 6 Ko)
NE PAS toucher `studio.svelte.ts` ni `state.svelte.ts`. Ce module lit directement leurs runes `$state` / getters réactifs :
- `app` (`./state.svelte`)
- `studio` (`./studio.svelte`)
- `timelineViewport` (`./studio/timelineViewport.svelte`)
- `comparison` (`./comparison.svelte`)
- `bridge` (`./ipc`)

Fonction `buildUiLiveStatePayload()` :
- Mapper `studio.leftTab` vers le nom canonique documenté (`'Séquences' -> 'sequences'`, `'Médias' -> 'media'`, `'Texte' -> 'text'`, `'Skills' -> 'skills'`, `'Effects' -> 'effects'`, `'Quiz' -> 'quiz'`, `'Template' -> 'template'`, sinon minuscule).
- Calculer `selected_clip_ids` trié (`[...studio.selectedClipIds].sort()`) et `selected_track_id` (`studio.selectedClip?.trackId ?? null`).
- Calculer `work_area` (`in_us`, `out_us`, `duration_us` si `inUs != null && outUs != null && outUs > inUs`, `track_ids`).
- Construire l'objet JSON :
  ```ts
  {
    shell_preferences: {
      panel_visible: app.workPanelVisible,
      panel_dock: app.effectiveDock,
      panel_expanded: app.workPanelExpanded,
      panel_open_tabs: [...app.workPanelOpenTabs],
      project_panel_open: app.sidebarOpen,
      activity_bar_position: app.activityBarPosition,
      activity_drawer: app.activityDrawer,
      editing_studio_compact_layout: window.innerWidth < 1200,
    },
    work_panel: {
      visible: app.workPanelVisible,
      active_tab: app.workPanelActiveTab,
      open_tabs: [...app.workPanelOpenTabs],
      dossier: {
        selected_folder_id: app.dossierView?.project?.folderId ?? app.activeProject.folderId ?? null,
        loaded: app.dossierView !== null,
        loading: app.dossierLoading,
        error: app.dossierError,
        documents_count: app.dossierView ? Object.keys(app.dossierView.documents ?? {}).length : 0,
      },
      media_viewer: app.workPanelMedia
        ? { open: true, name: app.workPanelMedia.name, kind: app.workPanelMedia.kind, path: app.workPanelMedia.path }
        : { open: false, name: null, kind: null, path: null },
      modals_open: {
        command_palette: app.commandPaletteOpen,
        create_project: app.createModalOpen,
        popover: app.popover?.kind ?? null,
      },
    },
    timeline: {
      composition_id: studio.activeCompId || null,
      playhead_us: Math.round(studio.playheadUs),
      playing: studio.playing,
      playback_rate: studio.playbackRate,
      zoom_px_per_sec: Math.round(timelineViewport.pxPerSec * 100) / 100,
      scroll_left: timelineViewport.scrollLeft,
      selected_clip_ids: selectedClipIds,
      selected_track_id: selectedTrackId,
      snap_enabled: studio.autoSnap,
      main_track_magnet_enabled: studio.mainTrackMagnet,
      tool_mode: studio.toolMode,
      work_area: workArea,
      can_undo: studio.undoStack.length > 0,
      can_redo: studio.redoStack.length > 0,
      loaded: studio.activeComp !== null,
      loading: studio.loading,
      load_failed: studio.error !== null && studio.activeComp === null,
      dirty: studio.dirty,
      saving: studio.saving,
      media_import_pending: studio.importingMedia,
      error: studio.error,
    },
    studio: {
      composition_panel: canonicalLeftTab,
      library_drawer_open: studio.libraryDrawerOpen,
      library_tab: studio.libraryTab,
      expanded_preview_open: studio.expandedPreviewOpen,
      timeline_sidebar: {
        workspace_panel_open: studio.timelineWorkspaceOpen,
        inspector_panel_open: studio.timelineInspectorOpen,
      },
      modals_open: {
        skill_guide: studio.skillGuideModal?.id ?? null,
        skill_edit: studio.skillEditModal?.mode ?? null,
        expanded_preview: studio.expandedPreviewOpen,
      },
      comparison: {
        visible_count: comparison.visibleCount,
        focused_slot: comparison.focusedSlot,
        montage_linked: comparison.montageArmed,
        mute_montage_on_example_audio: comparison.muteMontageOnExampleAudio,
        slots: comparison.slots.map((slot, idx) => ({
          slot: idx + 1,
          source_id: slot.source?.id ?? null,
          label: slot.source?.label ?? null,
          playhead_us: Math.round(slot.playheadUs),
          playing: slot.playing,
          linked: slot.armedForGroup,
          muted: slot.muted,
          loop_enabled: slot.loopEnabled,
          loop_in_us: slot.loopInUs,
          loop_out_us: slot.loopOutUs,
        })),
      },
    },
  }
  ```

### 3.2 Déclenchement propre sans bruit dans `App.svelte`
- Dans `resources/ui-v2/src/App.svelte`, appeler un `$effect` léger (via un helper `scheduleUiStateSync()` dans `uiStateSync.svelte.ts`) qui :
  1. Ne s'exécute que si `app.connection === 'connected'`.
  2. Sérialise `buildUiLiveStatePayload()` en JSON ; si identique au `lastSentJson`, ne fait rien.
  3. Sinon planifie un `window.setTimeout(..., 150)` (un seul timer en vol à la fois) pour appeler `bridge.call('desktop.ui_state.sync', payload).catch(() => undefined)` et mémorise `lastSentJson`.
  4. Nettoie le timer au démontage.
- Enregistrer `"resources/ui-v2/src/lib/uiStateSync.svelte.ts"` dans `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`.

---

## 4. Étape 3 — Évaluation Réelle des 9 Préconditions & Auto-Description dans `src/agent_registry/`

### 4.1 Enrichir `RuntimeContext` (`src/agent_registry/mod.rs`)
Ajouter les 4 champs booléens suivants avec `#[serde(default)]` :
```rust
#[serde(default)]
pub linked_capcut_draft: bool,
#[serde(default)]
pub browser_ready: bool,
#[serde(default)]
pub drive_configured: bool,
#[serde(default)]
pub design_approved: bool,
```
Mettre à jour les 2 schémas `schemas/agent-search-response.v1.schema.json` et `schemas/agent-suggest-response.v1.schema.json` pour déclarer ces 4 propriétés booléennes dans `runtime_context.properties` (et les inclure dans `runtime_context.required`).

### 4.2 Évaluation exacte dans `src/agent_registry/search.rs`
Dans `evaluate_preconditions(cmd, ctx)` :
- `Precondition::LinkedCapcutDraft => ctx.linked_capcut_draft`
- `Precondition::BrowserReady => ctx.browser_ready`
- `Precondition::DriveConfigured => ctx.drive_configured`
- `Precondition::DesignApproved => ctx.design_approved`
(Zéro `=> true` hardcodé restant !)

### 4.3 Remplissage réel dans `build_headless_context()` & `runtime_context_from_bridge()` (`src/agent_registry/mod.rs`)
Créer un helper partagé `enrich_context_with_project_and_services(ctx: &mut RuntimeContext, browser_snapshot: Option<&Value>)` :
1. **`composition` :** via `StudioStore::open()?.list_compositions(pid)` (déjà fait ; si `ctx.active_composition_id` est déjà fourni par `ui_live_state`, chercher cette composition exacte avant de retomber sur `list.first()`).
2. **`linked_capcut_draft` :** lire `Database::open()` -> `list_project_registry(false)` + `list_project_registry(true)` pour trouver `pid` et vérifier `project.draft_id.as_deref().is_some_and(|d| !d.trim().is_empty())` (en live, aussi vrai si `session.active_draft_id` est non vide).
3. **`design_approved` :** si `pid` présent, lire `crate::editing_studio::DesignStore::open()?.board(pid)` et vérifier `board.approved` (ou champ d'approbation courant du `DesignBoard` ; lecture seule, `false` si erreur ou non approuvé).
4. **`drive_configured` :** lire `Database::open()` -> `crate::google_drive::load_config(&db)` -> `let det = crate::google_drive::detect_environment(&cfg); det.api_v3_token_present || det.configured_root_accessible`.
5. **`browser_ready` :** en live depuis `browser_snapshot` (`flow.presentationPhase == "visible"` ou `!pages.is_empty()` ou `controlsReady == true`) ; en headless, via `crate::browser_cdp::status().ok()` si disponible, sinon `false`.

### 4.4 Helper `compute_action_availability()` (`src/agent_registry/search.rs`)
Ajouter :
```rust
pub fn compute_action_availability(
    ctx: &RuntimeContext,
    max_per_list: usize,
) -> (Vec<Value>, Vec<Value>)
```
- Sélectionne les commandes pertinentes pour le contexte courant (priorité aux commandes dont `screens`/`studio_views` matchent `active_screen`/`active_studio_view`, plus les commandes cœur du domaine actif et les commandes avec barrière humaine).
- Pour chaque commande :
  - Si `executable_now == true` et `human_gate != HumanGate::HumanOnlyUi` -> pousse dans `available_actions[]` : `{ command_id, title, surface, domain, risk, human_gate, command_template }`.
  - Sinon -> pousse dans `blocked_actions[]` : `{ command_id, title, surface, domain, reason, unmet_preconditions, human_gate, remediation_command }` où `remediation_command` résout le premier `command_id` de `unblock_with` vers son `command_template` (ou indique l'action humaine requise si `human_gate == HumanOnlyUi`).
- Tri déterministe (`screen/view match DESC`, `id ASC`) et troncature à `max_per_list` (`25` en `summary`, `100` en `full`).

---

## 5. Étape 4 — Module `src/ui_bridge/inspect.rs`, `desktop inspect --depth`, `desktop status` & `settings show`

### 5.1 Créer `native/track-content-desktop/src/ui_bridge/inspect.rs` (< 30 Ko) et déclarer `pub mod inspect;` dans `src/ui_bridge/mod.rs`
Domaines valides pour `--domains` (enum fermé) :
`window`, `studio`, `timeline`, `audio`, `review`, `browser`, `drive`, `scripts`, `dossiers`, `settings`.

Profondeurs valides pour `--depth` :
`summary` (défaut) | `full`.

Fonctions publiques :
1. `pub fn parse_inspect_options(depth: Option<&str>, domains: Option<&[String]>) -> Result<InspectOptions, String>` — rejette toute profondeur ou tout domaine inconnu en listant les valeurs valides.
2. `pub fn handle_ui_state_sync(params: &Value, context: &BridgeContext) -> Result<Value, (&'static str, String)>`
3. `pub fn handle_settings_show() -> Result<Value, (&'static str, String)>` — retourne `{ schema_version: 1, settings: { appearance, density, browser_restore_tabs, editing_studio_compact_layout }, layout: ..., studio_view_overrides: ..., drive: { config, detection } }`.
4. `pub fn handle_desktop_inspect(params: &Value, context: &BridgeContext) -> Result<Value, (&'static str, String)>` — construit la réponse live complète `desktop-inspect.v1` :
   - **Toujours présents (compatibilité stricte `SettingsAgentHealthCard` & tests) :** `schema_version: 1`, `protocol: "track-content-desktop-inspect.v1"`, `running: true`, `depth`, `domains`, `ui_host: "ui_v2_tao"`, `pid`, `bridge_port`, `active_screen`, `active_studio_view`, `active_project`, `active_composition`, `agent_runtime`, `native_audio`, `browser`, `hyperframes`.
   - **Blocs enrichis (filtrés par `domains`, tous inclus par défaut) :**
     - `window` : `shell_preferences` (SQLite + `ui_live_state.shell_preferences`), `work_panel` (`ui_live_state.work_panel`), `ui_state_synced: bool`.
     - `timeline` : `compositions[]` (résumé léger : `composition_id`, `name`, `revision`, `is_primary`, `is_active`, `duration_us`, `track_count`, `clip_count`, `render_engine`), `tracks[]` (`track_id`, `name`, `locked`, `visible`, `muted`) de la composition active, et fusion des champs live (`playhead_us`, `playing`, `zoom_px_per_sec`, `selected_clip_ids`, `selected_track_id`, `work_area`, `snap_enabled`, `main_track_magnet_enabled`, `can_undo`, `can_redo`, `dirty`, `saving`, `loading`, `media_import_pending`, `error`).
     - `studio` : `active_view`, `project_id`, `composition_id`, `composition_panel`, `timeline_sidebar`, `modals_open`, `composition_render` (`context.render_controller.cached_status_snapshot`), `subrender_preview` (`context.render_controller.subrender_snapshot`), `composition_silence` (`context.silence_jobs.latest_summary_for_project`), `capcut_caption` (`linked_draft_id`, `link_status`, `capcut_title`, `text_clip_count`), `skills` (nombre de skills par section), `comparison` (`ui_live_state.studio.comparison`), `script_visuals` (lecture seule `load_script_visual_document_for_composition` : `exists`, `document_id`, `revision`, `candidate_count`, `placement_count`, `passage_count`).
     - `audio` : `native_audio` (`status_snapshot()`), `buses_count`, `audio_clips_count`, `project_results_count` (et liste détaillée en `full`).
     - `review` : `design_review` (`exists`, `board_revision`, `approved`, `scene_count`, `open_comments_count` via `DesignStore::open()?.board(pid)`), `video_review` (`renders_count`, `latest_render_id`, `latest_version_id` via `StudioStore::open()?.list_renders(pid, 0, 20)`).
     - `drive` : `config`, `detection` ; en `full`, ajoute `project_state` (`load_project_state`) et `proposals_count` (`list_project_proposals_for_folder`).
     - `scripts` : `script_bridge_started: bool` (vérifié sur `context.script_bridge` SANS démarrer Node) ; en `full`, ajoute `recent_runs_count` et les 10 derniers résumés via lecture pure Rust (`agent-script-runs/*.json`).
     - `dossiers` : en `full`, ajoute `canonical_folder_id`, `exists`, `documents_present[]` (`Info.md`, `plan.md`, `Prompts.md`, `users.md`).
     - `settings` : copie structurée de `handle_settings_show()`.
   - **Blocs transversaux toujours présents :**
     - `human_gates[]` : liste explicite des frontières humaines applicables à l'état courant (`gate_id`, `label`, `active`, `reason`, `ui_action_required`).
     - `runtime_context` : `RuntimeContext` complet (avec les 9 préconditions évaluables).
     - `available_actions[]` & `blocked_actions[]` : calculés via `agent_registry::search::compute_action_availability(&runtime_context, if full { 100 } else { 25 })`.
5. `pub fn build_headless_inspect(options: &InspectOptions) -> Result<Value, String>` :
   - Même schéma `desktop-inspect.v1` avec `running: false`, `ui_host: "headless"`, `bridge_port: null`, `ui_state_synced: false`, lisant SQLite (`active_project_id`, `StudioStore`, `DesignStore`, `google_drive`, réglages) et calculant `human_gates`, `runtime_context`, `available_actions` et `blocked_actions`.
6. `pub fn build_live_heartbeat_state(bridge: &UiBridgeServer, sites: &mut crate::sites::Workspace, hyperframes: &crate::hyperframes_studio::Workspace, host_rect: HostRect, pixels_per_point: f32) -> Value` :
   - Appelé par `src/ui_v2/agent_live.rs::build_live_state_snapshot()` (toutes les 250 ms).
   - 100 % mémoire O(1) (aucun spawn Node, aucun scan disque ; composition/design lus au plus 1 fois par seconde ou sur changement d'`active_project_id` via un petit cache mémoire `Mutex` dans `inspect.rs` ou `BridgeContext`).
   - Publie enfin les vrais blocs documentés dans `docs/agent-first/live-control.md` : `live_contract_revision: 1`, `ui_host: "ui_v2_tao"`, `destination`, `screen`, `studio_view`, `project_id`, `folder_id`, `project_title`, `bridge_port`, `viewport`, `shell_preferences`, `work_panel`, `timeline`, `studio` (avec `composition_id` réel, `composition_render`, `subrender_preview`, `composition_silence`, `comparison`, `design_review`, `video_review`, `capcut_caption`), `browser`, `hyperframes`.

### 5.2 Mise à jour CLI (`src/agent_cli/desktop.rs`, `src/agent_cli.rs`, `src/agent_cli/projects.rs`)
1. **`src/agent_cli/desktop.rs` :**
   - Étendre `dispatch()` pour accepter `[action, rest @ ..] if action == "inspect"` avec options `[--depth summary|full] [--domains <d1,d2,...>]`.
   - Dans `try_inspect_live_bridge(options)`, passer `params: { "depth": ..., "domains": ... }` dans le POST `/api/rpc`, porter le `read_timeout` à `1500ms` (garder `connect_timeout` à `150ms`), et retourner la réponse live enrichie avec `"store_status": status`.
   - En fallback headless, appeler `crate::ui_bridge::inspect::build_headless_inspect(&options)` (avec `"store_status": status`).
2. **`src/agent_cli.rs` :**
   - Ajouter la route `[command, action] if command == "settings" && action == "show"` -> appelle `crate::ui_bridge::inspect::handle_settings_show()` et l'affiche via `print_json`.
   - Mettre à jour `print_help()` avec `desktop inspect [--depth summary|full] [--domains <list>]` et `settings show`.
3. **`src/agent_registry/catalog_cli.rs` & `src/agent_cli/schemas.rs` :**
   - Créer `native/track-content-desktop/schemas/desktop-inspect.v1.schema.json` (JSON Schema Draft 2020-12 strict) et l'enregistrer dans `SCHEMAS` (`src/agent_cli/schemas.rs`).
   - Mettre à jour `desktop.inspect` dans `catalog_cli.rs` (`command_template: "desktop inspect [--depth summary|full] [--domains <list>]"`, `schema_id: Some("desktop-inspect.v1")`).
   - Ajouter `cli.settings.show` (`"settings show"`, `Domain::Settings`, `Category::Inspect`, `RiskLevel::Read`) dans `catalog_cli.rs`.
4. **`src/agent_cli/projects.rs` (`show_native_project`) :**
   - Ajouter à la réponse JSON de `projects show <project-id>` (sans casser aucun champ existant) :
     - `"compositions_summary"`: `{ "count": N, "primary": { "composition_id", "name", "revision", "duration_us" } | null }` (lecture seule `StudioStore`),
     - `"available_actions"` et `"blocked_actions"` (calculés via `agent_registry::search::compute_action_availability` sur un `RuntimeContext` construit pour ce `project_id`, limité à 15 entrées).

---

## 6. Tests Obligatoires (Unitaires & Intégration)

Ajouter une suite dédiée dans `src/ui_bridge/inspect.rs` (`#[cfg(test)] mod tests`) et `src/agent_registry/tests.rs` couvrant au minimum ces **8 scénarios bloquants** :
1. `inspect_summary_and_full_validate_against_desktop_inspect_v1_schema` : valide les payloads réels de `handle_desktop_inspect` (`summary` et `full`) et `build_headless_inspect` contre `desktop-inspect.v1.schema.json` via `jsonschema::validator_for`.
2. `inspect_rejects_invalid_depth_and_unknown_domain` : vérifie que `--depth bogus` ou `--domains unknown` retourne une erreur explicite listant les valeurs valides.
3. `inspect_has_zero_side_effects_on_script_bridge_and_visuals` : appelle `handle_desktop_inspect` en `depth: "full"` sur un `BridgeContext::new(...)` -> vérifie que `context.script_bridge.lock().unwrap().is_none()` reste `true` (Node.js non démarré).
4. `ui_state_sync_feeds_desktop_inspect_and_live_snapshot` : envoie `desktop.ui_state.sync` avec `playhead_us: 4_200_000`, `selected_clip_ids: ["clip-a"]`, `work_area`, `comparison.visible_count: 2` -> vérifie que `desktop.inspect` ET `build_live_state_snapshot()` reflètent exactement ces valeurs (et non `Value::Null`).
5. `render_controller_cached_status_and_subrender_are_non_blocking` : vérifie `cached_status_snapshot` et `record_subrender_request` / `subrender_snapshot`.
6. `silence_manager_latest_summary_returns_idle_without_jobs` : vérifie `latest_summary_for_project` à vide.
7. `registry_evaluates_all_nine_preconditions_truthfully` : vérifie que `LinkedCapcutDraft`, `BrowserReady`, `DriveConfigured` et `DesignApproved` bloquent quand `false` et autorisent quand `true`, et que `compute_action_availability` produit des `blocked_actions` avec `remediation_command` non vide.
8. `settings_show_returns_structured_preferences` : vérifie le RPC `settings.show` via `handlers::dispatch`.

---

## 7. Portes de Validation Séquentielles & Rapport (`LOT-C2-REPORT.md`)

Exécuter dans l'ordre exact (TOUTES à **code retour 0**, ne jamais paralléliser Cargo) :
1. Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` sont intouchés (`git status --short`).
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (0 error)**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré)**.
4. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
5. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]`)**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**.
7. **Smoke tests CLI réels** (tous **code 0**) :
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact desktop inspect`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact desktop inspect --depth full --domains window,studio,timeline,drive,settings`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact settings show`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent index` (vérifier `by_surface.cli >= 179`, `total >= 288`)
8. **Contrôle modularité strict (tailles exactes en octets) :**
   - `src/ui_bridge/inspect.rs` < 30 720 o,
   - `resources/ui-v2/src/lib/uiStateSync.svelte.ts` < 6 144 o,
   - `src/agent_cli.rs` < 69 632 o,
   - 0 fichier UI v2 > 46 080 o, 0 fichier `.rs` > 204 800 o.
9. Rédiger `native/track-content-desktop/docs/agent-control-evolution/LOT-C2-REPORT.md` avec :
   - la liste exhaustive des fichiers créés/modifiés et leurs tailles exactes en octets,
   - les sorties exactes des 7 portes de validation + smoke tests CLI (dont un extrait synthétique des champs clés retournés par `desktop inspect --depth full` et `settings show`),
   - les observations utiles pour amorcer le **Lot C3** (recâblage des 16 actions live dans `agent_live.rs` + acquittement réel UI v2).
