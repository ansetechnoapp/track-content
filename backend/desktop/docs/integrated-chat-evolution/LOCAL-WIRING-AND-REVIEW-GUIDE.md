# Guide de Raccordement Final & Revue de Code Locale — Lots 1 à 4

- **Date :** 2026-12-28
- **Bundles déjà appliqués sur disque :**
  - `tc_v1.217.0_lot1_ssot_visuals_and_copilot_cohabitation.zip` (Lot 1 — 9 SSOT + 10 visuels + cohabitation `Inspecteur ⇄ Copilote`)
  - `tc_v1.218.0_lot2_local_chat_backend_and_cli.zip` (Lot 2 — `local_chat/`, `ui_bridge/local_chat.rs`, `agent_cli/chat.rs`, `catalog_cli_chat.rs`, gardes & crates)
  - `tc_v1.219.0_lots3_and_4_drag_bus_mockups_and_chat_ui_v1.zip` (Lots 3 & 4 — `dragEntity.ts`, Maquettes PNG `1360×860`, `localChat.svelte.ts`, `WorkPanelChatView.svelte`, `ChatModelPicker.svelte`, `LocalAgentSubscriptionsCard.svelte`, `local-chat.css`, `WorkPanel.svelte`, `CopilotFloatingPill.svelte`, `PreviewRetouchAsk.svelte`, `TimelineShareBar.svelte`)
  - `tc_v1.220.0_final_wiring_and_audit_hardening.zip` (Auto-audit Cloud + raccords frontend `App.svelte` `Ctrl+Maj+J`, `SettingsConnectionsTab.svelte`, `TimelineContextMenu.svelte`, `timelineDrag.ts` pont pointeur `<canvas>` à 0 octet dans `StudioTimelineStrip.svelte`, `dragEntity.ts` file de démarrage à froid, `runner.rs` RAII `TempFileGuard` & `codex resume`, `ChatModelPicker.svelte` clic extérieur, `CopilotFloatingPill.svelte` + `WorkPanelChatView.svelte` ghost propre).

---

## 1. Les 7 Micro-Raccords Chirurgicaux Restants (fichiers volumineux non écrasés en entier)

Applique exactement ces 7 raccords de 3 à 10 lignes chacun (ne modifie JAMAIS `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `StudioTimelineStrip.svelte`, ni `TextAudioTimeline.svelte`) :

### Raccord 1 — `backend/desktop/src/ui_bridge/mod.rs`
1. Dans les `pub mod ...;` en haut (après `pub mod inspect;`), ajouter :
   ```rust
   pub mod local_chat;
   ```
2. Dans `impl Drop for UiBridgeServer`, juste après `self.shutdown.store(true, Ordering::Release);`, ajouter :
   ```rust
   self.context.chat_manager.cancel_all();
   ```

### Raccord 2 — `backend/desktop/src/ui_bridge/handlers.rs`
1. Dans `pub struct BridgeContext`, ajouter :
   ```rust
   pub chat_manager: Arc<crate::local_chat::runner::ChatManager>,
   ```
2. Dans `BridgeContext::build(...)`, initialiser :
   ```rust
   chat_manager: Arc::new(crate::local_chat::runner::ChatManager::new()),
   ```
3. Dans `pub fn dispatch(...)` (dans le `match method`), ajouter :
   ```rust
   m if m.starts_with("chat.") => {
       let pid = resolve_pid(&request.params);
       super::local_chat::dispatch(m, &pid, &request.params, context)
   }
   ```

### Raccord 3 — `backend/desktop/src/agent_cli/mod.rs`
1. En haut avec les `mod ...;` (après `mod channel_plan;`), ajouter :
   ```rust
   mod chat;
   ```
2. Tout au début de `fn dispatch(args: &[String], host: &dyn DesktopCommandHost) -> Result<(), String>`, ajouter :
   ```rust
   crate::local_chat::guard::assert_cli_allowed_in_chat_mode(args)?;
   ```
3. Dans le `match args` de `dispatch`, ajouter :
   ```rust
   [command, rest @ ..] if command == "chat" => chat::handle_chat_cli(rest),
   ```
4. Dans `print_help()`, ajouter la ligne :
   ```text
   chat status|models [--refresh]|threads [--project-id <id>]|send --prompt <texte> ...|cancel --thread-id <id>\n\
   ```

### Raccord 4 — `backend/desktop/schemas/ui-rpc-methods.v1.json`
Ajouter les **11 méthodes `chat.*`** en ordre alphabétique (entre `channel_plan.summary` et `connections.guide`) :
```json
    {"method":"chat.cancel","params":["threadId","thread_id"],"gate":null},
    {"method":"chat.models.favorite","params":["favorite","modelId","model_id","providerId","provider_id"],"gate":null},
    {"method":"chat.models.list","params":[],"gate":null},
    {"method":"chat.models.refresh","params":[],"gate":null},
    {"method":"chat.send","params":["effort","entities","mode","modelId","model_id","projectId","project_id","prompt","providerId","provider_id","studioContext","studio_context","threadId","thread_id"],"gate":null},
    {"method":"chat.status","params":[],"gate":null},
    {"method":"chat.threads.create","params":["effort","mode","modelId","model_id","projectId","project_id","providerId","provider_id","title"],"gate":null},
    {"method":"chat.threads.delete","params":["threadId","thread_id"],"gate":"irreversible"},
    {"method":"chat.threads.get","params":["threadId","thread_id"],"gate":null},
    {"method":"chat.threads.list","params":["projectId","project_id"],"gate":null},
    {"method":"chat.threads.save_draft","params":["draftEntities","draftText","draft_entities","draft_text","threadId","thread_id"],"gate":null},
```

### Raccord 5 — `backend/desktop/src/editing_studio/motion_craft_unpack.rs` (Lot 1 polish)
Dans `push_text(...)` (~ligne 150), remplacer `let track_id = allocate_free_track(comp, "Motion · Texte", start_us, duration_us, true);` par :
```rust
    let snippet: String = text
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(10)
        .collect();
    let track_label = if snippet.is_empty() {
        "MC · Texte".to_owned()
    } else {
        format!("MC · {snippet}")
    };
    let track_id = allocate_free_track(comp, &track_label, start_us, duration_us, true);
```

### Raccord 6 — `backend/desktop/src/ui_bridge/parity_contract_tests.rs`
1. Dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`, ajouter les 15 nouveaux modules :
   `"src/local_chat/mod.rs"`, `"src/local_chat/process_group.rs"`, `"src/local_chat/guard.rs"`, `"src/local_chat/providers.rs"`, `"src/local_chat/store.rs"`, `"src/local_chat/runner.rs"`, `"src/ui_bridge/local_chat.rs"`, `"src/agent_cli/chat.rs"`, `"src/agent_registry/catalog_cli_chat.rs"`, `"ui/src/lib/dragEntity.ts"`, `"ui/src/lib/localChat.svelte.ts"`, `"ui/src/styles/local-chat.css"`, `"ui/src/components/chat/ChatModelPicker.svelte"`, `"ui/src/components/chat/WorkPanelChatView.svelte"`, `"ui/src/components/screens/settings/LocalAgentSubscriptionsCard.svelte"`.
2. Dans `perf3_canvas_timelines_and_video_review_budgets`, ajouter l'assertion que `ui/src/styles/local-chat.css` ne contient ni `#` ni `rgba(`.

### Raccord 7 — `frontend/desktop-ui/src/components/studio/visuals/StudioVisualsView.svelte` & `TabMedia.svelte`
1. Dans `StudioVisualsView.svelte` : importer `MediaHoverScrubThumb` (`../MediaHoverScrubThumb.svelte`) + `createDragEntity, setDragEntity` (`../../../lib/dragEntity`), remplacer les 2 `<video src={thumbUrl} muted preload="metadata" draggable="false"></video>` dans `.candidate-thumb` par `<MediaHoverScrubThumb path={clip.localPath} durationUs={clip.durationUs} alt={clip.name} />` (resp. `candidateMediaPath(candidate)`), et appeler `setDragEntity` dans le `ondragstart` des cartes candidats.
2. Dans `TabMedia.svelte` : importer `createDragEntity, setDragEntity` (`../../lib/dragEntity`), ajouter `name?: string` à `startDragMedia`, appeler `setDragEntity(event.dataTransfer, createDragEntity({ kind: 'media_asset', id: payload.assetId ?? payload.sourcePath ?? 'media', label: payload.name ?? 'Média', path: payload.sourcePath }))` en parallèle de `application/x-tc-media`, et passer `name` aux 5 appels `startDragMedia`.

---

## 2. Revue de Code Complète, Corrections de Bugs & Portes Obligatoires

Une fois ces 7 micro-raccords posés :
1. **Chasse aux bugs & erreurs :** compile et teste tout (`pnpm check`, `pnpm build`, `cargo clippy --workspace --bins --tests -- -D warnings`, `cargo test --workspace`). Corrige chaque erreur de compilation, warning Clippy, erreur `svelte-check`, test cassé ou bug fonctionnel repéré à la lecture du diff.
2. **Invariants absolus à vérifier :**
   - **0 octet modifié** sur `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `scripts/bridge-watch.ps1`, `StudioTimelineStrip.svelte` (`< 24 576 o`), `TextAudioTimeline.svelte` (`< 12 288 o`).
   - **0** `#[allow(dead_code)]`, **0** `std::process::Command::new`, **0** `#` hex / `rgba(` dans `local-chat.css`.
   - **0 commit Git** (laisse l'arbre prêt pour l'audit Cloud).
3. **Exécuter séquentiellement jusqu'à PASS 100 % :**
   - `pnpm --dir frontend/desktop-ui check && pnpm --dir frontend/desktop-ui build`
   - `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --workspace`
   - `pwsh -NoProfile -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1` (**6/6 PASS, FAIL: 0, WARN: 0**)
   - Test CLI réel : `track-content-desktop --compact chat status` et `track-content-desktop --compact chat threads` (vérifier la détection `claude_code`, `codex_cli`, `antigravity_cli` `agy.exe` et `0` fenêtre console).
4. **Rapport obligatoire :** écrire `backend/desktop/docs/integrated-chat-evolution/INTEGRATED-CHAT-ALL-LOTS-REPORT.md` avec :
   - les 7 raccords appliqués,
   - chaque bug/erreur trouvé et corrigé lors de ta revue (`fichier:ligne`),
   - tableau des tailles en octets des fichiers touchés,
   - résultats exacts des 6 portes `Invoke-MaintenanceGate.ps1` et la sortie JSON de `chat status`.
