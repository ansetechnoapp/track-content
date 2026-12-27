# LOT P1 — Rapport d’implémentation et de validation

- **Date de validation :** 2026-12-10
- **Spécification :** [LOT-P1-SPEC.md](./LOT-P1-SPEC.md)
- **Base diagnostiquée :** `%USERPROFILE%\.track-content\TrackContent\Desktop\track-content.db`
- **Résultat :** toutes les portes finales de la Section 6 passent. Aucun `--apply` ni `--vacuum` n’a été exécuté sur la base utilisateur.

## Résumé des changements

- `storage::maintenance` configure les PRAGMA runtime, identifie le fichier SQLite, dresse les statistiques table par table, prévisualise la rétention et applique celle-ci dans une transaction immédiate. `VACUUM` requiert `apply`, crée une sauvegarde WAL-safe adjacente et vérifie l’intégrité après compactage.
- Le compactage conserve toujours la révision courante, applique les seuils de conservation demandés et laisse `browser_storage_entries` intact par défaut.
- `storage stats` et `storage compact` sont exposés dans le CLI et dans le catalogue Agent-First; les deux sous-modules sont inclus dans le contrat de présence.
- Les lectures `agent search`, `storage stats` et `storage compact` sans `--apply` ne sont pas enregistrées dans `agent_action_history`, afin que ces diagnostics restent sans écriture sur la base.

## Effets de bord et sûreté de la base réelle

Les tests de mutation, y compris `--vacuum`, ont utilisé exclusivement des bases créées dans `std::env::temp_dir()`. Les trois commandes finales sur la base réelle étaient des lectures et leur compactage était un dry-run (`applied=false`, `vacuum_executed=false`).

**Incident à signaler :** lors du tout premier passage des trois commandes de diagnostic, avant l’ajout de l’exclusion du journal CLI, le wrapper commun a ajouté une entrée d’audit par commande. Le premier relevé affichait 34 lignes dans `agent_action_history`; le relevé final en affiche 37. Le garde-fou a été corrigé puis les trois commandes ont été rejouées sans nouvel enregistrement. Ces trois entrées historiques antérieures n’ont pas été supprimées : les effacer aurait constitué une nouvelle mutation non autorisée de la base réelle. Aucun autre compactage ou VACUUM n’a été appliqué à cette base.

La base existante conserve `auto_vacuum_mode=0`; l’activation `INCREMENTAL` est limitée aux nouvelles bases, car SQLite ne peut pas changer ce mode sur une base remplie sans reconstruire celle-ci. Le rapport expose cette valeur sans tenter de la modifier.

## Porte 1 — État Git et fichiers protégés

Sortie exacte de `git status --short` au contrôle final précédant la rédaction de ce rapport :

```text
 M native/track-content-desktop/docs/INDEX.md
 M native/track-content-desktop/src/agent_cli.rs
 M native/track-content-desktop/src/agent_registry/catalog_cli_tools.rs
 M native/track-content-desktop/src/storage.rs
 M native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs
 M scripts/bridge-watch.ps1
?? native/track-content-desktop/docs/bridge-v3/
?? native/track-content-desktop/docs/performance-evolution/
?? native/track-content-desktop/packaging/Capture-PerfBaseline.ps1
?? native/track-content-desktop/src/agent_cli/storage.rs
?? native/track-content-desktop/src/storage/maintenance.rs
```

Le répertoire `docs/performance-evolution/`, `docs/INDEX.md`, `scripts/bridge-watch.ps1`, `docs/bridge-v3/` et `packaging/Capture-PerfBaseline.ps1` étaient déjà présents dans l’état de travail initial. Aucun des fichiers protégés n’apparaît dans le statut ciblé ou dans le diff ciblé :

```text
--- PROTECTED PATH STATUS ---
--- PROTECTED DIFF ---
```

`Cargo.toml`, `Cargo.lock`, `resources/ui-v2/` et `src/ui_v2/` sont restés intacts.

## Porte 2 — Tailles exactes

```text
src\storage.rs 203436
src\storage\maintenance.rs 25432
src\agent_cli.rs 66595
src\agent_cli\storage.rs 2527
oversized_rs_files 0
added_allow_dead_code 0
```

Les quatre plafonds sont respectés; `src/storage.rs` respecte aussi la cible stricte de 204 200 octets. Aucun `.rs` de `src/` ne dépasse 204 800 octets. Aucun `#[allow(dead_code)]` n’a été ajouté.

## Porte 3 — Clippy strict

Commande :

```powershell
cargo clippy --manifest-path native\track-content-desktop\Cargo.toml --bins --tests --jobs 2 -- -D warnings
```

Sortie finale :

```text
    Checking track-content-desktop v0.1.0 (C:\Users\kevin\Allproject\track_content\native\track-content-desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3m 37s
```

Code retour : `0`, aucun avertissement.

## Porte 4 — Tests ciblés et suite complète

Commandes exécutées séquentiellement :

```powershell
cargo test --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop storage::maintenance --jobs 2 -- --test-threads=1
cargo test --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1
cargo test --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
cargo test --manifest-path native\track-content-desktop\Cargo.toml --bins --tests --jobs 2 -- --test-threads=1
```

Résultats exacts :

```text
storage::maintenance: 5 passed; 0 failed; 0 ignored; 0 measured; 1357 filtered out; finished in 2.05s
agent_registry: 19 passed; 0 failed; 0 ignored; 0 measured; 1343 filtered out; finished in 8.09s
parity_contract_tests: 3 passed; 0 failed; 0 ignored; 0 measured; 1359 filtered out; finished in 0.05s
track-content-desktop binary: test result: ok. 1359 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 255.07s
track-content-desktop-agent_update binary: test result: ok. 1359 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 242.15s
no_unprotected_commands integration tests: test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 23.61s
```

Suite complète : code retour `0`; 2 725 tests réussis (2 718 unitaires sur deux binaires et 7 tests d’intégration), 6 ignorés, 0 échec.

## Porte 5 — Diagnostics CLI en lecture seule

Les trois commandes ci-dessous ont été relancées après neutralisation du journal d’action pour les commandes de lecture.

### `storage stats`

Commande :

```powershell
cargo run --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop -- --compact storage stats
```

Sortie JSON exacte :

```json
{"schema_version":1,"database_path":"C:\\Users\\kevin\\.track-content\\TrackContent\\Desktop\\track-content.db","db_file_bytes":1122598912,"wal_file_bytes":0,"shm_file_bytes":32768,"total_disk_bytes":1122631680,"page_size":4096,"page_count":274072,"freelist_count":135,"freelist_bytes":552960,"journal_mode":"wal","synchronous_mode":1,"auto_vacuum_mode":0,"dbstat_available":true,"tables":[{"table_name":"desktop_agent_events","row_count":96201,"payload_bytes":1020815056,"dbstat_bytes":1098833920},{"table_name":"desktop_agent_commands","row_count":2749,"payload_bytes":12973454,"dbstat_bytes":15220736},{"table_name":"desktop_agent_sessions","row_count":531,"payload_bytes":2827005,"dbstat_bytes":3895296},{"table_name":"studio_compositions","row_count":11,"payload_bytes":1460757,"dbstat_bytes":1499136},{"table_name":"studio_script_visual_documents","row_count":5,"payload_bytes":845018,"dbstat_bytes":860160},{"table_name":"operations","row_count":72,"payload_bytes":133860,"dbstat_bytes":241664},{"table_name":"project_revisions","row_count":30,"payload_bytes":198324,"dbstat_bytes":225280},{"table_name":"studio_design_revisions","row_count":148,"payload_bytes":109788,"dbstat_bytes":192512},{"table_name":"studio_script_visual_transfer_operations","row_count":22,"payload_bytes":83607,"dbstat_bytes":122880},{"table_name":"studio_script_visual_transfers","row_count":22,"payload_bytes":47187,"dbstat_bytes":114688},{"table_name":"studio_events","row_count":167,"payload_bytes":71065,"dbstat_bytes":102400},{"table_name":"site_jobs","row_count":11,"payload_bytes":39843,"dbstat_bytes":69632},{"table_name":"app_settings","row_count":22,"payload_bytes":52789,"dbstat_bytes":65536},{"table_name":"studio_design_frames","row_count":108,"payload_bytes":12420,"dbstat_bytes":57344},{"table_name":"artifacts","row_count":71,"payload_bytes":36753,"dbstat_bytes":57344},{"table_name":"studio_versions","row_count":7,"payload_bytes":2199,"dbstat_bytes":24576},{"table_name":"studio_design_scenes","row_count":20,"payload_bytes":2105,"dbstat_bytes":16384},{"table_name":"project_registry","row_count":16,"payload_bytes":3647,"dbstat_bytes":16384},{"table_name":"project_registry_sync_receipts","row_count":16,"payload_bytes":6850,"dbstat_bytes":16384},{"table_name":"browser_storage_entries","row_count":0,"payload_bytes":0,"dbstat_bytes":16384},{"table_name":"studio_correction_batches","row_count":0,"payload_bytes":0,"dbstat_bytes":16384},{"table_name":"studio_design_claims","row_count":0,"payload_bytes":0,"dbstat_bytes":16384},{"table_name":"studio_design_comments","row_count":0,"payload_bytes":0,"dbstat_bytes":16384},{"table_name":"visual_variation_watchers","row_count":0,"payload_bytes":0,"dbstat_bytes":16384},{"table_name":"agent_action_history","row_count":37,"payload_bytes":1434,"dbstat_bytes":12288},{"table_name":"capcut_links","row_count":16,"payload_bytes":2276,"dbstat_bytes":12288},{"table_name":"studio_renders","row_count":6,"payload_bytes":679,"dbstat_bytes":12288},{"table_name":"import_receipts","row_count":3,"payload_bytes":1883,"dbstat_bytes":12288},{"table_name":"studio_script_visual_agent_imports","row_count":3,"payload_bytes":537,"dbstat_bytes":12288},{"table_name":"agent_task_claims","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"audacity_links","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"browser_media_artifacts","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"browser_media_operations","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"browser_storage_stores","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"media_assets","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"runs","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"studio_comments","row_count":0,"payload_bytes":0,"dbstat_bytes":12288},{"table_name":"projects","row_count":16,"payload_bytes":1226,"dbstat_bytes":8192},{"table_name":"site_ui_requests","row_count":9,"payload_bytes":403,"dbstat_bytes":8192},{"table_name":"local_media_probe_cache","row_count":6,"payload_bytes":1247,"dbstat_bytes":8192},{"table_name":"studio_design_requests","row_count":4,"payload_bytes":1204,"dbstat_bytes":8192},{"table_name":"studio_design_boards","row_count":3,"payload_bytes":129,"dbstat_bytes":8192},{"table_name":"studio_design_drafts","row_count":3,"payload_bytes":333,"dbstat_bytes":8192},{"table_name":"studio_drafts","row_count":1,"payload_bytes":282,"dbstat_bytes":8192},{"table_name":"browser_import_files","row_count":0,"payload_bytes":0,"dbstat_bytes":8192},{"table_name":"browser_storage_databases","row_count":0,"payload_bytes":0,"dbstat_bytes":8192},{"table_name":"studio_comment_revisions","row_count":0,"payload_bytes":0,"dbstat_bytes":8192},{"table_name":"studio_correction_items","row_count":0,"payload_bytes":0,"dbstat_bytes":8192},{"table_name":"studio_design_comment_revisions","row_count":0,"payload_bytes":0,"dbstat_bytes":8192},{"table_name":"tasks","row_count":0,"payload_bytes":0,"dbstat_bytes":8192},{"table_name":"visual_variation_watcher_service","row_count":0,"payload_bytes":0,"dbstat_bytes":4096}],"retention_preview":{"eligible_rows":24054,"estimated_payload_bytes":105620878,"browser_storage_bytes":0,"tables":[{"table_name":"project_revisions","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0},{"table_name":"studio_events","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0},{"table_name":"operations","eligible_rows":17,"deleted_rows":0,"estimated_payload_bytes":32515},{"table_name":"agent_action_history","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0},{"table_name":"desktop_agent_events","eligible_rows":21687,"deleted_rows":0,"estimated_payload_bytes":94978501},{"table_name":"desktop_agent_commands","eligible_rows":2350,"deleted_rows":0,"estimated_payload_bytes":10609862},{"table_name":"browser_storage_entries","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0}]}}
```

Répartition complète des 51 tables, triée comme le résultat SQLite (octets) :

| Table | Lignes | Payload | DBstat |
|---|---:|---:|---:|
| `desktop_agent_events` | 96201 | 1020815056 | 1098833920 |
| `desktop_agent_commands` | 2749 | 12973454 | 15220736 |
| `desktop_agent_sessions` | 531 | 2827005 | 3895296 |
| `studio_compositions` | 11 | 1460757 | 1499136 |
| `studio_script_visual_documents` | 5 | 845018 | 860160 |
| `operations` | 72 | 133860 | 241664 |
| `project_revisions` | 30 | 198324 | 225280 |
| `studio_design_revisions` | 148 | 109788 | 192512 |
| `studio_script_visual_transfer_operations` | 22 | 83607 | 122880 |
| `studio_script_visual_transfers` | 22 | 47187 | 114688 |
| `studio_events` | 167 | 71065 | 102400 |
| `site_jobs` | 11 | 39843 | 69632 |
| `app_settings` | 22 | 52789 | 65536 |
| `studio_design_frames` | 108 | 12420 | 57344 |
| `artifacts` | 71 | 36753 | 57344 |
| `studio_versions` | 7 | 2199 | 24576 |
| `studio_design_scenes` | 20 | 2105 | 16384 |
| `project_registry` | 16 | 3647 | 16384 |
| `project_registry_sync_receipts` | 16 | 6850 | 16384 |
| `browser_storage_entries` | 0 | 0 | 16384 |
| `studio_correction_batches` | 0 | 0 | 16384 |
| `studio_design_claims` | 0 | 0 | 16384 |
| `studio_design_comments` | 0 | 0 | 16384 |
| `visual_variation_watchers` | 0 | 0 | 16384 |
| `agent_action_history` | 37 | 1434 | 12288 |
| `capcut_links` | 16 | 2276 | 12288 |
| `studio_renders` | 6 | 679 | 12288 |
| `import_receipts` | 3 | 1883 | 12288 |
| `studio_script_visual_agent_imports` | 3 | 537 | 12288 |
| `agent_task_claims` | 0 | 0 | 12288 |
| `audacity_links` | 0 | 0 | 12288 |
| `browser_media_artifacts` | 0 | 0 | 12288 |
| `browser_media_operations` | 0 | 0 | 12288 |
| `browser_storage_stores` | 0 | 0 | 12288 |
| `media_assets` | 0 | 0 | 12288 |
| `runs` | 0 | 0 | 12288 |
| `studio_comments` | 0 | 0 | 12288 |
| `projects` | 16 | 1226 | 8192 |
| `site_ui_requests` | 9 | 403 | 8192 |
| `local_media_probe_cache` | 6 | 1247 | 8192 |
| `studio_design_requests` | 4 | 1204 | 8192 |
| `studio_design_boards` | 3 | 129 | 8192 |
| `studio_design_drafts` | 3 | 333 | 8192 |
| `studio_drafts` | 1 | 282 | 8192 |
| `browser_import_files` | 0 | 0 | 8192 |
| `browser_storage_databases` | 0 | 0 | 8192 |
| `studio_comment_revisions` | 0 | 0 | 8192 |
| `studio_correction_items` | 0 | 0 | 8192 |
| `studio_design_comment_revisions` | 0 | 0 | 8192 |
| `tasks` | 0 | 0 | 8192 |
| `visual_variation_watcher_service` | 0 | 0 | 4096 |

Constats :

- Base : 1 122 598 912 octets; WAL : 0; SHM : 32 768; total mesuré : 1 122 631 680.
- 274 072 pages de 4 096 octets; freelist : 135 pages = 552 960 octets.
- `desktop_agent_events` concentre 96 201 lignes, 1 020 815 056 octets de payload et 1 098 833 920 octets dbstat.
- Aperçu par défaut : 24 054 lignes éligibles, payload estimé à 105 620 878 octets; dont 21 687 événements, 2 350 commandes et 17 opérations. `browser_storage_entries` compte zéro ligne et n’est pas opt-in.

### `storage compact` — dry-run par défaut

Commande :

```powershell
cargo run --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop -- --compact storage compact
```

Sortie exacte :

```json
{"schema_version":1,"applied":false,"vacuum_executed":false,"backup_path":null,"integrity_ok":null,"options":{"apply":false,"vacuum":false,"keep_revisions":10,"keep_events_per_project":500,"keep_operations_per_project":50,"retention_days":30,"prune_browser_storage":false},"before":{"db_file_bytes":1122598912,"wal_file_bytes":0,"total_disk_bytes":1122598912,"freelist_bytes":552960,"freelist_count":135},"after":{"db_file_bytes":1122598912,"wal_file_bytes":0,"total_disk_bytes":1122598912,"freelist_bytes":552960,"freelist_count":135},"reclaimed_disk_bytes":0,"tables":[{"table_name":"project_revisions","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0},{"table_name":"studio_events","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0},{"table_name":"operations","eligible_rows":17,"deleted_rows":0,"estimated_payload_bytes":32515},{"table_name":"agent_action_history","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0},{"table_name":"desktop_agent_events","eligible_rows":21687,"deleted_rows":0,"estimated_payload_bytes":94978501},{"table_name":"desktop_agent_commands","eligible_rows":2350,"deleted_rows":0,"estimated_payload_bytes":10609862},{"table_name":"browser_storage_entries","eligible_rows":0,"deleted_rows":0,"estimated_payload_bytes":0}],"duration_ms":9153}
```

### Agent search

Commande :

```powershell
cargo run --manifest-path native\track-content-desktop\Cargo.toml --bin track-content-desktop -- --compact agent search "sqlite vacuum compact" --limit 5
```

Sortie JSON exacte :

```json
{"facets":{"category":{"inspect":3,"manage":5},"domain":{"discovery":1,"projects":5,"settings":2},"risk":{"read":3,"write":5},"surface":{"cli":8}},"protocol":"track-content-agent-search-response.v1","query":"sqlite vacuum compact","results":[{"descriptor":{"aliases":["storage compact"],"category":"manage","command_template":"storage compact [--apply] [--vacuum]","domain":"settings","example_invocation":"track-content-desktop --compact storage compact","human_gate":"confirm_flag","id":"cli.storage.compact","idempotent":false,"keywords":["storage","sqlite","compact","vacuum","purge","retention","performance"],"live_action":null,"preconditions":[],"risk":"write","schema_id":null,"screens":[],"studio_views":[],"summary":"Prévisualise ou applique la rétention conservatrice de la base locale.","supports_dry_run":true,"surface":"cli","title":"Compacter Stockage SQLite","typical_next":["cli.storage.stats"],"ui_rpc_equivalents":[],"ui_v2_wired":true,"unblock_with":["cli.storage.stats"]},"executable_now":true,"matched_fields":["title","keywords","command_template","id","aliases"],"schema_command":null,"score":450,"unblock_with":["cli.storage.stats"],"unmet_preconditions":[]},{"descriptor":{"aliases":["storage stats"],"category":"inspect","command_template":"storage stats","domain":"settings","example_invocation":"track-content-desktop --compact storage stats","human_gate":"none","id":"cli.storage.stats","idempotent":true,"keywords":["storage","sqlite","db","stats","taille","disque","vacuum","performance"],"live_action":null,"preconditions":[],"risk":"read","schema_id":null,"screens":[],"studio_views":[],"summary":"Affiche les tailles, les tables et l’aperçu de rétention de la base locale.","supports_dry_run":false,"surface":"cli","title":"Statistiques SQLite","typical_next":["cli.storage.compact"],"ui_rpc_equivalents":[],"ui_v2_wired":true,"unblock_with":[]},"executable_now":true,"matched_fields":["title","keywords"],"schema_command":null,"score":130,"unblock_with":[],"unmet_preconditions":[]},{"descriptor":{"aliases":["import-d1-preview"],"category":"inspect","command_template":"import-d1-preview <readonly-sqlite-file>","domain":"projects","example_invocation":"track-content-desktop --compact import-d1-preview db.sqlite","human_gate":"none","id":"cli.import_d1.preview","idempotent":true,"keywords":["import","d1","sqlite"],"live_action":null,"preconditions":[],"risk":"read","schema_id":null,"screens":[],"studio_views":[],"summary":"Prévisualise l'import d'une base SQLite D1.","supports_dry_run":true,"surface":"cli","title":"Prévisualiser Import D1","typical_next":["cli.import_d1.apply"],"ui_rpc_equivalents":[],"unblock_with":[]},"executable_now":true,"matched_fields":["keywords","command_template","summary"],"schema_command":null,"score":90,"unblock_with":[],"unmet_preconditions":[]},{"descriptor":{"aliases":["import-d1-apply"],"category":"manage","command_template":"import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm","domain":"projects","example_invocation":"track-content-desktop --compact import-d1-apply db.sqlite fp --confirm","human_gate":"confirm_flag","id":"cli.import_d1.apply","idempotent":false,"keywords":["import","d1","apply"],"live_action":null,"preconditions":[],"risk":"write","schema_id":null,"screens":[],"studio_views":[],"summary":"Applique l'import d'une base SQLite D1.","supports_dry_run":false,"surface":"cli","title":"Appliquer Import D1","typical_next":[],"ui_rpc_equivalents":[],"unblock_with":["cli.import_d1.preview"]},"executable_now":true,"matched_fields":["command_template","summary"],"schema_command":null,"score":50,"unblock_with":["cli.import_d1.preview"],"unmet_preconditions":[]},{"descriptor":{"aliases":["settings update"],"category":"manage","command_template":"settings update [--appearance light|dark|auto] [--density standard|compact] [--browser-restore-tabs true|false] [--compact-layout true|false]","domain":"projects","example_invocation":"track-content-desktop --compact settings update --compact-layout true","human_gate":"none","id":"cli.settings.update","idempotent":true,"keywords":["settings","update","preferences"],"live_action":null,"preconditions":[],"screens":[],"studio_views":[],"summary":"Met à jour les réglages UI (apparence, densité, restauration onglets, layout compact).","supports_dry_run":false,"surface":"cli","title":"Mettre à Jour Réglages","typical_next":[],"ui_rpc_equivalents":[],"unblock_with":["cli.settings.show"]},"executable_now":true,"matched_fields":["command_template","summary"],"schema_command":null,"score":50,"unblock_with":["cli.settings.show"],"unmet_preconditions":[]}],"returned":5,"runtime_context":{"active_composition_id":"de77dfcf-61b8-49c2-9d62-4d0d590c64fd","active_composition_revision":"361","active_project_id":"projet-93c33ff9-7199-4c6b-9bac-4342b2502069","active_screen":null,"active_studio_view":null,"browser_ready":false,"design_approved":false,"desktop_live":false,"drive_configured":true,"has_composition":true,"linked_capcut_draft":true},"schema_version":1,"total_matches":8}
```

## Décision proposée à l’Architecte

Le relevé indique que le principal gisement est `desktop_agent_events`; le dry-run par défaut estime aussi 2 350 anciennes commandes et 17 opérations terminales au-delà des seuils. Aucune suppression réelle n’a été faite. Le compactage appliqué et le choix d’une éventuelle rétention de `browser_storage_entries` restent à décider après examen de ces chiffres et d’une sauvegarde utilisateur.
