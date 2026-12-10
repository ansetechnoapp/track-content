# LOT-C2-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Post-C2

Date : 2026-12-09  
Périmètre audité : **24/24 fichiers** (Batches 1, 2 & 3 : `LOT-C2-REPORT.md`, `inspect.rs`, `uiStateSync.svelte.ts`, `App.svelte`, 3 schémas v1, `render_controller.rs`, `studio_silence.rs`, `studio_audio.rs`, `handlers*.rs`, `ui_bridge/mod.rs`, `agent_live.rs`, `agent_cli/{desktop,projects,schemas}.rs`, `parity_contract_tests.rs`, `agent_registry/{mod,search,catalog_cli,tests}.rs`, `agent_cli.rs`)  
Verdict : **BASE C2 SOLIDE & PORTES CARGO/UI v2 AU VERT (1 308 tests PASS, 0 warning Clippy, `Cargo.toml`/`studio.svelte.ts`/`state.svelte.ts` intacts), MAIS 5 CORRECTIFS CHIRURGICAUX REQUIS AVANT VALIDATION DÉFINITIVE C2** (3 bugs bloquants de données silencieusement fausses, 1 dépassement du budget 30 Ko sur `inspect.rs` + champs/tests incomplets, et 1 bug de famine debounce sur `uiStateSync.svelte.ts` pendant la lecture vidéo).

Appliquer **strictement et intégralement** les 5 correctifs ci-dessous dans l'ordre, puis exécuter les validations séquentielles de la Section 6 jusqu'au **code retour 0 sur chaque porte**.

---

## Correctif 1 (BLOQUANT — Clés camelCase ↔ snake_case cassées) — `src/ui_bridge/studio_silence.rs`

### Problème constaté
`SilenceJobManager::snapshot(&self, job)` produit des clés **camelCase** :
`"jobId"`, `"compositionId"`, `"clipId"`, `"thresholdDb"`, `"minimumSilenceSeconds"`, `"edgePaddingSeconds"`, `"selectedRemovedUs"`, `"fullClipRemovalRequiresConfirmation"`.

Or `SilenceJobManager::latest_summary_for_project()` lit des clés **snake_case** inexistantes (`"job_id"`, `"composition_id"`, `"linked_clip_id"`, `"threshold_db"`, `"minimum_silence_seconds"`, `"edge_padding_seconds"`, `"result_current"`, `"full_clip_removal_requires_confirmation"`, `"selected_total_us"`). Conséquence : sur n'importe quel job d'analyse actif ou prêt, tous ces champs tombent en silence sur `null` / `0` / `false` / valeurs par défaut.

### Correction exacte
Dans `native/track-content-desktop/src/ui_bridge/studio_silence.rs` (`latest_summary_for_project`) :
1. Lire les vraies clés camelCase de `snap` :
   - `"job_id"` ← `snap.get("jobId")`
   - `"composition_id"` ← `snap.get("compositionId")`
   - `"linked_clip_id"` ← `snap.get("clipId")`
   - `"threshold_db"` ← `snap.get("thresholdDb")`
   - `"minimum_silence_seconds"` ← `snap.get("minimumSilenceSeconds")`
   - `"edge_padding_seconds"` ← `snap.get("edgePaddingSeconds")`
   - `"result_current"` ← `Value::Bool(status == "ready")`
   - `"full_clip_removal_requires_confirmation"` ← `snap.get("fullClipRemovalRequiresConfirmation")`
   - `"selected_total_us"` ← `snap.get("selectedRemovedUs")`
2. Normaliser chaque entrée de `ranges` (`startUs`/`endUs` -> conserver ou exposer `index`, `start_us`, `end_us`, `duration_us`, `included` alignés sur `live-control.md`).
3. Ajouter un test unitaire dans `studio_silence.rs` (insérant un `SilenceJob` en état `SilenceJobState::Ready(...)` dans `mgr.jobs`) vérifiant que `latest_summary_for_project("proj-1")` renvoie bien le vrai `job_id`, `composition_id`, `linked_clip_id`, `threshold_db`, `result_current == true`, `ranges_count > 0` et `selected_total_us > 0`.

---

## Correctif 2 (BLOQUANT — Mauvaises clés SQLite & mauvais chemin Dossiers) — `src/ui_bridge/inspect.rs`

### Problèmes constatés
1. Dans `handle_settings_show()` :
   - Lit `"ui_v2_layout_preferences_v1"` au lieu de `crate::layout::LAYOUT_SETTING_KEY` (la vraie clé écrite par `shell_handlers.rs`).
   - Lit `"ui_v2_activity_bar_preferences_v1"` au lieu de `"ui_v2_activity_bar_v1"` (`ACTIVITY_BAR_SETTING_KEY` dans `shell_handlers.rs`).
   - Utilise `"comfortable"` par défaut pour `"ui_density"` au lieu de `"standard"` (seules valeurs valides : `"standard"` | `"compact"`).
   - Utilise un objet layout par défaut incohérent (`"bottom"`, `380`, `260`) au lieu de `crate::layout::LayoutPreferences::default()`.
2. Dans `build_dossiers_block(folder_id)` :
   - Cherche le dossier sous `crate::desktop_data::root()?.join("dossiers").join(folder_id)` alors que les dossiers canoniques de Track Content vivent sous la racine canonique `project/<folder_id>/` résolue par `crate::project_root` / `crate::dossiers` ! Résultat : `dossiers` renvoie toujours `exists: false` et `documents_present: []`.

### Correction exacte
1. Dans `handle_settings_show()` :
   - Lire `crate::layout::LAYOUT_SETTING_KEY` et désérialiser via `crate::layout::LayoutPreferences` (avec `.normalized()`, fallback `LayoutPreferences::default()`).
   - Lire `"ui_v2_activity_bar_v1"` (avec fallback par défaut `position: "bottom", activeDrawer: "studio", hiddenDrawers: [], showBadges: true`).
   - Remplacer la valeur par défaut de `"ui_density"` par `"standard"`.
2. Dans `build_dossiers_block(folder_id)` :
   - Résoudre le chemin exact du dossier canonique en utilisant le même résolveur que `src/dossiers.rs` / `src/project_root.rs` (ex. `crate::project_root::discover_canonical_project_root()` + `.join(folder_id)` ou l'accesseur canonique existant dans `crate::dossiers`) sans jamais créer ni modifier de fichier.

---

## Correctif 3 (HAUT — Frontière Human-Only UI, compteurs réels & complétude `desktop inspect`) — `src/ui_bridge/inspect.rs`

### Problèmes constatés
1. **Frontière d'autorité humaine falsifiée dans `build_human_gates()` :**
   `"ui_action_required"` sur `design_approval` indique `"Approuver le Design Board dans Studio → Frame Review ou via CLI"`, ce qui est faux et viole la Section 4 du Plan Directeur : seule l'interface humaine UI v2 peut approuver une planche Design (aucune commande CLI ne peut l'approuver).
2. **`open_comments_count` codé en dur à `0` dans `build_review_block()` :**
   Ne compte jamais les commentaires ouverts réels du `DesignBoard`.
3. **`image_clips` omis dans `clip_count` (`build_timeline_and_studio_blocks`) :**
   `clip_count` additionne `video_clips + audio_clips + text_clips + graphic_clips + quiz_clips`, en oubliant `comp.image_clips.len()`.
4. **Champs spécifiés manquants dans `handle_desktop_inspect` et `build_headless_inspect` :**
   - `window.shell_preferences` : ne fusionne pas les préférences SQLite (`appearance`, `density`, `browser_restore_tabs`, `editing_studio_compact_layout`) avec `ui_live.shell_preferences`.
   - `studio.skills` : absent (doit publier les compteurs de skills par section `text_motion`, `video_montage`, `audio`, `visual_research` via `load_skill_catalogs()` en lecture seule).
   - `studio.capcut_caption` : manque `linked_draft_id`, `link_status` et `capcut_title`.
   - `audio` : manque `buses_count`, `audio_clips_count`, `project_results_count` (et `project_results` en `--depth full`), et le domaine `"audio"` est totalement omis en mode headless.
   - `scripts` : omis en mode headless, et manque en `--depth full` la lecture pure Rust des derniers runs (`recent_runs_count`, `recent_runs` max 10 depuis `agent-script-runs/*.json`, toujours sans démarrer Node.js).

### Correction exacte
1. Corriger `"ui_action_required"` sur `design_approval` :
   `"Approuver la planche Design dans l'interface UI v2 (Studio → Frame sélectionnée ; action humaine uniquement, jamais par CLI)."`
2. Dans `build_review_block()` : calculer le vrai `open_comments_count` à partir des données réelles de `DesignStore` / `DesignBoard` (en lecture seule, sans hardcoder `0`).
3. Ajouter `+ comp.image_clips.len()` dans `clip_count`.
4. Compléter `window.shell_preferences`, `studio.skills`, `studio.capcut_caption`, `audio` (live + headless) et `scripts` (live + headless + `recent_runs` pure Rust en `--depth full`).

---

## Correctif 4 (HAUT — Modularité `inspect.rs` < 30 Ko, synchro `RuntimeContext` & tests complets)

### Problèmes constatés
1. **`src/ui_bridge/inspect.rs` mesure 34 498 octets**, dépassant le plafond strict **< 30 720 octets (30 Ko)** fixé en Section 1 et Section 7 de `LOT-C2-SPEC.md`.
2. **`src/agent_registry/mod.rs` (`runtime_context_from_bridge` & `enrich_context_with_composition`) :**
   - `runtime_context_from_bridge` ignore `context.ui_live_state.pointer("/timeline/composition_id")` et `session.active_draft_id`.
   - `enrich_context_with_composition` prend toujours `list.first()` au lieu de chercher d'abord `ctx.active_composition_id` quand il est déjà renseigné.
   - `enrich_context_with_project_and_services` ouvre `Database::open()` deux fois et évalue `browser_ready` en headless avec `crate::browser_cdp::status().is_ok()` même si aucune surface/cible CDP n'est effectivement active (vérifier le JSON renvoyé par `browser_cdp::status()` pour confirmer qu'une surface/cible est prête, sinon `false`).
3. **`src/agent_registry/tests.rs` (`registry_evaluates_all_nine_preconditions_truthfully`) :**
   Ne vérifie pas individuellement les 4 nouvelles préconditions (`LinkedCapcutDraft`, `BrowserReady`, `DriveConfigured`, `DesignApproved`) ni que `blocked_actions` contient une `remediation_command` non vide.
4. **`inspect.rs` (`ui_state_sync_feeds_desktop_inspect_and_live_snapshot`) :**
   Ne vérifie que `handle_desktop_inspect` et pas `build_live_heartbeat_state()` (`desktop status`).

### Correction exacte
1. Déplacer `#[cfg(test)] mod tests` hors de `src/ui_bridge/inspect.rs` vers `native/track-content-desktop/src/ui_bridge/inspect_tests.rs` (déclaré avec `#[cfg(test)] #[path = "inspect_tests.rs"] mod tests;` à la fin d'`inspect.rs`) et, si nécessaire après les ajouts du Correctif 3, factoriser les helpers de lecture de domaine pour que **`src/ui_bridge/inspect.rs` soit strictement inférieur à 30 720 octets** (cible ≤ 28 000 o). Enregistrer `src/ui_bridge/inspect.rs` dans `src/ui_bridge/parity_contract_tests.rs`.
2. Dans `src/agent_registry/mod.rs` :
   - Pré-remplir `ctx.active_composition_id` depuis `context.ui_live_state.pointer("/timeline/composition_id")` et `ctx.linked_capcut_draft` depuis `!session.active_draft_id.trim().is_empty()` (quand `project_override.is_none()`).
   - Dans `enrich_context_with_composition(ctx)`, chercher d'abord la composition correspondant à `ctx.active_composition_id` avant de retomber sur `list.first()`.
   - N'ouvrir `Database::open()` qu'une seule fois dans `enrich_context_with_project_and_services`, et vérifier concrètement la présence d'une surface/cible prête dans `crate::browser_cdp::status()`.
3. Dans `src/agent_registry/tests.rs` : renforcer `registry_evaluates_all_nine_preconditions_truthfully` pour tester chaque précondition individuellement (`false` -> bloqué avec `unmet_preconditions` contenant son nom et `remediation_command` non vide ; `true` -> débloqué) :
   - `LinkedCapcutDraft` sur `live.studio_capcut_control` (avec `DesktopLive` + `ActiveProject`),
   - `BrowserReady` sur `cli.browser.cdp`,
   - `DriveConfigured` sur `cli.google_drive.plan`,
   - `DesignApproved` sur `cli.editing_studio.design.sync_composition` (avec `ActiveProject`).
4. Dans `src/ui_bridge/inspect_tests.rs` : vérifier aussi `build_live_heartbeat_state(...)` dans `ui_state_sync_feeds_desktop_inspect_and_live_snapshot` (via `UiBridgeServer::start_ephemeral()`).

---

## Correctif 5 (MOYEN — Famine debounce pendant lecture 60 fps & `work_area.track_ids`) — `resources/ui-v2/src/lib/uiStateSync.svelte.ts`

### Problèmes constatés
1. `scheduleUiStateSync()` fait un *debounce* pur (`clearTimeout` + `setTimeout(..., 150)` à chaque appel). Pendant la lecture vidéo (`studio.playing === true`), `studio.playheadUs` se met à jour à 60 Hz (~16 ms), ce qui annule et repousse le timer indéfiniment : **aucun `desktop.ui_state.sync` ne part pendant toute la lecture**, laissant `playing: false` et `playhead_us` figé dans `desktop status` / `desktop inspect` jusqu'à la pause.
2. `workArea.track_ids` convertit `null` (toutes les pistes) en `[]`, alors que `live-control.md` attend `track_ids` ou `null`.

### Correction exacte dans `native/track-content-desktop/resources/ui-v2/src/lib/uiStateSync.svelte.ts`
1. Remplacer `track_ids: [...(studio.workArea.trackIds ?? [])]` par :
   `track_ids: studio.workArea.trackIds ? [...studio.workArea.trackIds] : null`.
2. Passer d'un *debounce* pur à un **throttle trailing 150 ms** (avec conservation du dernier payload en mémoire, sans annuler un timer déjà armé) :
   ```ts
   let lastSentJson = '';
   let pendingTimer: number | null = null;
   let pendingPayload: ReturnType<typeof buildUiLiveStatePayload> | null = null;
   let pendingSerialized = '';

   export function scheduleUiStateSync(): () => void {
     if (app.connection !== 'online') {
       return () => undefined;
     }
     const payload = buildUiLiveStatePayload();
     const serialized = JSON.stringify(payload);
     if (serialized === lastSentJson) {
       return () => undefined;
     }
     pendingPayload = payload;
     pendingSerialized = serialized;
     if (pendingTimer === null) {
       pendingTimer = window.setTimeout(() => {
         pendingTimer = null;
         if (!pendingPayload || pendingSerialized === lastSentJson) return;
         lastSentJson = pendingSerialized;
         const toSend = pendingPayload;
         pendingPayload = null;
         bridge.call('desktop.ui_state.sync', toSend).catch(() => undefined);
       }, 150);
     }
     return () => undefined;
   }
   ```
   Et exposer `export function disposeUiStateSync(): void` appelé dans le nettoyage `return () => { ... }` de `onMount` dans `App.svelte` (afin de ne pas tuer le timer entre deux ticks réactifs du `$effect` à 60 fps !).
3. Vérifier que `uiStateSync.svelte.ts` reste strictement `< 6 144 o` et que `studio.svelte.ts` et `state.svelte.ts` restent **intouchés**.

---

## 6. Portes de Revalidation Séquentielles Obligatoires (TOUTES à code retour 0)

1. Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` restent **intouchés**.
2. Vérifier les tailles exactes en octets :
   - `src/ui_bridge/inspect.rs` **< 30 720 o** (strictement !),
   - `resources/ui-v2/src/lib/uiStateSync.svelte.ts` **< 6 144 o**,
   - `src/agent_cli.rs` **< 69 632 o**,
   - 0 fichier UI v2 > 46 080 o, 0 fichier `.rs` > 204 800 o.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (0 error)**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré)**.
5. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**.
6. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]`)**.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**.
8. Smoke tests CLI réels (tous **code 0**) :
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact desktop inspect --depth full`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact settings show`
9. Ajouter la section `## 4. Revalidation post-audit C2` dans `native/track-content-desktop/docs/agent-control-evolution/LOT-C2-REPORT.md` avec toutes les tailles exactes en octets (dont `inspect.rs` < 30 720 o) et les sorties exactes des portes ci-dessus.
