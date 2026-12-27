# LOT-SK1-SPEC — Cœur Skills v2, 5ᵉ Section `workflow_delivery`, 6 Nouveaux Skills Globaux, Guides Autonomes, Pont `SKILL.md` (`agentskills.io`) & Verrouillage CI

Date : 2026-12-18  
Plan directeur : [MASTER-PLAN.md](MASTER-PLAN.md)  
Mode d'exécution obligatoire : **3 Vagues Code-Only (0 `cargo` / 0 `pnpm` pendant l'écriture) → 1 Passe de Vérification Unique**  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/skills-evolution/LOT-SK1-REPORT.md`

---

## 0. Garde-Fous Non Négociables

1. **Fichiers STRICTEMENT PROTÉGÉS (0 diff autorisé) :**
   - `native/track-content-desktop/Cargo.toml`
   - `native/track-content-desktop/Cargo.lock`
   - `native/track-content-desktop/src/storage.rs`
   - `native/track-content-desktop/src/editing_studio/text_audio.rs`
   - **Tout le dossier `native/track-content-desktop/resources/ui-v2/`** *(Lot SK1 est 100 % Backend + Ressources + CLI + RPC + Schémas ; UI v2 est réservé au Lot SK2)*
   - `scripts/bridge-watch.ps1`
2. **Invariant métier vérifié à NE PAS casser :**
   - `audio_expressive_tags` **reste** dans `SkillSection::TextMotion` (`resources/editing-studio/skills/`). Ne pas le déplacer vers `audio`.
3. **Budgets de taille et hygiène :**
   - 0 fichier Rust `> 204 800` o (200 Ko) ; `src/editing_studio/workflow_delivery_skills.rs < 10 000` o ; `src/editing_studio/skills_export.rs < 18 000` o ; `src/agent_cli.rs < 76 000` o.
   - 0 `#[allow(dead_code)]` ajouté.
   - `MissionPacket` strictement `<= 6 000` octets (`MISSION_BUDGET_BYTES`).
   - Encodage **UTF-8 propre sans BOM** et fins de ligne `LF` sur tous les fichiers `.json`, `.md` et `.rs` modifiés ou créés.

---

## VAGUE 1 (Code-Only) — Modèle Enrichi, 5ᵉ Section `workflow_delivery` & Pont `SKILL.md`

*(Ne lancer aucune commande `cargo` ni `pnpm` pendant les Vagues 1, 2 et 3.)*

### SK1.1 — Enrichir le modèle `MotionSkillItem` & `SkillInput` (`not_when_fr`, `entry_command`)
1. **`native/track-content-desktop/src/editing_studio/text_motion_templates.rs` :**
   - Ajouter sur `MotionSkillItem` (avec `#[serde(default)]` pour 100 % rétrocompatibilité avec les skills personnalisés déjà stockés en SQLite) :
     ```rust
     #[serde(default)]
     pub not_when_fr: String,
     #[serde(default)]
     pub entry_command: String,
     ```
   - Ajouter les mêmes champs `#[serde(default)]` sur `RawSkillJson` dans `text_motion_templates.rs`, `video_montage_skills.rs`, `audio_skills.rs`, `visual_research_skills.rs` et le nouveau `workflow_delivery_skills.rs`, et les propager lors de la construction de `MotionSkillItem` (embedded ET lecture disque).
2. **`native/track-content-desktop/src/editing_studio/skills_edit.rs` :**
   - Ajouter sur `SkillInput` :
     ```rust
     pub not_when_fr: String,
     pub entry_command: String,
     ```
   - Dans `validate_skill_input`: garder les 6 champs obligatoires inchangés (pour ne casser aucun client existant), et borner les 2 champs optionnels :
     - `not_when_fr`: max `20_000` caractères.
     - `entry_command`: max `500` caractères.
   - Dans `motion_skill_from_input`: assigner `not_when_fr: input.not_when_fr.trim().to_owned()` et `entry_command: input.entry_command.trim().to_owned()`.
   - Dans `append_user_managed_skill_definition`:
     - Ajouter `"workflow-skills"` à la liste des répertoires remplacés (`["skills", "video-skills", "audio-skills", "visual-skills", "workflow-skills"]`).
     - Si `!skill.not_when_fr.trim().is_empty()`, ajouter le bloc `\n\n**Quand ne pas l'utiliser**\n{not_when_fr}`.
     - Si `!skill.entry_command.trim().is_empty()`, ajouter le bloc `\n\n**Commande CLI d'entrée**\n\`{entry_command}\``.
3. **`native/track-content-desktop/schemas/skills-edit-request.v1.schema.json` :**
   - Ajouter `"workflow_delivery"` dans `properties.section.enum` :
     `["text_motion", "video_montage", "audio", "visual_research", "workflow_delivery"]`.
   - Ajouter dans `$defs.skillInput.properties` (optionnels, non ajoutés à `required`) :
     - `"not_when_fr": { "type": "string", "maxLength": 20000, "default": "" }`
     - `"entry_command": { "type": "string", "maxLength": 500, "default": "" }`

### SK1.2 — Créer la 5ᵉ section `SkillSection::WorkflowDelivery`
1. **Nouveau fichier `native/track-content-desktop/src/editing_studio/workflow_delivery_skills.rs` (`< 10 Ko`) :**
   - Sur le modèle exact de `audio_skills.rs` / `video_montage_skills.rs`, exposer `pub(crate) fn workflow_delivery_skills_catalog() -> Vec<MotionSkillItem>` embarquant via `include_str!` les 4 paires `.json` + `.md` sous `resources/editing-studio/workflow-skills/` :
     1. `ypp_retention_anti_slop_audit`
     2. `skill_postmortem_evolution`
     3. `organic_affiliate_sponsor_slot`
     4. `thumbnail_studio_subject_cutout`
   - Supporter aussi la découverte disque dans `resources/editing-studio/workflow-skills` (comme les 4 autres catalogues).
2. **`native/track-content-desktop/src/editing_studio/mod.rs` :**
   - Déclarer `mod workflow_delivery_skills;` et ré-exporter `pub(crate) use workflow_delivery_skills::workflow_delivery_skills_catalog;`, plus `pub(crate) use skills_export::{SkillsSyncReport, sync_agent_standard_skills};`.
3. **`native/track-content-desktop/src/editing_studio/video_montage_skills.rs` :**
   - Retirer les 3 skills de gouvernance (`ypp_retention_anti_slop_audit`, `skill_postmortem_evolution`, `organic_affiliate_sponsor_slot`) et supprimer leurs anciens fichiers sous `resources/editing-studio/video-skills/` (après migration vers `resources/editing-studio/workflow-skills/`).
   - Ajouter les 3 nouveaux skills montage dans `video_montage_skills_catalog()` (`webgl2_transitions_luts_grade`, `subject_mask_behind_reframe`, `studio_catalog_subprojects_intellisearch`) → total exact **`9` skills** dans `video_montage`.
4. **`native/track-content-desktop/src/editing_studio/text_motion_templates.rs` :**
   - Ajouter les 2 nouveaux skills motion/sous-titres dans `motion_skills_catalog()` (`stage_director_25d_worlds`, `auto_captions_transcript_edit`) → total exact **`7` skills** dans `text_motion`.
5. **`native/track-content-desktop/src/editing_studio/skill_catalog.rs` :**
   - Ajouter `pub(crate) const WORKFLOW_DELIVERY_SKILLS_DELETED_KEY: &str = "editing_studio_workflow_delivery_skills_deleted";`.
   - Ajouter `WorkflowDelivery` à `enum SkillSection` :
     - `soft_deleted_setting_key` → `WORKFLOW_DELIVERY_SKILLS_DELETED_KEY`
     - `label` → `"Gouvernance & livraison"`
     - `allows_skill_id`: verrouiller
       ```rust
       "audio_expressive_tags" => self == Self::TextMotion,
       "ypp_retention_anti_slop_audit"
       | "skill_postmortem_evolution"
       | "organic_affiliate_sponsor_slot"
       | "thumbnail_studio_subject_cutout" => self == Self::WorkflowDelivery,
       ```
       *(Garantit qu'un ancien override utilisateur stocké dans `video_montage` ne crée jamais de doublon après mise à jour.)*
   - Ajouter `#[serde(default)] workflow_delivery: SkillCatalogData` dans `SkillCatalogsState` et couvrir `SkillSection::WorkflowDelivery` dans `remove_retired_skills`, `section`, `section_mut` et `find_global_skill_hint`.
   - Ajouter un helper `pub(crate) fn all_skill_sections() -> [(SkillSection, &'static str); 5]` afin d'éviter toute liste éclatée.
   - Enrichir `GlobalSkillHint` :
     ```rust
     #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
     #[serde(rename_all = "camelCase")]
     pub struct GlobalSkillHint {
         pub id: String,
         pub section: String,
         pub name_fr: String,
         pub summary_fr: String,
         pub use_when_fr: String,
         #[serde(default)]
         pub not_when_fr: String,
         #[serde(default)]
         pub entry_command: String,
     }
     ```
   - Propager `not_when_fr` et `entry_command` dans `find_global_skill_hint`.
6. **`native/track-content-desktop/src/editing_studio/skills_edit.rs` :**
   - Ajouter `SkillSection::WorkflowDelivery` dans `base_skills_for_section`, `parse_section` (`"workflow_delivery"`), `new_skill_id`, et `build_skill_copy_prompt` (créer `workflow_delivery_skill_copy_prompt` pointant vers `resources/editing-studio/workflow-skills/`).
   - Mettre à jour le message d'erreur de `parse_section` pour lister les 5 sections.
7. **Mises à jour d'exhaustivité `SkillSection` et références déplacées :**
   - `src/active_planner/mod.rs` & `src/active_planner/skill_resolver.rs` : ajouter sur `GlobalSkillHintDigest` :
     ```rust
     #[serde(default)]
     pub not_when: String,
     #[serde(default)]
     pub entry_command: String,
     ```
     et les remplir dans `resolve_for_step` avec `clip(&hint.not_when_fr, 120)` et `clip(&hint.entry_command, 120)` (et borner `summary` à `140`, `use_when` à `120` pour préserver la marge sous `MISSION_BUDGET_BYTES = 6 000`).
   - `src/channel_plan/launch.rs` (ligne ~281) & `src/channel_plan/tests.rs` (ligne ~648) : mettre à jour `"editing-studio skills show video_montage organic_affiliate_sponsor_slot"` → `"editing-studio skills show workflow_delivery organic_affiliate_sponsor_slot"`.
   - `src/ui_bridge/inspect.rs` (lignes ~370–374) : ajouter `"workflow_delivery": cat.merge(SkillSection::WorkflowDelivery, workflow_delivery_skills_catalog()).len()`.
   - `src/ui_bridge/studio_data.rs` (lignes ~1289–1293) : ajouter `(SkillSection::WorkflowDelivery, workflow_delivery_skills_catalog())`.
   - `src/ui_bridge/studio_assets.rs` : supporter `workflow_delivery` dans `section_from_params` / `build_skills_section_payload`, et transmettre `not_when_fr` / `entry_command` (optionnels, défaut `""`) lors de `handle_skills_create` / `handle_skills_update`.

### SK1.3 — Moteur d'export Standard Ouvert `SKILL.md` (`src/editing_studio/skills_export.rs`, `< 18 Ko`)
Créer `native/track-content-desktop/src/editing_studio/skills_export.rs` :
1. **Structures :**
   ```rust
   #[derive(Clone, Debug, PartialEq, Eq, Serialize)]
   #[serde(rename_all = "camelCase")]
   pub(crate) struct SkillsSyncReport {
       pub out_dir: String,
       pub dry_run: bool,
       pub total_exported: usize,
       pub written: usize,
       pub unchanged: usize,
       pub removed_stale: usize,
       pub skill_dirs: Vec<String>,
   }
   ```
2. **Contrat de génération `agentskills.io` (compatible Codex, Claude Code, Antigravity) :**
   - Pour chaque section demandée (ou les 5 sections), charger `list_skills_section(section)?` (ou variante pure testable `sync_agent_standard_from_catalogs` prenant `&SkillCatalogsState` + map `soft_deleted` afin que les tests unitaires ne touchent jamais la vraie DB utilisateur !).
   - Ignorer les skills présents dans `soft_deleted_ids`.
   - Calculer le dossier cible strictement préfixé `tc-` en kebab-case : `format!("tc-{}", skill.id.to_ascii_lowercase().replace('_', "-"))` (filtré sur `[a-z0-9-]`).
   - Générer `<out_dir>/<dir_name>/SKILL.md` avec :
     - Frontmatter YAML valide (échappement propre des guillemets doubles et retours à la ligne) :
       - `name: tc-<kebab-id>`
       - `description: "<résumé compact : summary_fr + ' Utiliser quand : ' + use_when_fr, max 320 car.>"`
       - `metadata:` (`source: track-content-desktop`, `section: <section_key>`, `skill_id: <skill.id>`, `entry_command: "<entry_command>"`)
     - Corps Markdown structuré :
       - `# <name_fr>`
       - `## Intention` (`intent_fr`)
       - `## Quand l'utiliser` (`use_when_fr`)
       - `## Quand ne pas l'utiliser` (`not_when_fr` si non vide)
       - `## Commande CLI d'entrée` (bloc `text` avec `track-content-desktop --compact <entry_command>` si non vide, plus `track-content-desktop --compact editing-studio skills show <section> <id>`)
       - `## Consigne agent` (`prompt_template_fr`)
       - `## Procédure détaillée` (`markdown_guide`)
   - **Idempotence & sécurité :**
     - Si le fichier existe déjà avec un contenu strictement identique → incrémenter `unchanged`, ne pas réécrire le disque.
     - Si `section_filter.is_none()` : ne nettoyer les dossiers obsolètes (`removed_stale`) **QUE** s'ils commencent par `tc-` ET contiennent `source: track-content-desktop` dans leur `SKILL.md` (ne JAMAIS toucher les dossiers `.agents/skills/*` créés manuellement par l'utilisateur !).
     - En mode `dry_run: true` : ne créer ni écrire ni supprimer aucun fichier ou dossier, retourner les compteurs exacts attendus.
3. **Résolution du dossier par défaut :**
   - Utiliser `crate::project_root::resolve_repo_root()` (ou équivalent déjà existant dans `src/project_root.rs`) + `.agents/skills`, avec surcharge explicite via `out_dir: Option<&Path>`.

---

## VAGUE 2 (Code-Only) — 6 Nouveaux Skills Globaux, 11 Guides Autonomes & Enrichissement des 34 Fiches

*(Toujours 0 `cargo` / 0 `pnpm` dans cette vague.)*

### SK1.4 — Créer les 6 nouveaux Skills Globaux (paires `.json` + `.md`)
Chaque `.json` doit inclure les champs `id`, `name_fr`, `category_fr`, `summary_fr`, `intent_fr`, `use_when_fr`, `not_when_fr`, `entry_command`, `files`, `prompt_template_fr`.  
Chaque `.md` doit faire **`>= 1 100` octets**, en français clair, structuré en 4 sections (`## Objectif & périmètre`, `## Commandes CLI exactes`, `## Procédure étape par étape`, `## Pièges à éviter & critères de vérification`), en citant **exclusivement des commandes CLI réelles vérifiées dans `src/agent_cli/` et `src/agent_registry/`**.

| # | Section & dossier | `id` | `category_fr` | `entry_command` (vérifiée `agent_registry`) | Sujet couvert |
| :-: | :--- | :--- | :--- | :--- | :--- |
| 1 | `text_motion` (`skills/`) | `stage_director_25d_worlds` | `Scène 2.5D & Worlds` | `editing-studio stage compose-shot` | Mise en scène 2.5D complète (`stage world-list/world-apply`, `stage camera-set`, `stage rig-set/rig-auto-fit`, `stage action-upsert`, `stage compose-shot`, `stage light-upsert`). |
| 2 | `text_motion` (`skills/`) | `auto_captions_transcript_edit` | `Sous-titres & Transcription` | `editing-studio captions generate` | Génération de sous-titres Whisper natifs (`captions generate`, `captions style`) et édition de montage pilotée par le texte (`transcript-edit show/apply`) sans script externe. |
| 3 | `video_montage` (`video-skills/`) | `webgl2_transitions_luts_grade` | `Transitions & Étalonnage` | `editing-studio transitions apply` | Transitions vidéo WebGL 2 (`transitions apply`), étalonnage LUT/couleur (`grade apply`), calques d'ajustement (`adjustment-layer upsert`) et validation Visual FX IR (`visual-fx validate`). |
| 4 | `video_montage` (`video-skills/`) | `subject_mask_behind_reframe` | `Sujet IA & Auto-Reframe` | `editing-studio subject-mask probe` | Détourage sujet ONNX local (`subject-mask probe/extract`), effets corporels & **Behind People** (`subject-fx apply`) et recadrage intelligent 16:9 → 9:16 Shorts/Reels (`auto-reframe run`). |
| 5 | `video_montage` (`video-skills/`) | `studio_catalog_subprojects_intellisearch` | `Catalogue & Réutilisation` | `editing-studio catalog search` | Exploration du catalogue unifié multi-domaines (`catalog search/favorite/apply`), création et réinsertion de sous-projets composés (`subprojects create/list/insert`) et recherche cross-projets (`intelli-search query`). |
| 6 | `workflow_delivery` (`workflow-skills/`) | `thumbnail_studio_subject_cutout` | `Packaging & Miniatures` | `editing-studio frame-review thumbnail-export` | Composition de miniatures YouTube 1280×720 natives haute lisibilité (`frame-review thumbnail-export`, max 3–4 mots, détourage sujet ONNX optionnel, variantes A/B/C et contrôle visuel). |

*(Note importante : avant d'écrire chaque `.md`, relire les constantes `COMMANDS` ou `catalog_cli_studio_ext.rs` / `catalog_cli_stage.rs` correspondantes pour garantir que 100 % des sous-commandes citées existent mot pour mot.)*

### SK1.5 — Réécrire les 11 guides `.md` squelettiques en procédures autonomes (`>= 1 100` octets)
1. **Les 3 fiches migrées dans `resources/editing-studio/workflow-skills/` (et supprimées de `video-skills/`) :**
   - `ypp_retention_anti_slop_audit.{json,md}` (`entry_command: "editing-studio retention audit"`) : procédure complète Hook 0–30 s (`preview capture --contact-sheet`), seuil dynamique `max_static_span_sec`, `editing-studio retention audit`, `editing-studio copyright audit` (`blocker_count == 0`, licences CC0/vérifiées, `syntheticDisclosureChecked`), et zéro contournement FFmpeg/Python externe.
   - `skill_postmortem_evolution.{json,md}` (`entry_command: "active-planner receipts"`) : procédure complète post-épisode (`active-planner receipts`, `active-planner apply-review-batch`, matrice de routage `timeline_fix` / `project-skills upsert` / `project-skills promote` / `editing-studio skills edit` / `benchmark gaps upsert`, garde budget `<= 6 000 o`).
   - `organic_affiliate_sponsor_slot.{json,md}` (`entry_command: "creators sponsors summary"`) : procédure complète d'activation conditionnelle (`monetizationPlan.mode != "adsense_only"`), interdiction absolue dans le Hook `0–45 s`, fenêtre `15–25 s`, transition narrative et divulgation légale triple (oral, écran, description).
2. **Les 8 fiches de `resources/editing-studio/visual-skills/` :**
   - `web_media_research_router.md`, `search_stock_video_public.md`, `search_wikimedia_archives.md`, `search_internet_archive.md`, `search_open_museums_science.md`, `search_svg_vectors_icons.md`, `search_youtube_transcripts_clips.md`, `search_web_factcheck_press.md`.
   - **Exigence impérative :** chaque `.md` doit être **100 % autonome** (aucune phrase du type *« Lire `.agents/skills/.../SKILL.md` »* comme seul contenu) : inclure l'intention, les critères de licence/vérification, les commandes Studio/agent exactes (`editing-studio script-visuals check/import/transfer`, `media-catalog`, `agent-control.mjs broll-search`, etc.) et les erreurs à éviter.

### SK1.6 — Compléter `not_when_fr` et `entry_command` sur les 17 autres Skills Globaux existants (+ enrichir `audio_sfx_placement`)
- Mettre à jour tous les `.json` restants (`text_motion` ×5, `video_montage` ×6, `audio` ×5, `visual_research` ×9) pour qu'absolument **100 % des 34 Skills Globaux** disposent de :
  - `not_when_fr` (court, concret, orientant vers le bon skill alternatif en cas de confusion),
  - `entry_command` (préfixe CLI réel présent dans `agent_registry`),
  - un `.md` substantiel (`>= 800` octets).
- Dans `resources/editing-studio/audio-skills/audio_sfx_placement.{json,md}` : intégrer l'usage du **Pack SFX CC0 local natif** (Lot X4 : `editing-studio sfx preview` + `editing-studio catalog search`) en priorité avant tout téléchargement externe.
- Dans `resources/editing-studio/audio-skills/gemini_tts_voice.md` : ajouter un renvoi explicite vers `audio_expressive_tags` (section `text_motion`) pour la préparation du script avant génération vocale.

---

## VAGUE 3 (Code-Only) — CLI, RPC, Registre SSOT & Verrouillage CI

*(Toujours 0 `cargo` / 0 `pnpm` dans cette vague.)*

### SK1.7 — Route CLI & RPC `sync-agent-standard` + Mise à jour de l'aide CLI
1. **`native/track-content-desktop/src/agent_cli/editing_studio/skills.rs` :**
   - Mettre à jour `COMMANDS` : inclure `workflow_delivery` dans `list` et ajouter `"editing-studio skills sync-agent-standard [--dry-run] [--section <section>] [--out-dir <dir>]"`.
   - Ajouter `not_when_fr` et `entry_command` (avec `#[serde(default)]`) sur `SkillRequestInput` et `skill_input_from`.
   - Ajouter `SkillSection::WorkflowDelivery` dans `list()` et `section_key()`.
   - Implémenter `pub fn sync_agent_standard(dry_run: bool, section: Option<&str>, out_dir: Option<&str>) -> Result<(), String>` qui appelle `crate::editing_studio::sync_agent_standard_skills(...)` et renvoie un JSON structuré (`schema_version`, `read_only: dry_run`, `report`).
2. **`native/track-content-desktop/src/agent_cli/editing_studio.rs` & `native/track-content-desktop/src/agent_cli.rs` :**
   - Exporter `skills_sync_agent_standard` depuis `agent_cli/editing_studio.rs`.
   - Router `editing-studio skills sync-agent-standard [--dry-run] [--section <section>] [--out-dir <dir>]` dans `src/agent_cli.rs` (parser les flags proprement, rejeter tout flag inconnu).
   - Mettre à jour les listes d'aide (`COMMANDS` dans `editing_studio.rs` et `USAGE` dans `agent_cli.rs`) pour refléter les 5 sections et `sync-agent-standard`.
3. **`native/track-content-desktop/src/ui_bridge/studio_assets.rs` & `src/ui_bridge/handlers/studio_dispatch.rs` :**
   - Ajouter `handle_skills_sync_agent_standard(params: &Value)` dans `studio_assets.rs` (acceptant `dryRun?: bool`, `section?: string`, `outDir?: string`) et câbler `"studio.skills.sync_agent_standard"` dans `studio_dispatch.rs`.
   - Dans `src/workspace_leases/guard.rs` : vérifier que `"studio.skills.list"` (et `"studio.skills.sync_agent_standard"` en lecture/export hors timeline) est bien autorisé sans faux blocage de bail timeline.
4. **`native/track-content-desktop/src/agent_registry/` :**
   - `catalog_scripts.rs` : ajouter la 5ᵉ section `("workflow_delivery", Domain::Montage, &workflow_delivery)` dans la boucle dynamique d'agrégation des skills Studio.
   - `catalog_cli_studio.rs` :
     - Corriger l'exemple de `cli.editing_studio.skills.show` (`gemini_tts` → `gemini_tts_voice`) et renseigner `ui_rpc_equivalents` sur les commandes skills (`studio.skills.list`, `studio.skills.update`, `studio.skills.copy_prompt`, `studio.skills.hard_delete`).
     - Enregistrer `cli.editing_studio.skills.sync_agent_standard` (`command_template: "editing-studio skills sync-agent-standard [--dry-run] [--section <section>] [--out-dir <dir>]"`, `ui_rpc_equivalents: ["studio.skills.sync_agent_standard"]`, `supports_dry_run: true`, keywords FR/EN incluant `agentskills`, `SKILL.md`, `codex`, `claude`, `antigravity`).

### SK1.8 — Verrouillage CI & Parité (`agent_registry/tests.rs`, `skills_export.rs`, `parity_contract_tests.rs`, `project_skills_tests.rs`)
1. **`native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` :**
   - Ajouter `"src/editing_studio/workflow_delivery_skills.rs"` et `"src/editing_studio/skills_export.rs"` dans `expected_paths`.
2. **`native/track-content-desktop/src/agent_registry/tests.rs` :**
   - Renommer/mettre à jour `registry_aggregates_real_studio_skills_across_four_sections` → **`registry_aggregates_real_studio_skills_across_five_sections`** vérifiant :
     - `skills.len() >= 34`,
     - chacune des **5 sections** (`skill.text_motion.`, `skill.video_montage.`, `skill.audio.`, `skill.visual_research.`, `skill.workflow_delivery.`) compte **`>= 4`** entrées.
   - Ajouter **`all_builtin_studio_skills_have_complete_metadata_and_valid_entry_commands`** :
     - Parcourt les 5 catalogues embarqués (`motion_skills_catalog`, `video_montage_skills_catalog`, `audio_skills_catalog`, `visual_research_skills_catalog`, `workflow_delivery_skills_catalog`).
     - Vérifie sur **100 % des 34 skills** :
       - `!not_when_fr.trim().is_empty()`,
       - `!entry_command.trim().is_empty()`,
       - `markdown_guide.len() >= 800`,
       - `!markdown_guide.contains("Lire `.agents/skills/")` (zéro fiche stub dépendante d'un fichier externe),
       - `entry_command` correspond à au moins une entrée CLI/Script réelle dans `super::registry()` (`d.command_template.starts_with(entry_cmd)` ou préfixe canonique exact des 2 premiers tokens + sous-commande).
3. **`native/track-content-desktop/src/editing_studio/skills_export.rs` (`#[cfg(test)]`) :**
   - Minimum **4 tests unitaires isolés** (dossier temporaire nettoyé en fin de test, 0 écriture dans la base utilisateur ni dans le dépôt) :
     1. `dry_run_reports_all_34_skills_without_writing_files`
     2. `sync_writes_valid_agentskills_frontmatter_and_is_idempotent` (vérifie `name: tc-...`, `description:`, sections Markdown, puis 2ᵉ passe `written == 0 && unchanged == total_exported`)
     3. `sync_prunes_stale_tc_dirs_but_preserves_foreign_user_skills` (crée `tc-obsolete/SKILL.md` avec `source: track-content-desktop` + `mon-skill-perso/SKILL.md` étranger → vérifie que `tc-obsolete` est supprimé et `mon-skill-perso` intact)
     4. `sync_section_filter_exports_only_requested_section`
4. **`native/track-content-desktop/src/active_planner/project_skills_tests.rs` :**
   - Ajouter 1 test vérifiant que `resolve_effective_skill` + `next_mission` propagent `entryCommand` et `notWhen` dans `globalSkillHints` (y compris pour un skill de `workflow_delivery` comme `ypp_retention_anti_slop_audit`) tout en maintenant `packet.budget_bytes <= 6 000`.
5. **`native/track-content-desktop/src/editing_studio/skill_catalog.rs` (`#[cfg(test)]`) :**
   - Étendre `built_in_skill_ids_are_owned_by_one_window` et `find_global_skill_hint_resolves_builtin_tools` pour inclure `WorkflowDelivery` (vérifier `find_global_skill_hint("ypp_retention_anti_slop_audit")` → `section == "workflow_delivery"` et `!entry_command.is_empty()`), et ajouter un test vérifiant qu'un ancien override `ypp_retention_anti_slop_audit` dans `video_montage` est filtré par `allows_skill_id`.

---

## PASSE DE VÉRIFICATION UNIQUE (UNE SEULE FOIS après les 3 Vagues Code-Only)

1. **Contrôle rapide de compilation (pour corriger en lot toute erreur éventuelle avant le Gate) :**
   ```powershell
   cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests
   ```
2. **Contrôle des garde-fous de périmètre et de taille :**
   - `git diff --name-only` → confirmer **0** fichier protégé touché et **0** fichier sous `resources/ui-v2/` modifié.
   - Vérifier les tailles exactes en octets (`workflow_delivery_skills.rs < 10 000`, `skills_export.rs < 18 000`, `agent_cli.rs < 76 000`, 0 `.rs > 204 800`, 0 `#[allow(dead_code)]` ajouté).
3. **UNE SEULE Porte Qualité Complète 6/6 (sans `-SkipTests`, couvre Clippy `-D warnings` + 100 % des tests Rust + UI v2) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   *Objectif strict : **`PASS (FAIL: 0, WARN: 0)`**.*
4. **UN build debug final + 3 smoke tests CLI réels :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   .\native\track-content-desktop\target\debug\track-content-desktop.exe --compact editing-studio skills list
   .\native\track-content-desktop\target\debug\track-content-desktop.exe --compact editing-studio skills show workflow_delivery thumbnail_studio_subject_cutout
   .\native\track-content-desktop\target\debug\track-content-desktop.exe --compact editing-studio skills sync-agent-standard --dry-run
   ```
   *(Ne pas lancer `sync-agent-standard` sans `--dry-run` sur le repo de travail pendant le smoke test, ou alors utiliser un `--out-dir $env:TEMP\tc-sk1-smoke` puis le supprimer, afin de garder `git status` parfaitement propre !)*
5. **Rédiger le rapport complet** dans `native/track-content-desktop/docs/skills-evolution/LOT-SK1-REPORT.md` :
   - Tableau des 5 sections et compteurs exacts (total = 34 skills),
   - Tailles exactes des fichiers créés/modifiés + confirmation 0 fichier protégé touché,
   - Sorties exactes des tests CI (`agent_registry`, `skills_export`, `skill_catalog`, `active_planner`, `channel_plan`, `parity_contract_tests`),
   - Verdict `Invoke-MaintenanceGate.ps1` (6/6) et sorties des 3 smoke tests CLI.
