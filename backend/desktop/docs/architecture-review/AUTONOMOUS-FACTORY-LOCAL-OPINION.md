# Contre-Analyse Critique Locale — Usine Autonome Multi-Chaînes

- **Date :** 2026-12-30
- **Base :** `main` @ `f0f53ce0` + doc `50bf56f3` (`AUTONOMOUS-FACTORY-CLOUD-BRIEF.md`) ; `ORCHESTRATOR-MEMORY-LOCAL-AUDIT.md` intact, **0 fichier existant modifié**, 0 build `cargo`/`pnpm`, 0 test, 0 commit, 0 secret `[lu]`.
- **Profil SQLite réel** (`%USERPROFILE%\.track-content\TrackContent\Desktop`, tailles seules) `[lu]` : `track-content.db` (`26,71 Mio`), `workspace_leases.db` (`8,51 Mio`), **`track-content.sqlite` (`1 163 264 o` / `1,11 Mio` — données présentes !)**, `voice_studio.db` (`114 Ko`), `local_chat.db` (`90 Ko`), `assisted_generation.db` (`28 Ko`).
- **Preuves :** `[lu]` = vérifié (`fichier:ligne` ou relevé système) · `[déduit]` = calcul/estimation dérivés des faits lus.

---

## 0. Verdict global franc (Accord / Désaccord / Réalisme 10×20 min/j sur ce PC)

**J'approuve la colonne vertébrale technique du Cloud, mais je contredis 4 hypothèses structurantes.**

- **Accords forts :** rejet d'Obsidian (**D1**), `dispatch_jobs` dans `track-content.db` après Lot 0 SQLite (**D2**), superviseur Rust `Condvar` + `cli_notify` sans `resource-supervisor.mjs` (**D3**), baux `CefIdleReaper`/`WebViewMemoryGuard` (**D4**), reprise au boot + grâce 5 s (**D5**), préemption `human_ui` 0 token (**D6**), réservoir `approved` + `daily_launch_cap` (**D7**), Porte B Storyboard avant montage 30 fps (**D12**), et `memory_index.db` isolée FTS5 BM25 → HTTP 0 € (**D13**).
- **4 désaccords francs :**
  1. **10+ vidéos × 20+ min/j sur ce PC à 0 € : IRRÉALISTE en régime soutenu 7j/7.** Avec `i5-8365U` (4C/8T 15 W, UHD 620, **`12,71 Gio` RAM libre** soit **~8,7 Gio nets** après la garde `4 096 Mio`, `150,35 Gio` libres sur `C:`) `[lu]`, plus le **plafond caché YouTube Data API v3 = 4 uploads/j** sur l'unique client GCP global, le **vrai plafond soutenable 7j/7 est 3–5 vidéos × 20 min/j** (pic 24 h : 6–8) `[déduit]`.
  2. **Rejet des 6 rôles d'agents (D9) :** duplique les **19 étapes / 7 phases déjà compilées** (`niche_forge/compiler.rs:34-191`) et servies en `MissionPacket <= 6 Ko` (`active_planner/mission.rs:19-156`) `[lu]`. Un **runner unique** + table `19 étapes -> { Tier0_Rust, Tier1_Fast, Tier2_Strong }` avec escalade `attempt == 2` est 3× plus simple `[déduit]`.
  3. **Quota Gate 85 % inapplicable tel quel (D11) & `verified_facts` sans SSOT (D14) :** `allow_claude_oauth_probe = false` (`local_chat/usage.rs:107-118`), Codex `unavailable` à froid (`usage.rs:849-856`), Antigravity écrase `top_primary` par `"gemini"` (`usage_probes.rs:394-410`), et **aucune SSOT `verified_facts` n'existe** `[lu]`.
  4. **Ordonnancement risqué :** repousser le Kill-Switch UI au Lot 4 laisse le Lot 2 sans frein manuel, et tourner l'usine depuis `target\debug\track-content-desktop.exe` verrouille Auto-Bridge (`LNK1104`).

---

## 1. Analyse capacitaire réelle du poste Windows & vrais goulots

### 1.1 Matériel et binaires observés `[lu]`

- **CPU / GPU :** `Intel(R) Core(TM) i5-8365U @ 1.60GHz` (`4` cœurs / `8` threads, 15 W ULV) + `Intel(R) UHD Graphics 620 (1 GB)` (Quick Sync `h264_qsv` dispo, 0 GPU dédié, `memory/agents/07-logiciel-de-bureau.md:126`).
- **RAM :** `31,73 Gio` installés, **`12,71 Gio` libres** → moins `TRACK_RESOURCE_MIN_FREE_MIB = 4 096 Mio` (`memory/agents/02-budget-automatisation.md:83`) = **~8,7 Gio nets**. Trois CLI simultanés (~330–410 Mo binaire chacun + sous-processus) + CEF (~1 Go) + WebView2 + FFmpeg provoqueraient du swap → **`llm_agent` max 2 slots** `[déduit]`.
- **Disque :** `C:` `150,35 Gio` libres (`802,01` utilisés), `G:` `142,83 Gio`, `D:` `33,81 Gio`, `F:` `33,99 Gio`.
- **Binaires CLI présents (0 secret vérifié) :** `C:\Users\kevin\.local\bin\claude.exe` (`328,5 Mo`, `2026-12-24`), `C:\Users\kevin\AppData\Local\Programs\OpenAI\Codex\bin\codex.exe` (`412,4 Mo`, `2026-12-23`), `C:\Users\kevin\AppData\Local\agy\bin\agy.exe` (`334,7 Mo`, `2026-12-29`, hors `PATH` mais élu par `local_chat/providers.rs:208-227`). `ffmpeg`, `ffprobe`, `node`, `pnpm` présents.

### 1.2 Les 6 goulots réels sur 24 h (vidéos 20+ min)

| Goulot | Preuve / calcul | Plafond réel |
|---|---|---|
| **1. `media_heavy` (1/1)** | Export `native-unified-1` (`native_export/mod.rs:1-130`) = **4,0–5,5 min** *LiveScenes cuites* (`EXPORT-ENGINE-LONG-TERM-LOCAL-OPINION.md:203`). + cuisson `LiveScene` 30 fps (6–12 min) + proxies/loudnorm 2-passes/planches PNG Porte B (5–9 min) = **16–28 min/vidéo** (**25–38 min** avec 1 retouche) `[déduit]`. | **4,2–6,3 h** CPU/QSV continu pour 10 vidéos (throttling 15 W) |
| **2. Quotas CLI (5 h + 7 j)** | 1 vidéo 20 min (~3 200 mots FR, ~300 beats, ~180 plans Porte A) = **14–19 micro-sessions CLI** (150–220/j pour 10). Le plafond **`WINDOW_7D_MS`** (`usage.rs:31`) sature avant 5 h `[déduit]`. | **3–5 vidéos/j** soutenable 7j/7 |
| **3. YouTube Data API v3** | **`channel_publish/oauth.rs:62-75` : un seul `api_v3_client_id` global**. `youtube_upload.rs:20-25,64,224,268` = `1 600` (`videos.insert`) + `50` (`thumbnails.set`) + `400` (`captions.insert`) = **2 050 u./vidéo** `[lu]` sur `10 000 u./j` Google. | **4 uploads complets/j** toutes chaînes confondues (`403` à la 5e) |
| **4. TTS & Vidéo IA 0 €** | `voice_studio/mod.rs:27-35` (`1 800`/`1 200` car., pacing `4 500 ms`) : 20 min FR (~19 500 car.) = **11–18 req Gemini TTS/vidéo** sur **la même clé Free Tier** que `cloud_stt` (`cloud_stt/keyring.rs:163-171`, `GEMINI_REQUESTS_PER_DAY = 300`, `cloud_stt/quota.rs:16`) `[lu]`. Flow en pause `15h–18h WAT` (`ai_video_pool/quota.rs:1-79`). | **3–4/j en Gemini TTS** ; repli auto Edge TTS (`voice_studio/mod.rs:5,39`) |
| **5. Disque `C:`** | `150,35 Gio` libres `[lu]`. À **2,5–4,5 Go/vidéo**, 10/j = **25–45 Go/j** `[déduit]`. | Saturation dès **J+3 / J+5** (pas J+10) → Disk Guard **`25 Go`** |
| **6. Revue humaine** | 6–9 min/vidéo (sujet, hook 0–30 s, miniature, 1/5 revue complète) `[déduit]`. | **60–90 min/j** à 10/j |

---

## 2. Scope explicite multi-chaînes (`channel_not_active` / `project_scope_mismatch`) & risques d'isolation

### 2.1 Couplages au curseur UI global `[lu]`

1. **`channel_plan/launch.rs:81-93,193-195` :** bloque `channel_not_active` *et* **écrit inconditionnellement `set_setting_text("active_project_id", &project_id)`** (`ui_bridge/channel_plan.rs:154` mute aussi `session.active_project_id`). Retirer seulement la garde ligne 88 ferait sauter le projet ouvert dans le Studio humain.
2. **`ActivePlannerStore::active_context(&self)` (`active_planner/store.rs:223-230`) :** lit toujours `active_channel` → `project_scope_mismatch` (`store.rs:265`, `project_skills.rs:335`) sur 18+ méthodes (`mission.rs:23`, `plan_init.rs:36`, `plan_evolution.rs:147,315,441`, `store_ops.rs:101,430,618,818`, `review_batch.rs:137`, `review_policy.rs:153,205`, `skill_resolver.rs:74`, `store.rs:512,608,639,668`).
3. **`AutopilotStore` (`autopilot/store.rs:144`) :** 9 appels passent `None` en dur (`store.rs:188,276,395,420,571` ; `store_decisions.rs:95,155,229,327`) → `project_scope_mismatch` ligne 599 (`sync_stage_from_planner`).
4. **Filtre mono-compte :** `channel_plan/store.rs:203-218`, `niche_forge/store.rs:219`, `creators_radar/store.rs:332`, `capability_lab/store.rs:168` rejettent les chaînes hors `summary.active_account`.

### 2.2 Les 4 risques cachés d'isolation / sécurité `[lu]`

1. **Verrou PIN `workspace.session_locked` :** `workspace_hub/store.rs:32,574`, `active_planner/store.rs:232`, `channel_publish/youtube_upload.rs:34`. Interdit à contourner → passer en `waiting_account_unlock`.
2. **Course sur `project/Index.md` (`project_coordinator/native_create.rs:58-127`) :** crée `project/<folder_id>` et réécrit `Index.md` **sans verrou `locks/dossiers`** (`07-logiciel-de-bureau.md:107`) ni garde worktree principal (`02-budget-automatisation.md:45`).
3. **Téléchargements CEF liés à `self.active_project_id` :** `workspace_hub/mod.rs:172` isole `cef_session_id`, mais `sites/flow_browser/native_downloads.rs:536,1275-1278` et `project_binding.rs:35,71-77` routent via le `active_project_id` global UI. Il faut un `bound_project_id` explicite par `target_id`/job.
4. **Replis implicites UI :** `agent_cli/editing_studio/{audio_captions.rs:45, catalog.rs:34, subject_reframe.rs:32, supervision.rs:33, timeline_assets.rs:942, visual_fx.rs:30}`, `agent_registry/mod.rs:415-421`, `voice_studio/pipeline.rs:20`, `workspace_leases/guard.rs:233-244`, `ui_bridge/drive.rs:62-95`.

**Solution propre :** `ExecutionScope { account_id, channel_id, project_id, origin: HumanUi | AutonomousWorker }`. Sans scope explicite, garder le chemin actuel (**tests `project_scope_mismatch` intacts** : `active_planner/tests.rs:761,842`, `project_skills_tests.rs:249-284`, `autopilot/tests.rs:233`, `channel_plan/tests.rs:401`) `[lu]`. Avec `AutonomousWorker` (et env `TC_EXECUTION_SCOPE`), vérifier `workspace_channel_projects` (`workspace_hub/store.rs:198`), ne **jamais** muter le curseur UI, et refuser fail-closed toute mutation CLI sans `--project-id` `[déduit]`.

---

## 3. Architecture sous-agents (`local_chat/runner.rs`), 6 rôles vs simplification par phase

- **Séparation d'avec `local_chat.db` `[lu]` :** ne pas passer par `ChatManager::start_turn` (`runner.rs:131-277`, qui écrit `chat_threads` et émet `chat.stream.delta` à 35 ms `l. 33,1360-1398`). Extraire `run_ephemeral_cli_mission()` autour de `build_provider_command` (`l. 504-634`), `ChatProcessGroup` (`process_group.rs:20-76`, Win32 Job Object `KILL_ON_JOB_CLOSE`), `read_bounded_line` (`256 KiB`, `l. 802`) et `parse_stream_json_line` (`l. 649`).
- **Flags réels (`runner.rs:513-633`) `[lu]` :** Claude `-p --output-format stream-json --permission-prompts none --permission-mode acceptEdits --allowedTools Read,Glob,Grep,Edit,Write,Bash` (stdin) · Codex `exec --json -C <cwd> -s workspace-write -c approval_policy="never" -` (stdin) · Antigravity `-p <prompt|TempFileGuard_si_>8Ko> --output-format stream-json --mode auto --sandbox` (`l. 1153-1174`).
- **4 correctifs obligatoires :** (1) ajouter `step_timeout` (8/15 min) + `idle_timeout` (180 s) absents d'`execute_provider_turn` (`l. 1267,1401`) ; (2) ouvrir la sandbox Windows (`codex -s workspace-write`, `agy --sandbox`) vers `%USERPROFILE%\.track-content\TrackContent\Desktop` et `TRACK_CONTENT_MEDIA_ROOT` (`--add-dir` / `writable_roots`) ; (3) injecter `TC_AGENT_OWNER_ID`, `TRACK_CONTENT_RESOURCE_LEASE` (`scheduler.rs:58-77`) et `TC_EXECUTION_SCOPE` ; (4) valider la fin d'étape par `StepReceiptRecord` / `status == "done"` en SQLite (`active_planner/mod.rs:56`, `mission.rs:146-150`), jamais par parsing de prose stdout.
- **Rejet des 6 rôles (D9) :** `niche_forge/compiler.rs:34-191` compile déjà 19 `STEP_SEEDS` / 7 phases + `MissionPacket <= 6 Ko` (`mission.rs:84-156`) `[lu]`. Une table `StepExecutionProfile(step_key -> { tier, lane, lease_scope, timeout_sec })` + escalade `Tier1_Fast -> Tier2_Strong` sur `attempt == 2` remplace les 6 rôles avec 3× moins de code `[déduit]`.

---

## 4. Quotas 85 % / 15 %, sondes réelles `usage.rs` & Circuit Breakers

Les sondes actuelles **ne supportent pas un seuil dur `85 %` naïf** `[lu]` :

| Fournisseur | Fait vérifié | Conséquence si seuil `85 %` naïf |
|---|---|---|
| **Claude Code** | `allow_claude_oauth_probe = false` (`usage.rs:107-118`) → `local_estimated` sans `%` ni `resets_at_ms` (`usage.rs:841-846`). Sonde OAuth opt-in cooldown 5 min (`usage.rs:32`, `usage_probes.rs:251-311`). | Aveugle par défaut ; échec si `expiresAt <= now` (`usage_probes.rs:262-267`). |
| **Codex CLI** | `scan_codex_uncompressed_rate_limits` (`usage_probes.rs:647-686`) lit les `.jsonl` non compressés. À froid : `unavailable` (`usage.rs:828-856`). | **Deadlock permanent** si `used_percent.is_none()` bloque le 1er tour ! |
| **Antigravity** | `parse_agy_usage_json` (`usage_probes.rs:333-427`) écrase `top_primary` par le groupe `"gemini"` (`l. 394-401`). Timeout 25 s, TTL 10 min (`l. 27-28`). | Un bucket `"gemini"` plein bloque à tort `"claude"` ; TTL trop large. |

**Contrat Quota Gate corrigé :** tester `85 % (5 h) / 90 % (7 j)` sur le **`ModelGroupQuotaSnapshot` exact du `model_id`** (`resets_at_ms > now`) ; en `unavailable`/`local_estimated`, passer en **mode Canary (`concurrency = 1` + plafond local `local_5h_turns`/`tokens`)** ; sur `429` avant 85 %, `classify_quota_error` (`usage.rs:413`) pose `cooldown_until` (défaut 15 min `usage.rs:38`, backoff max 60 min). Étendre les Circuit Breakers à **YouTube Data API v3 (`10 000 u./j`)**, **Gemini Free Tier (`300 req/j`)** et **crash CEF (`surface.lock`)**.

---

## 5. Mémoire hybride `memory_index.db`, embeddings 0 € & réalisme des 5 collections

- **Rejet d'Obsidian et du worker Python local confirmés :** FTS5 + `bm25()` est déjà compilé dans `rusqlite = "=0.40.2"` bundled (`template_catalog_db.rs:144-151,652`) `[lu]`. Un modèle local ~1,5–2 Go concurrencerait les rendus sur `~8,7 Gio` nets `[déduit]`.
- **Fournisseurs HTTP 0 € déjà câblés `[lu]` :**
  1. **Cloudflare `@cf/baai/bge-m3` (1024 dims, FR/EN) — Priorité n°1 :** keyring Windows prêt (`cloud_stt/keyring.rs:16-17,67-80,180-191`, `frame_studio/creative_cloud.rs:55-62`) et permissions `Workers AI · Read & Edit` documentées (`connections_hub/guides.rs:205`). Sous-plafond strict `100 Neurons/j` sur `CF_DAILY_NEURONS_BUDGET = 10_000` (`creative_quota.rs:13-15`), sans toucher aux `3 000 Neurons` STT.
  2. **Gemini `gemini-embedding-001` (768 dims) — Priorité n°2 :** clé partagée (`cloud_stt/keyring.rs:163-171`) avec `voice_studio`/`cloud_stt` (`300 req/j`, `cloud_stt/quota.rs:16`). Exiger `batchEmbedContents` (50–100 chunks), clé `(model_id, dim)` stricte dans `memory_vectors`.
- **Collections face aux SSOT existantes `[lu]` :** **4 prêtes** (`media_assets` ← `studio_compositions`, `media_provenance_by_sha256` `provenance_store.rs:22`, `local_media_probe_cache` `schema_migrations.rs:837`, `browser_media_artifacts` ; `editorial_episodes` ← `channel_plan_items` `channel_plan/store.rs:41`, `project_registry`, `Info.md`/`plan.md`, `storyboard_plans` `storyboard/store.rs:80` ; `lessons_golden` ← `golden_examples`, `project_skills` `active_planner/store.rs:88`, `capability_skill_proposals` `skill_proposals.rs:34`, `active_plan_receipts` ; `reference_patterns` ← `radar_videos`/`radar_video_patterns` `creators_radar/store.rs:172,205`, `vision_niche_reference_cache` `niche_cache.rs:15`, `capability_benchmarks`). **Désaccord `verified_facts` :** aucune table ni fichier JSONL SSOT n'existe → l'indexer violerait la reconstructibilité. Livrer **4 collections en Lot 3A** et différer `verified_facts` jusqu'à ajout de `project/<folderId>/production/verified-facts.jsonl`.

---

## 6. Contre-audit des 16 scénarios pré-mortem + angles morts oubliés par le Cloud

- **3 scénarios à alléger en v1 :** *#13 Dérive d'embeddings* (simple filtre `model_id`/`dim`) · *#10 Quarantaine `verified_facts`* (SSOT absente) · *#12 Cooldown 30 j sur `hookFormulaId`/`thumbnailStyleId`* (un profil `niche_forge` n'a souvent qu'**1 seule** formule, `mission.rs:175-176` `[lu]` → auto-blocage garanti dès l'épisode 2 ! Appliquer 30 j sur `media_sha256` + similarité sujet, et sur formules seulement si `>= 5` variantes actives).
- **8 angles morts du code actuel oubliés par le Cloud `[lu]` :**
  1. **Données réelles `track-content.sqlite` (`1,11 Mio`) :** migrer `studio_frame_documents` via `ATTACH DATABASE` avant de basculer `frame_studio/store.rs:28`.
  2. **Conflit Windows `LNK1104` / `dist/` avec Auto-Bridge :** `scripts/bridge-watch.ps1:1388-1413` rebuild `dist/` et `target/` ; exécuter l'usine depuis un **binaire + `dist/` stagés hors `target/`** `[déduit]`.
  3. **Double upload YouTube non idempotent :** `youtube_upload.rs:64-137,189-203` ne persiste ni `Location` avant `PUT` ni `external_video_id` avant `link_uploaded_video_to_plan_item` (échec rabaissé en `warning` ligne 199) → double upload + perte de `2 050` sur `10 000 u./j`.
  4. **Course sur `project/Index.md`** dans `project_coordinator/native_create.rs:58-127` (sans `locks/dossiers`).
  5. **Pollers Svelte cachés :** `workspaceLeases.svelte.ts:48,126` (`IDLE_POLL_MS = 10_000` malgré `workspace.leases.changed` l. 120) et `HomeScreen.svelte:64-67` (`setInterval` 15 s).
  6. **Maintenance SQLite partielle :** `storage/maintenance.rs:82-160` ignore les 6 bases satellites (dont `workspace_leases.db` déjà à `8,51 Mio`, `snapshots.rs:22`) et `dispatch_jobs`.
  7. **Sandbox Windows + timeout absent dans `local_chat/runner.rs:568,622,1267,1401`** (§3).
  8. **Gates CI :** déclarer les RPC dans `schemas/ui-rpc-methods.v1.json` (`62,3 Ko`) et bannir `#hex`/`rgba(` du CSS (`ui_bridge/parity_contract_tests.rs:688-720`).

---

## 7. Faisabilité UX/UI v2, budgets Gate 2 & anti-boucles Svelte 5

Plafonds Gate 2 (`Invoke-MaintenanceGate.ps1:171,177` ; `maintenance-gate-report.md:20-39` : `0` Rust > `200 Kio`, `storage/mod.rs` = `140,7 Kio`) `[lu]` :

| Fichier UI v2 | Taille `[lu]` | Marge (`45 Kio`) | Action |
|---|---:|---:|---|
| `TabMedia.svelte` | `33 801 o` (930 l.) | `12,0 Kio` | **CRITIQUE** : extraire `TabMediaCrossSearch.svelte`, `ChannelMemoryDrawer.svelte`, `memorySearch.svelte.ts` |
| `state.svelte.ts` | `33 181 o` (1 018 l.) | `12,6 Kio` | **CRITIQUE** : ne rien ajouter → créer `lib/factorySupervisor.svelte.ts` |
| `Titlebar.svelte` | `28 194 o` (792 l.) | `17,5 Kio` | **ATTENTION** : `jobsTrayOpen` l. 418-443 → extraire `TitlebarFactoryPill.svelte` |
| `WorkPanel.svelte` | `17 226 o` (466 l.) | `28,2 Kio` | OK → extraire `WorkPanelConflictBanner.svelte` |
| `JobsTrayPopover.svelte` | `14 809 o` (476 l.) | `30,5 Kio` | OK (`.jobs-tray` déjà dans `viewportOcclusion.ts:13`) |
| `HomeOperationsPanel` / `HomeScreen` / `GovernanceScreen` / `HomeAgentsPanel` | `12,2` / `9,2` / `9,1` / `6,7 Ko` | `> 33 Kio` | OK |

Côté Rust, créer `src/dispatch_supervisor/` et `src/memory_index/` (jamais `storage/mod.rs`). **Anti-boucles Svelte 5 :** coalescer `dispatch.summary.changed` à `<= 1 / 500 ms` sans redéclencher les 5 RPC de `GovernanceScreen.svelte:60-70` sur un projet non affiché ; couper `idleTimer` (`10 s`, `workspaceLeases.svelte.ts:126`) quand le WS est ouvert ; retirer le `setInterval` `15 s` de `HomeScreen.svelte:64-67` ; inscrire toute nouvelle surface flottante dans `viewportOcclusion.ts:8-16`.

---

## 8. Tableau décisionnel sur les 15 décisions, Plan par lots recommandé & 3 Anti-priorités

| # | Décision | Verdict | Ajustement exigé |
|---|---|---|---|
| **D1** | Rejet d'Obsidian | **Feu vert** | Markdown natif + SQLite WAL SSOT. |
| **D2** | `dispatch_jobs` + Lot 0 SQLite | **À ajuster** | Migrer *avec données* `track-content.sqlite` (`1,11 Mio`) + rétention `maintenance.rs`. |
| **D3** | Superviseur Rust 0 polling | **À ajuster** | Retirer aussi les `setInterval` Svelte (10 s / 15 s). |
| **D4** | Baux CEF/WV2 + Disk Guard | **À ajuster** | Disk Guard **`25 Go`** + `bound_project_id` CEF par `target_id`. |
| **D5** | Boot Option B + grâce 5 s | **Feu vert** | Couplé à `!is_pid_alive` + `effect_indeterminate`. |
| **D6** | Préemption douce `human_ui` | **Feu vert** | 0 token consommé en `waiting_zone_lease`. |
| **D7** | Réservoir `approved` + cap | **Feu vert** | Verrou `locks/dossiers` sur `native_create.rs`. |
| **D8** | Scope explicite multi-chaînes | **À ajuster** | Retirer mutation `active_project_id` (`launch.rs:194`), respecter `locked`, `--project-id` strict. |
| **D9** | 6 rôles sous-agents | **À rejeter** | Remplacer par `19 étapes active_planner` + runner unique + `Tier0/1/2` (escalade `attempt == 2`). |
| **D10** | 5 couloirs + WIP 3–4 | **À ajuster** | **`llm_agent` max 2**, **WIP 2–3** (`8,7 Gio` nets). |
| **D11** | Quota 85 % + Circuit Breakers | **À ajuster** | Par `model_group` AGY, Canary `concurrency=1` si inconnu, disjoncteurs YouTube 10k / Gemini 300. |
| **D12** | Porte B + 3 paliers | **À ajuster** | Recalibrer : `1–2/j` → `3–4/j` → **`5–6/j` max soutenable** sur ce PC. |
| **D13** | `memory_index.db` FTS5 → HTTP | **Feu vert** | Cloudflare `@cf/baai/bge-m3` prioritaire (`100 Neurons/j` max). |
| **D14** | 5 collections + quarantaine | **À reporter (partiel)** | 4 collections + cooldown `media_sha256` 30 j ; **différer `verified_facts`** (SSOT absente) et cooldown formule si `< 5` variantes. |
| **D15** | UX « Calm Control » UI v2 | **À ajuster** | **Kill-Switch minimal dès Lot 1** ; extraire hors `TabMedia` et `state.svelte.ts`. |

**Plan par lots réordonné :** **Lot 0** (hygiène SQLite 7 bases, migration `track-content.sqlite`, `ProcessGroup`/`fold_char` `tc-core`, verrou `locks/dossiers`, `ExecutionScope` sans mutation UI) → **Lot 1** (`dispatch_jobs`, superviseur `Condvar`/`cli_notify`, 0 polling Rust & Svelte, fin `resource-supervisor.mjs`, baux CEF/WV2, Disk Guard `25 Go`, rétention `maintenance.rs`, **Kill-Switch `Actif/Drain/Pause`**) → **Lot 2A** (`run_ephemeral_cli_mission` isolé de `local_chat.db` + timeouts + `--add-dir`, table `19 étapes -> Tier 0/1/2`, Porte B, Canary + Circuit Breakers, validation 1–2×20 min sur binaire stagé hors `target/`) → **Lot 2B** (WIP 2–3, `llm_agent=2`, réservoir `approved` + `daily_launch_cap`, préemption `human_ui`, idempotence `youtube_upload.rs` + quota 10k + repli Edge TTS) → **Lot 3A** (FTS5 BM25 4 collections SSOT + `intelli_search.rs` + cooldown `media_sha256`) → **Lot 3B** (Cloudflare `bge-m3` + RRF + SSOT `verified-facts.jsonl`) → **Lot 4** (Mission Control complet, `factorySupervisor.svelte.ts`, `GovernanceScreen`, `HomeScreen`, `WorkPanelConflictBanner`, extraction `TabMedia`, `ui-rpc-methods.v1.json`, CSS `tokens.css`).

**3 Anti-Priorités fermes :**
1. Ne **pas** coder 6 rôles/personas ni bus inter-agents, et ne **jamais** écrire les runs autonomes dans `local_chat.db`.
2. Ne **pas** coder d'embeddings (HTTP ou Python/ONNX) ni `verified_facts` sans SSOT avant Lot 2A + Lot 3A FTS5 pur.
3. Ne **pas** activer `llm_agent = 3`, `WIP > 3` ni le multi-chaînes depuis `target\debug\track-content-desktop.exe` avant validation Palier 1 sur binaire stagé et garde-fou YouTube `10 000 u./j`.
