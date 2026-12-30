# Audit local — Files/workers, supervision Rust et mémoire hybride (SQLite FTS5 + vecteurs, sans Obsidian)

> **Date** : 30 décembre 2026
> **Mode** : audit en lecture seule (**0 modification de code**, **0 build Cargo/pnpm**, **0 commit**). Seul ce rapport a été créé.
> **Cible architecturale évaluée** :
> 1. File unique persistante `dispatch_jobs` ;
> 2. Superviseur Rust déclenché uniquement par les tâches (zéro polling au repos) ;
> 3. Mémoire hybride locale SQLite FTS5 / vecteurs (**sans Obsidian**).

---

## 1. Verdict exécutif

Le socle `backend/desktop/src/` contient déjà **toutes les briques primitives critiques** d'un orchestrateur local fiable et d'une recherche FTS5 — mais elles sont **dispersées sur 7 fichiers SQLite distincts**, **au moins 6 mécanismes de file/suivi hétérogènes**, **3 boucles de veille périodique actives même au repos**, et **un passage inutile par Node.js** dans `worker.rs`.

**Constats majeurs (tous prouvés par le code) :**

1. **FTS5 est déjà compilé et en production** via `rusqlite = "=0.40.2"` (`features = ["backup", "bundled"]`, `libsqlite3-sys = 0.38.2`) dans `editing_studio/template_catalog_db.rs:144-151,652` (`bm25(templates_fts)`). **Aucune nouvelle dépendance Cargo ni extension C n'est requise** pour la moitié lexicale de la mémoire hybride.
2. **Contention SQLite structurelle existante** : `Database::open()` règle `busy_timeout = 10s` (`storage/mod.rs:279`), mais **11 sous-stores le rétrogradent silencieusement à `2s`**, `ActivePlannerStore::open()` ouvre **9 connexions SQLite distinctes** sur `track-content.db`, `voice_studio.db` et `track-content.sqlite` n'activent ni WAL ni `busy_timeout`, et `frame_studio/store.rs:28` écrit dans un nom de fichier divergent (`track-content.sqlite` au lieu de `track-content.db`).
3. **Zéro polling au repos exige de supprimer 3 sources actives** : le heartbeat `RuntimeActor` toutes les **250 ms** même inactif (`agent_runtime/actor.rs:12,220-226`, soit 4 écritures SQLite/s permanentes) et les deux watchers **25 s** `vision-inbox-watcher` / `assisted-inbox-watcher` (`ui_bridge/mod.rs:333-401`).
4. **Piège release critique** : `worker.rs:85,679,956-971` force un sous-processus Node.js (`resource-supervisor.mjs`) et échoue en `release` si `runtime/node.exe` manque, alors que `native_script_engine/scheduler.rs` implémente déjà un ordonnanceur disque pur Rust compatible avec `tools/resource-scheduler.mjs`.
5. **Risque CEF direct** : `CefIdleReaper` (`ui_v2/cef_idle_reaper.rs:6-8,96-109`, branché dans `ui_v2/mod.rs:638-660`) met CEF en veille après 180 s (raccourci à **30 s pendant un export**). Sans intégration explicite des jobs CEF dans `is_busy_for_idle_reaper()`, un job `dispatch_jobs` dépendant de CEF sera tué en plein vol.
6. **Garde-fou d'architecture (anti-monolithe)** : il **ne faut pas** fusionner dans `dispatch_jobs` la boîte aux lettres UI temps réel (`desktop_agent_commands`), la machine à états éditoriale (`active_planner`), les verrous logiques de zones (`workspace_leases`) ni le routeur statique de commandes (`agent_registry/search.rs`). Chacun a un cycle de vie et un modèle de cohérence différents.

### Synthèse décisionnelle

| Composant audité | Décision cible | Raison synthétique |
|---|---|---|
| `worker.rs` | **Remplacer la couche supervision / Réutiliser les gardes I/O** | Réutiliser `run_media_command_cancellable`, bornage stdout/stderr, `MediaProbe` ; supprimer le détour Node `resource-supervisor.mjs` au profit de `NativeResourceScheduler`. |
| `native_script_engine/scheduler.rs` | **Réutiliser comme courtier de ressources (avec durcissement)** | Déjà compatible disque avec `tools/resource-scheduler.mjs` (`scheduler.lock` + `leases/*.json`). À compléter : file FIFO équitable, vrai contrôle non-Windows, `Drop` sûr. |
| `agent_runtime/actor.rs` | **Réutiliser le patron acteur / Stopper le heartbeat à vide** | Excellents canaux bornés, `generation`, `PendingCompletion`, fermeture sur thread worker. Ne pas le laisser écrire 4 fois/s au repos. |
| `agent_runtime/store.rs` | **Conserver séparé (boîte aux lettres UI) + copier le patron SQL** | Réutiliser `enqueue` idempotent + `take_next` en `TransactionBehavior::Immediate` + détection d'état indéterminé. Corriger `busy_timeout`, `DELETE` non indexé et `unchecked_transaction()`. |
| `local_chat/runner.rs` | **Réutiliser `ChatProcessGroup` + bornage flux / Refactorer le spawn** | Win32 Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), coalescing 35 ms et repli sûr sont solides. Ajouter reprise après crash, cap global de concurrence et lecture légère du brief projet. |
| `local_chat/usage.rs` | **Réutiliser comme fournisseur de quotas / cooldown** | `FallbackPolicy`, `classify_quota_error`, `suggest_fallback_target`, sonde single-flight `AtomicBool`. À exposer au moteur d'admission `dispatch_jobs`. |
| `assisted_generation/store.rs` | **Conserver le domaine métier / Brancher le cycle de vie** | `assisted_prompt_jobs` est un workflow humain-dans-la-boucle (`armed_page_id`, `allowed_hosts`). Garder le schéma métier ou l'adresser via un `dispatch_jobs.kind`, corriger `LIMIT 200` avant filtre et l'écriture cross-DB non atomique. |
| `workspace_leases/mod.rs` (+ `store`, `guard`, `scoped`, `snapshots`) | **Réutiliser tel quel comme verrou logique de zone** | Isolation compte/projet, matrice de conflits, priorité humaine `LOCK_HELD_BY_USER`, `ScopedZoneLease` RAII. Ne pas confondre avec les baux RAM/CPU. Réduire les réouvertures SQLite par heartbeat. |
| `editing_studio/intelli_search.rs` | **Remplacer par la mémoire hybride SQLite FTS5 + vecteurs** | Scan mémoire pur plafonné à 15 projets × 2 compositions, sans index ni persistance ni BM25 ni vecteurs. |
| `agent_registry/search.rs` | **Conserver séparé (routeur statique ≤ 4 Ko) + mutualiser `fold_char`** | Très adapté au catalogue compilé (préconditions, pénalité contrastive `not_when_fr`). Ne pas y injecter de documents dynamiques ni d'embeddings. |
| `active_planner/store_ops.rs` | **Conserver en amont (orchestration éditoriale)** | Gère les étapes séquentielles, auto-checks, portes humaines et reçus. Doit *soumettre* des jobs à `dispatch_jobs`, pas devenir une file générique. Corriger les 9 connexions et la non-atomicité des transitions. |
| `editing_studio/template_catalog_db.rs` *(découverte)* | **Réutiliser comme modèle FTS5 de référence** | Démontre FTS5 + `bm25()` + fallback `AND -> OR` en `rusqlite` bundled. Ajouter `tokenize='unicode61 remove_diacritics 2'` et `busy_timeout`. |

---

## 2. Périmètre exact et méthodologie

### 2.1 Les 11 fichiers explicitement audités

- [worker.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs) (2 054 lignes)
- [scheduler.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/native_script_engine/scheduler.rs) (500 lignes)
- [actor.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/actor.rs) (1 235 lignes)
- [store.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs) (538 lignes)
- [runner.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/runner.rs) (1 474 lignes)
- [usage.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/usage.rs) (1 057 lignes)
- [store.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/assisted_generation/store.rs) (736 lignes)
- [mod.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/workspace_leases/mod.rs) (387 lignes)
- [intelli_search.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/editing_studio/intelli_search.rs) (263 lignes)
- [search.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_registry/search.rs) (608 lignes)
- [store_ops.rs](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/active_planner/store_ops.rs) (1 117 lignes)

### 2.2 Modules compagnons et recherches transverses vérifiés

Pour documenter les interactions réelles SQLite, CEF, threads de veille et profil `release` :
- `Cargo.toml`, `Cargo.lock` (`rusqlite 0.40.2`, `libsqlite3-sys 0.38.2`, `[profile.release]`)
- `storage/mod.rs`, `storage/maintenance.rs`, `storage/schema_migrations.rs`
- `native_script_engine/mod.rs`, `native_script_engine/runner.rs`
- `local_chat/store.rs`, `local_chat/process_group.rs`, `local_chat/usage_probes.rs`
- `assisted_generation/inbox.rs`
- `workspace_leases/store.rs`, `workspace_leases/guard.rs`, `workspace_leases/scoped.rs`, `workspace_leases/snapshots.rs`
- `editing_studio/template_catalog_db.rs`, `editing_studio/store.rs`, `editing_studio/voice_studio/store.rs`, `editing_studio/frame_studio/store.rs`
- `vision_missions/store.rs`, `autopilot/store.rs`, `active_planner/store.rs`, `niche_forge/store.rs`, `creators_radar/store.rs`, `workspace_hub/store.rs`, `channel_analytics/store_reach.rs`
- `sites.rs`, `sites/jobs_poll.rs`, `sites/flow_browser/provider_provenance.rs`
- `ui_bridge/mod.rs`, `ui_v2/agent_live.rs`, `ui_v2/cef_idle_reaper.rs`, `ui_v2/webview_memory_guard.rs`, `ui_v2/mod.rs`
- `agent_registry/resolve.rs`, `crates/tc-core/src/host_wakeup.rs`

Aucune référence active à `obsidian` ou `dispatch_jobs` n'a été trouvée dans `backend/desktop/src/` ni `backend/desktop/crates/`.

---

## 3. Analyse détaillée : réutilisable vs fragmenté (avec preuves fichier/ligne)

### 3.1 Files d'exécution, workers et ordonnancement

#### A. `worker.rs` — Fragmenté (double-spawn Node.js + périmètre figé)
- **Ce qui est réutilisable** :
  - `run_media_command_cancellable` ([worker.rs:317-457](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L317-L457)) : drain parallèle stdout/stderr borné avec signalement de débordement (`Arc<AtomicBool>`), délai dur et annulation coopérative.
  - `inspect_media_file` / `inspect_media_file_cancellable` ([worker.rs:1178-1182](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L1178-L1182)) : sonde `ffprobe` typée avec `MediaInspectionErrorKind`.
  - `verify_inherited_lease_file` ([worker.rs:859-914](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L859-L914)) : logique testable de vérification de bail transmis aux processus enfants.
- **Ce qui est fragmenté ou bloquant** :
  - `run_scheduled_media_command_inner` ([worker.rs:68-190](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L68-L190)) refuse tout programme hors `ffmpeg`/`ffprobe` (ligne 75), fige en dur `--memory-mib 1536 --cpu-threads 2 --lock native:editing-studio-media` (lignes 118-123) et **lance un sous-processus Node.js `resource-supervisor.mjs`** (lignes 85, 97, 114).
  - `execute_local_checks` ([worker.rs:670-758](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L670-L758)) relance aussi `resource-supervisor.mjs` avec `--binary <current_exe> --run-id <id>` (lignes 679, 711) : double démarrage de processus + dépendance à Node.js alors que le scheduler natif Rust existe déjà.
  - `node_executable` ([worker.rs:956-971](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L956-L971)) échoue en `release` (`allow_path_fallback = false`) si `runtime/node.exe` est absent (confirmé par le test `release_worker_requires_bundled_node_while_development_can_use_path`).
  - `execute_local_checks_inner` ([worker.rs:1003-1114](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L1003-L1114)) est une boucle séquentielle limitée à 3 opérations (`ProbeMedia`, `InventoryMedia`, `InspectDataFile`) stockées dans `runs`/`tasks` (`storage/mod.rs`).
  - `terminate_scheduled_process_with_diagnostics` ([worker.rs:489-575](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L489-L575)) appelle `taskkill.exe /PID /T /F` (sous-processus externe) sous Windows au lieu d'un Win32 Job Object comme `local_chat/process_group.rs`.
  - Boucles `try_wait` + `sleep` de `50 ms` (`run_scheduled_command`, ligne 191) et `20 ms` (`run_media_command_cancellable`, ligne 317).
  - `resource_scheduler_root` ([worker.rs:919-935](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/worker.rs#L919-L935)) duplique la résolution du dossier scheduler avec un ordre de repli différent de `native_script_engine/scheduler.rs:212-223` (qui privilégie `worktree_runtime::primary_root()/work/resource-scheduler`).

#### B. `native_script_engine/scheduler.rs` (+ `runner.rs`) — Réutilisable comme brique de budget, incomplet comme file
- **Ce qui est réutilisable** :
  - `NativeResourceScheduler` ([scheduler.rs:50-468](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/native_script_engine/scheduler.rs#L50-L468)) : protocole disque pur Rust compatible avec `tools/resource-scheduler.mjs` (`scheduler.lock` + `leases/<uuid>.json`, lignes 1-2, 212-223, 333-342).
  - Garde RAM dynamique Windows (`GlobalMemoryStatusEx`, réserve par défaut `TRACK_RESOURCE_MIN_FREE_MIB = 4096 Mio`) et budget CPU `100 %` des cœurs logiques par défaut (`TRACK_RESOURCE_CPU_THREADS`), cohérents avec [02-budget-automatisation.md](file:///c:/Users/kevin/Allproject/track_content/memory/agents/02-budget-automatisation.md).
  - Propagation complète de l'environnement vers les enfants (`ActiveLeaseGuard::child_env`, lignes 58-77 : `TRACK_CONTENT_RESOURCE_LEASE`, `OMP_NUM_THREADS`, `MKL_NUM_THREADS`, etc.).
  - Réutilisation directe possible par `worker.rs` pour **éliminer `resource-supervisor.mjs`**.
- **Ce qui est fragmenté / à corriger** :
  - **Aucune file persistante ni FIFO équitable** : `acquire_lease` boucle avec `sleep(250 ms)` en compétition sur `scheduler.lock` (lignes 225-282, 465). Sous charge, un petit job ou un retry peut affamer un job lourd.
  - **Fallbacks non-Windows incomplets** : `system_memory_mib()` renvoie `(16*1024, 8*1024)` en dur (lignes 173-176) et `process_is_alive()` renvoie toujours `false` (lignes 206-210), ce qui purgerait à tort les baux actifs hors Windows.
  - **`ActiveLeaseGuard::drop` risqué** (lignes 80-89) : si `acquire_mutex` expire après 3 s, le `else` supprime quand même le fichier `leases/<id>.json` sans mutex.
  - **Couplage à un journal JSON fichier dans `native_script_engine/runner.rs`** : un thread OS par run (`native-script-*`), persistance en fichiers JSON individuels (`runs_dir/<sha256(owner)>/<project>/<run_id>.json`), polling enfant toutes les `25 ms`, arrêt par `taskkill` (no-op non-Windows). **Bug observé** : `RunnerContext::hydrate_and_recover` ([runner.rs:236-252](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/native_script_engine/runner.rs#L236-L252)) marque un run mort en `"failed"` en mémoire mais fait `let _ = runs_dir;` sans réécrire le fichier sur disque (la récupération se recalcule à chaque lecture).

#### C. `agent_runtime/actor.rs` — Patron acteur réutilisable, polling au repos incompatible
- **Ce qui est réutilisable** :
  - Architecture acteur dédiée mono-thread propriétaire de sa connexion SQLite hors thread UI ([actor.rs:78-145](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/actor.rs#L78-L145)).
  - Canaux bornés (`COMMAND_CAPACITY = 16`, `REPLY_CAPACITY = 16`, lignes 9-10) avec `try_send` non bloquant côté UI.
  - Jeton `generation: u64` anti-réponses périmées et fermeture SQLite sur le thread worker (`Drop` détache le handle, lignes 140-146).
  - Machine de retry `PendingCompletion` (`event_recorded`, `clears_active`, `unblocks_deferred`, lignes 148-156, 336-389) évitant le double enregistrement d'événements lors d'une panne SQLite transitoire.
- **Ce qui entre en conflit avec « déclenché uniquement par les tâches »** :
  - Spawne dès le démarrage de l'application (`ui_v2/agent_live.rs:37`).
  - `HEARTBEAT_INTERVAL = 250 ms` ([actor.rs:12](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/actor.rs#L12)) appelle `state.heartbeat()` sur timeout `recv_timeout` ([actor.rs:220-226](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/actor.rs#L220-L226)) **même sans aucun client agent ni tâche active** : **~4 écritures/s (`UPDATE desktop_agent_sessions`) permanentes sur `track-content.db`**.

#### D. `agent_runtime/store.rs` — Boîte aux lettres UI à garder séparée, primitives SQL à reprendre
- **Ce qui est réutilisable pour `dispatch_jobs`** :
  - Idempotence d'`enqueue` sur clé primaire (`request_id`) avec détection de divergence de payload ([store.rs:182-218](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs#L182-L218)) + borne de file (`128` commandes en attente/en cours).
  - Réclamation atomique `take_next` sous `TransactionBehavior::Immediate` ([store.rs:221-236](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs#L221-L236)).
  - Détection explicite d'effet indéterminé (`effect_indeterminate` / `effect_verification_required`) quand la session meurt pendant un `queued`/`running` ([store.rs:328-350](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs#L328-L350)).
- **Ce qui est à ne pas fusionner + défauts SQLite** :
  - `desktop_agent_commands` est une boîte aux lettres **synchrone UI live** (navigate, snapshot, input, reveal, CanvasRenderer) avec TTL de session court — pas une file de batch/rendus.
  - **Rétrograde `busy_timeout` de `10s` à `2s`** ([store.rs:82](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs#L82)).
  - `register` ([store.rs:118](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs#L118)) et `close` ([store.rs:152](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs#L152)) utilisent `unchecked_transaction()` au lieu de `TransactionBehavior::Immediate`.
  - `record_agent_action` ([store.rs:433-469](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_runtime/store.rs#L433-L469)) exécute à **chaque insertion** un `DELETE FROM agent_action_history WHERE action_id NOT IN (SELECT action_id ... LIMIT 5000)` (scan coûteux en écriture). À passer en purge par stride comme `EVENT_PRUNE_STRIDE = 100` (ligne 9, 368).

#### E. `local_chat/runner.rs` & `local_chat/usage.rs` — Bonnes briques de supervision CLI & quotas, aucune file persistante
- **Ce qui est réutilisable** :
  - `ChatProcessGroup` (`local_chat/process_group.rs:20-76`) : **Win32 Job Object avec `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`** — bien supérieur à `taskkill.exe` utilisé par `worker.rs` et `native_script_engine/runner.rs` car il tue atomiquement tout l'arbre même en cas de crash du parent. **À promouvoir en utilitaire commun du superviseur Rust** (en implémentant le groupe de processus POSIX côté non-Windows, actuellement no-op lignes 90-106).
  - Bornage stdout `256 KiB/ligne` ([runner.rs:32](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/runner.rs#L32)), tampon circulaire stderr `32 KiB` ([runner.rs:1255](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/runner.rs#L1255)), coalescing streaming `35 ms` ([runner.rs:33](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/runner.rs#L33)), `TempFileGuard` pour les prompts Antigravity volumineux.
  - Politique de repli sûre ([runner.rs:915](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/runner.rs#L915)) : bascule auto uniquement si `policy.mode == "auto"` et `(mode == "conseil" || tools.is_empty())` — réutilisable pour les retries idempotents de `dispatch_jobs`.
  - Dans `usage.rs` : `classify_quota_error` ([usage.rs:413](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/usage.rs#L413)), `suggest_fallback_target` ([usage.rs:1005](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/usage.rs#L1005)), `compute_usage_status_fast` ([usage.rs:750](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/usage.rs#L750)) avec cache Claude 60 s / 16 MiB ([usage.rs:33-34](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/usage.rs#L33-L34)) et sonde asynchrone single-flight `AGY_USAGE_IN_FLIGHT` (`usage_probes.rs:503-525`).
  - Libération propre de `LocalChatStore` avant l'appel CLI bloquant, puis réouverture à la clôture ([runner.rs:891-1060](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/runner.rs#L891)).
- **Ce qui est fragmenté / risqué** :
  - `ChatManager` maintient uniquement une `HashMap` en mémoire (1 thread OS `tc-chat-*` par tour, aucun plafond global de concurrence, aucun bail `NativeResourceScheduler`). Un redémarrage en plein streaming laisse des lignes `status = 'streaming'` orphelines dans `local_chat.db`.
  - `build_readonly_runtime_brief` ([runner.rs:362](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/local_chat/runner.rs#L362)) appelle `ActivePlannerStore::open()` à **chaque tour de chat** uniquement pour lire l'étape courante — ce qui déclenche l'ouverture de **9 connexions SQLite** sur `track-content.db` (voir § 4.2).
  - `local_chat/store.rs:861` exécute un `DELETE FROM chat_usage_events WHERE created_at_ms < ?1` à chaque événement d'usage (à espacer).

#### F. `assisted_generation/store.rs` — Workflow humain-dans-la-boucle isolé + couplage CEF
- **Ce qui est réutilisable** :
  - Machine d'état ciblée `queued -> armed -> completed | cancelled`, routage strict `(armed_page_id, allowed_hosts)` en FIFO (`match_armed_job_for_download`, [store.rs:411](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/assisted_generation/store.rs#L411)).
  - Copie atomique `.part` + `rename` + SHA-256 + anti-doublon `assisted_inbox_ingested` (`deliver_file`, [store.rs:483](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/assisted_generation/store.rs#L483)).
  - Garde `AssistedInboxStabilityTracker` à double passe dans `assisted_generation/inbox.rs` pour Drive Desktop.
- **Fragmentation & défauts** :
  - **Base SQLite WAL autonome** `assisted_generation.db` ([store.rs:78,174-180](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/assisted_generation/store.rs#L78)), `busy_timeout = 2s`.
  - **Écriture cross-DB non atomique** : `seal_provenance_and_quota` ([store.rs:668-735](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/assisted_generation/store.rs#L668)) met à jour `assisted_generation.db`, puis ouvre séparément `Database::open()` (`track-content.db`) pour `upsert_provenance` et `AiVideoQuotaStore::open_default()`, en avalant les erreurs (`let _ =`). En cas de panne ou contention, un job peut être marqué `completed` sans provenance scellée ni quota décompté.
  - **`list()` tronque à `LIMIT 200` avant filtrage en Rust** ([store.rs:272-324](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/assisted_generation/store.rs#L272-L324)) : `summary()` ([store.rs:326](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/assisted_generation/store.rs#L326)) renvoie des compteurs faux au-delà de 200 lignes historiques, et les filtres SQL devraient être poussés dans le `WHERE`.
  - **Polling permanent** : `spawn_assisted_inbox_watcher` ([ui_bridge/mod.rs:368-401](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/ui_bridge/mod.rs#L368-L401)) ouvre `assisted_generation.db` toutes les **25 s** même si la file est vide.

#### G. `workspace_leases/mod.rs` (+ `store.rs`, `guard.rs`, `scoped.rs`, `snapshots.rs`) — Socle de verrous logiques mature
- **Ce qui est très réutilisable (ne PAS fusionner dans le scheduler RAM/CPU)** :
  - Séparation saine des portées : `TimelineAll`, `TimelineTrack`, `Script`, `AudioVoiceQueue`, `Visuals`, `Render`, `Cleanup` ([mod.rs:38-46](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/workspace_leases/mod.rs#L38-L46)).
  - Isolation compte/projet (`leases_conflict`, [mod.rs:362-387](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/workspace_leases/mod.rs#L362-L387)), modes `Exclusive`/`SharedRead`, priorité humaine `LOCK_HELD_BY_USER`, annulation coopérative `cancel_requested`.
  - `ScopedZoneLease` RAII (`workspace_leases/scoped.rs`) : acquisition, heartbeat cadencé, libération automatique et non-libération d'un bail parent hérité (`TC_AGENT_OWNER_ID`).
- **Points de vigilance** :
  - `workspace_leases.db` est une base SQLite autonome (`store.rs:13,88-96`), `busy_timeout = 2s`.
  - `ScopedZoneLease::heartbeat_if_due` et `release_now` réouvrent une **nouvelle connexion `WorkspaceLeaseStore::open()` à chaque appel** (`scoped.rs:201-204,228-235`).
  - `snapshots.rs:22-77` stocke des checkpoints jusqu'à `16 MiB` dans la même base `workspace_leases.db` **sans exécuter `PRAGMA journal_mode = WAL`** si appelé en premier.
  - `guard.rs:14-43` : `is_pid_alive()` renvoie toujours `true` hors Windows (un bail d'un processus crashé attend donc l'expiration du TTL).
  - `guard.rs:233-244` : chaque RPC UI mutante ouvre `workspace_leases.db` **plus** `WorkspaceHubStore` (`track-content.db`) pour lire `active_account_id()`.

#### H. `active_planner/store_ops.rs` — Machine éditoriale amont (pas une file d'exécution)
- **Rôle exact** : orchestre l'enchaînement séquentiel des étapes d'un projet (`active_plans`, `active_plan_steps`, `active_plan_receipts`, `project_skills`), vérifie les `auto_checks`, escalade vers `autopilot.request_decision` après `max_attempts`, et verrouille le saut d'étapes obligatoires ([store_ops.rs:86,261,307,419,609,807](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/active_planner/store_ops.rs#L86)).
- **Défauts majeurs à corriger avant de l'intégrer à `dispatch_jobs`** :
  - **Multiplication de connexions SQLite** : `ActivePlannerStore::open()` (`active_planner/store.rs:146-153`) ouvre **9 handles `rusqlite::Connection` séparés** sur `track-content.db` (`ActivePlannerStore.database`, `hub`, `NicheForgeStore.database`, `NicheForgeStore.hub`, `CreatorsRadarStore.database`, `CreatorsRadarStore.hub`, `AutopilotStore.database`, `AutopilotStore.hub`, `StudioStore.database`). Les 8 sous-stores abaissent tous `busy_timeout` à `2s`.
  - **Transactions non atomiques** : `complete_step` (`store_ops.rs:86-255`), `block_step` (`store_ops.rs:419-605`), `insert_step` (`store_ops.rs:609-805`) et `skip_step` (`store_ops.rs:807-930`) enchaînent `save_step`, `record_receipt`, `save_plan` et `autopilot.sync_stage_from_planner` sur des connexions/requêtes séparées. `insert_step` utilise `unchecked_transaction()` puis appelle `save_plan` hors transaction. Un crash ou `SQLITE_BUSY` entre deux écritures peut désynchroniser l'étape courante et son reçu.

### 3.2 Recherche et mémoire existantes

#### A. `editing_studio/intelli_search.rs` — Fragmenté et non scalable
- **Implémentation actuelle** : scan linéaire en mémoire (`search_in_memory_corpus`, [intelli_search.rs:92-148](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/editing_studio/intelli_search.rs#L92-L148)) sur des sous-chaînes normalisées + 8 groupes de synonymes codés en dur (lignes 71-81).
- **Limites bloquantes** :
  - `run_intellisearch` ([intelli_search.rs:150-238](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/editing_studio/intelli_search.rs#L150-L238)) ouvre `Database::open()` + `StudioStore::open()`, ne charge que **15 projets** (`.take(15)`, lignes 155, 169) et **2 compositions par projet** (`.take(2)`, ligne 171), et désérialise l'intégralité des compositions à chaque requête pour extraire sous-titres et médias.
  - Normalisation française incomplète (`normalize_search_text`, lignes 45-68) : oublie `œ`, `æ`, `ñ`, `á`, `ý` (pourtant gérés dans `agent_registry/search.rs:39-55`).
  - Scoring additif ad-hoc (`+80/+45/+25/+12/+6`) sans IDF, sans BM25, sans vecteurs, sans persistance, sans récence.

#### B. `agent_registry/search.rs` — Routeur statique à conserver tel quel
- **Implémentation actuelle** : recherche déterministe en mémoire sur le registre compilé des commandes CLI/live/scripts/skills (`execute_search`, [search.rs:314-420](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_registry/search.rs#L314-L420)).
- **Points forts à préserver** :
  - `fold_char` / `normalize_text` / `tokenize` ([search.rs:39-80](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/agent_registry/search.rs#L39-L80)) : **meilleure implémentation de normalisation du dépôt**, à extraire dans `tc-core` pour supprimer la triple duplication (`intelli_search.rs`, `agent_registry/search.rs`, `template_catalog_db.rs`).
  - Facettes (`domain`, `category`, `surface`, `risk`), évaluation des préconditions (`evaluate_preconditions`, ligne 82) et pénalité contrastive `not_when_norm` (lignes 203, 294-301) qui alimentent `agent resolve` (plafonné à 4 Ko, `agent_registry/resolve.rs:15`).
- **Pourquoi ne pas le fusionner dans la mémoire hybride** : le corpus est statique, compilé, petit et exige un routage déterministe sans rappel vectoriel flou (un embedding ne doit jamais faire exécuter une commande destructive proche sémantiquement).

#### C. `editing_studio/template_catalog_db.rs` *(découverte clé hors liste)* — Preuve FTS5 prête à l'emploi
- Table virtuelle active : `CREATE VIRTUAL TABLE IF NOT EXISTS templates_fts USING fts5(...)` ([template_catalog_db.rs:144-151](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/editing_studio/template_catalog_db.rs#L144-L151)).
- Ranking natif `ORDER BY bm25(templates_fts)` ([template_catalog_db.rs:652](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/editing_studio/template_catalog_db.rs#L652)).
- Constructeur sécurisé de requêtes avec repli `AND -> OR` (`fts_tokens` / `build_fts_query` / `build_fts_or_query`, [template_catalog_db.rs:454-470](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/src/editing_studio/template_catalog_db.rs#L454-L470)).
- **Manques à corriger lors de la généralisation** : absence de directive `tokenize='unicode61 remove_diacritics 2'` (pour plier les accents français nativement dans FTS5), absence de `busy_timeout`, et réindexation complète (`DELETE FROM templates_fts`) au lieu de mises à jour incrémentales par empreinte de document.

### 3.3 Autres files, tables et watchers fragmentés détectés

| Emplacement | Structure / mécanisme | Observation clé |
|---|---|---|
| `storage/schema_migrations.rs:10-37` | `runs`, `tasks`, `agent_task_claims` | File des `RunPlan` de `worker.rs`, avec réservations à TTL. |
| `storage/schema_migrations.rs:223-242`, `sites.rs:1161-1188` | `site_jobs` | **Bonne file FIFO** dans `track-content.db` avec `claim_next_job` en `TransactionBehavior::Immediate`, flags `pause_requested` / `cancel_requested`. |
| `vision_missions/store.rs:22-102,195` | `vision_missions`, `vision_mission_parts`, `vision_inbox_ledger` | File multi-projets dans `track-content.db` (`busy_timeout = 2s`), **scrutée toutes les 25 s** par `vision-inbox-watcher` (`ui_bridge/mod.rs:333-364`). |
| `autopilot/store.rs:68,79-120` | `autopilot_runs`, `autopilot_decisions` | Suivi d'étapes et décisions humaines (`busy_timeout = 2s`). |
| `editing_studio/store.rs:1101` | `studio_correction_batches` | Lot de corrections avec `lease_expires_at_ms`. |
| `editing_studio/voice_studio/store.rs:196,248-308` | `voice_studio_sessions`, `voice_studio_batches`, `voice_studio_quota_log` | **DB séparée `voice_studio.db`** avec `concurrency`/`pacing_ms`, **sans WAL ni `busy_timeout`**. |
| `channel_analytics/store_reach.rs:15-22` | `analytics_reporting_jobs` | Suivi des jobs distants YouTube Reporting API. |
| `sites/jobs_poll.rs:12-49` | `Task<T>` (`sync_channel(1)` + `catch_unwind` + `HostWakeup`) | Excellent petit helper one-shot réutilisable pour les tâches UI courtes. |

---

## 4. Cartographie des 7 bases SQLite et des boucles de veille

### 4.1 Inventaire des fichiers SQLite en production

| Base | Emplacement code | Journal mode | `synchronous` | `busy_timeout` | Inclus dans `maintenance.rs` / B2 backup ? |
|---|---|---|---|---|---|
| `track-content.db` | `storage/mod.rs:256,279` + `storage/maintenance.rs:70-74` | `WAL` | `NORMAL` | `10 s` *(rétrogradé à `2 s` par 11 sous-stores !)* | **Oui** (`maintenance.rs:309-332`, `b2_backup.rs:1`) |
| `workspace_leases.db` | `workspace_leases/store.rs:13,88-92` *(+ `snapshots.rs:71-76`)* | `WAL` *(omis si `snapshots.rs` ouvre en 1er)* | `NORMAL` *(idem)* | `2 s` | Non |
| `local_chat.db` | `local_chat/store.rs:198,231-234` | `WAL` | `NORMAL` | `2 s` | Non |
| `assisted_generation.db` | `assisted_generation/store.rs:78,176-179` | `WAL` | `NORMAL` | `2 s` | Non |
| `templates_catalog.db` | `editing_studio/template_catalog_db.rs:73,105` | `WAL` | `NORMAL` | **Aucun (`0 ms` par défaut !)** | Non (reconstructible) |
| `voice_studio.db` | `editing_studio/voice_studio/store.rs:196` | **Défaut (`DELETE`)** | **Défaut (`FULL`)** | **Aucun (`0 ms`)** | Non |
| `track-content.sqlite` | `editing_studio/frame_studio/store.rs:28,33` | **Défaut (`DELETE`)** | **Défaut (`FULL`)** | **Aucun (`0 ms`)** | Non (**nom divergent !**) |

### 4.2 Sources d'amplification d'ouverture et de contention mesurées dans le code

- **Rétrogradation silencieuse `10 s -> 2 s`** sur `Database::open()` dans :
  `active_planner/store.rs:181`, `agent_runtime/store.rs:82`, `autopilot/store.rs:68`, `capability_lab/store.rs:65`, `channel_analytics/store.rs:128`, `channel_plan/store.rs:130`, `creators_radar/store.rs:133`, `editing_studio/storyboard/store.rs:69`, `niche_forge/store.rs:133`, `vision_missions/store.rs:195`, `workspace_hub/store.rs:150`.
- **Ouverture en cascade `ActivePlannerStore::open()`** : 9 connexions simultanées sur `track-content.db` par appel (y compris à chaque tour de Chat via `local_chat/runner.rs:362`).
- **Trafic SQLite au repos (0 tâche, 0 utilisateur actif)** :
  1. `RuntimeActor` (`agent_runtime/actor.rs:12,220-226`) : **4 écritures/s** (`UPDATE desktop_agent_sessions`) + polling `mpsc`.
  2. `vision-inbox-watcher` (`ui_bridge/mod.rs:333-364`) : **1 ouverture + requête + `expire_stale_reservations` / 25 s**.
  3. `assisted-inbox-watcher` (`ui_bridge/mod.rs:368-401`) : **1 ouverture + `has_pending_jobs()` / 25 s**.

---

## 5. Architecture cible recommandée (compatible avec l'existant)

```mermaid
flowchart TD
    UI["UI v2 / Bridge HTTP-WS"] -->|enqueue + signal| DJ["Table dispatch_jobs (SQLite WAL unique)"]
    CLI["CLI track-content-desktop"] -->|enqueue + cli_notify loopback| DJ
    AP["active_planner (etapes + portes humaines)"] -->|soumet intent & lit recu| DJ
    AG["assisted_generation (workflow armed CEF)"] -->|etat & livraison| DJ

    DJ -->|notify Condvar| SUP["Superviseur Rust evenementiel (1 thread, 0 polling au repos)"]
    SUP -->|1. admission budget RAM/CPU/locks| NRS["NativeResourceScheduler (scheduler.lock + leases/*.json)"]
    SUP -->|2. verrou logique de zone| WL["workspace_leases (ScopedZoneLease RAII)"]
    SUP -->|3. quotas & cooldowns| QUOTA["local_chat/usage + pools 0 EUR"]
    SUP -->|4. spawn & tree-kill| PG["ProcessGroup commun (Win32 Job Object / POSIX pgid)"]
    SUP -->|5. signal surface occupee| CEF["CefIdleReaper & WebViewMemoryGuard"]

    SUP -->|handlers| W1["Media (FFmpeg / FFprobe)"]
    SUP -->|handlers| W2["Scripts natifs (NativeScriptEngine)"]
    SUP -->|handlers| W3["Chat CLI (claude / codex / agy)"]
    SUP -->|handlers| W4["Sites / Vision / Indexation memoire"]

    MEM["memory.db ou tables dédiées (FTS5 bm25 + BLOB vecteurs + RRF)"]
    W4 -->|indexation asynchrone bornee| MEM
    UI -->|recherche hybride < 15 ms| MEM
    CAT["agent_registry/search.rs (routeur statique <= 4 Ko)"] -. "normalisation partagee tc-core" .-> MEM
```

### 5.1 File unique `dispatch_jobs` (frontière nette)

- **À héberger dans `dispatch_jobs`** : exécution asynchrone durable de `media_cmd` (FFmpeg/FFprobe), `native_script`, `local_chat_turn`, `site_job` (reprise progressive de `site_jobs`), `memory_index` (mise à jour incrémentale FTS5/vecteurs), `inbox_ingest` (déclenché seulement si pending > 0 ou dépôt détecté), `vision_mission_step`, `voice_batch` (reprise progressive).
- **À garder HORS `dispatch_jobs`** :
  - `desktop_agent_commands` (boîte aux lettres UI temps réel basse latence) ;
  - `active_plans` / `active_plan_steps` / `active_plan_receipts` (machine éditoriale) ;
  - `resource_leases` (`workspace_leases.db` : verrous de zone d'édition) ;
  - `agent_registry` (catalogue compilé statique de commandes).
- **Champs essentiels inspirés des meilleures briques existantes** :
  - `job_id`, `idempotency_key UNIQUE` (pattern `agent_runtime/store.rs:182` + `vision_missions`), `kind`, `queue_lane` (`interactive`, `media_heavy`, `cef_bound`, `cli_agent`, `background_index`), `project_id`, `account_id`, `priority`, `status` (`queued`, `waiting_resources`, `waiting_zone_lease`, `waiting_human`, `running`, `completed`, `failed`, `cancelled`, `effect_indeterminate`),
  - `resource_memory_mib`, `resource_cpu_threads`, `resource_locks_json`, `lease_scopes_json`, `requires_cef` (protège contre `CefIdleReaper`),
  - `payload_json`, `result_json`, `error_code`, `attempt`, `max_attempts`, `not_before_ms` (cooldown quotas `local_chat/usage.rs`), `owner_pid`, `started_at_ms`, `completed_at_ms`, `updated_at_ms`.
- **Sémantique transactionnelle** : `TransactionBehavior::Immediate` (reprise de `sites.rs:1164` et `agent_runtime/store.rs:224`), `busy_timeout = 10s` uniformisé via un helper unique `storage::configure_connection`, et **libération systématique des connexions SQLite avant tout appel enfant bloquant** (pattern `local_chat/runner.rs`).

### 5.2 Superviseur Rust déclenché uniquement par les tâches (0 polling au repos)

- **1 seul thread superviseur `tc-dispatch-supervisor`** bloqué sur `Condvar::wait()` quand `queued == 0 && delayed == 0 && running == 0` (**0 % CPU, 0 écriture SQLite au repos**).
- **Réveil événementiel** :
  - In-process : `SupervisorWake::notify()` (`Mutex<u64> + Condvar`) appelé après chaque `enqueue`, `cancel`, libération d'un bail ou fin d'un worker enfant.
  - Cross-process (CLI → Desktop ouvert) : réutiliser le canal loopback TCP existant (`tc-core/src/events/cli_notify.rs`) + `HostWakeup` ([host_wakeup.rs:1-31](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/crates/tc-core/src/host_wakeup.rs#L1-L31)) ; si Desktop n'est pas lancé, la CLI peut soit traiter un job borné in-process avec `NativeResourceScheduler`, soit le laisser en `queued`.
  - **Seul timeout permis** : `Condvar::wait_timeout(next_not_before - now)` lorsque un job est explicitement différé (cooldown quota, retry backoff, ou scan `_assisted_inbox/` / `_vision_inbox/` **uniquement tant qu'au moins 1 job est `queued`/`armed`**). Dès que le dernier job actif se termine, retour à `Condvar::wait()` infini.
- **Élimination des 3 pollers au repos** :
  1. `RuntimeActor` (`agent_runtime/actor.rs:12,220-226`) : ne rafraîchir le heartbeat que sur activité réelle ou à cadence basse (ex. 5–10 s avec `SESSION_TTL_MS` adapté) lorsqu'une session agent est réellement ouverte/active, ou sur événement `cli_notify`.
  2. `vision-inbox-watcher` et `assisted-inbox-watcher` (`ui_bridge/mod.rs:333-401`) : les convertir en tâches conditionnelles armées uniquement quand `count(pending) > 0`.
- **Suppression du détour Node.js** : remplacer les appels à `resource-supervisor.mjs` dans `worker.rs:85,679` par un appel direct à `NativeResourceScheduler` + `ProcessGroup` commun (extrait de `local_chat/process_group.rs`).

### 5.3 Mémoire hybride SQLite FTS5 + vecteurs (sans Obsidian)

- **Emplacement recommandé** : **une base dédiée reconstruisible `memory_index.db`** (WAL, `synchronous = NORMAL`, `busy_timeout = 10s`, hors `track-content.db`) — pourquoi ?
  - Évite de bloquer les écritures transactionnelles de `track-content.db` (projets, timeline, `dispatch_jobs`) pendant l'indexation de textes longs, sous-titres, transcriptions et BLOBs de vecteurs.
  - Reste reconstructible à partir des sources canoniques (`project/` texte, compositions Studio, transcriptions, reçus `active_planner`, fils `local_chat`, catalogue templates) — aligné avec le modèle déjà éprouvé de `templates_catalog.db`.
  - Garde `b2_backup.rs` et `track-content.db` compacts.
- **Schéma hybride minimal (0 nouvelle dépendance C++/ONNX)** :
  1. `memory_docs(doc_id PRIMARY KEY, source_kind, project_id, entity_id, title, body, content_sha256, updated_at_ms, metadata_json)` — suivi incrémental par `content_sha256` (fini les `DELETE FROM templates_fts` complets de `template_catalog_db.rs:335`).
  2. `memory_docs_fts USING fts5(doc_id UNINDEXED, title, body, tags, tokenize='unicode61 remove_diacritics 2')` — plie les accents français nativement dans SQLite, exploite `bm25()` (prouvé par `template_catalog_db.rs:652`), fallback `AND -> OR` repris de `template_catalog_db.rs:454-470`.
  3. `memory_vectors(doc_id, chunk_index, model_id, dim, norm, vec_blob, PRIMARY KEY(doc_id, chunk_index, model_id))` — stockage binaire `f32` (ou quantifié `i8` + scale) et recherche cosine en Rust pur. À l'échelle locale (quelques milliers à ~30 000 chunks en 384–768 dim), un scan vectoriel contigu filtré par `project_id`/`source_kind` prend quelques millisecondes sans extension `sqlite-vec` ni recompilation C.
  4. **Fusion RRF (*Reciprocal Rank Fusion*)** : combiner `rank_fts` (BM25) et `rank_vec` (cosine) avec `1 / (60 + rank)` + léger boost exact sur `project_id` actif et récence.
  5. **Mutualisation** : extraire `fold_char`/`normalize_text`/`tokenize` de `agent_registry/search.rs:39-80` vers `tc-core`, puis migrer `intelli_search.rs` comme façade de requête vers `memory_index.db` (+ jointure lecture catalogue templates).
  6. **Génération d'embeddings (contrainte 0 € + release léger)** : **ne pas embarquer `ort`, `candle` ni `fastembed` dans `track-content-desktop`**. Passer par un job `memory_index` dans `dispatch_jobs` (asynchrone, basse priorité, borné) qui appelle soit un worker Python encapsulé (`EncapsulatedWorker`, conforme à la règle des 3 runtimes de [02-budget-automatisation.md](file:///c:/Users/kevin/Allproject/track_content/memory/agents/02-budget-automatisation.md)), soit une API gratuite configurée ; tant qu'aucun modèle d'embedding n'est actif, la recherche fonctionne en **FTS5 BM25 pur dégradé proprement** (zéro blocage, zéro erreur).

---

## 6. Matrice des risques de contention (SQLite, CEF, Release, Cross-platform)

| Catégorie | Risque identifié | Sévérité | Preuve fichier/ligne | Mitigation recommandée |
|---|---|---|---|---|
| **SQLite** | Rétrogradation silencieuse de `busy_timeout` de `10 s` à `2 s` sur `track-content.db` → `SQLITE_BUSY` sous rafale (CLI + UI + superviseur) | **Critique** | `storage/mod.rs:279` vs `agent_runtime/store.rs:82`, `active_planner/store.rs:181`, `autopilot/store.rs:68`, `vision_missions/store.rs:195`, `workspace_hub/store.rs:150`, etc. | Helper unique `storage::apply_busy_timeout()` (10 s) ; supprimer les appels locaux `2 s` sur la connexion partagée. |
| **SQLite** | 9 connexions simultanées dans `ActivePlannerStore::open()` (déclenché à chaque tour de Chat) | **Élevée** | `active_planner/store.rs:146-153`, `niche_forge/store.rs:99-101`, `creators_radar/store.rs:117-122`, `autopilot/store.rs:51-52`, `local_chat/runner.rs:362` | Partager un `Rc`/référence ou exposer une requête lecture seule directe `current_step_readonly(&Connection, project_id)` dans `local_chat`. |
| **SQLite** | Deux bases sans WAL ni `busy_timeout` + dérive de nom `track-content.sqlite` | **Élevée** | `editing_studio/voice_studio/store.rs:196`, `editing_studio/frame_studio/store.rs:28,33` | Migrer `frame_studio` vers `track-content.db` (après plan de migration données) ; appliquer WAL + `NORMAL` + `busy_timeout` à `voice_studio.db` et `templates_catalog.db`. |
| **SQLite** | Écritures permanentes au repos (`RuntimeActor` 4/s) amplifiant la pression WAL et bloquant `wal_checkpoint(TRUNCATE)` | **Élevée** | `agent_runtime/actor.rs:12,220-226`, `storage/maintenance.rs:145,153` | Heartbeat piloté par activité réelle ou cadence longue + arrêt des écritures à vide. |
| **SQLite** | Transactions non atomiques multi-requêtes (`active_planner/store_ops.rs`) et cross-DB (`assisted_generation` → `track-content.db` + `AiVideoQuotaStore`) | **Élevée** | `active_planner/store_ops.rs:86-255,419-605,609-805`, `assisted_generation/store.rs:668-735` | Englober `active_planner` dans une transaction `Immediate` unique ; journaliser un outbox idempotent pour les effets cross-DB de `assisted_generation`. |
| **SQLite** | Purges coûteuses à chaque insertion (`NOT IN ... LIMIT 5000`, `DELETE` daté) | **Moyenne** | `agent_runtime/store.rs:462`, `local_chat/store.rs:861` | Espacer par stride (comme `EVENT_PRUNE_STRIDE = 100`, `agent_runtime/store.rs:9,368`) ou confier au `maintenance.rs`. |
| **SQLite** | `assisted_generation/store.rs::list()` applique `LIMIT 200` avant le filtrage Rust + `snapshots.rs` sans `PRAGMA journal_mode = WAL` | **Moyenne** | `assisted_generation/store.rs:272-354`, `workspace_leases/snapshots.rs:71-76` | Filtrer en SQL `WHERE` ; unifier l'ouverture de `workspace_leases.db` dans `store.rs`. |
| **SQLite** | Maintenance / backup incomplets : `compact_storage` et `b2_backup.rs` ignorent les 6 bases satellites et les futures tables `dispatch_jobs` | **Moyenne** | `storage/maintenance.rs:309-332`, `editing_studio/asset_vault/b2_backup.rs:1` | Déclarer les règles de rétention `dispatch_jobs` dans `maintenance.rs` et documenter le périmètre de sauvegarde (reconstructibles vs autoritaires). |
| **SQLite** | Contention sur `scheduler.lock` (spin 40 ms) + absence d'équité FIFO + `Drop` sans mutex | **Moyenne** | `native_script_engine/scheduler.rs:80-89,225-282,465` | Centraliser l'admission dans `dispatch_jobs` (1 seul ordonnanceur FIFO in-process + bail disque uniquement pour les frontières inter-processus). |
| **CEF / UI** | `CefIdleReaper` endort CEF après 180 s (**30 s pendant un export**) sans savoir qu'un job `dispatch_jobs` / `assisted_generation` attend un téléchargement ou pilote CDP | **Critique** | `ui_v2/cef_idle_reaper.rs:6-8,96-109`, `ui_v2/mod.rs:638-660` | Exposer `dispatch.has_active_cef_jobs()` et l'inclure dans `sites_busy` ; sérialiser la lane `cef_bound` pour éviter deux jobs concurrents sur le même onglet/profil. |
| **CEF / UI** | Callback de téléchargement CEF ouvre et écrit `assisted_generation.db` + `track-content.db` + quota de façon synchrone | **Élevée** | `sites/flow_browser/provider_provenance.rs:15-75` | Enqueue rapide d'un événement/job `assisted_delivery` dans `dispatch_jobs` (ou garder seulement la résolution de `project_id` en lecture rapide sans bloquer sur `upsert_provenance`). |
| **CEF / UI** | `WebViewMemoryGuard` passe WebView2 en basse mémoire/veille après 30 s d'inactivité sans tenir compte des jobs UI-bound | **Moyenne** | `ui_v2/webview_memory_guard.rs:3-30` | Inclure l'état `dispatch_jobs` actif nécessitant WebView2 (`CanvasRenderer`/preview) dans `busy`. |
| **Release** | `worker.rs` échoue dur en `release` si `runtime/node.exe` est absent (dépendance `resource-supervisor.mjs`) | **Critique** | `worker.rs:85,679,956-971` | Basculer `worker.rs` sur `NativeResourceScheduler` pur Rust (supprime la dépendance à Node pour la supervision locale). |
| **Release** | `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = true`) : ajouter `ort`/`candle`/`fastembed`/`sqlite-vec` ferait exploser le temps de build, la taille binaire et le packaging DLL | **Élevée** | `Cargo.toml:23,135-138`, `Cargo.lock:1721-1723,2752-2754` | Zéro nouvelle crate ML/C++ native au démarrage : FTS5 bundled (déjà inclus) + cosinus Rust pur sur `BLOB` + embedding via worker Python encapsulé optionnel. |
| **Release / Crash** | `native_script_engine/runner.rs::hydrate_and_recover` ne persiste pas l'état récupéré sur disque ; `local_chat` laisse des messages `streaming` orphelins | **Moyenne** | `native_script_engine/runner.rs:236-252`, `local_chat/runner.rs` (absence de sweep au boot) | La passe de récupération au démarrage du superviseur `dispatch_jobs` doit marquer atomiquement en SQLite les jobs morts (`!is_pid_alive`) en `effect_indeterminate` ou `failed`/`queued` selon idempotence. |
| **Cross-platform** | `is_pid_alive` et `system_memory_mib` et `ChatProcessGroup` ont des stubs incomplets hors Windows | **Faible (Windows cible) / Élevée si portage** | `native_script_engine/scheduler.rs:173-176,206-210`, `workspace_leases/guard.rs:41-44`, `local_chat/process_group.rs:90-106`, `native_script_engine/runner.rs:201-204` | Factoriser `process_control` (`is_pid_alive`, `ProcessGroup` Win32 Job Object + POSIX `kill(-pgid)`) dans `tc-core` et documenter le statut Windows-first. |

---

## 7. Feuille de route incrémentale recommandée (sans régression, 0 €)

1. **Lot 0 — Hygiène SQLite & fondations communes (risque minimal, gain immédiat)**
   - Créer un helper unique `configure_sqlite_connection` (`WAL`, `NORMAL`, `busy_timeout = 10s`) et supprimer les 11 rétrogradations à `2s`.
   - Ajouter `busy_timeout` à `templates_catalog.db` et WAL + `busy_timeout` à `voice_studio.db` ; planifier la fusion de `track-content.sqlite` (`frame_studio`) dans `track-content.db`.
   - Remplacer `ActivePlannerStore::open()` dans `local_chat/runner.rs:362` par une lecture directe sur 1 connexion.
   - Espacer les purges `agent_action_history` et `chat_usage_events`.
   - Extraire `fold_char`/`normalize_text`/`tokenize` (`agent_registry/search.rs`) et `ChatProcessGroup` (`local_chat/process_group.rs`) dans `tc-core`.

2. **Lot 1 — Supervision Rust sans Node.js & zéro polling au repos**
   - Remplacer `resource-supervisor.mjs` dans `worker.rs` par un appel direct à `NativeResourceScheduler` + `ProcessGroup`.
   - Introduire `dispatch_jobs` (dans `track-content.db`, `TransactionBehavior::Immediate`, reprise de crash au boot) et le thread superviseur unique piloté par `Condvar` + `cli_notify` / `HostWakeup`.
   - Brancher `CefIdleReaper` et `WebViewMemoryGuard` sur `dispatch.has_active_cef_jobs()` / `has_active_ui_jobs()`.
   - Couper le heartbeat 250 ms à vide de `RuntimeActor` et rendre `vision-inbox-watcher` / `assisted-inbox-watcher` purement conditionnels (`pending > 0`).

3. **Lot 2 — Migration progressive des producteurs vers `dispatch_jobs`**
   - Aligner `site_jobs`, `worker.rs` (`runs`/`tasks`), `native_script_engine` (fin du JSON fichier concurrent), `local_chat` (reprise des `streaming` orphelins + cap de concurrence + quotas `usage.rs`) et la clôture asynchrone `assisted_generation` (hors callback CEF).
   - Conserver strictement séparés : `desktop_agent_commands`, `active_planner` (avec transactions `Immediate` corrigées), `workspace_leases` (avec connexion réutilisée sur heartbeat) et `agent_registry`.

4. **Lot 3 — Mémoire hybride `memory_index.db` (FTS5 BM25 + vecteurs BLOB + RRF)**
   - Reprendre le modèle `template_catalog_db.rs` avec `tokenize='unicode61 remove_diacritics 2'` et mises à jour incrémentales par `content_sha256`.
   - Ajouter `memory_vectors` (`BLOB` `f32`/`i8`) + cosine Rust pur + fusion RRF (`1/(60+rank)`), piloté par des jobs `memory_index` dans `dispatch_jobs`.
   - Dégrader gracieusement en FTS5 pur tant qu'aucun fournisseur d'embeddings 0 € (worker Python encapsulé ou API gratuite) n'est activé.
   - Brancher `editing_studio/intelli_search.rs` sur `memory_index.db` pour lever la limite codée en dur de `15 projets × 2 compositions`.

---

## 8. Points à trancher avant toute implémentation

1. **Emplacement de `dispatch_jobs`** : table dans `track-content.db` (avantage : transactions atomiques avec `active_planner`, `site_jobs`, `runs`, `vision_missions`, backup B2 déjà couvert) vs base dédiée `dispatch_jobs.db` (avantage : isolation des écritures fréquentes). Recommandation actuelle : **`track-content.db`** *une fois* `busy_timeout = 10s` uniformisé et le heartbeat 250 ms arrêté, car la majorité des producteurs atomiques y résident déjà.
2. **Emplacement de `memory_index.db`** : base reconstructible séparée (recommandé ci-dessus pour isoler les BLOBs vectoriels et le rebuild FTS5 du cœur transactionnel et des backups B2).
3. **Fournisseur d'embeddings 0 € retenu** : aucun (FTS5 seul au lot 3a), worker Python encapsulé (`EncapsulatedWorker`), ou API HTTP gratuite. Ce choix dicte le dimensionnement exact (`dim`, `f32` vs `i8`) de `memory_vectors`.
4. **Sort de `track-content.sqlite` (`frame_studio`)** : migration vers `track-content.db` (nécessite de vérifier si des profils utilisateurs possèdent déjà des données dans `track-content.sqlite`).

---

## 9. Contrôle d'intégrité de l'audit

- **Fichiers modifiés** : aucun (`git status -s` vide avant rédaction de ce rapport).
- **Fichier créé** : `backend/desktop/docs/architecture-review/ORCHESTRATOR-MEMORY-LOCAL-AUDIT.md`.
- **Builds / tests / commits exécutés** : aucun (conformément à la demande « 0 modification, 0 build, 0 commit »).
