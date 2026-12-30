# Plan Directeur Définitif — Usine Autonome Multi-Chaînes (Lots 0 → 4)

- **Date :** 2026-12-30
- **Socle vérifié :** `main` @ `50bf56f3` (post-audit croisé Cloud ↔ Local : `ORCHESTRATOR-MEMORY-LOCAL-AUDIT.md`, `AUTONOMOUS-FACTORY-CLOUD-BRIEF.md`, `AUTONOMOUS-FACTORY-LOCAL-OPINION.md`)
- **Objectif produit :** doter Track Content Desktop d'un **Superviseur Rust événementiel** (0 polling, 0 token au repos), d'un **moteur d'orchestration CLI éphémère** piloté par les 19 étapes compilées d'`active_planner`, d'une **Mémoire Hybride SQLite** isolée (`memory_index.db`, sans Obsidian) et d'une UX **Mission Control « Calm Control »** dans UI v2.
- **Capacité réaliste calibrée sur ce poste Windows (`i5-8365U` 4C/8T 15 W, `~8,7 Gio` RAM nets, `150 Gio` libres `C:`, quota YouTube API `10 000 u./j`):**
  - **Palier 1 (Rodage) :** `1–2` vidéos × 20 min/jour sur 1–2 chaînes.
  - **Palier 2 (Croisière) :** `3–5` vidéos × 20 min/jour soutenable 7j/7 (pic 24 h : `6–8`), avec architecture prête à scaler à `10+/jour` sur poste fixe dédié.

---

## 1. Les 6 Lois de Fer & 3 Anti-Priorités (Non Négociables)

### Lois de Fer
1. **Scope explicite sans état global UI :** un worker autonome passe `ExecutionScope::AutonomousWorker` (`TC_EXECUTION_SCOPE`), respecte strictement `workspace.session_locked` (PIN), ne lit ni ne modifie jamais la chaîne ou le projet actif de l'interface.
2. **Assainissement SQLite (Lot 0) avant l'Orchestrateur (Lot 1) :** `busy_timeout = 10 s` unifié, `WAL` + `NORMAL` sur toutes les bases, migration avec données de `track-content.sqlite` (`1,11 Mio`) via `ATTACH DATABASE`, transitions atomiques `TransactionBehavior::Immediate`, 0 polling au repos (Rust + Svelte).
3. **Kanban à WIP borné + priorité Fin de chaîne :** `llm_agent` max `2`, `WIP` max `2–3` projets, priorité `delivery > assembly > visuals > audio > script > ideation`.
4. **Triple bouclier Quotas & Infra :** réserve humaine `15 %` (seuil autonome `85 %` 5 h / `90 %` 7 j évalué sur `ModelGroupQuotaSnapshot`), mode Canary (`concurrency = 1`) si sonde inconnue/à froid, Circuit Breakers globaux (CLI + YouTube `10 000 u./j` + Gemini `300 req/j` + CEF), récupération crash `effect_indeterminate` + idempotence YouTube.
5. **Hygiène Machine continue :** Win32 Job Object (`ProcessGroup`) commun dans `tc-core`, baux vivants reliés à `CefIdleReaper` & `WebViewMemoryGuard`, Disk Guard `25 Go`, maintenance étendue aux bases satellites, exécution usine sur binaire stagé hors `target/`.
6. **Mémoire sous SSOT reconstructible & diversité :** `memory_index.db` isolée (Phase 1 FTS5 BM25 4 collections SSOT → Phase 2 Cloudflare `@cf/baai/bge-m3` `100 Neurons/j` + RRF Rust pur + `verified-facts.jsonl`), cooldown `media_sha256` 30 j (et formules uniquement si `>= 5` variantes actives).

### 3 Anti-Priorités Fermes
1. **Jamais** de 6 personas/bus inter-agents ni d'écriture des runs autonomes dans `local_chat.db`.
2. **Jamais** d'embeddings (HTTP/Python/ONNX) ni de table `verified_facts` sans SSOT avant validation Lot 2A + Lot 3A FTS5 pur.
3. **Jamais** de `llm_agent = 3`, `WIP > 3` ni d'exécution de l'usine depuis `target\debug\` avant validation Palier 1 sur binaire stagé.

---

## 2. Feuille de Route Exécutée en Mode `code-only` (Lots 0 → 4)

| Lot | Périmètre livré | Fichiers clés |
|---|---|---|
| **Lot 0** | Socle `tc-core` (`sqlite_pragmas`, `text_normalize`, `process_control`, `execution_scope`), hygiène SQLite 7 bases, migration `track-content.sqlite` -> `track-content.db` via `ATTACH DATABASE`, verrou `locks/dossiers` dans `native_create.rs`, atomicité `active_planner/store_ops.rs`, `current_step_readonly`, `ExecutionScope` sans mutation UI. | `crates/tc-core/src/*.rs`, `frame_studio/store.rs`, `native_create.rs`, `active_planner/store*.rs`, `autopilot/store.rs`, `channel_plan/launch.rs`, `agent_runtime/store.rs`, `workspace_leases/*.rs` |
| **Lot 1** | Table `dispatch_jobs`, `src/dispatch_supervisor/` (`Condvar` + `cli_notify`, 0 polling Rust & Svelte, reprise crash `effect_indeterminate`, Option B + grâce 5 s), suppression `resource-supervisor.mjs` dans `worker.rs`, baux vivants `CefIdleReaper`/`WebViewMemoryGuard`, Disk Guard `25 Go`, rétention satellites `maintenance.rs`, **Kill-Switch UI (`Actif / Drain / Pause`)**. | `src/dispatch_supervisor/*.rs`, `src/worker.rs`, `src/agent_runtime/actor.rs`, `src/ui_v2/cef_idle_reaper.rs`, `src/ui_v2/webview_memory_guard.rs`, `src/ui_bridge/dispatch.rs`, `lib/factorySupervisor.svelte.ts`, `TitlebarFactoryPill.svelte` |
| **Lot 2A** | Runner CLI éphémère (`run_ephemeral_cli_mission`) isolé de `local_chat.db` + `step_timeout`/`idle_timeout` + sandbox `--add-dir`, table `19 étapes -> Tier 0/1/2` (escalade `attempt == 2`), Porte B Storyboard, Quota Gate par `model_group` + mode Canary + Circuit Breakers. | `src/dispatch_supervisor/ephemeral_cli.rs`, `step_profiles.rs`, `quota_gate.rs`, `circuit_breaker.rs` |
| **Lot 2B** | Multi-chaînes (`llm_agent = 2`, `WIP = 2–3`), réservoir `approved` + `daily_launch_cap` + auto-proposition `< 3`, préemption douce `human_ui`, idempotence `youtube_upload.rs` (`Location` + `external_video_id` avant lien) + budget YouTube `10 000 u./j` + repli Edge TTS. | `src/dispatch_supervisor/factory_planner.rs`, `src/channel_publish/youtube_upload.rs`, `src/channel_plan/launch.rs` |
| **Lot 3A** | Base isolée `memory_index.db`, `src/memory_index/` (FTS5 BM25 `unicode61 remove_diacritics 2`, incrémental `content_sha256`, 4 collections SSOT, cooldown `media_sha256` 30 j, remplacement `intelli_search.rs`, CLI `memory search|rebuild|status`, RPC `memory.*`). | `src/memory_index/{mod,store,indexer,query,tests}.rs`, `src/editing_studio/intelli_search.rs`, `src/ui_bridge/memory.rs` |
| **Lot 3B** | Embeddings HTTP 0 € Cloudflare `@cf/baai/bge-m3` (`100 Neurons/j` max) + `memory_vectors` `(model_id, dim)` + scan cosinus/RRF Rust pur (repli silencieux FTS5) + SSOT `verified-facts.jsonl`. | `src/memory_index/embeddings.rs`, `src/memory_index/verified_facts.rs` |
| **Lot 4** | Mission Control UI v2 complet (`JobsTrayPopover`, `HomeScreen` vue Usine, `GovernanceScreen` portée Toutes les chaînes, `WorkPanelConflictBanner`, `TabMediaCrossSearch`, `ChannelMemoryDrawer`), 100 % `tokens.css`, conformité Gate 2 (`< 45 Ko` UI, `< 200 Ko` Rust), `ui-rpc-methods.v1.json` + `LOCAL-EXECUTION-RUNBOOK.md`. | `frontend/desktop-ui/src/components/**`, `frontend/desktop-ui/src/lib/factorySupervisor.svelte.ts`, `memorySearch.svelte.ts` |
