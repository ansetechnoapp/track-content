# Rapport de Clôture — Raccordement Chirurgical & Revue Critique Locale (Lots SB1 → SB4)

- **Date :** 2026-12-28
- **Bundle audité :** `tc_v1.215.0_storyboard_agent_logic_lots_sb1_to_sb4.zip` (29 fichiers applicatifs constatés dans l’arbre de travail : 27 modifiés + 2 nouveaux `.rs`, plus les documents de `docs/` ; le prompt mentionnait 30 fichiers, aucun 30ᵉ fichier de code n’a été observé dans `git status --short`)
- **Guide suivi :** `backend/desktop/docs/storyboard-agent-logic/LOCAL-WIRING-AND-REVIEW-GUIDE.md`
- **État Git :** **0 commit effectué** (`HEAD` inchangé : `c874eddc fix(storyboard): serve previews from desktop_data cache, preserve clip durations and captions, add img fallback`)
- **Statut global `Invoke-MaintenanceGate.ps1` :** **PASS (6/6, FAIL: 0, WARN: 0)** en 752,9 s

---

## 1. Les 7 raccordements chirurgicaux appliqués

| Raccord | Fichier(s) | Modification exacte |
| :--- | :--- | :--- |
| **1** | `backend/desktop/src/niche_forge/store_skills.rs` | Ajout de `storyboard_pause_mode: String` (`#[serde(default = "default_storyboard_pause_mode")]`), initialisation `"off"` dans `Default`, helper `has_storyboard_pause(&self) -> bool`, normalisation rétrocompatible dans `ReviewPolicy::normalize` (`"" | "off"` + `pause_after_storyboard == true` → `"full_board"` ; `"hook_only" | "full_board"` → `pause_after_storyboard = true` ; valeur inconnue → `Err`). |
| **2** | `backend/desktop/src/active_planner/verifier.rs` | Doc-comment mis à jour (`26 AutoCheckSpec`), déclaration `mod storyboard_checks;`, bras booléen dans `validate_checks`, chargement de `composition` dans `evaluate`, et délégation à `storyboard_checks::evaluate_storyboard_check` dans `evaluate_check`. |
| **3** | 6 schémas JSON (`AUTO_CHECK_KINDS` 24 → 26) | Ajout de `"storyboard_intention_ready"` et `"storyboard_illustrated_audited"` en fin d’`enum` dans : `niche-forge-skill-request.v1.schema.json`, `niche-forge-template-request.v1.schema.json`, `active-planner-project-skill-request.v1.schema.json`, `active-planner-update-step-request.v1.schema.json`, `active-planner-insert-step-request.v1.schema.json`, `channel-plan-item-request.v1.schema.json`. |
| **4** | `backend/desktop/schemas/ui-rpc-methods.v1.json` | `"studio.storyboard.reopen_comment"` passé à `"gate": "user_decision"` ; `"studio.storyboard.set_pause_policy"` étendu à `["pauseAfterStoryboard","projectId","storyboardPauseMode"]`. |
| **5** | `backend/desktop/src/editing_studio/script_visuals_transfer.rs` | 2 appels à `super::storyboard::transfer_guard::enforce_storyboard_transfer_guards(&request.project_id, &request.composition_id, &document, placement, None)?;` juste après `if candidate.is_working_card { ... }` (dans `validate_script_visual_transfer_request` et dans la transaction `transfer_script_visual_placement_with_store`). |
| **6** | `backend/desktop/src/agent_cli/editing_studio/timeline.rs` & `motion_studio.rs` | Ajout non bloquant du champ optionnel `"storyboardWarning"` (`super::storyboard::storyboard_bypass_warning(&project_id)`) sur `timeline edit` et sur `motion craft-render` (hors `--dry-run`, lorsque `req.project_id` est présent). |
| **7** | `backend/desktop/src/ui_bridge/parity_contract_tests.rs` | Enregistrement de `"src/editing_studio/storyboard/transfer_guard.rs"` et `"src/active_planner/verifier/storyboard_checks.rs"` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`. Frontière `tc-agent-cli` vérifiée : `crates/tc-agent-cli/src/lib.rs` ré-exportait déjà `active_planner` et `autopilot`. |

---

## 2. Anomalies détectées lors de la revue critique & corrections appliquées

### A. Erreurs de compilation, Clippy et code mort (bloquantes)
1. **`active_planner/verifier/storyboard_checks.rs` & `editing_studio/storyboard/tests.rs` — import et champs erronés** (`E0432`, `E0560`) :
   - Import inexistant `VisualPlacementReviewState` → corrigé en `ScriptVisualPlacementReviewState`.
   - Littéraux `ScriptVisualPlacement` contenant des champs inexistants (`target_track_id`, `linked_clip_id`) et omettant `timing_basis` → alignés sur la définition réelle (`timing_basis: VisualTimingBasis::Imported`).
2. **`active_planner/verifier/storyboard_checks.rs` — champ inexistant sur `ScriptVisualVoiceReference`** (`E0609`) :
   - Remplacé `vref.duration_us` par `vref.end_us - vref.start_us` (`> 0`).
3. **`active_planner/verifier/storyboard_checks.rs` — durée voix ignorée sans composition et isolation de base SQLite** :
   - Déplacement du contrôle `doc.voice_reference` hors du bloc `if let Some(c) = comp` afin que la Porte A contrôle la couverture voix même avant création d’une composition.
   - Remplacement de `StudioStore::open()` / `StoryboardStore::open()` par `store.studio` et ouverture de `StoryboardStore` sur `store.database.connection.path()` (repli sur `StoryboardStore::open()`), aligné sur le motif `CreatorsRadarStore` de `verifier.rs` : évite de lire le profil utilisateur réel depuis les tests isolés `ActivePlannerStore::from_path(&root)`.
   - Suppression de l’import `StudioStore` devenu inutile (`-D unused-imports`).
4. **`active_planner/skill_resolver.rs:63` — lint Clippy `clippy::extend_with_drain`** :
   - Remplacé `front.extend(global_hints.drain(..))` par `front.append(global_hints)`.
5. **`agent_cli/editing_studio/storyboard.rs:79` — emprunt mutable manquant** (`E0596`) :
   - `let store = ActivePlannerStore::open().ok()?;` → `let mut store = ActivePlannerStore::open().ok()?;` (`show_plan` prend `&mut self`).
6. **`ui_bridge/studio_storyboard.rs` — 3 fonctions signalées `dead_code` dans le binaire `track-content-desktop`** :
   - Suppression des 2 wrappers inutilisés dans tout le workspace : `read_pause_after_storyboard` et `write_pause_after_storyboard`.
   - Extraction de `pub fn pick_effective_composition(compositions, composition_id)` utilisée à la fois par `load_context` (binaire Desktop) et par le helper local `resolve_effective_composition_id` dans `agent_cli/editing_studio/storyboard.rs` (`tc-agent-cli`). **0 `#[allow(dead_code)]`** ajouté.

### B. Bugs fonctionnels / régressions détectés par la revue et les tests
7. **`ui_bridge/studio_storyboard.rs:726` — échec de journalisation de planche PNG silencieusement ignoré** :
   - `studio.storyboard.render_sheet` exécutait `let _ = sb.record_sheet_render(...)`. Désormais, l’ouverture du store et `record_sheet_render` propagent explicitement une erreur RPC (`storyboard_store_failed` / `storyboard_sheet_record_failed`) afin que l’état UI reste cohérent avec la Porte B et `audit-mark`.
8. **`frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardAnimatic.svelte` — réinitialisation intempestive de la tête de lecture** :
   - Le `$effect` dépendait de `plan?.totalDurationUs` et écrasait `currentUs` à chaque changement réactif de `plan` pendant la lecture. Corrigé avec `lastAppliedInitialUs` + `untrack(() => plan?.totalDurationUs ?? requestedUs)` pour ne recaler `currentUs` que lorsque `initialUs` change réellement.
9. **`agent_registry/catalog_cli_storyboard.rs` — régression de classement `agent resolve`** :
   - Le test `agent_registry::resolve::tests::retouching_a_title_offers_edits_rather_than_audits` échouait : sur `"retoucher un titre animé sur le hook"`, `cli.editing_studio.storyboard.policy` passait devant `cli.editing_studio.motion.craft_update` parce que `"hook"` matchait à la fois le titre (`"Hook 30s"`, +50), les mots-clés (`"hook_only"`, +40), le template (+35) et le résumé (+15) = 140 pts.
   - Corrigé en renommant le titre en `"Lire ou basculer la politique de pause du storyboard"` et en retirant `"hook_only"` des mots-clés (tout en le conservant dans le résumé et la syntaxe `--mode <off|hook_only|full_board>`).
10. **Fixtures de tests E2E / gabarit devenus obsolètes avec Porte A (étape 09) et Porte B (étape 11)** :
    - `backend/desktop/src/niche_forge/tests.rs` (`template_auto_compile_generates_19_ordered_steps_bound_to_niche_skills_and_style_thresholds`) : vérification de `storyboard_intention_ready` sur `visual_shot_list`, `storyboard_illustrated_audited` sur `visual_coverage_check`, et `max_static_span_sec == 3.0` sur `timeline_rough_cut`.
    - `backend/desktop/src/active_planner/benchmark_e2e_tests.rs` (`small_agent_e2e_niche_forge_to_verified_18_step_completion`) : création d’une seule composition réutilisée entre les étapes 09, 11, 12 et 13, et peuplement réel du `ScriptVisualDocument` (UUID valides, `draft_text`, `script_sha256`, `VisualTargetMedium::LocalImage`), du `StoryboardStore`, de la planche PNG et des verdicts `agent_audited` (Porte A avec cartes de travail, Porte B illustrée et auditée).
    - `backend/desktop/src/channel_plan/e2e_multi_episode_tests.rs` (`multi_episode_unified_loop_forge_to_episode2_inherits_promotions`) : même peuplement Storyboard complet sur `proj_ep1` avant la boucle de 19 étapes (détecté grâce à l’exécution complète `--workspace` de `Invoke-MaintenanceGate.ps1`).

### C. Points d’attention résiduels (non bloquants, signalés pour l’audit Cloud)
- **`transfer_guard.rs:171`** : `enforce_storyboard_transfer_guards` utilise `let Ok(db) = Database::open() else { return Ok(()); };` (fail-open si la base ne s’ouvre pas) et ouvre la base par défaut plutôt que `store.database.connection.path()` ; acceptable pour la compatibilité des tests unitaires sans profil, mais à durcir éventuellement dans un lot dédié si les gardes doivent aussi lire une base temporaire injectée dans `script_visuals_transfer`.
- **`cmd_check` / `studio.storyboard.check` / `build_board_state`** passent encore `voice_duration_us: None` (contrairement à `storyboard_checks.rs`, qui mesure la couverture voix réelle). `validate_and_audit_mark_plans` passe aussi `open_blocking_comment_count: 0`.
- **Synchronisation des skills (`totalExported: 37` vs `40`)** : le catalogue global `ROUTERS` dans `skills_export.rs` contient bien **40** skills (prouvé par les tests unitaires `skills_export` : `assert_eq!(report.total_exported, 40)` et `assert_eq!(linked, 40)`). En revanche, sur le profil local réel, 3 skills `text_motion` sont déjà marqués `soft_deleted: true` (`kinetic_word_2d`, `framed_card`, `sequenced_list`), d’où `37` fiches exportées + `6` routeurs (`written: 5`, `unchanged: 38`, `removedStale: 0`). Aucun skill utilisateur n’a été restauré ni altéré.

---

## 3. Contrôle des garde-fous invariants

| Garde-fou | Résultat |
| :--- | :--- |
| Fichiers protégés (`Cargo.toml`, `Cargo.lock`, `frontend/desktop-ui/package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `scripts/bridge-watch.ps1`) | **0 octet modifié** (`git diff --name-only` vide) |
| `#[allow(dead_code)]` dans les fichiers Rust touchés | **0** |
| `std::process::Command::new` dans les fichiers Rust touchés | **0** |
| Couleurs hex / `rgba(` dans `studio-storyboard.css` et composants Storyboard | **0** |
| Fichiers Rust `> 204 800 o` | **0** (max global dépôt : `src/dossiers.rs` 177,9 KB) |
| Fichiers UI v2 `src/` `> 46 080 o` | **0** |
| Commits Git | **0** |

---

## 4. Liste des fichiers concernés et tailles exactes (octets)

### A. Ressources Skills & Schémas JSON (14 fichiers)
| Octets | Chemin |
| ---: | :--- |
| 1 843 | `backend/desktop/resources/editing-studio/visual-skills/script_to_video_pipeline.json` |
| 2 155 | `backend/desktop/resources/editing-studio/visual-skills/script_to_video_pipeline.md` |
| 2 111 | `backend/desktop/resources/editing-studio/visual-skills/visual_production_director.json` |
| 4 243 | `backend/desktop/resources/editing-studio/visual-skills/visual_production_director.md` |
| 1 352 | `backend/desktop/resources/editing-studio/workflow-skills/ypp_retention_anti_slop_audit.json` |
| 1 950 | `backend/desktop/resources/editing-studio/workflow-skills/ypp_retention_anti_slop_audit.md` |
| 2 095 | `backend/desktop/schemas/active-planner-review-policy-request.v1.schema.json` |
| 2 662 | `backend/desktop/schemas/niche-forge-skill-request.v1.schema.json` |
| 2 700 | `backend/desktop/schemas/niche-forge-template-request.v1.schema.json` |
| 2 739 | `backend/desktop/schemas/active-planner-project-skill-request.v1.schema.json` |
| 2 490 | `backend/desktop/schemas/active-planner-update-step-request.v1.schema.json` |
| 2 469 | `backend/desktop/schemas/active-planner-insert-step-request.v1.schema.json` |
| 4 616 | `backend/desktop/schemas/channel-plan-item-request.v1.schema.json` |
| 57 492 | `backend/desktop/schemas/ui-rpc-methods.v1.json` |

### B. Rust Backend (24 fichiers)
| Octets | Chemin |
| ---: | :--- |
| 13 557 | `backend/desktop/src/active_planner/mission.rs` |
| 17 567 | `backend/desktop/src/active_planner/review_policy.rs` |
| 10 612 | `backend/desktop/src/active_planner/skill_resolver.rs` |
| 33 126 | `backend/desktop/src/active_planner/verifier.rs` |
| 17 032 | `backend/desktop/src/active_planner/verifier/storyboard_checks.rs` |
| 28 313 | `backend/desktop/src/active_planner/benchmark_e2e_tests.rs` |
| 41 745 | `backend/desktop/src/agent_cli/editing_studio/motion_studio.rs` |
| 29 251 | `backend/desktop/src/agent_cli/editing_studio/storyboard.rs` |
| 55 144 | `backend/desktop/src/agent_cli/editing_studio/timeline.rs` |
| 13 255 | `backend/desktop/src/agent_registry/catalog_cli_storyboard.rs` |
| 29 772 | `backend/desktop/src/channel_plan/e2e_multi_episode_tests.rs` |
| 88 249 | `backend/desktop/src/editing_studio/script_visuals_transfer.rs` |
| 20 610 | `backend/desktop/src/editing_studio/storyboard/check.rs` |
| 38 735 | `backend/desktop/src/editing_studio/storyboard/mod.rs` |
| 23 125 | `backend/desktop/src/editing_studio/storyboard/sheet.rs` |
| 42 658 | `backend/desktop/src/editing_studio/storyboard/store.rs` |
| 28 377 | `backend/desktop/src/editing_studio/storyboard/tests.rs` |
| 7 342 | `backend/desktop/src/editing_studio/storyboard/transfer_guard.rs` |
| 27 856 | `backend/desktop/src/niche_forge/compiler.rs` |
| 12 484 | `backend/desktop/src/niche_forge/mod.rs` |
| 40 400 | `backend/desktop/src/niche_forge/store_skills.rs` |
| 31 690 | `backend/desktop/src/niche_forge/tests.rs` |
| 36 386 | `backend/desktop/src/ui_bridge/parity_contract_tests.rs` |
| 34 545 | `backend/desktop/src/ui_bridge/studio_storyboard.rs` |

### C. Frontend UI v2 & Skills Exportés (12 fichiers sources/exportés + `dist/` reconstruit)
| Octets | Chemin |
| ---: | :--- |
| 7 865 | `frontend/desktop-ui/src/components/planner/PlannerReviewPolicyBar.svelte` |
| 31 118 | `frontend/desktop-ui/src/components/studio/visuals/StudioVisualsView.svelte` |
| 6 681 | `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardAnimatic.svelte` |
| 19 635 | `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte` |
| 14 015 | `frontend/desktop-ui/src/lib/autopilot.svelte.ts` |
| 15 274 | `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts` |
| 4 899 | `frontend/desktop-ui/src/lib/storyboardTypes.ts` |
| 1 246 | `.agents/skills/tc-domain-live-scene-and-motion/SKILL.md` |
| 6 515 | `.agents/skills/tc-domain-live-scene-and-motion/references/visual_production_director.md` |
| 1 048 | `.agents/skills/tc-domain-pipeline-and-audit/SKILL.md` |
| 4 061 | `.agents/skills/tc-domain-pipeline-and-audit/references/script_to_video_pipeline.md` |
| 3 369 | `.agents/skills/tc-domain-pipeline-and-audit/references/ypp_retention_anti_slop_audit.md` |

*(Artefacts de build : `frontend/desktop-ui/dist/` synchronisé — 137 assets, entrée 87,3 KB / limite 205 KB, plus gros chunk 181,6 KB, total 2 928,2 KB.)*

---

## 5. Résultats exacts des portes de validation

### 5.1 `editing-studio skills sync-agent-standard`
- **Binaire compilé :** `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop` (`exit 0`, 5 m 34 s).
- **Sortie exacte :**
  `{"read_only":false,"report":{"dryRun":false,"outDir":"\\\\?\\C:\\Users\\kevin\\Allproject\\track_content\\.agents\\skills","referenceFiles":37,"removedStale":0,"routerCount":6,"skillDirs":["tc-domain-pipeline-and-audit","tc-domain-live-scene-and-motion","tc-domain-timeline-editing","tc-domain-voice-and-audio","tc-domain-media-research","tc-domain-packaging-and-niche"],"totalExported":37,"unchanged":38,"written":5},"schema_version":1}`
- **5 fichiers mis à jour :** `tc-domain-live-scene-and-motion/SKILL.md`, `references/visual_production_director.md`, `tc-domain-pipeline-and-audit/SKILL.md`, `references/script_to_video_pipeline.md`, `references/ypp_retention_anti_slop_audit.md`.

### 5.2 Preuves ciblées & E2E
- **`pnpm --dir frontend/desktop-ui check && pnpm --dir frontend/desktop-ui build`** : **exit 0** — `svelte-check found 0 errors and 3 warnings in 3 files` (warnings préexistants hors Storyboard : `GovernanceDecisionInbox.svelte:291`, `FrameDesignCanvasStage.svelte:310`, `CreatorsRadarManageDrawer.svelte:124`) ; `vite build` : 137 fichiers dans `dist/assets/`.
- **`cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings`** : **exit 0**, 0 warning, 0 erreur.
- **Test de preuve des 7 invariants :**
  `active_planner::verifier::storyboard_checks::e2e_proof_tests::storyboard_agent_logic_e2e_proof_all_seven_invariants ... ok`
- **Suites ciblées** (`storyboard`, `active_planner`, `niche_forge`, `script_visuals`, `skills_export`, `agent_registry`, `parity_contract`, `--test no_unprotected_commands`) : **100 % PASS** après correction des fixtures et du classement `catalog_cli_storyboard.rs` :
  - `tc-agent-cli` : `61 passed; 0 failed`
  - `tc-studio` (ciblé puis complet) : `122/122` sur les suites ciblées, `1 307 passed; 0 failed` sur le crate complet
  - `track-content-desktop` : `8 passed; 0 failed` (ciblé)
  - `tests/no_unprotected_commands.rs` : `7 passed; 0 failed`

### 5.3 `pwsh -NoProfile -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1` (passe finale complète)
- **Date du rapport :** `2026-12-28 11:42:03` — **Durée :** `752,9 s` — **Cargo jobs :** `8` (100 % des 8 cœurs logiques)
- **Rapport généré :** `backend/desktop/docs/maintenance-gate-report.md` (miroir Drive bridge : `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md`)

| Porte | Statut | Durée | Résumé |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 3,2 s | No residual artifacts or non-ASCII `.ps1` issues. |
| 2. Modularity Budget | **PASS** | 0,3 s | Rust >200KB: 0 \| Rust 100-200KB: 17 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0,0 s | 0 compile errors (`--workspace --bins --tests`), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 78,4 s | 0 Clippy warnings/errors (`--workspace --bins --tests`). |
| 5. Cargo Test | **PASS** | 562,6 s | `310 passed; 0 failed` \| `133 passed; 0 failed; 1 ignored` \| `1307 passed; 0 failed` \| `459 passed; 0 failed; 2 ignored` \| `459 passed; 0 failed; 2 ignored` \| `7 passed; 0 failed` |
| 6. UI v2 (`pnpm check & build`) | **PASS** | 108,3 s | 0 `svelte-check` errors, `dist` built (entry: 87,3 KB / limit 205 KB, largest: 181,6 KB, total: 2928,2 KB, 137 assets). |

---

## 6. Revalidation post-audit Cloud (5 correctifs)

- **Date :** 2026-12-28 12:11:41
- **État Git :** **0 commit effectué** (`HEAD` inchangé : `c874eddc`)
- **Garde-fous invariants :** **0 octet modifié** sur les 6 fichiers protégés, **0** `#[allow(dead_code)]`, **0** `std::process::Command::new`.

### 6.1 Correctifs appliqués

| # | Sévérité | Fichier(s) | Correction |
| :--- | :--- | :--- | :--- |
| **1** | CRITIQUE | `StudioVisualsView.svelte:219` (31 117 o), `VisualsStoryboardView.svelte:151` (19 634 o), `PlannerReviewPolicyBar.svelte:187` (7 864 o) | Remplacement de l’emoji `🎯 Hook 30s` (octets UTF-8 valides `F0 9F 8E AF` affichés `ðŸŽ¯` en lecture CP1252) par le glyphe BMP monochrome `◎ Hook 30s`. |
| **2** | CRITIQUE | `editing_studio/storyboard/transfer_guard.rs` (9 228 o), `active_planner/review_policy.rs` (21 824 o) | `read_persisted_pause_mode` lit d’abord `active_plans.review_policy_json` (`ORDER BY updated_at_ms DESC LIMIT 1`, repli gracieux si table absente) puis `settings` (`storyboard.pause_mode.{id}` / `storyboard.pause_after.{id}`). En miroir, `set_review_policy` (branche `"project"`) synchronise ces deux clés `settings`. Test unitaire ajouté : `set_review_policy_hook_only_syncs_settings_and_blocks_transfer_guard`. |
| **3** | HAUT | `editing_studio/storyboard/transfer_guard.rs`, `editing_studio/store.rs` (89 986 o), `editing_studio/script_visuals_transfer.rs` (88 317 o) | Ajout de `StudioStore::database_path(&self) -> Option<&Path>` et `enforce_storyboard_transfer_guards_at(db_path: Option<&Path>, ...)` qui propage toute erreur d’ouverture SQLite (suppression du fail-open `let Ok(db) = Database::open() else { return Ok(()); };`). Les 2 appels dans `script_visuals_transfer.rs` passent `store.database_path()`. |
| **4** | HAUT | `editing_studio/storyboard/mod.rs` (39 851 o), `active_planner/verifier/storyboard_checks.rs` (16 311 o), `ui_bridge/studio_storyboard.rs` (34 793 o), `agent_cli/editing_studio/storyboard.rs` (31 641 o) | Extraction des helpers partagés `compute_voice_duration_us(comp, doc)` et `count_open_blocking_comments(comments)` dans `storyboard/mod.rs`, réutilisés dans `storyboard_checks.rs`, `build_board_state`, `studio.storyboard.check` et `cmd_check` (`load_context` passé en `pub fn`). Dans `validate_and_audit_mark_plans`, lecture des remarques ouvertes bloquantes et refus explicite `OPEN_COMMENTS_BLOCKING` si `> 0` (même en `StoryboardGateMode::Standard`). Test unitaire ajouté : `validate_and_audit_mark_blocks_on_open_blocking_comments`. |
| **5** | MOYEN | `ui_bridge/studio_storyboard.rs`, `frontend/desktop-ui/src/lib/autopilot.svelte.ts` (14 331 o) | Dans `create_storyboard_review_decision`, déduplication via `autopilot.list_decisions(Some(project_id), Some("pending"))` (renvoie la carte existante si `stage == "visuals"`, `kind == "review_segment"` et `expected_asset_kind.starts_with("storyboard:")`). Dans `openDecisionContext`, passage de `card.projectId === app.activeProject.projectId ? studio.activeCompId : ''` à `storyboard.ensureLoaded(...)` et `await app.activateProject(card.projectId)` dans la promesse avant le chargement si le projet diffère. |

### 6.2 Résultats de validation post-correctifs

- **`pnpm --dir frontend/desktop-ui check && pnpm --dir frontend/desktop-ui build`** : **exit 0** (2 m 52 s) — **0 erreur** `svelte-check` (3 warnings préexistants hors Storyboard), 137 chunks générés dans `dist/assets/`.
- **`cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop`** : **exit 0** (2 m 57 s), 0 warning.
- **`pwsh -NoProfile -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1`** : **PASS 6/6 (`FAIL: 0, WARN: 0`, `930,7 s`, 8/8 cœurs)** — miroir Drive bridge : `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md` :

| Porte | Statut | Durée | Résumé |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 3,6 s | No residual artifacts or non-ASCII `.ps1` issues. |
| 2. Modularity Budget | **PASS** | 0,3 s | Rust >200KB: 0 \| Rust 100-200KB: 17 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0,0 s | 0 compile errors (`--workspace --bins --tests`), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | 132,8 s | 0 Clippy warnings/errors (`--workspace --bins --tests`). |
| 5. Cargo Test | **PASS** | 686,8 s | `311 passed; 0 failed` (+1) \| `133 passed; 0 failed; 1 ignored` \| `1308 passed; 0 failed` (+1) \| `459 passed; 0 failed; 2 ignored` \| `459 passed; 0 failed; 2 ignored` \| `7 passed; 0 failed` |
| 6. UI v2 (`pnpm check & build`) | **PASS** | 107,1 s | 0 `svelte-check` errors, `dist` built (entry: 87,3 KB / limit 205 KB, largest: 181,7 KB, total: 2928,3 KB, 137 assets). |
