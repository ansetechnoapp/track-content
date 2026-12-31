# LOT-STAB1-SPEC — Fiabilité Runtime, Unification SQLite, Anti-Panics & Boucle Rapide

- **Destinataire :** Agent d'implémentation local
- **Date :** 2026-12-30
- **Plan parent :** `backend/desktop/docs/stabilization-pro/MASTER-PLAN.md`
- **Base vérifiée :** `main` @ `814d9415`
- **Rapport obligatoire en fin de tâche :** `backend/desktop/docs/stabilization-pro/LOT-STAB1-REPORT.md`
- **Protocole obligatoire :** **Phase A 100 % Code-Only** (0 `cargo`, 0 `pnpm`, 0 `Invoke-MaintenanceGate.ps1` pendant l'écriture) → **Phase B 1 passe unique de vérification** à 100 % CPU.

---

## 0. Fichiers STRICTEMENT PROTÉGÉS & Garde-fous du Lot STAB-1

### Fichiers STRICTEMENT PROTÉGÉS (0 octet modifié dans STAB-1)
- `backend/desktop/Cargo.toml` et `backend/desktop/Cargo.lock` *(0 dépendance ajoutée ; `STAB-1` utilise 100 % std + crates déjà présentes)*
- `backend/desktop/browser-runtime/Cargo.toml` *(traité en `STAB-2`)*
- `backend/desktop/src/storage/mod.rs` *(protégé dans `STAB-1` — les 12 stores s'alignent déjà sur ses `10 s` via `tc_core::sqlite_pragmas`)*
- `frontend/desktop-ui/package.json` et `frontend/desktop-ui/pnpm-lock.yaml` *(Vitest/Biome en `STAB-2`)*
- `scripts/bridge-watch.ps1`
- `backend/desktop/docs/architecture-review/PRO-STABILIZATION-CLOUD-BRIEF.md` et `PRO-STABILIZATION-LOCAL-OPINION.md`

### Garde-fous techniques
- **0 `#[allow(dead_code)]` ajouté** ; **0 `std::process::Command::new` brut** (compatibilité `tests/no_unprotected_commands.rs`).
- **100 % ASCII pur** dans tous les `.ps1` modifiés (`Invoke-MaintenanceGate.ps1`, `Capture-PerfBaseline.ps1`).
- **Plafonds modularité :** 0 fichier Rust > 200 KiB, 0 fichier UI v2 > 45 KiB.
- **0 modification UI Svelte/TS dans `STAB-1`** : la Gate 6 vérifiera quand même `pnpm check` & `pnpm build` ventilés.

---

## 1. Inventaire exact des fichiers du Lot STAB-1

### Nouveau fichier Rust à créer (1 fichier, ≤ 6 KiB)
1. `backend/desktop/crates/tc-core/src/panic_hook.rs` — Hook de panique non-bloquant, journal rotatif borné (`logs/panic.log`, max 512 KiB) et helpers purs testables.

### Fichiers existants à modifier (22 fichiers vérifiés sur `main @ 814d9415`)
- **Socle `tc-core` (1) :**
  1. `backend/desktop/crates/tc-core/src/lib.rs` *(exporter `pub mod panic_hook;`)*
- **Unification SQLite `busy_timeout = 10 s` (12) :**
  2. `backend/desktop/src/assisted_generation/store.rs`
  3. `backend/desktop/src/capability_lab/store.rs`
  4. `backend/desktop/src/channel_analytics/store.rs`
  5. `backend/desktop/src/channel_plan/store.rs`
  6. `backend/desktop/src/creators_radar/store.rs`
  7. `backend/desktop/src/editing_studio/storyboard/store.rs`
  8. `backend/desktop/src/niche_forge/store.rs`
  9. `backend/desktop/src/vision_missions/store.rs`
  10. `backend/desktop/src/workspace_hub/store.rs`
  11. `backend/desktop/src/sites/bookmarks.rs`
  12. `backend/desktop/src/workspace_leases/store.rs`
  13. `backend/desktop/src/local_chat/store.rs`
- **Élimination des panics production, branche CLI & installation panic hook (4) :**
  14. `backend/desktop/src/ui_bridge/studio_rhythm.rs`
  15. `backend/desktop/src/editing_studio/store.rs`
  16. `backend/desktop/src/editing_studio/peak_profile.rs`
  17. `backend/desktop/src/desktop_main.rs`
- **Concurrence bornée `ui_bridge` & latence `cliInspect` (2) :**
  18. `backend/desktop/src/ui_bridge/mod.rs`
  19. `backend/desktop/src/ui_bridge/inspect_headless.rs`
- **Boucle qualité, CI & baseline perf (3) :**
  20. `backend/desktop/packaging/Invoke-MaintenanceGate.ps1`
  21. `backend/desktop/packaging/Capture-PerfBaseline.ps1`
  22. `.github/workflows/ci.yml`
- **Parité contractuelle (1 si requis) :**
  - `backend/desktop/src/ui_bridge/parity_contract_tests.rs` *(uniquement si nécessaire — ajouter `crates/tc-core/src/panic_hook.rs` dans `expected_paths` si le test vérifie les nouveaux modules socle ; aucun chemin existant n'est déplacé)*.

---

## 2. Spécification Détaillée par Chantier (Phase A — 100 % Code-Only)

### Chantier 1.1 — Unification SQLite `busy_timeout = 10 s` sur les 12 stores
**Problème vérifié (`[lu]`) :** `crates/tc-core/src/sqlite_pragmas.rs` définit déjà la constante canonique `DEFAULT_BUSY_TIMEOUT_MS = 10_000` ainsi que `apply_busy_timeout(&Connection)` et `configure_sqlite_connection(&Connection)`, mais 12 stores écrasent encore ce délai à `2 s` ou `250 ms`, créant des erreurs `SQLITE_BUSY` sous écriture concurrente CLI + UI v2.

**Modifications exactes :**
1. **9 stores partageant `track-content.db` via `Database::open()` :**
   - `src/assisted_generation/store.rs` (~L176)
   - `src/capability_lab/store.rs` (~L65)
   - `src/channel_analytics/store.rs` (~L128)
   - `src/channel_plan/store.rs` (~L130)
   - `src/creators_radar/store.rs` (~L133)
   - `src/editing_studio/storyboard/store.rs` (~L69)
   - `src/niche_forge/store.rs` (~L133)
   - `src/vision_missions/store.rs` (~L195)
   - `src/workspace_hub/store.rs` (~L150)
   → Remplacer l'appel manuel `database.connection.busy_timeout(Duration::from_secs(2))` (ou `from_millis(2000)`) par :
   ```rust
   crate::sqlite_pragmas::apply_busy_timeout(&database.connection)?;
   ```
   *(Adapter le `.map_err(...)` si le store renvoie une erreur typée autre que `String`, et retirer l'import `std::time::Duration` s'il devient inutilisé pour éviter tout warning Clippy.)*
2. **Lecture diagnostique `src/sites/bookmarks.rs:188-190` :**
   - Conserver `OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX` (aucune écriture ni création de schéma).
   - Remplacer `.busy_timeout(std::time::Duration::from_millis(250))` par `crate::sqlite_pragmas::apply_busy_timeout(&connection)?` (`10 s`, non-bloquant sous WAL pendant les écritures courantes et immunisé contre les courts checkpoints WAL).
3. **2 bases SQLite satellites dédiées :**
   - `src/workspace_leases/store.rs:86-94` (`from_connection`) : remplacer les appels manuels `busy_timeout(2_000)` + `execute_batch("PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 2000; PRAGMA synchronous = NORMAL;")` par :
     ```rust
     crate::sqlite_pragmas::configure_sqlite_connection(&connection)
         .map_err(LeaseError::store_error)?;
     ```
     *(Note : dans `tc-core` / `workspace_leases`, vérifier le préfixe d'import `crate::sqlite_pragmas` qui est dans le même crate `tc-core`.)*
   - `src/local_chat/store.rs:230-235` (`open_at`) : remplacer `busy_timeout(Duration::from_secs(2))` + `pragma_update("journal_mode", "WAL")` + `pragma_update("synchronous", "NORMAL")` par :
     ```rust
     crate::sqlite_pragmas::configure_sqlite_connection(&conn)?;
     ```
4. **Tests unitaires obligatoires :**
   - Vérifier / ajouter un test dans `workspace_leases/tests.rs` (ou `store.rs`) et dans `local_chat/store.rs` vérifiant via `PRAGMA busy_timeout` que la connexion ouverte est bien à `10_000` ms (`DEFAULT_BUSY_TIMEOUT_MS`).

---

### Chantier 1.2 — Suppression des panics production vérifiés & déduplication CLI
**Modifications exactes :**
1. **`src/ui_bridge/studio_rhythm.rs:234` (`sequencer_create`) :**
   - Remplacer :
     ```rust
     *composition = editor.active.unwrap();
     ```
     par :
     ```rust
     *composition = editor.active.ok_or_else(|| {
         "Composition active introuvable après création du séquenceur.".to_owned()
     })?;
     ```
2. **`src/editing_studio/store.rs:705-727` (`create_batch`) :**
   - Au lieu de construire un `Vec<serde_json::Value>` puis de relire `item["comment_id"].as_str().unwrap()` et `item["revision"].as_u64().unwrap()`, définir une petite struct locale typée :
     ```rust
     struct SelectedCommentRow {
         comment_id: String,
         revision: u64,
         frozen_json: String,
     }
     ```
     construite directement dans le `query_map` (en sérialisant exactement le même objet JSON dans `frozen_json` pour préserver le format `studio_correction_items.frozen_comment_json` à l'octet près), puis itérer sans aucun `.unwrap()`.
3. **`src/editing_studio/store.rs:942-960` (`submit_batch` / validation `outcome == "corrected"`) :**
   - Remplacer `result.verification_frame_index.unwrap()` (L955) en extrayant explicitement `let Some(verification_frame_index) = result.verification_frame_index else { return Err(...); };` avant le contrôle de bornes `>= output_version.frame_count`, puis passer `verification_frame_index` directement à `verification_index.point(verification_frame_index)`.
4. **`src/editing_studio/peak_profile.rs:108-115` et `:282` (`decode` + site L282) :**
   - Dans `decode(bytes: &[u8])` : remplacer les `try_into().unwrap()` par des slices typés sans panic :
     ```rust
     let bucket_bytes: [u8; 4] = bytes[4..8]
         .try_into()
         .map_err(|_| "En-tête du profil de crêtes invalide.".to_owned())?;
     let count_bytes: [u8; 4] = bytes[8..12]
         .try_into()
         .map_err(|_| "Compteur du profil de crêtes invalide.".to_owned())?;
     let bucket_us = u32::from_le_bytes(bucket_bytes) as i64;
     let count = u32::from_le_bytes(count_bytes) as usize;
     ```
     et dans la boucle `chunks_exact(4)` utiliser `[frame[0], frame[1], frame[2], frame[3]]` (zéro `try_into().unwrap()`).
   - Inspecter également L282 de `peak_profile.rs` et appliquer le même pattern `[frame[0], frame[1], frame[2], frame[3]]` (ou `map_err`).
5. **`src/desktop_main.rs:180-189` (branche CLI dupliquée) :**
   - Fusionner les deux bras `sites submit <path> --execute-now` et `sites submit --execute-now <path>` en un seul bras clair :
     ```rust
     [command, action, first, second]
         if command == "sites"
             && action == "submit"
             && (first == "--execute-now" || second == "--execute-now")
             && first != second =>
     {
         let path = if first == "--execute-now" { second } else { first };
         Some(sites::submit_and_execute_file(path)?)
     }
     ```
     *(Conserve exactement les deux ordres d'arguments tout en rejetant `--execute-now --execute-now` et en éliminant la duplication.)*

---

### Chantier 1.3 — `std::panic::set_hook` & Journal de crash borné (`crates/tc-core/src/panic_hook.rs`)
**Problème vérifié (`[lu]`) :** `src/main.rs:2` compile en `#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]` et il y a `0` `std::panic::set_hook` : tout panic dans la GUI disparaît silencieusement sans trace diagnostiquable.

**Spécification exacte :**
1. Créer `backend/desktop/crates/tc-core/src/panic_hook.rs` (exporté `pub mod panic_hook;` dans `crates/tc-core/src/lib.rs` et réexporté dans `tc_core` si besoin) :
   - Constante `MAX_PANIC_LOG_BYTES: u64 = 512 * 1024;` (512 KiB).
   - Fonction pure `pub fn format_panic_entry(timestamp_utc: &str, thread_name: &str, location: Option<(&str, u32, u32)>, message: &str, backtrace: &str) -> String`.
   - Fonction `pub fn append_bounded_panic_log(log_path: &Path, entry: &str, max_bytes: u64) -> std::io::Result<()>` :
     - Crée le dossier parent (`create_dir_all`) si absent.
     - Si `log_path` existe déjà et dépasse `max_bytes`, renomme en `panic.log.1` (écrase l'ancienne rotation `panic.log.1` si présente) avant de créer un nouveau `panic.log`.
     - Écrit l'entrée en mode append et flush.
   - Fonction `pub fn install_panic_hook()` protégée par un `Once` (idempotente) :
     - Capture le hook précédent (`let previous = std::panic::take_hook();`).
     - Dans le nouveau hook (enveloppé de façon 100 % fail-safe — aucun `.unwrap()` dans le hook !) :
       - Extrait le payload `&str` ou `String` (fallback `"<non-string panic payload>"`), le nom du thread courant, la localisation (`file:line:col`) et `std::backtrace::Backtrace::force_capture().to_string()`.
       - Résout le chemin `crate::desktop_data::root().map(|r| r.join("logs").join("panic.log"))` (avec fallback `std::env::temp_dir().join("track-content-panic.log")` si indisponible).
       - Appelle `let _ = append_bounded_panic_log(&log_path, &entry, MAX_PANIC_LOG_BYTES);`.
       - Appelle ensuite `previous(info);` afin de préserver intégralement le comportement stderr en CLI et sous `cargo test`.
2. Appeler `tc_core::panic_hook::install_panic_hook();` au tout début de `fn main()` dans `src/desktop_main.rs` (avant `resolve_launch_mode`).
3. **Tests unitaires dans `panic_hook.rs` (≥ 2 tests) :**
   - `format_panic_entry_includes_thread_location_message_and_backtrace`
   - `append_bounded_panic_log_rotates_when_exceeding_max_bytes` (sur `temp_dir` unique par `Uuid::new_v4()`).

---

### Chantier 1.4 — Concurrence bornée dans `src/ui_bridge/mod.rs` (`accept_loop`)
**Problème vérifié (`[lu]`) :** `src/ui_bridge/mod.rs:556-579` appelle `thread::Builder::new().name("ui-v2-bridge-conn").spawn(...)` pour chaque connexion TCP entrante sans aucune limite.

**Spécification exacte :**
1. Définir dans `src/ui_bridge/mod.rs` :
   ```rust
   const MAX_CONCURRENT_BRIDGE_CONNECTIONS: usize = 64;
   ```
2. Introduire un petit contrôleur atomique + garde RAII dans `src/ui_bridge/mod.rs` (zéro dépendance externe) :
   ```rust
   struct ConnectionLimiter {
       active: AtomicUsize,
       limit: usize,
   }
   ```
   - `try_acquire(self: &Arc<Self>) -> Option<ConnectionPermit>` via boucle `compare_exchange_weak` (jamais de dépassement concurrent).
   - `impl Drop for ConnectionPermit` décrémente `active` (`fetch_sub(1, Ordering::AcqRel)`), y compris en cas de panic ou de retour anticipé dans `handle_connection`.
3. Dans `accept_loop` :
   - Instancier `let limiter = Arc::new(ConnectionLimiter::new(MAX_CONCURRENT_BRIDGE_CONNECTIONS));`.
   - À chaque `Ok((mut stream, _))` :
     - Si `let Some(permit) = limiter.try_acquire()` → déplacer `_permit` dans la closure du thread `ui-v2-bridge-conn` (garantie de libération en fin de connexion).
     - Si `None` (pont saturé) → **ne pas spawner de thread** ; fixer `set_write_timeout(Some(Duration::from_millis(500)))`, écrire une réponse HTTP 503 propre (`HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nRetry-After: 1\r\nConnection: close\r\nContent-Length: ...\r\n\r\n{"schema_version":1,"ok":false,"error":{"code":"bridge_overloaded","message":"Pont local saturé : réessayez dans un instant."}}`) et fermer la socket.
   - Si `thread::Builder::spawn` échoue (`Err(_)`), libérer le `permit` automatiquement (par `Drop`) et renvoyer la même réponse `503`.
4. **Tests unitaires dans `src/ui_bridge/mod.rs` (≥ 2 tests) :**
   - `connection_limiter_enforces_cap_and_releases_on_drop`
   - `connection_limiter_allows_reacquire_after_saturation`

---

### Chantier 1.5 — Correction du timeout `cliInspect` (> 5 s) & bug `Capture-PerfBaseline.ps1`
**Causes racines vérifiées (`[lu]`) :**
1. `build_headless_inspect` (`src/ui_bridge/inspect_headless.rs:629-709`) ouvre SQLite ~10 fois de suite (chacune exécutant `create_dir_all`, 6 PRAGMAs dont `mmap_size = 128 MiB`, et `initialize_schema`) et exécute `build_timeline_and_studio_blocks` même quand ni `timeline` ni `studio` ne sont demandés.
2. `Capture-PerfBaseline.ps1:276` passe `-Extension ".rs"` à `Get-TopFiles` qui n'accepte que `-Root` et `-Filter` (`L31-37`), et lit uniquement des champs camelCase (`activeScreen`, `activeStudioView`, `clipCount`, `trackCount`, `nativeAudioAvailable`) alors que `desktop inspect --depth summary` renvoie du snake_case (`active_screen`, `active_studio_view`, `active_composition`, `native_audio`).

**Modifications exactes :**
1. **Mutualisation SQLite dans `src/ui_bridge/inspect_headless.rs` :**
   - Ouvrir `Database::open()` **une seule fois** dans `build_headless_inspect` (et `build_live_inspect` si applicable) et passer `Option<&Database>` aux helpers internes :
     - `build_drive_block_with_db(db: Option<&Database>, folder_id: &str, full: bool)` (en conservant `pub fn build_drive_block(...)` intacte en wrapper si appelée ailleurs),
     - `build_settings_block_with_db(db: Option<&Database>)` (éviter de rouvrir `Database::open()` dans `handle_settings_show()` quand une connexion est déjà ouverte).
   - Ouvrir `StudioStore::open()` **au plus une fois** et le partager entre `build_timeline_and_studio_blocks`, `build_audio_block` et `build_review_block` (via une méthode/helper prenant `&StudioStore` ou `Option<&StudioStore>`, sans rouvrir 4 fois `StudioStore::open()` !).
   - Ne pas appeler `build_timeline_and_studio_blocks` si ni `"timeline"` ni `"studio"` n'est demandé (ou quand `pid.is_empty()`), et ne pas ouvrir `DesignStore::open()` dans `build_review_block` si `pid.is_empty()` ou si `options.depth == InspectDepth::Summary` et que seuls les compteurs légers suffisent (conserver les mêmes clés JSON dans le schéma `desktop-inspect.v1.schema.json` !).
   - Vérifier que **tous les tests `inspect_tests.rs` passent sans régression de contrat JSON**.
2. **Correction `backend/desktop/packaging/Capture-PerfBaseline.ps1` (100 % ASCII pur) :**
   - L276 : retirer `-Extension ".rs"` de l'appel `Get-TopFiles -Root (Join-Path $desktopRoot "src") -Filter "*.rs"`.
   - L220-230 : supporter proprement le JSON snake_case retourné par `desktop inspect --depth summary` (avec repli camelCase pour rétrocompatibilité) sans violer `Set-StrictMode -Version Latest` (utiliser `PSObject.Properties.Match(...)` pour lire sans exception sur propriété absente) :
     - `activeScreen` ← `active_screen` / `activeScreen`
     - `activeStudioView` ← `active_studio_view` / `activeStudioView`
     - `clipCount` ← `active_composition.clip_count` / `timeline.clip_count` / `clipCount`
     - `trackCount` ← `active_composition.track_count` / `timeline.track_count` / `trackCount`
     - `nativeAudioAvailable` ← `native_audio.available` / `nativeAudioAvailable`

---

### Chantier 1.6 — Suppression du doublon 469 tests & ventilation `pnpm check` / `pnpm build`
**Causes racines vérifiées (`[lu]`) :**
- Dans `Invoke-MaintenanceGate.ps1:80,229` et `.github/workflows/ci.yml:129`, `cargo test --workspace --bins --tests` force Cargo à compiler, lier (`88,3 Mio`) et exécuter la suite complète de `track-content-desktop-agent-update` (`469 passed; 2 ignored`, `41,92 s`), car `--bins` outrepasse `test = false` dans `Cargo.toml:84` !
- En revanche, `cargo test --workspace --tests` (sans `--bins`) exécute **toutes les cibles dont `test = true`** : `tc-core` (`lib`, 145), `tc-studio` (`lib`, 1 393), `tc-agent-cli` (`lib`, 318), `track-content-desktop` (`bin`, 469) et `tests/no_unprotected_commands.rs` (7), tout en **ignorant** `track-content-desktop-agent-update` (`test = false`) et les doctests.

**Modifications exactes :**
1. **`backend/desktop/packaging/Invoke-MaintenanceGate.ps1` (100 % ASCII pur) :**
   - Séparer `$ClippyTargets = @("--workspace", "--bins", "--tests")` (afin que `agent_update.rs` reste bien compilé et linté par Clippy en ~3 s) et `$TestTargets = @("--workspace", "--tests")` pour Gate 5 (`cargo test`).
   - Mettre à jour le commentaire en tête de script (L14-16) pour documenter précisément pourquoi `--tests` (sans `--bins`) est utilisé en Gate 5 (respect de `test = false` sur `track-content-desktop-agent-update`, fin du doublon 469 tests).
   - Dans Gate 6 (`UI v2`), chronométrer **séparément** `pnpm check` (`$pnpmCheckSec`) et `pnpm build` (`$pnpmBuildSec`) avec `[System.Diagnostics.Stopwatch]` et afficher les deux durées dans le résumé du rapport Markdown (`check: Xs, build: Ys`).
2. **`.github/workflows/ci.yml` :**
   - Garder L116 : `cargo clippy --workspace --bins --tests -- -D warnings`.
   - Modifier L129 : remplacer `cargo test --workspace --bins --tests --no-fail-fast -- --test-threads=1` par :
     `cargo test --workspace --tests --no-fail-fast -- --test-threads=1`
   - Ajouter un commentaire concis expliquant la suppression du doublon `track-content-desktop-agent-update` (`test = false`).

---

## 3. Phase B — Passe Unique de Vérification (100 % CPU, après fin complète de Phase A)

Exécuter **dans cet ordre**, une seule fois à la fin de Phase A :
1. **Contrôle statique & invariants :**
   - Vérifier que `Cargo.toml`, `Cargo.lock`, `browser-runtime/Cargo.toml`, `src/storage/mod.rs`, `frontend/desktop-ui/package.json`, `frontend/desktop-ui/pnpm-lock.yaml`, `scripts/bridge-watch.ps1` ont **0 modification** (`git status`).
   - Vérifier **0 `#[allow(dead_code)]` ajouté** et **0 octet non-ASCII** dans tous les `.ps1`.
   - Vérifier qu'aucun `busy_timeout(Duration::from_secs(2))` ni `busy_timeout = 2000` ni `from_millis(250)` ne subsiste dans les 12 stores unifiés.
2. **Porte de Maintenance Unifiée (100 % CPU, sans `-Jobs 2`) :**
   - Exécuter **une seule fois** `backend/desktop/packaging/Invoke-MaintenanceGate.ps1` et exiger **`6/6 PASS` (`FAIL: 0, WARN: 0`)**.
   - Vérifier explicitement dans `backend/desktop/docs/maintenance-gate-report.md` :
     - **5 suites de tests exactement** (fin du doublon 469 tests : `145 + 1393+ + 318 + 469+ + 7`, **0** seconde suite de `469`),
     - **Durée Gate 5 en baisse nette** par rapport aux `493,7 s` initiaux,
     - **Ventilation `check: Xs, build: Ys`** visible dans Gate 6.
3. **Vérification réelle `cliInspect` & `Capture-PerfBaseline.ps1` :**
   - Exécuter une mesure rapide de `track-content-desktop.exe desktop inspect --depth summary` (binaire debug compilé) et mesurer son temps de réponse réel (cible **< 1 500 ms**, et en tout cas bien en dessous des 5 000 ms).
   - Exécuter `Capture-PerfBaseline.ps1 -Samples 1 -IntervalSeconds 1 -IncludeCliInspect` (vérifier 0 erreur `-Extension` et champs `cliInspect` valides si l'app tourne ou sortie propre sinon).
4. **Rédaction du rapport obligatoire :**
   - Écrire `backend/desktop/docs/stabilization-pro/LOT-STAB1-REPORT.md` contenant :
     - Fichiers créés/modifiés + diff résumé,
     - Résultats exacts de la Porte 6/6 (`durée totale`, ventilation des 5 suites de tests, ventilation `pnpm check` vs `pnpm build`),
     - Temps mesuré de `desktop inspect --depth summary` avant vs après,
     - Preuve `git status` confirmant les fichiers protégés intacts,
     - Éventuels résidus détectés à passer en `STAB-2`.
   - **Ne pas lancer de `git commit` automatique** avant validation de l'audit Cloud (ou respecter la préférence de l'utilisateur après audit).
