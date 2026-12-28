# Avis local indépendant — Storyboard au cœur de la logique agent

- **Date :** 2026-12-28 · **Base :** `main` @ `c874eddc` (arbre propre hors brief Cloud).
- **Mode :** lecture seule stricte (0 edit de code, 0 build/test, 0 commit ; seul fichier créé).
- **Marques :** `[lu]` lu dans le code · `[déduit]` conséquence mécanique à vérifier par test.
- **Correctif de chemins vs brief `[lu]` :** `backend/desktop/resources/editing-studio/visual-skills/` et `backend/desktop/docs/architecture-review/STORYBOARD-WORKFLOW-LOCAL-OPINION.md`.

## 0. Verdict global franc (Accord / Désaccord / Angles morts du Cloud)

**Accord `[lu]` :** les 6 constats du brief sont exacts sur `c874eddc` :
1. `0` occurrence de `storyboard` dans `backend/desktop/resources/editing-studio/`.
2. `0` occurrence dans `agent_registry/resolve.rs` (401 l.) et `editing_studio/skills_export.rs` (597 l.).
3. `0` `autoCheck` Storyboard dans `AUTO_CHECK_KINDS` (`niche_forge/mod.rs:28-53`, 24 kinds) ni `active_planner/verifier.rs`.
4. `evaluate_storyboard` (`editing_studio/storyboard/check.rs:50-67`) renvoie `passed: true` à vide (`STORYBOARD_EMPTY` en `warning`).
5. `default_commands("visual_shot_list", "visuals")` (`niche_forge/compiler.rs:173-185`) omet `upsert-plans`, `audit-mark`, `present`, `events`, `claim-next`, `submit`, `animatic`, `drift`, `state`, `policy`.
6. `script_visuals_transfer.rs` bloque `is_working_card` (`:193-197`, `:412-416`) mais ignore l'état global du Storyboard.

**Désaccords / nuances :**
- **Prérequis absolu :** corriger d'abord 6 failles réelles du socle Lots 0→4 ci-dessous avant de bâtir des `autoChecks` bloquants dessus.
- **Q1 :** ni étape 09 seule (trop tôt pour un board illustré) ni 20ᵉ étape (churn inutile). L'étape **`11 · visual_coverage_check`** est déjà placée après le sourcing (10) et avant le montage (12).
- **Q3/Q4 :** ne pas bloquer durement `timeline edit`/`motion craft` ni créer un 41ᵉ skill global dès maintenant.

**Angles morts critiques absents du brief Cloud `[lu]` :**

| # | Faille / détail vérifié sur `c874eddc` | Preuve fichier:ligne | Effet |
| :-: | :--- | :--- | :--- |
| 1 | Défaut `composition_id = "main"` divergent | `agent_cli/editing_studio/storyboard.rs:102,163,186` vs `ui_bridge/studio_storyboard.rs:86-94` (`compositions.first()`) | Partition SQLite orpheline `"main"` si ID UUID `[déduit]`. |
| 2 | Bypass CLI de `pause_after_storyboard` | `schemas/ui-rpc-methods.v1.json:477` (`"gate":"user_decision"`) vs `agent_cli/editing_studio/storyboard.rs:348-356` | L'agent peut désactiver lui-même la pause sans `user_authorization`. |
| 3 | `agent_audited` jamais invalidé | `editing_studio/storyboard/mod.rs:948-958` (`human_approved` vérifie l'empreinte, pas `agent_audited`) | Un plan modifié reste audité indéfiniment. |
| 4 | `drift` aveugle en `Auto continu` | `editing_studio/storyboard/check.rs:275-277` (`if !plan.human_approved { continue; }`) | Retourne `[]` par défaut (`pause_after_storyboard == false`). |
| 5 | Planches non tracées & `audit-mark` aveugle | `storyboard/sheet.rs:180-188` (nom écrasé, 0 trace SQLite) ; `agent_cli/.../storyboard.rs:233-253` | Impossible de prouver qu'un `render-sheet` frais précède `audit-mark`. |
| 6 | `present` hors Boîte de Décisions / Animatique | `agent_cli/.../storyboard.rs:133-155` ; `ui_bridge/studio_storyboard.rs:425-451` ; `lib/autopilot.svelte.ts:331-356` | Aucune carte `autopilot_decisions`, ni routage `section=storyboard`/`actId`/Animatique. |
| 7 | `max_static_span_sec` prématuré en 11 | `niche_forge/compiler.rs:251-257` vs `active_planner/verifier.rs:297-312` | Évalue la `Composition` avant l'étape 12 (`timeline_rough_cut`). |
| 8 | Écrasement de `default_commands` | `niche_forge/compiler.rs:433-437` | Un Niche Skill avec `allowed_commands` non vide supprime toutes les commandes `storyboard`. |
| 9 | `fit_budget` dépile `global_skill_hints` d'abord | `active_planner/mission.rs:299-301` | Sous pression `6 000 o`, les consignes Storyboard sautent avant `avoid_rules`. |
| 10 | Écarts mineurs | `catalog_cli_storyboard.rs:95,112,129,146,163,180` (6 `ui_rpc_equivalents` inexacts) ; `ui-rpc-methods.v1.json:475` (`reopen_comment` sans `gate`) ; `studio_storyboard.rs:380-423` (`approve_act`/`approve_all` sans garde working-card/licence) ; `verifier.rs:1` (« 10 `AutoCheckSpec` » obsolète). | Diagnostics trompeurs et approbations imprudentes. |

*Tailles disque actuelles (`Get-Item`) `[lu]` :* `storyboard/mod.rs` `36 596 o`, `store.rs` `36 058 o`, `sheet.rs` `20 790 o`, `check.rs` `11 825 o`, `compiler.rs` `24 427 o`, `verifier.rs` `32 713 o`, `quality.rs` `43 670 o`, `review_policy.rs` `17 029 o`, `script_visuals_transfer.rs` `87 855 o`, `resolve.rs` `15 191 o`, `skills_export.rs` `21 277 o`, `VisualsStoryboardView.svelte` `19 152 o`, `StudioVisualsView.svelte` `30 729 o` (tous sous `204 800 o` Rust / `46 080 o` UI v2).

## 1. Arbitrage Plan Compilé : Étape 09 enrichie vs Porte A + Porte B

| Option | Emplacement | Intention avant sourcing | Illustré avant montage | Tests `len == 19` cassés | SQLite |
| :--- | :--- | :-: | :-: | :-: | :-: |
| A (09 seule) | `09` | Oui | **Non** (avant 10) | 0 | 0 |
| B (20ᵉ étape) | `09` + nouvelle étape | Oui | Oui | **7 assertions** (5 fichiers) | 0 (`MAX_STEPS_PER_PLAN=40`) |
| **B-bis (recommandée)** | **`09` = Porte A · `11` = Porte B** | **Oui** | **Oui** (avant 12) | **0** | **0** |

- **Ancrage réel `[lu]` (`niche_forge/compiler.rs:84-103`) :** `09 · visual_shot_list` (juste après audio 08) porte la **Porte A** (intention, actes/plans, matière, diversité, 0 coût IA). `10 · broll_and_archive_sourcing` source les médias. `11 · visual_coverage_check` (juste avant `12 · timeline_rough_cut`) porte la **Porte B** (composites A/B-roll, 0 `is_working_card`, 0 `missing_license`, planches PNG, `audit-mark` frais, pause humaine optionnelle).
- **Nettoyage :** retirer `max_static_span_sec` de l'étape 11 (`compiler.rs:251-257`) ; il reste sur `12` et `15`.
- **Compatibilité `[lu]` :** les 7 assertions `steps.len() == 19` (`niche_forge/tests.rs:192,223`, `active_planner/tests.rs:160,184,204`, `review_policy.rs:375`, `benchmark_e2e_tests.rs:341,420`, `channel_plan/e2e_multi_episode_tests.rs:383`) et les `step_key` restent intacts. Les plans déjà créés gardent leur snapshot dans `active_plan_steps` (`plan_init.rs`) jusqu'à `reset`/`update-step`.
- **Nuance vs `STORYBOARD-WORKFLOW-LOCAL-OPINION.md:161` :** maintien du « pas de 20ᵉ étape », mais déplacement de la pause illustrée par défaut de l'étape 09 vers l'étape 11 (là où l'humain voit les vrais médias).

## 2. AutoChecks bloquants & durcissement de `storyboard/check.rs`

**Durcissement de `evaluate_storyboard` (`check.rs`)** (bloquant même en `Auto continu` sous `--for-transfer` ou `autoCheck`) :
- `STORYBOARD_EMPTY` → `error` (aujourd'hui `passed: true`, `:50-67`).
- `VOICE_COVERAGE_LOW` → `error` (seuil aligné sur `MAX_UNCOVERED_VOICE_RATIO = 0.05`, `script_visuals_check.rs:14,734`).
- `TIMING_GAP` → `error` en Porte B / `warning` en Porte A (`check.rs:105-110` ne teste que `TIMING_OVERLAP`).
- `INTENTION_INCOMPLETE` → `error` en Porte A : exiger `intent` non vide **et** `target_medium != "unspecified"` (aujourd'hui `:100` tolère 2 champs vides sur 3).
- `HOOK_QUALITY_BLOCKED` → `error` en Porte B (`0–30 s` : 0 working card, 0 licence manquante, 0 trou).
- `OPEN_COMMENTS_BLOCKING` → `error` si `correct`/`redo` en `pending`/`in_progress`/`to_verify`.
- `HESITANT_UNRESOLVED` → `warning` en `Auto continu`, `error` si pause active ou sur Hook (`:85-87` compte déjà `hesitant_count` sans diagnostic).
- `SHEET_MISSING_OR_STALE` / `AGENT_AUDIT_STALE` → `error` en Porte B (via persistance SQLite des planches + vérif d'empreinte `mod.rs:956-958`).
- `approve_act`/`approve_all` (`studio_storyboard.rs:380-423`) : refuser d'approuver une `is_working_card` ou sans licence.

**2 nouveaux `AUTO_CHECK_KINDS` seulement (24 → 26)** — pour respecter `12 autoChecks` max (`verifier.rs:41-44`) et le budget `6 000 o` (`active_planner/mod.rs:51`) :

| `kind` | Op. / Valeur | Étape | Contrôle déterministe |
| :--- | :--- | :-: | :--- |
| `storyboard_intention_ready` | `eq: true` / `exists: true` | `09` | ≥ 1 plan, couverture voix ≥ 95 %, 0 `TIMING_OVERLAP`, `intent` + `target_medium` renseignés, pas de run ≥ 3 (exception `contemplative_ambient_quote`, `quality.rs:201-205`). |
| `storyboard_illustrated_audited` | `eq: true` / `exists: true` | `11` | ≥ 1 plan, 0 `is_working_card`, 0 `missing_license`, 0 `TIMING_GAP > 0,5 s`, Hook `0–30 s` propre, 0 remarque bloquante ouverte, **planche PNG fraîche** (`plan_fingerprints_hash`), **`audit-mark` ou `human_approved` frais**. |

- **Parité obligatoire `[lu]` :** `quality.rs:785-806` (`qrm1_schema_enum_parity_across_all_six_request_schemas`) exige la synchro exacte de `AUTO_CHECK_KINDS` dans les **6 schémas JSON** (`niche-forge-skill`, `niche-forge-template`, `active-planner-project-skill`, `active-planner-update-step`, `active-planner-insert-step`, `channel-plan-item`).
- **Exemption `quiz` `[lu]` :** `ActivePlanRecord` (`active_planner/mod.rs:58-77`) et `NicheStyleProfile` (`niche_forge/mod.rs:64-88`) n'ont pas de `content_type == "quiz"`. Seul `composition.quiz_clips` existe (`verifier/composition.rs:170,383`). Exempter explicitement si `!comp.quiz_clips.is_empty()` et aucun plan storyboard (ou option explicite `allowQuizBypass`), jamais un documentaire vide.

## 3. Transfert timeline & prévention des contournements

- **`script_visuals_transfer.rs` (`validate_script_visual_transfer_request:151-318` + transaction `:320-690`) :**
  1. `PAUSE_AFTER_STORYBOARD_BLOCKED` si `pause_after_storyboard == true` et plan couvrant `placement.passage_ids` non `human_approved`.
  2. `STORYBOARD_COMMENT_OPEN` si remarque `correct`/`redo` ouverte sur le plan, l'acte ou le `film`.
  3. En `Auto continu`, exiger `agent_audited` (empreinte fraîche) ou `human_approved` **seulement si** un storyboard existe pour ce `(project_id, composition_id)` (préserve les tests legacy sans `StoryboardStore` `[déduit]`).
- **`timeline edit` / `motion craft` (0 garde actuelle `[lu]`) :** ne pas bloquer brutalement (casserait retouches humaines, quiz et tests). Trois garde-fous non destructifs : (1) RPC UI humaines intactes ; (2) warning JSON `STORYBOARD_BYPASS_DETECTED` côté CLI agent si étape `11` non `done` ; (3) `drift` réparé (comparé à `agent_audited` ou `human_approved`) et remonté à l'étape `15 · pacing_and_style_self_audit`.

## 4. Skills, routage `resolve.rs`, `skills_export.rs` & budget `<= 6 000 o`

- **Stratégie recommandée : enrichir 3 skills existants (40 conservés, 0 nouveau skill global).**
  - `visual_production_director.{json,md}` (30 l. aujourd'hui, déjà obligatoire à l'étape 09) : Portes A/B, commandes `storyboard`, Triple Auto-Audit.
  - `script_to_video_pipeline.{json,md}` : insérer Portes A/B entre beats et transfert.
  - `ypp_retention_anti_slop_audit.{json,md}` : ajouter `storyboard check --for-transfer` et `storyboard drift`.
  - Évite de casser `skills_export.rs:444,468` (`total_exported==40`, `written==46`, `linked==40`) et de gonfler les 6 routeurs permanents `< 2 600 o`. Extraire un 41ᵉ skill seulement si la fiche dépasse `~6 Ko`.
- **Câblage :**
  1. `active_planner/skill_resolver.rs:94-106` : copier le modèle de `voice_generation_or_import` → injecter `["visual_production_director","script_to_video_pipeline"]` sur `09` et `["visual_production_director"]` sur `11`.
  2. `active_planner/mission.rs:299-301` : dans `fit_budget`, protéger `global_skill_hints[0]` avant d'élaguer `avoid_rules`, `artifact_summary` et `parameters` ; garder ≤ 6 `allowed_commands` sur `09` et `11` (`compiler.rs:479` max 10, `skill_resolver.rs:212` max 12).
  3. `niche_forge/compiler.rs:433-437` : fusionner (`chain` + dédup, max 10) les commandes Storyboard obligatoires avec `skill.allowed_commands` au lieu d'écraser.
  4. `agent_registry/resolve.rs` (`<= 4 096 o`) : pas de logique ad hoc ; enrichir `keywords`/`aliases` dans `catalog_cli_storyboard.rs` (`"planifier visuels"`, `"liste de plans"`, `"decoupage"`, `"planche contact"`, `"animatique"`, `"ecart montage"`), corriger les 6 `ui_rpc_equivalents`, et ajouter `"storyboard"`/`"planche"`/`"animatique"` dans les JSON de `visual_production_director` et `script_to_video_pipeline` pour remonter `skill_references`.
  5. `skills_export.rs` : simple `editing-studio skills sync-agent-standard` après MAJ des fichiers ressources.

## 5. Triple Auto-Audit Visuel, planches-contacts, Lookbook & Drift

Protocole court exécutable par un petit modèle :
1. `editing-studio storyboard check <id> --for-transfer` (0 `error`).
2. `editing-studio storyboard render-sheet <id> --per-page 12 --width 1920`.
3. Inspection PNG (Hook `0–30 s` exhaustif, puis ≥ 1 plan / 4) : **Test muet** (sujet compris sans narration, texte net, 0 carte de travail/écran noir) · **Rythme** (0 run ≥ 3 hors contemplatif, alternance matières) · **Lookbook** (aligné sur `DesignTokens` `[lu : store_skills.rs:20-58]` : `prefer_faceless_references`, `whitespace_min_pct`, `allow_neon_glow`, et miniatures/patterns des 3 vidéos de `select_niche_reference_pack` `[lu : creators_radar/reference_pack.rs:7-42,144-160]`). *Limite honnête :* `NicheReferenceVideo` n'embarque pas encore de frames vidéo extraites ; ne pas demander une comparaison frame-à-frame impossible.
4. `editing-studio storyboard audit-mark <id> --note "Muet:OK Rythme:OK Lookbook:OK (N, M hésit.)"` (**refusé** côté Rust sans planche fraîche ni `check` propre).
5. `editing-studio storyboard drift <id>` aux étapes `12` et `15` : corriger une dérive involontaire (`missing_on_timeline`, `timing_shifted > 0,5 s` sans décision humaine) ; ne **jamais** écraser une retouche humaine volontaire (documenter au reçu).

**Améliorations ponctuelles de `editing_studio/storyboard/sheet.rs` `[lu]` :**
1. Nom versionné `storyboard_sheet_{comp_id}_{hash8}_p{:02}.png` + trace SQLite `(composition_id, plan_fingerprints_hash, sha256, rendered_at_ms)` (`:180-188`).
2. Bandeau `label_h = 64` px (au lieu de `44`, `:106,144-175`) : ajouter **durée**, **acte**, **`intent`/`focus` court** même avec média, badge **`HOOK`**, et **`?`/`✎ N`** (`hesitation_note`/`open_comment_count`).
3. Adapter `tile_h` au `aspect_ratio` réel (`:108` est codé en dur 16:9, écrasant les Shorts `9:16`).
4. Documenter la limite non-Windows (`:562-575` dessine des barres sans texte).

## 6. Politique de pause humaine, Animatique & Boîte de Décisions

- **Mode recommandé :** garder `pause_after_storyboard: bool` (défaut `false`) en alias rétroactif et introduire **`storyboard_pause_mode: "off" | "hook_only" | "full_board"`** (défaut `"off"` ; `hook_only` = pause ultra-courte sur les 30 premières secondes). Auto-pause optionnelle si `hesitant_count > 0` ou échec d'audit uniquement hors `full_auto_end_review`.
- **UI à aligner `[lu]` :** `PlannerReviewPolicyBar.svelte` n'affiche pas encore `pauseAfterStoryboard` (présent seulement dans `StudioVisualsView.svelte:201-220` et `VisualsStoryboardView.svelte`).
- **Raccord `present` → Boîte de Décisions → Animatique :**
  1. `cmd_present` / escalade d'étape crée une carte `autopilot_decisions` (`store_decisions.rs:103-199` : `kind: "review_segment"`, `stage: "visuals"`, `target_screen: "editing_studio"`, `target_studio_view: "script_visuals"`, `target_timecode_sec: first_attention_sec`, `blocking: true`) et renseigne `linked_decision_id`.
  2. Ajouter un champ optionnel `target_context: { section: "storyboard", actId, openAnimatic: true }` et étendre `AutopilotStore.openDecisionContext` (`lib/autopilot.svelte.ts:331-356`) + un prop `initialUs` sur `VisualsStoryboardAnimatic.svelte:10` (figé à `0`).
  3. Protéger `editing-studio storyboard policy --pause false` par `--user-authorization` obligatoire (parité `ui-rpc-methods.v1.json:477` et `desktop_rpc.rs:120-156`).

## 7. Tableau décisionnel, plan par lots & 2 anti-priorités

### 7.1 Choix à trancher par l'utilisateur

| # | Décision | Options | Recommandation |
| :-: | :--- | :--- | :--- |
| D1 | Place dans le plan | (A) 09 seule · (B) 20ᵉ étape · **(B-bis) 09=A, 11=B (19 étapes)** | **B-bis** |
| D2 | Nouveaux `AUTO_CHECK_KINDS` | (a) 0 · **(b) 2 checks** · (c) 5+ | **(b)** (`storyboard_intention_ready`, `storyboard_illustrated_audited`) |
| D3 | Garde `script_visuals_transfer.rs` | (a) `WORKING_CARD` seul · **(b) pause + remarque + audit si board présent** | **(b)** |
| D4 | Contournement `timeline`/`motion` | (a) Blocage dur · **(b) Warning CLI + `drift` réparé + porte 11/15** | **(b)** |
| D5 | Skills | **(a) Enrichir 3 existants (40)** · (b) 41ᵉ skill | **(a)** |
| D6 | Mode de pause | (a) Booléen · **(b) `off \| hook_only \| full_board` (défaut `off`)** | **(b)** |
| D7 | Exemption `quiz` | **(a) Auto si `!comp.quiz_clips.is_empty()` sans board** · (b) Aucune | **(a)** |

### 7.2 Plan par lots courts

| Lot | Taille | Contenu & fichiers exacts | Risque principal |
| :--- | :-: | :--- | :--- |
| **1** | **S** | Fiabiliser socle Lots 0→4 : défaut `composition_id` (`agent_cli/editing_studio/storyboard.rs:102,163,186`), invalidation empreinte `agent_audited` (`storyboard/mod.rs:956-958`), `--user-authorization` sur `policy --pause`, `drift` sur `agent_audited` (`check.rs:276`), trace SQLite planches + `hash8` + `label_h=64` + ratio `9:16` (`sheet.rs`, `store.rs`), `audit-mark` conditionnel, 6 `ui_rpc_equivalents` (`catalog_cli_storyboard.rs`), garde `approve_act`/`approve_all` (`studio_storyboard.rs:380-423`). | 0 edit `storage/mod.rs` (`user_version=18`, `CREATE TABLE IF NOT EXISTS`). |
| **2** | **M** | Durcir `storyboard/check.rs` ; ajouter les 2 `AUTO_CHECK_KINDS` (`niche_forge/mod.rs:28`, `verifier.rs`, `verifier/quality.rs`, + **6 schémas JSON** de `quality.rs:790-798`) ; câbler Porte A (09) / Porte B (11, retirer `max_static_span_sec`), fusionner `default_commands` (`compiler.rs:433-437`) ; aligner `review_policy.rs`. | Parité des 6 schémas (`qrm1_schema_enum_parity...`), maintien `len == 19`. |
| **3** | **S** | Enrichir `visual_production_director`, `script_to_video_pipeline`, `ypp_retention_anti_slop_audit` ; injecter hints dans `skill_resolver.rs:94-106` ; protéger `global_skill_hints[0]` dans `mission.rs:299-301` ; mots-clés `catalog_cli_storyboard.rs` ; `skills sync-agent-standard`. | Budgets `<= 6 000 o` / `<= 4 096 o` ; garder 40 skills. |
| **4** | **M** | Gardes `script_visuals_transfer.rs` ; warning CLI `timeline edit`/`motion craft` ; raccord `present` → `autopilot_decisions` (`store_decisions.rs`) → `openDecisionContext` (`autopilot.svelte.ts`) → `VisualsStoryboardAnimatic.svelte` (`initialUs`) ; sélecteur dans `PlannerReviewPolicyBar.svelte`. | Tests legacy transfert & seuils UI `<= 46 080 o`. |

### 7.3 Deux anti-priorités
1. **Ne pas bloquer durement `timeline edit` / `motion craft` hors storyboard** : friction humaine, casse quiz/tests, contournement assuré ; la porte appartient à `09`/`11` et `script_visuals_transfer.rs` + `drift`.
2. **Ne pas cumuler 20ᵉ étape dans `STEP_SEEDS` + 41ᵉ skill global** : maintenance lourde (9 assertions figées `19`/`40`) et inflation du contexte pour zéro gain face à Option B-bis + 3 skills enrichis.

### 7.4 Test de preuve réel (E2E Rust isolé)
Vérifier en une passe : (1) étape `09` refusée si storyboard vide ou sans `intent` ; (2) `09` validée après `upsert-plans` seul ; (3) étape `11` refusée si `is_working_card`, licence manquante, sans `render-sheet`, ou `audit-mark` périmé après edit d'un plan ; (4) `11` validée après média licencié + `render-sheet` + `audit-mark` frais ; (5) `next_mission` des étapes `09`/`11` `<= 6 000 o` avec `visual_production_director` présent ; (6) avec `pause_after_storyboard=true`, transfert refusé, `present` crée une carte `autopilot_decisions`, et `policy --pause false` échoue sans `--user-authorization` ; (7) en `Auto continu`, `drift` détecte un clip manquant/remplacé face à `agent_audited`.
