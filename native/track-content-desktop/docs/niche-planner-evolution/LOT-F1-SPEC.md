# LOT-F1-SPEC — Forge de Niche : Import Express de Groupes de Chaînes, Synthèse Multi-Créateurs & Niche Skill Packs (Rust + CLI + RPC + SSOT)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-12  
**Plan parent :** `native/track-content-desktop/docs/niche-planner-evolution/MASTER-PLAN.md`  
**Prérequis validés :** Lots N1 (`src/workspace_hub/`), N2 (`src/creators_radar/`), N3 (`src/capability_lab/`), N4 (`src/autopilot/`).  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/niche-planner-evolution/LOT-F1-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(203 436 o — 0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/` *(aucune modification frontend dans Lot F1 — réservé aux Lots F3 et F4)*
- `native/track-content-desktop/src/creators_radar/store.rs` *(34 276 o — ne pas alourdir ; utiliser son API publique `CreatorsRadarStore` depuis `src/niche_forge/`)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (204 800 octets).
- Chaque nouveau fichier sous `src/niche_forge/` **< 34 000 octets**.
- `src/agent_cli.rs` < 70 000 octets ; `src/ui_bridge/handlers.rs` < 25 000 octets.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **Zéro exception ajoutée** dans `ALLOWED_UNMAPPED_RPCS` (`agent_full_coverage_contract`).

### Nouveaux fichiers à créer (13 fichiers)
1. `native/track-content-desktop/src/niche_forge/mod.rs` *(constantes enums, DTOs publics `NicheStyleProfile`, `NicheSkillRecord`, `NichePlanTemplate`, `PlanTemplateStep`, `AutoCheckSpec`, `NicheStudyPack`, `BatchImportReport`, `NicheForgeSummary`, `NichePackExport`, `ForgeError` — < 14 Ko)*
2. `native/track-content-desktop/src/niche_forge/store.rs` *(store SQLite auto-initialisé `NicheForgeStore`, DDL des 3 tables `niche_style_profiles`, `niche_skills`, `niche_plan_templates`, contexte `(account_id, channel_id)` + verrou PIN N1, `summary`, `study_pack`, `import_channels_batch`, `sync_dna` — < 30 Ko)*
3. `native/track-content-desktop/src/niche_forge/store_skills.rs` *(CRUD `style.get`/`style.save`, `skills.list`/`skills.upsert`/`skills.delete`, `pack.export`, validations strictes bornées — < 28 Ko)*
4. `native/track-content-desktop/src/niche_forge/compiler.rs` *(compilateur déterministe du Gabarit de Plan 18 étapes `template.get` / `template.compile`, liaison automatique aux `niche_skills` et aux paramètres de `niche_style_profiles` / `ChannelDna` — < 26 Ko)*
5. `native/track-content-desktop/src/niche_forge/tests.rs` *(min. 10 tests unitaires 100 % hors-ligne sur bases SQLite temporaires isolées — < 24 Ko)*
6. `native/track-content-desktop/src/agent_cli/niche_forge.rs` *(12 routes CLI déterministes `niche-forge *` avec validation JSON stricte et `cli_notify::notify_event("niche_forge.updated", ...)` — < 18 Ko)*
7. `native/track-content-desktop/src/ui_bridge/niche_forge.rs` *(12 handlers JSON-RPC `niche_forge.*` + émission `PushEvent::new("niche_forge.updated", summary)` — < 18 Ko)*
8. `native/track-content-desktop/src/agent_registry/catalog_cli_niche_forge.rs` *(enregistrement SSOT des 12 commandes CLI `cli.niche_forge.*` sous `Domain::Runs` avec `ui_rpc_equivalents` 1:1 — < 15 Ko)*
9. `native/track-content-desktop/schemas/niche-forge-channels-batch.v1.schema.json` *(schéma Draft 2020-12 strict pour import express d'un groupe de liens de chaînes YouTube)*
10. `native/track-content-desktop/schemas/niche-forge-style-request.v1.schema.json` *(schéma Draft 2020-12 strict pour enregistrer la synthèse multi-créateurs du Style Personnalisé d'une niche)*
11. `native/track-content-desktop/schemas/niche-forge-skill-request.v1.schema.json` *(schéma Draft 2020-12 strict pour créer/mettre à jour un Niche Skill exécutable)*
12. `native/track-content-desktop/schemas/niche-forge-template-request.v1.schema.json` *(schéma Draft 2020-12 strict pour compiler ou personnaliser le Gabarit de Plan de la niche)*

### Fichiers existants à modifier (7 fichiers — modifications chirurgicales)
1. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod niche_forge;` juste après `pub mod autopilot;`)*
2. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod niche_forge;`, router `["niche-forge", rest @ ..]` vers `niche_forge::dispatch(rest)` et ajouter 1 ligne dans `print_help()`)*
3. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer les 4 nouveaux schémas `niche-forge-*.v1.schema.json` dans `SCHEMAS`)*
4. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_niche_forge;` et l'inclure dans `registry()`)*
5. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod niche_forge;` juste après `pub mod autopilot;`)*
6. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(router `m if m.starts_with("niche_forge.") => super::niche_forge::dispatch(m, &request.params, context, &mut events)`)*
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les nouveaux fichiers Rust et schémas de `niche_forge` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## Étape 1 — Socle Rust `src/niche_forge/` (SQLite auto-initialisé + Groupes de Chaînes + Style + Skills + Compilateur)

### 1.1 Schéma SQLite dans `NicheForgeStore::initialize(&self)`
Ne **pas** modifier `src/storage.rs`. Configurer `database.connection.busy_timeout(Duration::from_secs(2))` puis exécuter `execute_batch` :

```sql
CREATE TABLE IF NOT EXISTS niche_style_profiles (
    profile_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL UNIQUE,
    version INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'draft',
    title TEXT NOT NULL,
    editorial_identity TEXT NOT NULL DEFAULT '',
    source_creators_json TEXT NOT NULL DEFAULT '[]',
    hook_formula_json TEXT NOT NULL DEFAULT '{}',
    pacing_rules_json TEXT NOT NULL DEFAULT '{}',
    visual_grammar_json TEXT NOT NULL DEFAULT '{}',
    audio_signature_json TEXT NOT NULL DEFAULT '{}',
    narrative_arc_json TEXT NOT NULL DEFAULT '{}',
    thumbnail_formula_json TEXT NOT NULL DEFAULT '{}',
    avoid_rules_json TEXT NOT NULL DEFAULT '[]',
    synthesized_by_agent TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_niche_style_account_channel
    ON niche_style_profiles(account_id, channel_id);

CREATE TABLE IF NOT EXISTS niche_skills (
    skill_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    slug TEXT NOT NULL,
    phase TEXT NOT NULL,
    title TEXT NOT NULL,
    objective TEXT NOT NULL,
    rules_json TEXT NOT NULL DEFAULT '[]',
    parameters_json TEXT NOT NULL DEFAULT '{}',
    allowed_commands_json TEXT NOT NULL DEFAULT '[]',
    auto_checks_json TEXT NOT NULL DEFAULT '[]',
    source_creator_ids_json TEXT NOT NULL DEFAULT '[]',
    priority INTEGER NOT NULL DEFAULT 50,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(channel_id, slug)
);

CREATE INDEX IF NOT EXISTS idx_niche_skills_channel_phase
    ON niche_skills(channel_id, phase, enabled, priority DESC);

CREATE TABLE IF NOT EXISTS niche_plan_templates (
    template_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL UNIQUE,
    version INTEGER NOT NULL DEFAULT 1,
    title TEXT NOT NULL,
    steps_json TEXT NOT NULL DEFAULT '[]',
    compiled_from_profile_version INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
```

### 1.2 Isolation stricte Compte / Niche & Respect du verrou PIN (Lot N1)
- Chaque lecture résout par défaut le couple actif `(account_id, channel_id)` via `WorkspaceHubStore::bootstrap_summary()`. Si un `channel_id` explicite est fourni, vérifier qu'il appartient au compte actif (`channel_not_found` sinon).
- **Verrou PIN N1 obligatoire :** toute mutation (`import_channels_batch`, `save_style`, `upsert_skill`, `delete_skill`, `compile_template`, `sync_dna`) vérifie d'abord `ensure_unlocked()` et rejette avec code `"account_locked"` si le compte actif est verrouillé.
- **Constructeur de test isolé :** exposer `#[cfg(test)] pub(crate) fn from_path(path: &std::path::Path) -> ForgeResult<Self>` qui ouvre `Database::open_at(path)`, `WorkspaceHubStore::from_database(Database::open_at(path)?)` et `CreatorsRadarStore::from_database(Database::open_at(path)?)` sur la même base temporaire afin que les tests couvrent le pipeline réel `WorkspaceHub` + `CreatorsRadar` + `NicheForge` sans jamais toucher la DB de production.

### 1.3 Import express d'un groupe de liens YouTube (`import_channels_batch`)
Objectif produit : permettre à l'utilisateur (ou à l'agent) de coller d'un seul coup une liste de liens de chaînes YouTube pour constituer le groupe de la niche.
- Payload accepté (`niche-forge-channels-batch.v1`) :
  - `urls`: `Option<Vec<String>>` (max 30 entrées)
  - `rawText`: `Option<String>` (max 16 000 caractères — découpé sur retours à la ligne, virgules, points-virgules et espaces ; ignore les lignes vides et commentaires commençant par `#`)
  - `notes`: `Option<String>` (note optionnelle appliquée aux chaînes nouvellement ajoutées, max 500 chars)
  - `syncAfter`: `Option<bool>` (défaut `false` — si `true`, lance `creators_store.sync(Some(&ctx.channel_id), None, false)` après l'import et remonte les warnings dans le rapport)
  - Au moins une entrée non vide doit résulter de `urls` + `rawText` (`invalid_payload` sinon), maximum **30 entrées uniques** après déduplication insensible à la casse.
- Traitement résilient entrée par entrée :
  - Pour chaque entrée nettoyée :
    1. Si la chaîne est déjà suivie dans la niche active (match par `youtube_channel_id` ou `@handle` normalisé via `creators_store.list_creators(Some(&ctx.channel_id))`), la compter en `status = "existing"` sans erreur.
    2. Sinon appeler `creators_store.add_creator(Some(&ctx.channel_id), &json!({ "channelInput": input, "notes": notes }))`.
       - Succès → `status = "added"`, `creatorId = Some(...)`, `title = Some(...)`.
       - Erreur (URL non-YouTube ou invalide) → `status = "failed"`, `error = Some(err.message)` **sans interrompre les entrées suivantes**.
  - Retourner `BatchImportReport { accountId, channelId, channelName, totalSubmitted, addedCount, existingCount, failedCount, synced, syncWarnings, items }`.

### 1.4 Agrégateur d'étude multi-créateurs (`study_pack`)
`study_pack(channel_id: Option<&str>, max_videos_per_creator: usize)` (`max_videos_per_creator` borné `1..=25`, défaut `8`) agrège tout le dossier de recherche de la niche en 1 appel JSON :
- `channel`: `ChannelRecord` (incluant `ChannelDna`)
- `creatorCount`: `usize`
- `creatorsWithVideosCount`: `usize`
- `studiedPatternCount`: `usize`
- `readyForMultiCreatorSynthesis`: `bool` (`creator_count >= 2`)
- `synthesisGuidance`: message court et actionnable en français (ex. si `< 2` créateurs : *"Ajoutez au moins 2 chaînes YouTube dans cette niche pour synthétiser un style multi-créateurs original."* ; si `>= 2` : *"Prêt pour la synthèse croisée multi-créateurs : combinez les meilleures mécaniques de chaque chaîne sans cloner un seul créateur."*)
- `creators`: liste de `StudyCreatorBundle { creator, topVideos (non-Shorts triées par outlierRatio DESC puis viewCount DESC, max N), patterns (tous les VideoPatternRecord liés aux vidéos de ce créateur) }`
- `currentStyle`: `Option<NicheStyleProfile>`
- `currentSkillsCount`: `usize`
- `hasCompiledTemplate`: `bool`

### 1.5 Synthèse du Style Personnalisé (`style.save` / `style.get`)
- `style_status` strictement dans `["draft", "ready", "needs_refresh"]`.
- `sourceCreators` : `Vec<StyleSourceCreator>` (`creatorId`, `creatorTitle`, `youtubeChannelId`, `studiedVideoIds`, `adoptedStrengths` — 1..=8 forces adoptées par créateur).
  - Règle produit anti-clone : si `status == "ready"` et `sourceCreators.len() < 2`, accepter uniquement si `allowSingleCreator == Some(true)` ; sinon renvoyer `"multi_creator_required"` (*"Un style de niche prêt à l'emploi doit synthétiser au moins 2 créateurs différents (ou préciser allowSingleCreator: true)."*).
- Structuration typée et bornée des 6 axes :
  - `hookFormula`: `targetDurationSec` (`3..=90`, défaut `18`), `openingPattern` (max 500 chars), `retentionTriggers` (max 10), `visualProofRule` (max 400 chars).
  - `pacingRules`: `targetCutIntervalSec` (`0.5..=30.0`, défaut `3.5`), `maxStaticSpanSec` (`1.0..=30.0`, défaut `4.5`), `maxSilenceMs` (`50..=3000`, défaut `450`), `chapterBeatIntervalSec` (`15..=600`, défaut `90`).
  - `visualGrammar`: `defaultWorldId: Option<String>`, `brollRatioPct` (`0..=100`), `motionRatioPct` (`0..=100`), `stage25dRatioPct` (`0..=100`), `typographyNotes`, `transitionRules` (max 12).
  - `audioSignature`: `targetLufs` (`-24.0..=-8.0`, défaut `-14.0`), `voiceCadenceNotes`, `musicDuckingDb` (`-40.0..=0.0`, défaut `-16.0`), `sfxDensity` (`"low" | "medium" | "high"`), `sfxPalette` (max 15).
  - `narrativeArc`: `actStructure` (max 10), `rehookCadenceSec` (`20..=300`, défaut `75`), `closingPattern`.
  - `thumbnailFormula`: `maxWords` (`0..=10`, défaut `4`), `compositionRule`, `contrastPalette` (max 8 `#RRGGBB` ou descriptions courtes), `focalSubjectRule`.
- Upsert par `channel_id` : la première création donne `version = 1` ; chaque mise à jour incrémente `version = version + 1` et préserve `profile_id` et `created_at_ms`.

### 1.6 Niche Skills exécutables (`skills.list` / `skills.upsert` / `skills.delete`)
Chaque Niche Skill est conçu pour tenir dans un **Colis de Mission borné (< 1 500 tokens)** consommé par un petit agent au Lot F2 :
- `slug`: `[a-z0-9_-]`, 2..=64 caractères, normalisé en minuscules, unique par niche (`channel_id`).
- `phase`: strictement dans `crate::autopilot::AUTOPILOT_STAGES` (`ideation | script | audio | visuals | assembly | benchmark_audit | delivery`).
- `title`: 1..=100 caractères ; `objective`: 1..=300 caractères.
- `rules`: `1..=12` règles impératives courtes (chacune `1..=240` caractères) — empêche les prompts fleuves qui noient les petits modèles.
- `parameters`: objet JSON libre (borné < 8 Ko sérialisé).
- `allowedCommands`: `Vec<String>` (max 10 commandes CLI autorisées, chacune <= 240 chars).
- `autoChecks`: `Vec<AutoCheckSpec>` (max 10) avec `kind` strictement dans :
  `["non_empty_artifact", "file_exists", "max_static_span_sec", "target_lufs_range", "has_world_applied", "zero_clip_overlap", "min_clip_count", "min_word_count", "human_decision_resolved", "custom_receipt_flag"]`
  et `operator` strictement dans `["eq", "lte", "gte", "range", "exists"]`, plus `value: Value` et `label: String` (`1..=160` chars).
- `priority`: `1..=100` (défaut `50`) ; `enabled`: `bool` (défaut `true`).
- Upsert idempotent sur `(channel_id, slug)` : conserve `skill_id` et `created_at_ms` si le `slug` existe déjà dans la niche.

### 1.7 Compilateur Déterministe du Gabarit de Plan (`src/niche_forge/compiler.rs`)
`compile_template(channel_id: Option<&str>, payload: Option<&Value>) -> ForgeResult<NichePlanTemplate>` :
- **Mode `"auto"` (défaut si `payload` vide ou `mode == "auto"`) :**
  - Lit `ChannelRecord` (dont `ChannelDna`), `Option<NicheStyleProfile>` et les `niche_skills` actifs (`enabled == true`) de la niche.
  - Génère de manière 100 % déterministe un **Gabarit de Plan de 18 micro-étapes atomiques** réparties sur les 7 phases `autopilot` :
    1. `ideation` (2 étapes) : `idea_angle_selection` *(requiresHumanGate: true, kind: "choice")*, `project_brief_lock`
    2. `script` (3 étapes) : `hook_draft`, `script_full_draft`, `script_beat_segmentation`
    3. `audio` (3 étapes) : `voice_generation_or_import`, `audio_silence_cleanup`, `audio_lufs_mix`
    4. `visuals` (3 étapes) : `visual_shot_list`, `broll_and_archive_sourcing`, `visual_coverage_check`
    5. `assembly` (3 étapes) : `timeline_rough_cut`, `stage_25d_and_motion_pass`, `sfx_and_music_polish`
    6. `benchmark_audit` (2 étapes) : `pacing_and_style_self_audit`, `human_segment_review` *(requiresHumanGate: true, kind: "review_segment")*
    7. `delivery` (2 étapes) : `thumbnail_variants_creation` *(requiresHumanGate: true, kind: "choice")*, `final_export_and_archive` *(requiresHumanGate: true, kind: "unlock_gate")*
  - Pour chaque étape :
    - Associe automatiquement le meilleur `niche_skill` actif correspondant (match par `slug` exact ou meilleur skill de la même `phase` trié par `priority DESC`).
    - Hérite les `allowedCommands` du skill (ou des commandes CLI déterministes par défaut de Track Content si aucun skill spécifique n'est encore défini sur cette phase).
    - Injecte les `autoChecks` issus du skill **et** des seuils numériques du `niche_style_profile` (ex. `max_static_span_sec <= pacingRules.maxStaticSpanSec`, `target_lufs_range` centré sur `audioSignature.targetLufs ± 1.5`, `has_world_applied` si `visualGrammar.defaultWorldId` est renseigné).
- **Mode `"custom"` :**
  - Valide strictement `steps` (`3..=32` étapes), unicité de `stepKey` (`[a-z0-9_-]`), `phase` valide, `autoChecks` valides, et renumérote `orderIndex` de `1..=N`.
- Upsert par `channel_id` avec incrément de `version` et `compiledFromProfileVersion`.

### 1.8 Projection vers `ChannelDna` (`sync_dna`)
`sync_dna(channel_id: Option<&str>) -> ForgeResult<SyncDnaReport>` :
- Vérifie `ensure_unlocked()` et exige qu'un `niche_style_profile` existe pour la niche (`style_not_found` sinon).
- Projette proprement dans `workspace_channels.dna_json` via `WorkspaceHubStore::update_channel` :
  - `editorialPromise` (si `editorialIdentity` non vide),
  - `targetCutIntervalSec = style.pacingRules.targetCutIntervalSec`,
  - `targetLufs = style.audioSignature.targetLufs`,
  - `defaultWorldId = style.visualGrammar.defaultWorldId` (si présent),
  - `avoidRules = style.avoidRules` (tronqué à 20),
  - `preferredSkills` = slugs des `niche_skills` actifs triés par `priority DESC` (tronqué à 20).
- Retourne `{ channelId, profileVersion, syncedSkillSlugs, updatedDna }` et l'appelant RPC/CLI émet à la fois `niche_forge.updated` et `workspace.changed`.

---

## Étape 2 — Parité 100 % Agent-First : 12 CLI, 12 RPC, 4 Schémas JSON v1 & Registre SSOT

### 2.1 Schémas JSON v1 (`native/track-content-desktop/schemas/`)
Créer 4 schémas Draft 2020-12 stricts (`additionalProperties: false` au niveau racine) et les déclarer dans `SCHEMAS` de `src/agent_cli/schemas.rs` :
1. `niche-forge-channels-batch.v1.schema.json`
2. `niche-forge-style-request.v1.schema.json`
3. `niche-forge-skill-request.v1.schema.json`
4. `niche-forge-template-request.v1.schema.json`

### 2.2 Commandes CLI (`src/agent_cli/niche_forge.rs` + routage dans `src/agent_cli.rs`)
Exposer exactement ces **12 routes déterministes** (toutes sortent du JSON propre via `super::print_json` et notifient UI v2 via `cli_notify::notify_event("niche_forge.updated", ...)` sur mutation ; `channels import-batch` notifie aussi `creators.updated`, `sync-dna` notifie aussi `workspace.changed`) :
1. `niche-forge summary [--channel-id <id>]`
2. `niche-forge study-pack [--channel-id <id>] [--max-videos-per-creator <n>]`
3. `niche-forge channels import-batch <request.json>`
4. `niche-forge style get [--channel-id <id>]`
5. `niche-forge style save <request.json>`
6. `niche-forge skills list [--channel-id <id>] [--phase <phase>] [--enabled-only]`
7. `niche-forge skills upsert <request.json>`
8. `niche-forge skills delete <skill-id>`
9. `niche-forge template get [--channel-id <id>]`
10. `niche-forge template compile [<request.json>]`
11. `niche-forge pack export [--channel-id <id>]`
12. `niche-forge sync-dna`

### 2.3 Handlers RPC UI v2 (`src/ui_bridge/niche_forge.rs` + dispatch dans `src/ui_bridge/handlers.rs`)
Exposer les **12 méthodes RPC 1:1** (acceptant `camelCase` et `snake_case`, chaque mutation pousse `PushEvent::new("niche_forge.updated", summary)`) :
- `niche_forge.summary`
- `niche_forge.study_pack`
- `niche_forge.channels.import_batch` *(pousse aussi `creators.updated`)*
- `niche_forge.style.get`
- `niche_forge.style.save`
- `niche_forge.skills.list`
- `niche_forge.skills.upsert`
- `niche_forge.skills.delete`
- `niche_forge.template.get`
- `niche_forge.template.compile`
- `niche_forge.pack.export`
- `niche_forge.sync_dna` *(pousse aussi `workspace.changed`)*

### 2.4 Registre SSOT (`src/agent_registry/catalog_cli_niche_forge.rs`)
Enregistrer les **12 commandes CLI** (`cli.niche_forge.*`) sous `Domain::Runs` — **sans modifier l'enum `Domain`** — avec :
- `ui_rpc_equivalents` contenant **exactement** le nom de la méthode `niche_forge.*` correspondante (**0 exception** ajoutée à `ALLOWED_UNMAPPED_RPCS`),
- `schema_id` pointant vers les 4 nouveaux schémas `niche-forge-*.v1`,
- `keywords` bilingues FR/EN (`niche`, `forge`, `style`, `skills`, `groupe`, `chaines`, `youtube`, `batch`, `synthese`, `multi-createurs`, `gabarit`, `plan`, `template`, `dna`, `petit agent`),
- test unitaire dédié dans `catalog_cli_niche_forge.rs` vérifiant la parité exacte des 12 commandes et leurs `schema_id`.

---

## Étape 3 — Suite de Tests Obligatoires (`src/niche_forge/tests.rs` — min. 10 tests hors-ligne)

Tous les tests doivent utiliser un répertoire temporaire isolé (`std::env::temp_dir()`) et ne faire **aucun appel réseau** :
1. `batch_import_parses_raw_text_deduplicates_skips_existing_and_reports_invalid_urls` : importe un bloc texte contenant 2 handles/URLs YouTube valides (dont 1 en doublon), 1 URL non-YouTube invalide et un commentaire `#`, puis relance le même import et vérifie `addedCount`, `existingCount`, `failedCount` sans jamais planter le lot.
2. `study_pack_aggregates_multi_creator_videos_and_patterns_for_active_niche` : ajoute 2 créateurs, des vidéos (dont 1 Short exclu) et des patterns horodatés, puis vérifie `readyForMultiCreatorSynthesis == true`, le tri des `topVideos` et l'agrégation des `patterns`.
3. `style_profile_enforces_multi_creator_rule_for_ready_status_and_versions_updates` : rejette `status = "ready"` avec 1 seul créateur sans `allowSingleCreator`, accepte avec 2 créateurs (`version = 1`), met à jour (`version = 2`) en conservant `profile_id`.
4. `niche_skills_upsert_list_filter_and_delete_preserve_isolation` : crée des skills sur 2 phases (`script`, `assembly`), vérifie le filtrage `--phase` et `--enabled-only`, l'upsert idempotent sur `slug`, et la suppression propre.
5. `niche_skills_reject_invalid_phase_check_kind_or_overlong_rules` : vérifie les validations strictes (phase inconnue, `autoCheck.kind` inconnu, > 12 règles ou règle > 240 chars).
6. `template_auto_compile_generates_18_ordered_steps_bound_to_niche_skills_and_style_thresholds` : compile en mode `auto` avec un style (`maxStaticSpanSec: 3.0`, `targetLufs: -15.0`, `defaultWorldId: "noir-archive"`) et 2 skills custom, puis vérifie les 18 étapes ordonnées sur les 7 phases, la liaison `skillSlug` et l'injection des seuils dans `autoChecks`.
7. `template_custom_compile_validates_unique_step_keys_and_increments_version` : teste le mode `custom`, vérifie le rejet d'un `stepKey` dupliqué et l'incrément de version.
8. `sync_dna_projects_style_metrics_and_enabled_skills_into_workspace_channel_dna` : exécute `sync_dna` et vérifie dans `WorkspaceHubStore` que `targetCutIntervalSec`, `targetLufs`, `defaultWorldId`, `avoidRules` et `preferredSkills` sont synchronisés.
9. `niche_forge_data_is_strictly_isolated_per_channel_and_blocked_when_account_locked` : vérifie zéro fuite entre 2 niches distinctes, puis verrouille un compte protégé par PIN et vérifie que toutes les mutations renvoient `account_locked`.
10. `niche_forge_request_payloads_validate_against_all_four_v1_schemas` : valide des payloads conformes et invalides contre les 4 nouveaux schémas via `jsonschema::validator_for`.

---

## Étape 4 — Portes de Validation Séquentielles Obligatoires & Rapport

Exécuter séquentiellement dans cet ordre (sans sauter aucune porte) :
1. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
2. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2` → **≥ 10/10 PASS**
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop creators_radar --jobs 2` → **PASS**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_hub --jobs 2` → **PASS**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2` → **PASS** (incluant `agent_full_coverage_contract`)
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2` → **PASS** (`every_schema_file_on_disk_is_indexed`)
8. Smoke tests CLI réels :
   - `track-content-desktop.exe niche-forge summary`
   - `track-content-desktop.exe agent search "forge niche style skills groupe chaines"` *(vérifier que les commandes `cli.niche_forge.*` remontent en tête)*
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS**
10. Rédiger `native/track-content-desktop/docs/niche-planner-evolution/LOT-F1-REPORT.md` avec : liste des fichiers créés/modifiés + tailles exactes en octets, résultats exacts de chaque porte de validation, preuve `0 #[allow(dead_code)]`, et preuve que les fichiers protégés sont restés intacts.
