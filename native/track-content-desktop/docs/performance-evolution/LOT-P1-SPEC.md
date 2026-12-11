# LOT-P1-SPEC — Optimisation SQLite, Diagnostic par Table & Compactage Sûr (`track-content.db`)

- **Date :** 2026-12-10
- **Plan directeur :** `native/track-content-desktop/docs/performance-evolution/MASTER-PLAN.md`
- **Problème mesuré :** `track-content.db` atteint **1 096 288 Ko (~1,07 Go)**, sans aucun `VACUUM`, sans politique de rétention sur les tables d'historique, et sans les `PRAGMA` runtime complets sur `Database::open_at`.
- **Rapport obligatoire à produire :** `native/track-content-desktop/docs/performance-evolution/LOT-P1-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- Tout dossier `native/track-content-desktop/resources/ui-v2/` (réservé au Lot P2)
- Tout dossier `native/track-content-desktop/src/ui_v2/` (réservé au Lot P3)

### Fichiers à créer (2 nouveaux sous-modules propres)
1. `native/track-content-desktop/src/storage/maintenance.rs` *(cible < 25 Ko — pragmatique, modulaire, 100 % testé)*
2. `native/track-content-desktop/src/agent_cli/storage.rs` *(cible < 10 Ko — sous-commandes CLI `storage stats` et `storage compact`)*

### Fichiers existants à modifier (changements chirurgicaux uniquement)
1. `native/track-content-desktop/src/storage.rs` *(CRITIQUE : actuellement 203 490 o / plafond 204 800 o → ajouter **au maximum ~400 octets** : `pub(crate) mod maintenance;` + appel `maintenance::apply_runtime_pragmas(&connection, current_schema_version == 0)?;` dans `open_at`)*
2. `native/track-content-desktop/src/agent_cli.rs` *(ajouter `mod storage;`, 2 bras de dispatch `storage stats` / `storage compact`, et 1 ligne dans `print_help()`, taille finale **< 68 000 o**)*
3. `native/track-content-desktop/src/agent_registry/catalog_cli_tools.rs` *(enregistrer `cli.storage.stats` et `cli.storage.compact` dans le registre SSOT)*
4. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `src/storage/maintenance.rs` et `src/agent_cli/storage.rs` à `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Garde-fous absolus
- **NE PAS lancer `storage compact --apply` ni `--vacuum` sur la vraie base utilisateur pendant l'implémentation !**
  - Sur la vraie base utilisateur (`%USERPROFILE%\.track-content\TrackContent\Desktop\track-content.db`), exécuter **UNIQUEMENT** les deux commandes **100 % lecture seule** :
    1. `storage stats`
    2. `storage compact` *(dry-run par défaut, sans `--apply` ni `--vacuum`)*
  - Tous les tests de mutation (`--apply`, `--vacuum`, rétention, intégrité) s'exécutent exclusivement dans des dossiers temporaires isolés (`std::env::temp_dir()`) via `cargo test`.
- **Zéro `#[allow(dead_code)]`** ajouté.
- **0 fichier `.rs` > 204 800 octets (200 Ko)**.

---

## 1. Étape 1 — Optimisations `PRAGMA` à l'ouverture (`src/storage/maintenance.rs` + `src/storage.rs`)

### 1.1 Fonction `pub(crate) fn apply_runtime_pragmas(connection: &Connection, is_fresh_db: bool) -> Result<(), String>`
Appelée depuis `Database::open_at` (`src/storage.rs`) :
- **Avant** la création des tables lorsque `is_fresh_db == true` (`current_schema_version == 0`) :
  - `PRAGMA auto_vacuum = INCREMENTAL;`
- **Systématiquement** après `PRAGMA journal_mode = WAL;` :
  ```sql
  PRAGMA synchronous = NORMAL;
  PRAGMA temp_store = MEMORY;
  PRAGMA cache_size = -16000;
  PRAGMA mmap_size = 134217728;
  PRAGMA wal_autocheckpoint = 1000;
  ```
- Si un pragma optionnel comme `mmap_size` échoue sur un environnement restreint, ne pas bloquer l'ouverture : ignorer uniquement `mmap_size` si nécessaire, mais retourner une erreur explicite sur `synchronous` / `temp_store` / `cache_size`.
- Ne PAS modifier `CURRENT_SCHEMA_VERSION` (reste à `18`).

### 1.2 Résolution fiable du chemin SQLite (`pub(crate) fn database_file_path(connection: &Connection) -> Option<PathBuf>`)
`Database` ne stocke pas de `PathBuf` en champ. Utiliser `PRAGMA database_list;` (colonne 1 = `"main"`, colonne 2 = chemin du fichier ; retourner `None` si vide / `:memory:`).
Cette méthode fonctionne identiquement pour `Database::open()` et `Database::open_at(&temp_dir)`.

---

## 2. Étape 2 — Diagnostic complet lecture seule (`Database::storage_stats`)

Créer dans `src/storage/maintenance.rs` les structures sérialisables (`#[derive(Clone, Debug, Serialize)]`, `#[serde(rename_all = "snake_case")]`) :

```rust
pub struct StorageTableStat {
    pub table_name: String,
    pub row_count: u64,
    pub payload_bytes: u64,
    pub dbstat_bytes: Option<u64>,
}

pub struct StorageStatsReport {
    pub schema_version: u32,           // 1
    pub database_path: Option<String>,
    pub db_file_bytes: u64,
    pub wal_file_bytes: u64,
    pub shm_file_bytes: u64,
    pub total_disk_bytes: u64,
    pub page_size: u64,
    pub page_count: u64,
    pub freelist_count: u64,
    pub freelist_bytes: u64,
    pub journal_mode: String,
    pub synchronous_mode: i64,
    pub auto_vacuum_mode: i64,
    pub dbstat_available: bool,
    pub tables: Vec<StorageTableStat>, // trié décroissant par dbstat_bytes.unwrap_or(payload_bytes), puis row_count
    pub retention_preview: CompactStoragePreview,
}
```

### Règles de collecte (`Database::storage_stats(&self)`)
1. Lire les `PRAGMA` : `page_size`, `page_count`, `freelist_count`, `journal_mode`, `synchronous`, `auto_vacuum`.
2. Lire la taille disque réelle (`fs::metadata(...).len()`) de `<db>`, `<db>-wal`, `<db>-shm` (`0` si absent).
3. Lister dynamiquement toutes les tables utilisateur présentes via :
   `SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name`
   *(sécurité absolue : ne jamais supposer qu'une table optionnelle existe, afin de fonctionner sur n'importe quelle base ou fixture de test)*.
4. Tenter une requête `SELECT name, SUM(pgsize) FROM dbstat GROUP BY name` :
   - Si elle réussit : `dbstat_available = true` et renseigner `dbstat_bytes` par table (et inclure les plus gros index ou agréger par table).
   - Si `dbstat` n'est pas compilé dans `rusqlite` : `dbstat_available = false`, `dbstat_bytes = None`, **sans erreur**.
5. Pour chaque table existante dans `sqlite_master` :
   - Compter `SELECT COUNT(*) FROM "<table_name>"` (nom validé strictement `[a-zA-Z0-9_]+`).
   - Calculer `payload_bytes` via `COALESCE(SUM(length(CAST(<col> AS BLOB))), 0)` sur les colonnes TEXT/BLOB connues (ou détectées via `PRAGMA table_info("<table>")` pour toute colonne de type `TEXT` ou `BLOB`). Cela garantit un diagnostic exact **même sans `dbstat`** sur 100 % des tables de la base !
6. Calculer `retention_preview` en appelant la logique dry-run par défaut (`CompactStorageOptions::default()`) pour montrer immédiatement combien de lignes et d'octets sont récupérables.

---

## 3. Étape 3 — Compactage sûr & Rétention conservatrice (`Database::compact_storage`)

### 3.1 Options (`CompactStorageOptions`)
```rust
#[derive(Clone, Debug)]
pub struct CompactStorageOptions {
    pub apply: bool,                  // défaut: false (dry-run strict)
    pub vacuum: bool,                 // défaut: false
    pub keep_revisions: usize,        // défaut: 10 (min: 1)
    pub keep_events_per_project: usize, // défaut: 500 (min: 50)
    pub keep_operations_per_project: usize, // défaut: 50 (min: 10)
    pub retention_days: u64,          // défaut: 30 (min: 1)
    pub prune_browser_storage: bool,  // défaut: false (opt-in explicite uniquement)
}
```

### 3.2 Règles de sélection des lignes éligibles (EXACTES et conservatrices)
Pour chaque table, vérifier d'abord son existence dans `sqlite_master` (si absente → 0 ligne éligible, pas d'erreur) :

1. **`project_revisions`** (si `projects` et `project_revisions` existent) :
   - Ne **JAMAIS** supprimer une ligne dont `project_revisions.revision = projects.current_revision`.
   - Conserver en plus les `keep_revisions` révisions les plus récentes (`ORDER BY revision DESC`) par `project_id`.
   - Condition SQL de ciblage sûre :
     ```sql
     WHERE NOT EXISTS (
       SELECT 1 FROM projects p
       WHERE p.project_id = project_revisions.project_id
         AND p.current_revision = project_revisions.revision
     )
     AND rowid NOT IN (
       SELECT rowid FROM (
         SELECT rowid,
                ROW_NUMBER() OVER (PARTITION BY project_id ORDER BY revision DESC) AS rn
         FROM project_revisions
       ) WHERE rn <= ?1
     )
     ```
2. **`studio_events`** (si existe) :
   - Conserver les `keep_events_per_project` événements les plus récents (`ORDER BY event_id DESC`) par `project_id`.
3. **`operations`** (si existe) :
   - Ne cibler **que** les statuts terminaux (`status IN ('completed', 'failed', 'cancelled')`), **ET** `created_at_ms < cutoff_ms` (`now_ms - retention_days * 86_400_000`), **ET** hors des `keep_operations_per_project` opérations les plus récentes par `project_id`.
4. **Tables d'historique agent** (`desktop_agent_events`, `desktop_agent_commands`, `agent_action_history` — si elles existent dans cette base) :
   - `agent_action_history` : purger `created_at_ms < cutoff_ms` (en vérifiant la colonne timestamp présente via `PRAGMA table_info`).
   - `desktop_agent_events` : purger les entrées âgées de plus de `retention_days` jours (hors les 200 plus récentes).
   - `desktop_agent_commands` : purger uniquement les commandes terminales (`status NOT IN ('pending', 'running', 'queued')`) âgées de plus de `retention_days` jours.
5. **`browser_storage_entries`** (si existe) :
   - **Si `prune_browser_storage == false` (défaut) :** `eligible_rows = 0` (ne jamais toucher, mais reporter `browser_storage_bytes` dans les stats pour visibilité).
   - **Si `prune_browser_storage == true` :** éligible à la purge complète (avec traçabilité exacte du nombre de lignes et d'octets libérés).

### 3.3 Exécution sûre (`apply == true`)
1. **Dry-run (`apply == false`) :** exécuter uniquement les `SELECT COUNT(*), COALESCE(SUM(...), 0)` correspondants, ne rien écrire, retourner `applied: false`, `vacuum_executed: false`, `backup_path: None`.
2. **Mode `apply == true` sans `vacuum` :**
   - Ouvrir une transaction `TransactionBehavior::Immediate`, exécuter les `DELETE` sur les tables éligibles, valider `commit()`.
   - Exécuter ensuite `PRAGMA incremental_vacuum(2000); PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;`.
3. **Mode `apply == true` avec `vacuum == true` :**
   - **Sauvegarde WAL-safe obligatoire AVANT toute écriture/VACUUM :**
     - Si la base est sur disque (`database_file_path` présent), créer/écraser un unique fichier de sécurité adjacent `track-content.db.pre-vacuum.bak` (en passant par `track-content.db.pre-vacuum.bak.tmp` puis `fs::rename`, pour ne jamais laisser de backup corrompu ni accumuler plusieurs fichiers de 1 Go sur le disque).
     - Utiliser **`rusqlite::backup::Backup::new(&self.connection, &mut dst)`** (`run_to_completion(200, Duration::from_millis(5), None)`) afin que la sauvegarde soit atomique et cohérente même en mode WAL.
   - Exécuter ensuite la transaction `DELETE` + `commit()`.
   - Exécuter `PRAGMA auto_vacuum = INCREMENTAL;` puis `VACUUM;` puis `PRAGMA wal_checkpoint(TRUNCATE); PRAGMA optimize;`.
   - Exécuter `PRAGMA integrity_check;` et vérifier que le résultat est `"ok"` (sinon retourner une erreur explicite indiquant le chemin du backup `track-content.db.pre-vacuum.bak`).
4. Retourner un `CompactStorageReport` JSON structuré contenant :
   - `schema_version: 1`, `applied`, `vacuum_executed`, `backup_path`, `integrity_ok`,
   - `options` (paramètres effectifs),
   - `before: { db_file_bytes, wal_file_bytes, total_disk_bytes, freelist_bytes }`,
   - `after: { db_file_bytes, wal_file_bytes, total_disk_bytes, freelist_bytes }`,
   - `reclaimed_disk_bytes: i64`,
   - `tables: Vec<{ table_name, eligible_rows, deleted_rows, estimated_payload_bytes }>`,
   - `duration_ms`.

---

## 4. Étape 4 — Exposition CLI & Registre Agent-First

### 4.1 Nouveau module `native/track-content-desktop/src/agent_cli/storage.rs` (< 10 Ko)
Exposer deux fonctions appelées depuis `src/agent_cli.rs` :
1. `pub(super) fn stats() -> Result<(), String>`
   - Ouvre `Database::open()?`, appelle `database.storage_stats()?`, affiche en JSON via `super::print_json(...)`.
2. `pub(super) fn compact(args: &[String]) -> Result<(), String>`
   - Parse strictement les drapeaux autorisés (refuser tout drapeau inconnu avec message clair) :
     - `--apply`
     - `--vacuum` *(exige `--apply`, sinon refuser proprement : `"--vacuum exige --apply."`)*
     - `--keep-revisions <N>` *(entier `>= 1`)*
     - `--keep-events <N>` *(entier `>= 50`)*
     - `--keep-operations <N>` *(entier `>= 10`)*
     - `--retention-days <N>` *(entier `>= 1`)*
     - `--prune-browser-storage`
   - Ouvre `Database::open()?`, appelle `database.compact_storage(opts)?`, affiche en JSON via `super::print_json(...)`.

### 4.2 Branchement minimal dans `src/agent_cli.rs`
- Ajouter `mod storage;` en tête.
- Dans `dispatch(args)`:
  ```rust
  [command, action] if command == "storage" && action == "stats" => storage::stats(),
  [command, action, rest @ ..] if command == "storage" && action == "compact" => {
      storage::compact(rest)
  }
  ```
- Ajouter 1 ligne dans `print_help()` :
  `  Storage SQLite: storage stats | storage compact [--apply] [--vacuum] [--keep-revisions N] [--retention-days N] [--prune-browser-storage]`

### 4.3 Registre SSOT (`src/agent_registry/catalog_cli_tools.rs`)
Enregistrer les 2 commandes sous `Domain::Settings` :
- `cli.storage.stats` (`Category::Inspect`, `RiskLevel::Read`, `HumanGate::None`, `idempotent: true`, `supports_dry_run: false`, `keywords: &["storage", "sqlite", "db", "stats", "taille", "disque", "vacuum", "performance"]`, `typical_next: &["cli.storage.compact"]`)
- `cli.storage.compact` (`Category::Manage`, `RiskLevel::Write`, `HumanGate::ConfirmFlag`, `idempotent: false`, `supports_dry_run: true`, `keywords: &["storage", "sqlite", "compact", "vacuum", "purge", "retention", "performance"]`, `typical_predecessors: &["cli.storage.stats"]`, `typical_next: &["cli.storage.stats"]`)

Vérifier que tous les tests d'intégrité de `src/agent_registry/tests.rs` (unicité des IDs, résolution des `typical_next` / `typical_predecessors`, recherche FR/EN) passent.

---

## 5. Tests unitaires obligatoires (`src/storage/maintenance.rs`)

Écrire et faire passer **au minimum ces 5 tests unitaires** dans `#[cfg(test)] mod tests` de `src/storage/maintenance.rs` :
1. `runtime_pragmas_enable_wal_normal_sync_cache_and_incremental_auto_vacuum` : vérifie `journal_mode == "wal"`, `synchronous == 1` (`NORMAL`), `auto_vacuum == 2` (`INCREMENTAL`) sur une base neuve créée via `Database::open_at`.
2. `storage_stats_reports_pages_freelist_and_table_payload_bytes` : insère des lignes dans `projects`, `project_revisions`, `browser_storage_entries` et vérifie les compteurs exacts (`row_count`, `payload_bytes > 0`, `page_count > 0`, `db_file_bytes > 0`).
3. `compact_dry_run_never_mutates_and_apply_preserves_current_revision` : crée 15 révisions d'un projet (avec `current_revision = 1` volontairement ancienne pour tester le garde-fou !), vérifie que le dry-run ne supprime rien, puis que `apply: true, keep_revisions: 3` conserve obligatoirement la `current_revision` (1) + les 3 plus récentes (15, 14, 13) et supprime uniquement les 11 intermédiaires (2..12).
4. `compact_respects_browser_storage_opt_in_and_retention_rules` : vérifie que `browser_storage_entries` est intact par défaut (`prune_browser_storage: false`), qu'il est purgé uniquement avec `prune_browser_storage: true`, et que les opérations non terminales (`running`) ne sont jamais supprimées même anciennes.
5. `compact_with_vacuum_creates_wal_backup_reclaims_disk_space_and_passes_integrity_check` : insère ~2 Mo de données réparties sur d'anciennes révisions, lance `compact_storage` avec `apply: true, vacuum: true, keep_revisions: 2`, vérifie :
   - `backup_path` existe et passe lui-même `PRAGMA integrity_check == "ok"`,
   - `integrity_ok == true`,
   - `after.freelist_count == 0` et `after.db_file_bytes < before.db_file_bytes` (gain disque réel mesuré).

---

## 6. Portes de validation obligatoires (séquentielles — TOUTES à code retour 0)

Exécuter dans cet ordre exact et consigner les sorties exactes dans `native/track-content-desktop/docs/performance-evolution/LOT-P1-REPORT.md` :

1. **Contrôle fichiers protégés :** `git status --short` — vérifier que `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/` et `src/ui_v2/` sont 100 % intouchés.
2. **Contrôle modularité strict (tailles exactes en octets) :**
   - `src/storage.rs` **<= 204 800 o** (cible <= 204 200 o)
   - `src/storage/maintenance.rs` **< 25 600 o**
   - `src/agent_cli.rs` **< 68 000 o**
   - `src/agent_cli/storage.rs` **< 10 240 o**
   - **0 fichier `.rs` > 204 800 o** dans tout `native/track-content-desktop/src/`.
3. **Compilation & Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
   *(doit retourner code 0, 0 warning, 0 `#[allow(dead_code)]` ajouté).*
4. **Tests unitaires ciblés + suite complète :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop storage::maintenance --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- --test-threads=1
   ```
5. **Diagnostic LECTURE SEULE sur la vraie base `track-content.db` (1,07 Go) :**
   ```powershell
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact storage stats
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact storage compact
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "sqlite vacuum compact" --limit 5
   ```
   **NE PAS passer `--apply` ni `--vacuum` sur la vraie base dans cette étape :** reporter la sortie JSON complète (Top 15 tables, `freelist_bytes`, `retention_preview`, `browser_storage_entries`) dans `LOT-P1-REPORT.md` afin que l'Architecte et l'utilisateur décident en connaissance de cause des paramètres exacts avant le compactage réel.
