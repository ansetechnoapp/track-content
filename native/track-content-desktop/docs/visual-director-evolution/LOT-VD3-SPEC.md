# LOT-VD3-SPEC — 36ᵉ Skill Global `visual_production_director` (Universel Multi-Domaines) & Verrous Anti-Monotonie (`verifier.rs`)

**Vague :** 3 / 4 (**Code-Only — n'exécute AUCUN `cargo` ni `pnpm` à la fin de cette vague**)
**Plan parent :** `native/track-content-desktop/docs/visual-director-evolution/MASTER-PLAN.md`

---

## 1. Objectif
1. Ajouter le **36ᵉ Skill Global Studio** : **`visual_production_director`** dans la section `visual_research` (`9 → 10` skills, total global **`35 → 36`**). Ce skill universel remplace toute improvisation visuelle à l'étape `09 · visual_shot_list`, quel que soit le domaine de la chaîne.
2. Câbler l'étape `09 · visual_shot_list` dans `src/niche_forge/compiler.rs` pour exposer directement `editing-studio visual-formats recommend` et `editing-studio skills show visual_research visual_production_director`.
3. Ajouter **2 vérificateurs déterministes non-contournables** dans `src/active_planner/verifier/quality.rs` + `AUTO_CHECK_KINDS` (`21 → 23`) + parité stricte sur les **6 schémas JSON** vérifiés par `qrm1_schema_enum_parity_across_all_six_request_schemas`.

---

## 2. Inventaire Exact des Fichiers (Vague 3)

### Nouveaux fichiers à créer (2)
1. `native/track-content-desktop/resources/editing-studio/visual-skills/visual_production_director.json`
2. `native/track-content-desktop/resources/editing-studio/visual-skills/visual_production_director.md` *(>= 2 200 octets, guide autonome universel multi-domaines)*

### Fichiers existants à modifier (chirurgical)
1. `native/track-content-desktop/src/editing_studio/visual_research_skills.rs` *(embarquer `SKILL_VISUAL_PRODUCTION_DIRECTOR_JSON` & `_MD`, section `visual_research` passe de 9 à **10**)*
2. `native/track-content-desktop/src/niche_forge/compiler.rs` *(mettre à jour `default_commands` pour `step_key == "visual_shot_list"` afin d'inclure `editing-studio visual-formats recommend` et `editing-studio skills show visual_research visual_production_director`)*
3. `native/track-content-desktop/src/niche_forge/mod.rs` *(ajouter `"shot_list_format_diversity"` et `"shot_list_zero_cost_discipline"` à `AUTO_CHECK_KINDS` : `[&str; 21]` → `[&str; 23]`)*
4. `native/track-content-desktop/src/active_planner/verifier/quality.rs` *(implémenter les 2 vérificateurs déterministes + 2 tests unitaires)*
5. Les **6 schémas de parité `AUTO_CHECK_KINDS`** (obligatoire pour `qrm1_schema_enum_parity_across_all_six_request_schemas`) :
   - `native/track-content-desktop/schemas/niche-forge-skill-request.v1.schema.json`
   - `native/track-content-desktop/schemas/niche-forge-template-request.v1.schema.json`
   - `native/track-content-desktop/schemas/active-planner-project-skill-request.v1.schema.json`
   - `native/track-content-desktop/schemas/active-planner-update-step-request.v1.schema.json`
   - `native/track-content-desktop/schemas/active-planner-insert-step-request.v1.schema.json`
   - `native/track-content-desktop/schemas/channel-plan-item-request.v1.schema.json`
6. `native/track-content-desktop/src/agent_registry/tests.rs` *(mettre à jour les assertions de comptage global `35 → 36`, `visual_research: 9 → 10`, et les 5 commandes `cli.editing_studio.visual_formats.*`)*
7. `native/track-content-desktop/src/editing_studio/skill_catalog.rs` *(si des tests comptent le total global, les mettre à jour `35 → 36`)*

---

## 3. Contenu Exigé pour `visual_production_director` (.json + .md)

- `id`: `"visual_production_director"`
- `name_fr`: `"Directeur Visuel Universel & Découpage Scène par Scène"`
- `category_fr`: `"Direction visuelle"`
- `entry_command`: `"editing-studio visual-formats list"`
- `use_when_fr`: `"À l'étape 09 (visual_shot_list) de TOUT projet vidéo (documentaire, tutoriel/code, fiction, quiz/gaming, test produit, cuisine/fitness, actu/sport ou Short 9:16), avant tout sourcing ou montage."`
- `not_when_fr`: `"Ne pas utiliser pour retoucher un seul clip isolé déjà monté (utiliser frame_design_parallax_studio ou stage_director_25d_worlds)."`
- Le guide `.md` explique en 6 étapes exécutables par un petit agent :
  1. Identifier `domainArchetype`, `aspectRatio` et la `styleVariationId` active depuis `topic-seed` / `niche-forge style get`.
  2. Découper le script/audio en scènes de 2 à 8 s (1.5 à 3 s en `short_form_vertical`), et classer chaque scène dans l'une des **12 `sceneIntent` universelles**.
  3. Interroger `editing-studio visual-formats recommend --intent <intent> --domain <domain> --aspect <ratio> --recent <n-1,n-2>` pour obtenir le Top 3 classé (jamais 3 scènes consécutives dans le même `formatId`).
  4. Appliquer la **Pyramide Économe 0 € d'abord** : (1) réutilisation locale `intelli_search` & sources réelles/stock libre, (2) templates SVG/HyperFrames/Motion/Stage 2.5D/Frame Design, (3) Three.js paramétrique ciblé, (4) IA générative Google Flow réservée aux plans héros (quota adapté au domaine, ex. `<= 25 %` par défaut, plus souple en `storytelling_fiction`).
  5. Écrire `docs/shot-list.v1.json` conforme à `visual-shot-list.v1.schema.json` (avec `timingCues` précis et `oneLineJustification` par scène).
  6. Si une tendance visuelle nouvelle est détectée dans `Creators Radar` et absente du registre : ajouter le format via `editing-studio visual-formats upsert` (ou logger un `software_gap` dans `Capability Lab`).

---

## 4. Spécification des 2 Nouveaux `autoChecks` (`src/active_planner/verifier/quality.rs`)

### A. `shot_list_format_diversity`
- Lit le fichier `shot-list.v1.json` depuis `request.artifact_paths` (premier chemin se terminant par `shot-list.v1.json` ou contenant `shot-list`, sinon fallback `<project_dir>/docs/shot-list.v1.json`).
- Valide la structure JSON (`scenes` non vide, chaque scène ayant `sceneId`, `formatId`, `sceneIntent`, `oneLineJustification`, `endUs > startUs`).
- Calcule :
  - `distinctFormats`: nombre de `formatId` uniques.
  - `maxConsecutiveSameFormat`: plus longue série consécutive d'un même `formatId`.
  - `minRequired`: `check.value.as_f64().unwrap_or(3.0)` (par défaut au moins 3 formats distincts pour une vidéo multi-scènes, borné à `scenes.len()` si la vidéo fait < 3 scènes).
- Passe si `compare(distinctFormats, &check.operator, minRequired)` ET `maxConsecutiveSameFormat <= 2` (sauf si `domainArchetype == "lifestyle_wellness_mindset"` et que toutes les scènes sont en mode contemplatif explicite `contemplative_ambient_quote`, où la tolérance passe à `<= 4`).
- En cas d'échec, renvoie un diagnostic chirurgical listant la scène coupable et la commande `editing-studio visual-formats recommend`.

### B. `shot_list_zero_cost_discipline`
- Lit le même `shot-list.v1.json`.
- Calcule le pourcentage de scènes dont `generationMethod == "ai_generative"` (`aiPct = 100.0 * ai_count / total_scenes`).
- Seuil par défaut : `check.value.as_f64().unwrap_or(25.0)` (avec opérateur `"lte"`). Si `domainArchetype == "storytelling_fiction"` et que `check.value` n'est pas explicite, tolérance jusqu'à `60.0 %`.
- Passe si `compare(aiPct, &check.operator, threshold)`.
