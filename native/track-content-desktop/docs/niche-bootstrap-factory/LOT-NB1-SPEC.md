# LOT-NB1-SPEC — Usine Native de Création de Niche (`niche-forge bootstrap`), 37ᵉ Skill Global `niche_bootstrap_factory` & Correctifs `styleVariationId` / BOM UTF-8

Date : 2026-12-19
Statut : **CLÔTURÉ · VALIDÉ (6/6 Gate PASS)**
Cible : `native/track-content-desktop/` (Rust edition 2024 · SQLite SSOT · 0 EUR · Zéro IA Locale · 0 modification UI v2 requise)
Rapport consolidé obligatoire : `native/track-content-desktop/docs/niche-bootstrap-factory/LOT-NB1-REPORT.md`

---

## 1. Objectif
Éliminer définitivement les scripts PowerShell fragiles de 300 lignes lors de la création d'une nouvelle niche en ajoutant :
1. **Les 2 micro-correctifs détectés en CLI réel :**
   - `styleVariationId` accepté et persisté par `channel-plan items upsert` (`src/channel_plan/store_items.rs::ItemUpsertRequest`).
   - Tolérance automatique au **BOM UTF-8 (`\u{feff}`)** sur la lecture des requêtes JSON CLI (`visual_formats.rs`, `niche_forge.rs`, `workspace.rs`, `channel_plan.rs`, `creators.rs`).
2. **La commande native atomique & idempotente `niche-forge bootstrap <request.json>`** (et son RPC 1:1 `niche_forge.bootstrap`) :
   - À partir d'**un seul fichier JSON déclaratif** validé par `schemas/niche-forge-bootstrap-request.v1.schema.json`, crée ou active la chaîne (dans n'importe quel domaine : documentaire, tutoriel/code, comparatif produit, fiction, quiz, lifestyle, actu, Short 9:16), importe les groupes de chaînes de référence Tri-Pôles (optionnel), enregistre le `NicheStyleProfile` (`domainArchetype` + `styleVariations`), enregistre les `niche_skills`, compile le gabarit 19 étapes, synchronise `ChannelDna` et crée les `pillars` + `items` de `channel_plan`.
   - **Zéro PowerShell, 100 % Rust natif, idempotent et hors-ligne testable.**
3. **Le 37ᵉ Skill Global Studio : `niche_bootstrap_factory`** (`workflow_delivery`: `4 → 5`, total global `36 → 37`), qui enseigne à tout agent comment fabriquer n'importe quelle nouvelle niche en 1 appel `niche-forge bootstrap`.

---

## 2. Inventaire Exact des Fichiers (Vérifié sur le Dépôt Vivant)

### Nouveaux fichiers à créer (4)
1. `native/track-content-desktop/src/niche_forge/bootstrap.rs` *(<= 20 Ko)*
2. `native/track-content-desktop/schemas/niche-forge-bootstrap-request.v1.schema.json`
3. `native/track-content-desktop/resources/editing-studio/workflow-skills/niche_bootstrap_factory.json`
4. `native/track-content-desktop/resources/editing-studio/workflow-skills/niche_bootstrap_factory.md` *(>= 1 800 o)*

### Fichiers existants à modifier (chirurgical — ZÉRO touche à `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, UI v2, `scripts/*`)
1. `native/track-content-desktop/src/channel_plan/store_items.rs` *(ajouter `style_variation_id: Option<String>` sur `ItemUpsertRequest`, validation `<= 64` car., persistance dans `upsert_item`)*
2. `native/track-content-desktop/src/agent_cli/editing_studio/visual_formats.rs` *(strip BOM UTF-8 `raw.trim_start_matches('\u{feff}')` dans `cmd_upsert`)*
3. `native/track-content-desktop/src/agent_cli/niche_forge.rs` *(strip BOM UTF-8 dans `read_request` + ajouter la route `["bootstrap", rest @ ..]`)*
4. `native/track-content-desktop/src/agent_cli/workspace.rs`, `src/agent_cli/channel_plan.rs`, `src/agent_cli/creators.rs` *(strip BOM UTF-8 dans leurs `read_request` respectifs)*
5. `native/track-content-desktop/src/niche_forge/mod.rs` *(exposer `pub mod bootstrap;` et `pub use bootstrap::NicheBootstrapReport;`)*
6. `native/track-content-desktop/src/ui_bridge/niche_forge.rs` *(ajouter le handler RPC `"niche_forge.bootstrap"` émettant `niche_forge.updated`, `workspace.changed` et `creators.updated`)*
7. `native/track-content-desktop/src/agent_registry/catalog_cli_niche_forge.rs` *(ajouter `cli.niche_forge.bootstrap` ↔ `niche_forge.bootstrap` avec schéma `niche-forge-bootstrap-request.v1` ; mettre à jour son test unitaire `12 → 13` et `[BATCH, STYLE, SKILL, TEMPLATE, BOOTSTRAP]`)*
8. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `"niche-forge-bootstrap-request.v1.schema.json"`)*
9. `native/track-content-desktop/src/editing_studio/workflow_delivery_skills.rs` *(embarquer `SKILL_NICHE_BOOTSTRAP_FACTORY_JSON` & `_MD`, section `workflow_delivery` `4 → 5`)*
10. `native/track-content-desktop/src/editing_studio/skill_catalog.rs` *(ajouter `"niche_bootstrap_factory"` dans `allows_skill_id` pour `Self::WorkflowDelivery`)*
11. `native/track-content-desktop/src/editing_studio/skills_export.rs` *(passer les 6 assertions `36 → 37`)*
12. `native/track-content-desktop/src/agent_registry/tests.rs` *(passer les assertions `36 → 37` et vérifier `cli.niche_forge.bootstrap`)*
13. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `"src/niche_forge/bootstrap.rs"`, `"schemas/niche-forge-bootstrap-request.v1.schema.json"`, `"resources/editing-studio/workflow-skills/niche_bootstrap_factory.json"`, `"resources/editing-studio/workflow-skills/niche_bootstrap_factory.md"` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## 3. Spécifications Techniques Détaillées

### A. Correctif #1 — `styleVariationId` dans `src/channel_plan/store_items.rs`
- Ajouter `style_variation_id: Option<String>` à `ItemUpsertRequest` (`#[serde(default, rename_all = "camelCase", deny_unknown_fields)]`).
- Dans `upsert_item` :
  - Si `request.style_variation_id` est `Some(raw)` : trim, rejeter si `chars().count() > 64` (`PlanError::invalid("styleVariationId accepte 64 caractères maximum.")`), et enregistrer la valeur nettoyée.
  - Si `None` : conserver `existing.as_ref().map(|i| i.style_variation_id.clone()).unwrap_or_default()`.
- Ajouter 1 test dans `src/channel_plan/tests.rs` vérifiant que `upsert_item` accepte, persiste et relit `styleVariationId` (et rejette `> 64` caractères), puis que `launch` respecte la valeur posée via `upsert_item` sans SQL manuel.

### B. Correctif #2 — Tolérance BOM UTF-8 sur la lecture JSON CLI
- Dans `src/agent_cli/editing_studio/visual_formats.rs::cmd_upsert`, `src/agent_cli/niche_forge.rs::read_request`, `src/agent_cli/workspace.rs::read_request`, `src/agent_cli/channel_plan.rs::read_request`, `src/agent_cli/creators.rs::read_request` :
  utiliser `contents.trim_start_matches('\u{feff}')` avant `serde_json::from_str(...)`.
- Ajouter 1 test unitaire dans `src/editing_studio/visual_formats.rs` ou `src/agent_cli/editing_studio/visual_formats.rs` prouvant qu'un JSON préfixé par `\u{feff}` se parse proprement.

### C. Moteur Natif `src/niche_forge/bootstrap.rs` (`NicheForgeStore::bootstrap_niche`)
Contrat `schemas/niche-forge-bootstrap-request.v1.schema.json` (`additionalProperties: false`) :
- `channel` *(requis)* : objet compatible `workspace-channel-request.v1` (`name`, `slug`, `nicheTopic`, `language`, `targetFormat`, `accentColor`, `description`, `dna`).
- `activate` *(bool, défaut `true`)* : active la chaîne à la création/mise à jour.
- `restorePreviousChannel` *(bool, défaut `false`)* : si `true`, restaure la chaîne active d'origine à la fin.
- `referenceBatches` *(array, 0..=6, défaut `[]`)* : chaque lot a la structure de `niche-forge-channels-batch.v1` (`urls`/`rawText`, `notes`, `syncAfter`, `referenceTier`, `marketLang`, `cadenceTargetDays`).
- `syncCreators` *(bool, défaut `false`)* et `pruneStaleCreators` *(bool, défaut `false`)*.
- `style` *(objet optionnel compatible `niche-forge-style-request.v1`)* + `autoPopulateSourceCreators` *(bool, défaut `true` : si `style.sourceCreators` est vide et que des créateurs existent dans la niche, peuple automatiquement jusqu'à 8 créateurs depuis `study_pack` ; si `< 2` créateurs disponibles et `status == "ready"` sans `allowSingleCreator`, bascule proprement `status` sur `"draft"` ou respecte `allowSingleCreator`)*.
- `skills` *(array, 0..=16, défaut `[]`)* : liste de requêtes `niche-forge-skill-request.v1`.
- `compileTemplate` *(bool, défaut `true`)* et `syncDna` *(bool, défaut `true`)*.
- `pillars` *(array, 0..=12, défaut `[]`)* : liste de requêtes `channel-plan-pillar-request.v1`.
- `items` *(array, 0..=20, défaut `[]`)* : liste de requêtes `channel-plan-item-request.v1` (idempotent par titre si `itemId` absent : réutilise `itemId` d'un sujet existant de même titre dans la chaîne au lieu de dupliquer).

**Comportement d'exécution (`bootstrap_niche`) :**
1. Vérifie `self.ensure_unlocked()?`.
2. Sauvegarde `previous_channel_id`.
3. Cherche dans `self.hub.list_channels(None, false)` une chaîne avec le même `slug` :
   - si existante → l'active si `activate` et réutilise son `channel_id` (`created_channel = false`),
   - sinon → appelle `self.hub.create_channel(&channel_value, activate)` (`created_channel = true`).
4. Exécute chaque lot de `referenceBatches` via `self.import_channels_batch(Some(&channel_id), &batch)`.
5. Si `syncCreators` → appelle `self.creators.sync(...)` (collecte les warnings sans faire échouer le bootstrap). Si `pruneStaleCreators` → retire les `staleCreators` retournés par `self.creators.health_report(Some(&channel_id))`.
6. Si `style` est fourni → appelle `self.save_style(Some(&channel_id), &style_value)`.
7. Pour chaque skill de `skills` → appelle `self.upsert_skill(Some(&channel_id), &skill)`.
8. Si `compileTemplate` → appelle `self.compile_template(Some(&channel_id), None)`. Si `syncDna` et un style existe → appelle `self.sync_dna(Some(&channel_id))`.
9. Si `pillars` ou `items` non vides → ouvre un `ChannelPlanStore` sur le même répertoire SQLite (`Database` path résolu depuis `self.database.connection.path()` pour que les tests hors-ligne isolés en tempdir fonctionnent à 100 % !) et exécute `upsert_pillar` puis `upsert_item` (idempotent par titre).
10. Si `restorePreviousChannel` → réactive `previous_channel_id`.
11. Retourne `NicheBootstrapReport` structuré (`channelId`, `channelSlug`, `createdChannel`, `importedCreatorsAdded`, `importedCreatorsExisting`, `importedCreatorsFailed`, `staleCreatorsPruned`, `styleVersion`, `styleStatus`, `domainArchetype`, `styleVariationCount`, `skillsUpserted`, `templateVersion`, `templateStepCount`, `pillarsUpserted`, `itemsUpserted`, `warnings`).

### D. 37ᵉ Skill Global : `niche_bootstrap_factory`
- Fichiers : `resources/editing-studio/workflow-skills/niche_bootstrap_factory.json` & `.md`.
- `id`: `"niche_bootstrap_factory"`
- `name_fr`: `"Usine de Création de Niche en 1 Commande"`
- `category_fr`: `"Gouvernance & livraison"`
- `entry_command`: `"niche-forge bootstrap <niche-pack.json>"`
- Explique en 4 étapes courtes comment préparer 1 seul fichier `niche-pack.json` pour n'importe quel domaine (`DOMAIN_ARCHETYPES`), choisir un `defaultWorldId` libre, définir 3–5 `styleVariations`, brancher le skill `visuals` sur `visual_production_director` et exécuter `niche-forge bootstrap` sans aucun script PowerShell.

### E. Tests Unitaires Obligatoires (Hors-Ligne)
1. Dans `src/niche_forge/tests.rs` : `bootstrap_niche_creates_full_niche_idempotently_across_forge_and_channel_plan` — exécute `bootstrap_niche` hors-ligne avec 1 chaîne (`product_review_comparison`), style + 2 `styleVariations`, 2 skills, 2 piliers, 2 sujets (avec `styleVariationId`), vérifie toutes les sorties du rapport, puis relance le même appel une 2ᵉ fois et vérifie l'idempotence (0 chaîne dupliquée, 0 pilier dupliqué, 0 sujet dupliqué).
2. Dans `src/channel_plan/tests.rs` : test prouvant que `upsert_item` persiste `styleVariationId` et rejette `> 64` caractères.
3. Dans `src/editing_studio/workflow_delivery_skills.rs` (ou `skill_catalog.rs`) : vérifie `niche_bootstrap_factory` présent dans `workflow_delivery` (5 skills, total global 37).

---

## 4. Passe Unique de Validation Finale (Règle 8 — Strictement à la Fin)
1. **Zéro** `cargo` / `pnpm` pendant l'écriture du code.
2. Pré-contrôle groupé : `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests` (0 erreur).
3. **UN SEUL** `powershell -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` → **6/6 PASS (`FAIL: 0, WARN: 0`)**.
4. **UN SEUL** `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` + 3 smoke tests CLI :
   - `track-content-desktop --compact editing-studio skills show workflow_delivery niche_bootstrap_factory`
   - `track-content-desktop --compact agent search "niche forge bootstrap" --limit 5`
   - `track-content-desktop --compact agent schema niche-forge-bootstrap-request.v1`
5. Rédiger `native/track-content-desktop/docs/niche-bootstrap-factory/LOT-NB1-REPORT.md` avec le tableau exact 6/6 de `Invoke-MaintenanceGate.ps1`, les tailles exactes des fichiers modifiés/créés et les 3 sorties smoke tests CLI.
