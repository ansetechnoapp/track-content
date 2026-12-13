# Spécification Exécutable — Correctif Révision 1 Native (`project_revisions` + Catalogue Média Hors-Ligne)

Date : 2026-12-13  
Statut : **Correctif chirurgical sans conflit avec les modifications locales (Voice Studio V1 / Lot SF1 / UI v2)**

## 0. Contexte & Zone Zéro Conflit (Audit Local Vérifié)

Lors de la pose de la voix off d'EP01 (`project/00000017/`) sur la Timeline via `editing-studio timeline insert-media`, le moteur a retourné :
`La révision courante 1 du projet projet-495c77b5-9bb0-400f-a755-23a2c328536b est absente.`

Cause vérifiée :
- `src/project_coordinator/native_create.rs` créait le dossier `project/00000017/`, mettait à jour `Index.md` et insérait la ligne dans `project_registry`, sans initialiser la paire `(projects, project_revisions)` en révision `1`.
- Ensuite, `editing-studio timeline create` insérait la ligne `projects` (`current_revision = 1`) sans ligne correspondante dans `project_revisions`, rendant `load_project_revision()` en échec pour `media list`, `media save` et `editing-studio timeline insert-media`.

### Règles anti-conflit & fichiers protégés (strictement non négociables)
1. **Ne toucher à AUCUN fichier de Voice Studio V1, Lot SF1 ou UI v2** (`src/editing_studio/voice_studio/*`, `src/ui_bridge/studio_voice.rs`, `src/agent_cli/editing_studio/voice_ops.rs`, `src/active_planner/*`, `resources/ui-v2/*`, `schemas/*`).
2. **Fichiers protégés (0 octet modifié — contrôler SHA-256 avant/après) :**
   - `native/track-content-desktop/Cargo.toml`
   - `native/track-content-desktop/Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json`
   - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage.rs` *(NE PAS MODIFIER — toute logique SQLite va dans `src/storage/project_revisions.rs`)*
   - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
   - `scripts/bridge-watch.ps1`
   - `native/track-content-desktop/src/active_planner/tests.rs`
3. **Zéro `#[allow(dead_code)]`**, **0 warning Clippy (`-D warnings`)**, **0 fichier Rust > 200 Ko**.
4. **Conserver strictement le comportement de `load_project_revision` sur les révisions corrompues (`current_revision > 1`) :** le test existant dans `src/storage/project_revisions.rs` ligne 351 (`"La révision courante 2 du projet active-missing est absente."`) doit continuer à passer sans modification.

---

## 1. Modifications Chirurgicales Exactes (3 fichiers Rust max)

### 1.1 `native/track-content-desktop/src/storage/project_revisions.rs` *(intact en local)*
Ajouter deux méthodes propres sur `impl Database` (sans modifier `load_project_revision` ni les tests existants) :

1. **`pub fn ensure_native_initial_revision(&self, project_id: &str, title: &str) -> Result<bool, String>`**
   - Vérifie `project_id` et `title` non vides.
   - Vérifie si une ligne existe déjà dans `project_revisions` pour `project_id` (`SELECT EXISTS(SELECT 1 FROM project_revisions WHERE project_id=?1)`). Si oui, retourne `Ok(false)` sans rien modifier.
   - Vérifie si `projects` possède déjà une ligne pour `project_id` :
     - Si la ligne `projects` existe avec `current_revision != 1` ou `archived_at_ms IS NOT NULL`, retourne `Ok(false)` (ne jamais masquer une révision corrompue `>= 2` ni un projet archivé).
     - Si la ligne `projects` n'existe pas, l'insérer :
       `INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',?3,?3)`
   - Construire le document JSON canonique initial de révision 1 (strictement compatible avec `save_project_revision_inner` et `crate::media`) :
     ```json
     {
       "schemaVersion": 5,
       "revision": 1,
       "updatedAt": "<crate::media::now_iso8601()>",
       "projectId": "<project_id>",
       "title": "<title>",
       "capcutDrafts": [],
       "media": []
     }
     ```
   - Insérer dans `project_revisions` :
     `INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'native',NULL,?4)`
   - Retourner `Ok(true)`.

2. **`pub fn ensure_native_initial_revision_from_registry(&self, project_id: &str) -> Result<bool, String>`**
   - Rattrapage sûr et idempotent pour les projets natifs déjà créés avant ce correctif (ex. `project/00000017/` — EP01 ASML) :
   - Vérifie dans `project_registry` s'il existe une ligne non archivée (`archived = 0`) pour `project_id` et récupère son `title`.
   - Vérifie également que soit la ligne `projects` n'existe pas encore, soit elle existe avec `current_revision = 1` et `source = 'native'` et `archived_at_ms IS NULL` et `0` ligne dans `project_revisions`.
   - Si ces conditions strictes sont réunies, appelle `self.ensure_native_initial_revision(project_id, &title)`. Sinon, retourne `Ok(false)`.

### 1.2 `native/track-content-desktop/src/project_coordinator/native_create.rs`
Dans `run_native_at(...)`, juste après l'insertion réussie dans `project_registry`, appeler :
```rust
database.ensure_native_initial_revision(&project_id, title)?;
```
Ainsi, **tout nouveau projet créé en Rust natif** (`channel-plan launch`, `projects create --confirm`, modal UI v2 *Nouveau projet*) naît immédiatement avec sa révision `1` dans `projects` + `project_revisions`, prêt pour le catalogue média et `timeline insert-media`.

### 1.3 Rattrapage transparent dans les points d'entrée Média & Timeline CLI
Inspecter en lecture seule `native/track-content-desktop/src/agent_cli.rs` autour de `resolve_timeline_media_source` (ligne ~30) et les handlers CLI `media list` / `media save` (ainsi que le handler UI v2 de galerie média s'il appelle `load_project_revision`) :
- Juste avant `database.load_project_revision(project_id)` dans les points d'entrée `media list`, `media save` et `resolve_timeline_media_source`, appeler :
  ```rust
  let _ = database.ensure_native_initial_revision_from_registry(project_id)?;
  ```
- Conséquence : les projets natifs déjà créés (dont EP01 ASML `projet-495c77b5-9bb0-400f-a755-23a2c328536b`) s'auto-initialisent proprement en révision 1 dès le premier accès média/timeline, sans aucune manipulation manuelle SQLite.

---

## 2. Tests Unitaires Hors-Ligne Obligatoires

Ajouter **4 tests unitaires déterministes** (dans `src/storage/project_revisions.rs` et `src/project_coordinator/tests.rs`) :
1. `ensure_native_initial_revision_creates_project_and_rev1_and_is_idempotent` : appelle 2 fois `ensure_native_initial_revision`, vérifie `Ok(true)` puis `Ok(false)`, puis `load_project_revision` retourne `(1, json)` avec `projectId`, `title` et `media: []`.
2. `ensure_native_initial_revision_from_registry_heals_legacy_native_project_with_missing_rev1` : simule exactement le cas `00000017` (`project_registry` + `projects` `current_revision=1` sans ligne `project_revisions`), appelle `ensure_native_initial_revision_from_registry` → `Ok(true)`, puis `load_project_revision` réussit.
3. `ensure_native_initial_revision_never_masks_corrupted_revision_two` : vérifie qu'un projet avec `current_revision = 2` sans ligne `project_revisions` renvoie `Ok(false)` et continue d'échouer sur `load_project_revision` avec `"La révision courante 2 ..."`.
4. `native_create_initializes_revision_one_ready_for_media_save` (dans `src/project_coordinator/tests.rs`) : après `run_native_at(..., false)`, vérifie immédiatement `database.load_project_revision(&project_id)` retourne révision `1` et `media: []`.

---

## 3. Portes de Validation Séquentielles (toutes à code retour 0)

1. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **PASS (0 warning)**
2. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop project_revisions --jobs 2` → **PASS**
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop project_coordinator --jobs 2` → **PASS**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` → **PASS**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop channel_plan --jobs 2` → **PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **PASS** *(reconstruit `target/debug/track-content-desktop.exe`)*
8. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (FAIL: 0, WARN: 0)**

---

## 4. Rapport d'Exécution (pour Audit Cloud)

Écrire le compte-rendu concis dans :
`native/track-content-desktop/docs/niche-bootstrap/NATIVE-REVISION-BOOTSTRAP-REPORT.md`
(liste exacte des fichiers modifiés + tailles, confirmation SHA-256 des 10 fichiers protégés, confirmation qu'aucun fichier Voice Studio / UI v2 n'a été écrasé, tableau des 8 portes).
