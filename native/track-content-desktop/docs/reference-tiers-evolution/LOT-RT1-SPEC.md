# LOT-RT1-SPEC — Architecture Références Tri-Pôles, Télémétrie Cadence/Fraîcheur/Croissance, Parité CLI/RPC/SSOT & Tests

Date : 2026-12-15  
Plan directeur : `docs/reference-tiers-evolution/MASTER-PLAN.md`  
Protocole agent : `docs/agent-first/REFERENCE-TIERS-PROTOCOL.md`  
Périmètre : **Backend Rust + Schémas JSON v1 + CLI + JSON-RPC + Registre SSOT + Tests unitaires hors-ligne** *(aucun changement UI v2 dans ce lot : réservé à `LOT-RT2-SPEC.md`)*.

---

## 0. Garde-fous Absolus & Budget Modularité

1. **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :**
   - `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
   - `native/track-content-desktop/src/storage.rs`
   - `native/track-content-desktop/resources/ui-v2/**` *(intouché dans RT1)*
   - `scripts/bridge-watch.ps1`
2. **Hygiène Rust obligatoire :**
   - `0 #[allow(dead_code)]`, `0` warning Clippy (`cargo clippy --bins --tests -- -D warnings`).
   - `0 std::process::Command::new` (`tests/no_unprotected_commands.rs` 100 % PASS).
   - `0` appel réseau dans les tests unitaires (`cargo test` 100 % hors-ligne et déterministe).
3. **Plafonds de taille & extraction propre :**
   - Créer un sous-module dédié **`src/creators_radar/telemetry.rs`** (`<= 18 Ko`) pour toute la logique pure de calcul (cadence médiane, fraîcheur par pôle, score de vélocité, audit `health_report`, validation des enums).
   - Garder `src/creators_radar/store.rs` `< 48 Ko`, `src/creators_radar/store_videos.rs` `< 40 Ko`, `src/niche_forge/store.rs` `< 45 Ko` (plafond absolu `204 800` o).

---

## 1. Constantes, Modèles & Télémétrie Pure (`src/creators_radar/mod.rs` + `src/creators_radar/telemetry.rs`)

### 1.1 Constantes publiques dans `src/creators_radar/mod.rs`
- `pub const REFERENCE_TIERS: [&str; 3] = ["local_leaders", "us_vanguard", "rising_challengers"];`
- `pub const FRESHNESS_STATUSES: [&str; 4] = ["fresh", "slow", "stale", "unknown"];`
- `pub const DEFAULT_STUDY_WINDOW_DAYS: u32 = 180;`
- Déclarer `pub mod telemetry;` et ré-exporter `RadarHealthReport`, `TierHealthSummary`, `CreatorHealthAlert`.

### 1.2 Nouveaux champs sur `CreatorRecord` (`#[serde(rename_all = "camelCase")]`)
Ajouter ces 9 champs (avec valeurs par défaut rétrocompatibles) à `CreatorRecord` :
- `pub reference_tier: String` *(défaut `"us_vanguard"`)*
- `pub market_lang: String` *(défaut `"en"`)*
- `pub cadence_target_days: Option<u32>` *(défaut `None`)*
- `pub last_upload_at_ms: Option<i64>`
- `pub median_upload_interval_days: Option<f64>`
- `pub uploads_last_30d: u32`
- `pub uploads_last_90d: u32`
- `pub freshness_status: String` *(défaut `"unknown"`)*
- `pub growth_velocity_score: f64` *(défaut `0.0`)*

### 1.3 Nouveaux compteurs sur `RadarSummary` (`#[serde(rename_all = "camelCase")]`)
Ajouter sans casser aucun champ existant :
- `pub local_leaders_count: usize`
- `pub us_vanguard_count: usize`
- `pub rising_challengers_count: usize`
- `pub fresh_creator_count: usize`
- `pub slow_creator_count: usize`
- `pub stale_creator_count: usize`

### 1.4 Calcul déterministe pur dans `src/creators_radar/telemetry.rs`
Implémenter des fonctions pures sans I/O ni réseau :

1. **Validation :**
   - `validate_reference_tier(raw: &str) -> RadarResult<&'static str>` : accepte uniquement `local_leaders`, `us_vanguard`, `rising_challengers`.
   - `normalize_market_lang(raw: &str) -> RadarResult<String>` : trim + lowercase, 2 à 12 caractères ASCII alphanumériques ou `-` (ex. `fr`, `en`, `en-us`, `es`).
   - `validate_cadence_target_days(days: u32) -> RadarResult<u32>` : exige `1..=90`.
2. **Calcul de télémétrie créateur (`compute_creator_telemetry`) :**
   Entrées : `reference_tier: &str`, `cadence_target_days: Option<u32>`, `subscriber_count: Option<i64>`, `long_form_videos: &[(i64, i64)]` *(paires `(published_at_ms, view_count)` filtrées `is_short == false` et `source_kind != 'discovery_api'`)*, `now_ms: i64`.
   Sortie `CreatorTelemetry` :
   - Si `long_form_videos` vide (ou tous `published_at_ms <= 0`) :
     - `last_upload_at_ms = None`, `median_upload_interval_days = None`, `uploads_last_30d = 0`, `uploads_last_90d = 0`, `freshness_status = "unknown"`, `growth_velocity_score = 0.0`.
   - Sinon :
     - Trier les vidéos par `published_at_ms` décroissant (plus récente d'abord).
     - `last_upload_at_ms = Some(videos[0].published_at_ms)`.
     - `days_since_last = ((now_ms - last_upload_at_ms).max(0) as f64) / 86_400_000.0`.
     - `uploads_last_30d` : nombre de vidéos avec `published_at_ms >= now_ms - 30 * 86_400_000`.
     - `uploads_last_90d` : nombre de vidéos avec `published_at_ms >= now_ms - 90 * 86_400_000`.
     - `median_upload_interval_days` : si `>= 2` vidéos, calculer les écarts positifs consécutifs `(videos[i].published_at_ms - videos[i + 1].published_at_ms).max(0) as f64 / 86_400_000.0`, trier ces écarts, prendre la médiane exacte (arrondie à 1 décimale : `(val * 10.0).round() / 10.0`). Si 1 seule vidéo : `None`.
     - `growth_velocity_score` : si `subscriber_count.is_some_and(|s| s > 0)`, prendre jusqu'aux 5 vidéos les plus récentes, calculer la médiane de leurs `view_count`, diviser par `subscriber_count as f64`, arrondir à 2 décimales (`(ratio * 100.0).round() / 100.0`). Sinon `0.0`.
     - `freshness_status` selon le pôle :
       - **`local_leaders`** (cible `target = cadence_target_days.unwrap_or(21) as f64`, seuil dormant `stale = (target * 2.2).max(45.0)`) :
         - si `days_since_last > stale` → `"stale"`
         - sinon si `days_since_last <= target && median_upload_interval_days.is_none_or(|m| m <= target)` → `"fresh"`
         - sinon → `"slow"`
       - **`us_vanguard`** (cible par défaut `target = cadence_target_days.unwrap_or(7) as f64`, seuil actif tolérance `fresh_last = (target * 2.0).max(14.0)`, seuil dormant `stale = (target * 5.0).max(35.0)`) :
         - si `days_since_last > stale` → `"stale"`
         - sinon si `days_since_last <= fresh_last && median_upload_interval_days.is_none_or(|m| m <= target)` → `"fresh"`
         - sinon → `"slow"`
       - **`rising_challengers`** (cible `target = cadence_target_days.unwrap_or(14) as f64`, seuil dormant `stale = 45.0`) :
         - si `days_since_last > stale` → `"stale"`
         - sinon si `days_since_last <= 30.0 && median_upload_interval_days.is_none_or(|m| m <= target)` → `"fresh"`
         - sinon → `"slow"`
3. **Construction de l'audit déterministe (`build_health_report`) :**
   Entrées : `account_id`, `channel_id`, `channel_name`, `niche_topic`, `creators: &[CreatorRecord]`, `now_ms: i64`.
   Sortie `RadarHealthReport` (`#[serde(rename_all = "camelCase")]`) :
   - `account_id`, `channel_id`, `channel_name`, `niche_topic`, `evaluated_at_ms`
   - `total_creators: usize`, `fresh_count: usize`, `slow_count: usize`, `stale_count: usize`, `unknown_count: usize`
   - `tiers: Vec<TierHealthSummary>` (toujours les 3 entrées dans l'ordre `local_leaders`, `us_vanguard`, `rising_challengers`, avec `tier`, `target_min` (`3`, `5`, `3`), `total`, `fresh`, `slow`, `stale`, `unknown`, `default_cadence_days` (`21`, `7`, `14`), `meets_target: bool` = `(fresh + slow) >= target_min`)
   - `stale_creators: Vec<CreatorHealthAlert>` (`creator_id`, `title`, `reference_tier`, `market_lang`, `days_since_last_upload`, `median_upload_interval_days`, `freshness_status`, `reason`)
   - `slow_us_vanguard_creators: Vec<CreatorHealthAlert>` (créateurs `us_vanguard` dont `freshness_status == "slow"`, avec leur médiane réelle vs cible `<= 7 j`)
   - `ready_for_tri_tier_synthesis: bool` : vrai s'il y a au moins **1 créateur non-dormant (`fresh` ou `slow`) dans chacun des 3 pôles** ET `total non-dormant >= 4` (ou >= 1 par pôle actif clairement documenté : exiger `>= 1` non-dormant dans `local_leaders`, `>= 2` non-dormants dans `us_vanguard`, `>= 1` non-dormant dans `rising_challengers`).
   - `recommendations: Vec<String>` : messages actionnables en français (ex. manque de chaînes FR, manque d'US `<= 7 j`, manque de chaînes en croissance, ou chaînes `stale` à remplacer).

---

## 2. Migration SQLite Idempotente & Méthodes Store (`src/creators_radar/store.rs`, `store_videos.rs`, `store_discovery.rs`)

### 2.1 Migration douce de `radar_creators` (`src/creators_radar/store.rs`)
1. Dans `CREATE TABLE IF NOT EXISTS radar_creators (...)`, inclure les 9 nouvelles colonnes pour toute nouvelle base.
2. Ajouter `ensure_creator_tier_columns(&self) -> RadarResult<()>` appelé dans `initialize()` juste après `execute_batch(...)` (modèle exact de `ensure_niche_skills_columns` dans `src/niche_forge/store.rs`) :
   - Lire `PRAGMA table_info(radar_creators)`.
   - Pour chaque colonne absente, exécuter un `ALTER TABLE radar_creators ADD COLUMN ...` idempotent :
     - `reference_tier TEXT NOT NULL DEFAULT 'us_vanguard'`
     - `market_lang TEXT NOT NULL DEFAULT 'en'`
     - `cadence_target_days INTEGER`
     - `last_upload_at_ms INTEGER`
     - `median_upload_interval_days REAL`
     - `uploads_last_30d INTEGER NOT NULL DEFAULT 0`
     - `uploads_last_90d INTEGER NOT NULL DEFAULT 0`
     - `freshness_status TEXT NOT NULL DEFAULT 'unknown'`
     - `growth_velocity_score REAL NOT NULL DEFAULT 0.0`
   - Créer ensuite `CREATE INDEX IF NOT EXISTS idx_radar_creators_channel_tier ON radar_creators(channel_id, reference_tier, updated_at_ms DESC);`.
3. Mettre à jour `CREATOR_COLUMNS` et `creator_from_row` pour charger les 9 colonnes.

### 2.2 `add_creator` & nouvelle méthode `update_creator` (`src/creators_radar/store.rs`)
1. Étendre `CreatorRequest` :
   - `#[serde(alias = "referenceTier")] reference_tier: Option<String>`
   - `#[serde(alias = "marketLang")] market_lang: Option<String>`
   - `#[serde(alias = "cadenceTargetDays")] cadence_target_days: Option<u32>`
   - Par défaut à l'insertion : `reference_tier = "us_vanguard"`, `market_lang = if tier == "local_leaders" { "fr" } else { "en" }` si omis.
   - Sur `ON CONFLICT(channel_id, youtube_channel_id)` : ne mettre à jour `reference_tier`, `market_lang` et `cadence_target_days` **que s'ils étaient explicitement fournis** dans la requête (préserver le classement existant sinon).
2. Ajouter `pub fn update_creator(&self, channel_id: Option<&str>, creator_id: &str, payload: &Value) -> RadarResult<CreatorRecord>` :
   - Vérifie `ensure_unlocked()?`, résout `active_context(channel_id)?`, valide `payload` avec `CREATOR_UPDATE_SCHEMA` (`schemas/creators-creator-update-request.v1.schema.json`).
   - Vérifie qu'au moins un champ modifiable est présent (`reference_tier`, `market_lang`, `cadence_target_days`, `clear_cadence_target`, `subscriber_count`, `notes`, `title`).
   - Met à jour la ligne existante dans `radar_creators` (sans toucher aux vidéos ni aux patterns), puis appelle `self.recompute_creator_telemetry(&ctx, creator_id)?` et retourne le `CreatorRecord` actualisé.
3. Ajouter `pub fn health_report(&self, channel_id: Option<&str>) -> RadarResult<RadarHealthReport>` et `pub fn health_report_json(&self, channel_id: Option<&str>) -> RadarResult<Value>`.
4. Ajouter `pub(crate) fn recompute_creator_telemetry(&self, context: &RadarContext, creator_id: &str) -> RadarResult<CreatorRecord>` :
   - Charge les vidéos non-short (`is_short = 0 AND source_kind <> 'discovery_api'`) du créateur, appelle `telemetry::compute_creator_telemetry(...)` et met à jour les 6 colonnes télémétriques dans `radar_creators`.
   - Appeler `recompute_creator_telemetry` automatiquement dans `store_videos.rs::sync()` après la synchronisation de chaque créateur (que le sync ait utilisé RSS seul ou RSS + YouTube API v3).

### 2.3 Filtres sur `list_videos` (`src/creators_radar/store_videos.rs`) & `discover` (`src/creators_radar/store_discovery.rs`)
1. Étendre `list_videos` avec deux paramètres optionnels (ou une struct `VideoListFilter` propre pour rester lisible sous Clippy `too_many_arguments`) :
   - `reference_tier: Option<&str>` : validé via `validate_reference_tier` ; filtre `radar_videos.creator_id IN (SELECT creator_id FROM radar_creators WHERE account_id=?1 AND channel_id=?2 AND reference_tier=?)`.
   - `published_within_days: Option<u32>` : si `Some(days)` avec `days > 0`, filtre `published_at_ms >= now_ms() - (days as i64) * 86_400_000`.
2. Étendre `discover` avec `DiscoverOptions` (`max_results: usize`, `tier: Option<String>`, `lang: Option<String>`, `max_subs: Option<i64>`, `published_within_days: Option<u32>`) :
   - Transmettre `relevanceLanguage` (`lang`) et `publishedAfter` (RFC3339 si `published_within_days` fourni) dans `youtube::search_videos_with_options(...)` (garder `youtube::search_videos` comme wrapper rétrocompatible).
   - Filtrer les résultats détaillés sur `max_subs` si fourni (ou `<= 150_000` par défaut si `tier == Some("rising_challengers")` et `max_subs` omis) et sur `published_within_days`.
   - Trier les résultats de `discover` par `discovery_ratio DESC` (puis `published_at_ms DESC`) afin que les meilleures chaînes en croissance remontent en tête.

---

## 3. Évolution `NicheForgeStore` (`src/niche_forge/mod.rs` + `src/niche_forge/store.rs`)

### 3.1 `import_channels_batch` typé par pôle
- Étendre `BatchRequest` (`niche-forge-channels-batch.v1.schema.json`) avec les champs optionnels :
  - `referenceTier` (`local_leaders | us_vanguard | rising_challengers`)
  - `marketLang` (`fr`, `en`, ...)
  - `cadenceTargetDays` (`1..=90`)
- Lors de l'import :
  - Pour chaque nouvelle chaîne : transmettre `reference_tier`, `market_lang`, `cadence_target_days` à `self.creators.add_creator(...)`.
  - Pour chaque chaîne déjà présente (`existing`) : si le batch spécifie explicitement au moins un de `referenceTier` / `marketLang` / `cadenceTargetDays`, appliquer la mise à jour via `self.creators.update_creator(...)` (en conservant `status: "existing"` et le `creator` actualisé).

### 3.2 `study_pack` Tri-Pôles & Fenêtre de Fraîcheur (`--window-days 180`)
- Signature : `pub fn study_pack(&self, channel_id: Option<&str>, max_videos_per_creator: usize, window_days: Option<u32>, include_stale: bool) -> ForgeResult<NicheStudyPack>`
  - `window_days_applied = window_days.unwrap_or(DEFAULT_STUDY_WINDOW_DAYS)` (`0` désactive le filtre d'âge ; borné `<= 3650`).
  - Exclure par défaut (`!include_stale`) les créateurs dont `freshness_status == "stale"` et les recenser dans `stale_creators_excluded: Vec<StaleCreatorNotice>` (`creator_id`, `title`, `reference_tier`, `last_upload_at_ms`, `median_upload_interval_days`).
  - Pour chaque créateur retenu, charger ses patterns horodatés ; si `window_days_applied > 0`, conserver une vidéo si `video.published_at_ms >= cutoff_ms` **OU** si cette vidéo possède au moins 1 pattern horodaté dans `radar_video_patterns` (protection des patterns épinglés).
  - Enrichir `NicheStudyPack` (`#[serde(rename_all = "camelCase")]`) **sans supprimer aucun champ existant** :
    - `pub window_days_applied: u32`
    - `pub include_stale: bool`
    - `pub stale_creators_excluded: Vec<StaleCreatorNotice>`
    - `pub tier_coverage: StudyTierCoverage` (`local_leaders_count`, `us_vanguard_count`, `rising_challengers_count`, `ready_for_tri_tier_synthesis`)
    - `pub tier_groups: StudyTierGroups` (`local_calibration_creator_ids`, `us_vanguard_creator_ids`, `rising_signals_creator_ids` — évite de dupliquer les listes vidéo dans le JSON tout en donnant un routage instantané aux agents).
  - Enrichir `synthesis_guidance` pour expliquer l'usage combiné des 3 pôles (ton Pôle 1 + qualité/rythme Pôle 2 + signaux d'idéation Pôle 3) et avertir si un pôle manque ou si des dormants ont été exclus.

---

## 4. Parité 1:1 CLI ↔ JSON-RPC ↔ Schémas v1 ↔ Registre SSOT

### 4.1 Schémas JSON (`native/track-content-desktop/schemas/` + `src/agent_cli/schemas.rs`)
1. **Mettre à jour `creators-creator-request.v1.schema.json`** : ajouter `reference_tier` (enum des 3 pôles), `market_lang` (2..12 chars), `cadence_target_days` (integer `1..=90`) — plus leurs équivalents documentés sans casser `additionalProperties: false` (vérifier si `normalize_keys` ou snake_case strict est utilisé par `validate_payload` dans `creators_radar/store.rs` et aligner strictement!).
2. **Créer `creators-creator-update-request.v1.schema.json`** : objet (`additionalProperties: false`) avec `reference_tier`, `market_lang`, `cadence_target_days`, `clear_cadence_target` (bool), `subscriber_count` (int `>= 0`), `title`, `notes` (max 2000), et `minProperties: 1`. Enregistrer ce schéma dans `src/agent_cli/schemas.rs::SCHEMAS` et dans `src/ui_bridge/parity_contract_tests.rs`.
3. **Mettre à jour `niche-forge-channels-batch.v1.schema.json`** : ajouter `referenceTier`, `marketLang`, `cadenceTargetDays`.

### 4.2 CLI (`src/agent_cli/creators.rs` & `src/agent_cli/niche_forge.rs`)
- `creators update <creator-id> <request.json>` → appelle `store.update_creator(...)`, notifie `creators.updated`, affiche le JSON du créateur.
- `creators health [--channel-id <id>]` → appelle `store.health_report_json(...)`.
- `creators videos list` → ajouter `--tier <local_leaders|us_vanguard|rising_challengers>` et `--published-within-days <n>`.
- `creators discover <query>` → ajouter `--tier <tier>`, `--lang <fr|en>`, `--max-subs <n>`, `--published-within-days <n>`.
- `niche-forge study-pack` → ajouter `--window-days <n>` (défaut `180`) et `--include-stale` (flag booléen).

### 4.3 JSON-RPC (`src/ui_bridge/creators_radar.rs` & `src/ui_bridge/niche_forge.rs`)
- `creators.update` (`creatorId` + champs de mise à jour, émet `creators.updated`).
- `creators.health` (`channelId?`).
- `creators.videos.list` : accepter `referenceTier` / `reference_tier` et `publishedWithinDays` / `published_within_days`.
- `creators.discover` : accepter `tier`, `lang`, `maxSubs` / `max_subs`, `publishedWithinDays` / `published_within_days`.
- `niche_forge.study_pack` : accepter `windowDays` / `window_days` et `includeStale` / `include_stale`.

### 4.4 Registre SSOT (`src/agent_registry/catalog_cli_creators.rs`, `catalog_cli_niche_forge.rs`, `parity_contract_tests.rs`)
- Enregistrer **`cli.creators.update`** (RPC `creators.update`, schéma `creators-creator-update-request.v1`) et **`cli.creators.health`** (RPC `creators.health`).
- Mettre à jour `usage`, `keywords` et `summary` de `cli.creators.add`, `cli.creators.videos.list`, `cli.creators.discover`, `cli.niche_forge.study_pack`, `cli.niche_forge.channels.import_batch`.
- Ajouter `src/creators_radar/telemetry.rs` et `schemas/creators-creator-update-request.v1.schema.json` dans `src/ui_bridge/parity_contract_tests.rs`.
- Mettre à jour `docs/agent-first/INDEX.md` (ou l'index existant s'il référence les protocoles agent) si pertinent, sans casser aucun test.

---

## 5. Tests Unitaires Hors-Ligne Exigés

Ajouter dans `src/creators_radar/tests.rs` et `src/niche_forge/tests.rs` au moins **7 tests déterministes hors-ligne** couvrant :
1. **`legacy_radar_creators_table_migrates_idempotently_with_tier_defaults`** : ouvre une table `radar_creators` pré-RT1 (sans les 9 colonnes), initialise `CreatorsRadarStore`, vérifie que les lignes existantes survivent avec `reference_tier == "us_vanguard"`, `market_lang == "en"`, `freshness_status == "unknown"`.
2. **`telemetry_computes_median_cadence_freshness_and_velocity_per_tier`** : vérifie les cas pair/impair/1 vidéo/0 vidéo, `uploads_last_30d`, `uploads_last_90d`, `us_vanguard` (`<= 7 j` → `fresh`, `12 j` → `slow`, `40 j` → `stale`, override `cadence_target_days = 14`), `local_leaders` (`<= 21 j` → `fresh`), `rising_challengers` + `growth_velocity_score` (`200_000 / 50_000 = 4.0`).
3. **`update_creator_reclassifies_tier_and_recomputes_freshness_preserving_videos_and_patterns`** : vérifie que le reclassement d'un créateur met immédiatement à jour `freshness_status` et ne perd aucune vidéo ni aucun pattern.
4. **`health_report_detects_missing_tiers_stale_creators_and_ready_flag`** : vérifie les compteurs par pôle, `stale_creators`, `slow_us_vanguard_creators`, `recommendations` et le passage de `ready_for_tri_tier_synthesis` de `false` à `true`.
5. **`list_videos_filters_by_reference_tier_and_published_within_days`** : vérifie l'isolation stricte des vidéos par pôle et par fenêtre de jours.
6. **`study_pack_excludes_stale_filters_old_videos_and_preserves_patterned_videos`** : vérifie `window_days = 180`, l'exclusion des créateurs `stale` (présents dans `stale_creators_excluded`), la conservation d'une vidéo de 300 jours portant un pattern horodaté, et le remplissage exact de `tier_coverage` + `tier_groups`.
7. **`import_batch_applies_tier_on_new_and_existing_creators`** : vérifie que `import_channels_batch` avec `referenceTier` et `marketLang` classe les nouveaux créateurs et met à jour le pôle des créateurs existants.

---

## 6. Portes de Validation Obligatoires (Toutes au Vert)

Exécuter dans cet ordre exact et consigner chaque commande + code de sortie dans le rapport :

1. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`
2. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 creators_radar -- --test-threads=1`
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 niche_forge -- --test-threads=1`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas -- --test-threads=1`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2`
9. `powershell -ExecutionPolicy Bypass -File scripts/Invoke-MaintenanceGate.ps1` → **6/6 PASS**
10. Build debug natif (`cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`) + **2 smoke tests CLI réels** sur la base locale (lecture seule, sans muter Niche #1–#3) :
    - `track-content-desktop creators health` (exit 0 + JSON valide avec les 3 pôles)
    - `track-content-desktop niche-forge study-pack --window-days 180` (exit 0 + `tierCoverage` et `tierGroups` présents)

---

## 7. Rapport Attendu

Écrire le rapport détaillé et factuel dans :
`native/track-content-desktop/docs/reference-tiers-evolution/LOT-RT1-REPORT.md`

Inclure :
- Liste des fichiers créés/modifiés avec leur taille exacte en octets (preuve `< 204 800` o et 0 fichier protégé touché).
- Sorties exactes des 10 portes de validation (nombre de tests passés / 0 échec / 0 warning Clippy).
- Résumé des 2 smoke tests CLI réels (`creators health` et `niche-forge study-pack --window-days 180`).
- `git status --short` (et ne pas faire de commit tant que l'audit Cloud n'a pas validé RT1, ou signaler clairement l'état git).
