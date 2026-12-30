# Contre-audit local — Grammaire Motion Design 30 fps, Routage Anti-Shadowing & Initiative Créative (90/10)

- **Date :** 2026-12-30
- **Document audité :** [MOTION-GRAMMAR-AND-SKILLS-ROUTING-CLOUD-BRIEF.md](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/docs/architecture-review/MOTION-GRAMMAR-AND-SKILLS-ROUTING-CLOUD-BRIEF.md)
- **Socle vérifié en lecture seule stricte :** `main @ 1dd5afee` (`chore(capability-lab): normalize agnes-software-gap.v1.json keys to snake_case`)
- **Référence Gate vérifiée :** `backend/desktop/docs/maintenance-gate-report.md` (2026-12-29 23:53:02) — **6/6 PASS**, `0` fichier Rust ≥ 200 KiB (`204 800` o), `17` fichiers Rust dans `100–200 KiB`, `0` fichier UI v2 ≥ 45 KiB (`46 080` o), **2 741 tests Rust verts** (`313 + 133 + 1362 + 463 + 463 + 7`).
- **Méthodologie :** lecture directe du code source et calculs numériques locaux ; **aucun** fichier de code, schéma, ressource ni base SQLite modifié, **aucune** commande mutante exécutée. `[lu]` = observé directement dans le fichier cité ; `[calculé]` = mesuré par script Node sans effet de bord.

> **Précision métrologique Gate 2 (`backend/desktop/packaging/Invoke-MaintenanceGate.ps1:134-139`) :** Gate 2 compare en **KiB binaires** (`/ 1024` : `204 800` o = `200,0 KiB` pour Rust, `46 080` o = `45,0 KiB` pour UI v2), alors que le Cloud Brief cite des Ko décimaux (`/ 1000`). Toutes les tailles ci-dessous indiquent **`octets exacts (KiB Gate 2 · lignes)`**.

---

## 0. Verdict Global (Accords, Contradictions Prouvées & Pièges Cachés)

**Verdict : direction architecturale VALIDÉE sur le fond, mais 4 erreurs factuelles et 2 pièges bloquants dans le Cloud Brief imposent de corriger les Lots M2/M3 et d'inverser l'ordre d'exécution (`M1-A → M3-v1 → M2 → M4+M1-B`) avant d'écrire la moindre ligne de code.**

### Accords confirmés dans le code vivant `[lu]`

1. **Exclusion de `colab-mcp`/`uvx` hors binaire et rejet définitif de `kaggle.com`** (incompatibilité YPP/AdSense et règles Windows du dépôt).
2. **Principe anti-*Skill Shadowing* (« 1 Skill Maître + Recettes Paramétrables + Garde-fous Code + Tickets Moteur »)** : le catalogue embarque aujourd'hui exactement **41 skills Studio intégrés** sur 5 sections et **6 routeurs `tc-domain-*`** (`backend/desktop/src/editing_studio/skills_export.rs:34-119,437,475`, `backend/desktop/src/agent_registry/tests.rs:365`). L'ajout d'un seul skill maître (`41 → 42`) reste nettement sous le plafond cible `≤ 45–50`.
3. **Angle mort réel du routage `agent_registry`** :
   - `backend/desktop/src/agent_registry/catalog_scripts.rs:360-401` n'indexe que `["skill", section_slug, skill.id, skill.category_fr]` dans `keywords` et `summary_fr` dans `summary` ; `use_when_fr`, `intent_fr` et `not_when_fr` sont totalement ignorés.
   - `backend/desktop/src/agent_registry/resolve.rs:96-99,211-222` charge `resolution.step` mais `skill_references()` ne lit jamais `step.phase` ni `step.step_key`.
4. **`DesignTokens` déjà prêt, mais sous-transmis au moteur de rendu** : `backend/desktop/src/niche_forge/store_skills.rs:20-58` déclare déjà `allow_neon_glow: false`, `max_nested_boxes: 1`, `whitespace_min_pct: 50`, `bottom_safe_zone_px: 110` et `caption_mode_16x9: "srt_sidecar"`, mais `backend/desktop/src/editing_studio/motion_craft.rs:1497-1510` ne transmet aujourd'hui que `bottomSafeZonePx` dans `job.json`.

### 6 Contradictions majeures & pièges cachés découverts dans le code

| # | Affirmation du Cloud Brief | Réalité vérifiée dans le code vivant | Impact si appliqué tel quel |
|---|---|---|---|
| **C1** | Lot M3 : « `native_motion_scene.rs::audit_dom_snapshot_json` vérifie aujourd'hui `offscreen_text`, `low_contrast` (`< 3.0`), `text_collision`, `dead_zone` (`> 1.0s`) » | **Module orphelin sans aucun appelant en production `[lu]`.** Un grep récursif sur tout `backend/desktop/src/` et `backend/desktop/crates/` ne trouve que ses propres tests unitaires (`crates/tc-studio/src/editing_studio/native_motion_scene.rs:293`). Le vrai audit bloquant (`exit code 2`) tourne exclusivement en JS/CDP dans `resources/motion-runtimes/studio-motion-craft-render.mjs` (`auditEditability` `l.143-207`, `runDomPreRenderAudit` `l.212-318`), appelé par `motion_craft.rs::run_scene_engine` (`l.1490-1536`). Or ce JS n'a aujourd'hui **aucun** contrôle de contraste (ni WCAG ni APCA), **aucun** contrôle de taille de police, **aucun** contrôle CPS, **aucun** contrôle `dead_zone`, et accepte `left >= -4..width+4` sans marge latérale 5 %. | Implémenter APCA dans `native_motion_scene.rs` seul produirait **du code mort** et laisserait `craft-render` sans aucun contrôle de contraste ni typographie. |
| **C2** | Lot M3 : « APCA `|Lc| >= 75/60/45` bloque le faux positif mode sombre `#94A3B8` sur `#111318`, plancher typographique `< 32 px` bloquant, marges 5 % (`x ∈ [96, 1824]`) » | **Triple contradiction mathématique et CSS `[calculé]` :** (1) En WCAG 2.1, `#94A3B8` sur `#111318` vaut **`7,25:1`** (`6,58:1` sur `#1A1D24`) — ce n'était donc **pas** un faux positif `< 3.0`. En APCA `0.0.98G-4g`, il tombe à **`Lc = -51,09`** (`-50,03` sur `#1A1D24`), `#3B82F6` à **`-37,12`** (`-36,07`), `#EF4444` à **`-36,14`** (et `#F8FAFC` sur `#111318` à **`-103,73`**, juste sous le seuil d'halation `104`). (2) Dans `resources/motion-runtimes/motion-craft-stage.html:35-107`, **7 des 8 composants natifs** utilisent des polices de `13–28 px` (`.stack-badge: 14px`, `.ui-hand-note: 15px`, `.date-pill/.bar-note/.wf-c-unit: 18px`, `.stack-detail: 19px`, `.wf-c-name/.chapter-pill: 20px`, `.eyebrow/.brand-chip/.matrix-feature/.matrix-cell: 22px`, `.subtitle: 24px`, `.bar-name: 28px`, `.sp-role: 13px`). (3) `#mc-speaker` (`data-mc-box="speaker_overlay"`) est positionné à `left: 56px` / `right: 56px` (`< 96px`). | Des seuils bloquants bruts (`|Lc| < 60/75`, `fontSize < 32px`, `x ∈ [96, 1824]`) **casseraient immédiatement les 8 composants intégrés et `speakerOverlay`** (`exit code 2`). |
| **C3** | Lot M2 : « `8` déjà couverts + `2` moteurs 2.5D + `5` à exposer = 15 archétypes » | **Erreur de comptage + dette `"hyperframes"` massive `[lu]` :** le Brief liste en fait **6** archétypes couverts par les 8 composants `mc.*`, **2** en 2.5D/ONNX et **7** à exposer (`6 + 2 + 7 = 15`). De plus, ces **7** archétypes existent **déjà** dans `backend/desktop/resources/editing-studio/visual-formats-catalog.v1.json` (36 formats), mais **20 formats sur 36** (et non pas seulement quelques-uns) déclarent encore `"engineTargets": ["hyperframes", ...]`, en contradiction avec `memory/agents/08-remotion-hyperframes.md`. | Oublier 2 des 7 recettes laisse des trous dans la parité ; laisser 20 entrées `"hyperframes"` continue d'induire les agents en erreur vers un moteur banni. |
| **C4** | Lot M3.6 : « conserver `allowHumanOverrideWarnings: true` après modification manuelle » | **Fuite de sécurité silencieuse dans `motion_craft.rs:1507-1508` `[lu]` :** `job.json` reçoit `"allowHumanOverrideWarnings": built.has_human_overrides` et `"strictEditability": built.strict_editability && !built.has_human_overrides`. Dès qu'un humain a déplacé **un seul** élément sur un clip, un appel agent ultérieur `craft-update` (`from_studio_ui == false`) hérite de `has_human_overrides == true` et **désactive globalement `strictEditability` ainsi que les blocages hors-cadre/collision sur toute la scène**, y compris sur les blocs nouvellement ajoutés par l'agent. | Un agent peut livrer une boîte noire non éditable ou une collision sur un élément neuf dès qu'un humain a retouché une autre étiquette du même clip. |
| **C5** | Lot M1 : « Ajouter `motion_craft_grammar` dans `tc-domain-live-scene-and-motion` » | **Risque de *Skill Shadowing* interne + tests durs `41`/`47` `[lu]` :** le dépôt impose déjà `.agents/skills/motion-design/SKILL.md` (`10 413` o + 5 fiches `49 890` o) via `memory/agents/11-motion-design.md`, et `visual_production_director` trône déjà en tête de `tc-domain-live-scene-and-motion`. Par ailleurs, `agent_registry/tests.rs:365` code en dur `assert_eq!(total, 41)` et `skills_export.rs:437,439,456,475,490` code en dur `41` skills / `47` fichiers. | Sans `use_when_fr`/`not_when_fr` orthogonaux, `motion_craft_grammar` entrera en collision frontale avec `visual_production_director` et `motion-design`. |
| **C6** | Lot M1 : « Journaliser les consultations de skills + corréler avec `verifier.rs` » | **Cécité structurelle des lectures directes `.md` `[lu]` :** dans Claude Code, Codex et Antigravity, les agents lisent directement `.agents/skills/tc-domain-*/references/*.md` via leur outil de lecture fichier sans exécuter `editing-studio skills show`. | Une télémétrie fondée sur les seuls appels CLI classera à tort la majorité des skills actifs comme « jamais utilisés » dans `SkillsHubScreen.svelte`. |

---

## 1. Inventaire Exact des Fichiers Auditables (Octets, KiB Gate 2 & Lignes)

| Fichier | Octets | KiB (Gate 2) | Lignes | Marge Gate 2 |
|---|---:|---:|---:|---|
| `backend/desktop/src/editing_studio/motion_craft.rs` | `129 428` | `126,39` | `3 251` | `73,61 KiB` avant `200 KiB` (8e fichier `100–200 KiB`) |
| `backend/desktop/src/storage/mod.rs` | `144 093` | `140,72` | `3 069` | `59,28 KiB` avant `200 KiB` (**intouchable**) |
| `backend/desktop/src/local_chat/runner.rs` | `52 235` | `51,01` | `1 473` | `148,99 KiB` avant `200 KiB` |
| `backend/desktop/src/editing_studio/retention_audit.rs` | `42 084` | `41,10` | `1 070` | `158,90 KiB` avant `200 KiB` |
| `backend/desktop/src/niche_forge/store_skills.rs` | `40 400` | `39,45` | `1 042` | `160,55 KiB` avant `200 KiB` |
| `backend/desktop/src/active_planner/verifier.rs` | `39 398` | `38,47` | `1 019` | `161,53 KiB` avant `200 KiB` |
| `backend/desktop/src/editing_studio/text_motion_templates.rs` | `38 688` | `37,78` | `1 131` | `162,22 KiB` avant `200 KiB` |
| `backend/desktop/resources/editing-studio/visual-formats-catalog.v1.json` | `36 408` | `35,55` | `758` | Hors Gate 2 (36 formats, 20 avec `"hyperframes"`) |
| `backend/desktop/src/active_planner/store.rs` | `30 974` | `30,25` | `784` | `169,75 KiB` avant `200 KiB` |
| `backend/desktop/src/agent_registry/tests.rs` | `28 696` | `28,02` | `855` | Tests |
| `backend/desktop/src/capability_lab/store.rs` | `27 265` | `26,63` | `709` | `173,37 KiB` avant `200 KiB` |
| `backend/desktop/src/capability_lab/store_ops.rs` | `27 065` | `26,43` | — | `173,57 KiB` avant `200 KiB` |
| `backend/desktop/src/agent_runtime/store.rs` | `24 073` | `23,51` | `538` | `176,49 KiB` avant `200 KiB` |
| `backend/desktop/src/editing_studio/skills_export.rs` | `21 410` | `20,91` | `599` | `179,09 KiB` avant `200 KiB` |
| `backend/desktop/src/editing_studio/storyboard/check.rs` | `20 610` | `20,13` | `573` | `179,87 KiB` avant `200 KiB` |
| `backend/desktop/resources/motion-runtimes/studio-motion-craft-render.mjs` | `20 581` | `20,10` | `538` | Hors Gate 2 (vrai moteur d'audit bloquant) |
| `backend/desktop/src/editing_studio/skill_catalog.rs` | `20 375` | `19,90` | `547` | `180,10 KiB` avant `200 KiB` |
| `backend/desktop/src/agent_registry/search.rs` | `19 545` | `19,09` | `561` | `180,91 KiB` avant `200 KiB` |
| `backend/desktop/src/agent_registry/mod.rs` | `17 157` | `16,75` | `557` | `183,25 KiB` avant `200 KiB` |
| `backend/desktop/src/agent_registry/resolve.rs` | `16 859` | `16,46` | `445` | `183,54 KiB` avant `200 KiB` |
| `backend/desktop/src/capability_lab/tech_watch.rs` | `16 244` | `15,86` | `457` | `184,14 KiB` avant `200 KiB` |
| `backend/desktop/src/agent_registry/catalog_scripts.rs` | `16 130` | `15,75` | `406` | `184,25 KiB` avant `200 KiB` |
| `backend/desktop/src/active_planner/mod.rs` | `14 696` | `14,35` | `498` | `185,65 KiB` avant `200 KiB` |
| `backend/desktop/crates/tc-studio/src/editing_studio/native_motion_scene.rs` | `11 087` | `10,83` | `320` | **Orphelin en production** |
| `backend/desktop/src/agent_registry/catalog_live_scenes.rs` | `5 877` | `5,74` | `135` | Plafond test `< 350` o/carte |
| `backend/desktop/src/capability_lab/mod.rs` | `5 054` | `4,94` | `163` | — |
| `frontend/desktop-ui/src/components/screens/home/HomeCapabilityLabPanel.svelte` | `14 024` | `13,70` | `282` | `31,30 KiB` avant `45 KiB` |
| `frontend/desktop-ui/src/components/skills/SkillsHubScreen.svelte` | `12 200` | `11,91` | `332` | `33,09 KiB` avant `45 KiB` |
| `frontend/desktop-ui/src/lib/studio/webgl2Compositor.ts` | `18 925` | `18,48` | `441` | `26,52 KiB` avant `45 KiB` |

---

## 2. Réponses Chiffrées aux 7 Questions Critiques

### Q1 — Architecture des 15 archétypes (Lot M2)

**Verdict : NE PAS ajouter de nouveaux variants à `MotionCraftComponentId`. Créer un registre de presets paramétrables `motion_craft_presets.rs` compilant vers `CustomHtml` typé.**

**Preuves `[lu]` :**
- `backend/desktop/src/editing_studio/motion_craft.rs` pèse déjà **`129 428` o (`126,39 KiB`, `3 251` lignes)**. Chaque composant natif représente environ 10 à 14 KiB (parsing, validation, SFX cues, HTML/JS). Ajouter 7 nouveaux variants à `MotionCraftComponentId` (`l.51-76`) pousserait le fichier vers **~200 KiB** (franchissement imminent du plafond Gate 2 WARN `204 800` o) et imposerait des changements synchronisés dans `motion_craft_recipes.rs`, `motion_craft_overrides.rs`, les sidecars `.recipe.json` et le HTML `motion-craft-stage.html`.
- `MotionCraftComponentId` n'est référencé que dans **4 fichiers** (`motion_craft.rs`: 39, `motion_craft_recipes.rs`: 4, `catalog_live_scenes.rs`: 2, `motion_craft_overrides.rs`: 1) : le garder figé à ses **9 variants stables** (`8` natifs + `CustomHtml`) protège l'intégralité des recettes SQLite existantes sans migration.
- `backend/desktop/src/agent_registry/catalog_live_scenes.rs:119-130` (`nine_compact_cards_match_the_real_components`) impose en fait **`size < 350` o/carte** (plus strict que les `400` o annoncés dans le Brief) et vérifie la désérialisation de `card.id.strip_prefix("mc.")` en `MotionCraftComponentId`.

**Architecture recommandée :**
1. Créer `backend/desktop/src/editing_studio/motion_craft_presets.rs` (~25–35 KiB) + templates modulaires sous `backend/desktop/resources/motion-runtimes/presets/` (HTML/CSS/SVG/GSAP ou Three.js + métadonnées `useWhen`, `notWhen`, `requiredParams`, `sfxCues`, `data-tc-id`).
2. Accepter `params.presetId` (ou un champ optionnel rétrocompatible) qui compile de façon déterministe vers `MotionCraftComponentId::CustomHtml` typé — donc **100 % compatible** avec `sceneOverrides`, l'édition souris 60 fps, le `strictEditability` et la cuisson/re-bake.
3. Adapter le test de `catalog_live_scenes.rs:119-130` pour valider `mc.*` contre `MotionCraftComponentId` et `mcp.*` contre `motion_craft_presets::PRESETS`, en maintenant le plafond `< 350` o/carte.
4. Corriger le comptage exact des **15 archétypes (`6 + 2 + 7`)** et purger les **20** occurrences de `"hyperframes"` dans `visual-formats-catalog.v1.json` (remplacées par `"live_scene"` / `"frame_studio"` / `"timeline"` selon le cas) :
   - **6 couverts par les 8 composants `mc.*` existants :** `kpi_shock_counter` → `mc.kinetic_stat_hero` ; `split_scale_duel` → `mc.proportional_bar_duel` / `mc.split_verdict_matrix` ; `live_system_workflow` → `mc.workflow_pipeline_flow` ; `ui_terminal_spotlight` → `mc.ui_zoom_spotlight` ; `stacked_tilted_cards` → `mc.stacked_ui_cards` ; `act_chapter_match_cut` → `mc.chapter_card_clean` / `mc.clean_typo_punch`.
   - **2 couverts par les moteurs natifs 2.5D / ONNX :** `depth_behind_people` → `behind_subject_title` (`frame_studio` + `subject_mask`) ; `redacted_dossier_board` → `document_redacted_board` (`frame_studio` / `stage_director`).
   - **7 à implémenter en presets `mcp.*` (tous déjà présents en `formatId` dans `visual-formats-catalog.v1.json`) :**
     1. `mcp.data_curve_storyteller` (`animated_chart_graph`)
     2. `mcp.bento_ecosystem_focus` (`bento_grid_focus`)
     3. `mcp.editorial_map_route` (`animated_map_route`)
     4. `mcp.press_clipping_highlight` (`press_clipping_highlight`)
     5. `mcp.scrolling_chronology_rail` (`scrolling_timeline`)
     6. `mcp.layered_blueprint_xray` (`exploded_blueprint_callout` — variante SVG plein cadre)
     7. `mcp.threejs_parametric_stage` (`parametric_3d_threejs` — `useThree: true` + `window.__tcOnSeek(t)` + calque DOM `[data-tc-id]`)

---

### Q2 — Coût réel & faisabilité des 12 garde-fous (Lot M3)

**Verdict : le vrai point d'injection est `studio-motion-craft-render.mjs` (extrait dans un module `dom-pre-render-audit.mjs`) + un nouveau pré-filtre statique Rust `motion_craft_audit.rs` — PAS `native_motion_scene.rs` (orphelin). *Subband Entropy* est REJETÉ en v1. Les seuils APCA / polices / marges doivent être recalibrés sur les 8 composants natifs.**

#### 2.1 Coût de la sonde aller-retour `seek(t1) → seek(t2) → seek(t1)`
- **Faux espoir du `< 150 ms` sur double screenshot PNG :** `studio-motion-craft-render.mjs:125` documente lui-même ~500 ms/capture en mode `singleFrames`. Deux appels `Page.captureScreenshot({ format: 'png', fromSurface: true })` en `1920×1080` sur Edge headless Windows (IPC WebSocket base64 + encodage/décodage PNG) coûtent réalistement **180 à 500 ms** (`80–250 ms/capture`).
- **Solution hybride recommandée (20× plus rapide sur 90 % des scènes) :**
  1. **Sonde DOM/Styles systématique (`< 10 ms`, 1 seul `Runtime.evaluate`) :** `seek(t1) → seek(t2) → seek(t1)` vérifie l'identité à `±0,01 px` de `(boundingClientRect, opacity, transform, color, backgroundColor, textContent)` sur tous les nœuds visibles. Détecte immédiatement `fromTo` tardif sans `immediateRender: false`, accumulateurs mutables et `Math.random()` / `Date.now()`.
  2. **Sonde Pixel Canvas/WebGL conditionnelle (`~180–300 ms`, uniquement si `useThree` ou `<canvas>` présent) :** compare le rendu à `t1 = sourceInSec + 0.5 * durationSec`. Surcoût nul sur HTML/SVG/GSAP, marginal (~2–3 %) sur un rendu Three.js complet.

#### 2.2 Verdict sur #9 (*Subband Entropy / Feature Congestion*)
- **REJETÉ en v1 (différé en R&D optionnelle).** Sans dépendance externe, les pyramides multi-échelles dans l'espace Lab coûtent **~300–900 ms/frame** et produisent des faux positifs massifs sur les captures SaaS réelles (`ui_zoom_spotlight`), les fonds B-roll (`params.backdrop`) et les documents d'archive.
- **Remplacement v1 (`< 3 ms` en DOM) :** ratio géométrique d'union des boîtes `[data-tc-id]` hors backdrop (`espace négatif < 25 %` bloquant sur `custom_html` hors `fullBleed` / `ui_zoom_spotlight`, `25–35 %` warning — **ne pas** utiliser `DesignTokens::default().whitespace_min_pct = 50` en seuil bloquant brut !) + plafond `<= 12` blocs texte visibles simultanément.

#### 2.3 Calibration APCA réelle (preuves chiffrées `[calculé]` sur `DesignTokens::default()`)

| Paire couleur (`niche_forge/store_skills.rs:40-57`) | Usage réel (`motion-craft-stage.html`) | WCAG 2.1 | APCA `0.0.98G-4g` `Lc` | Verdict si seuil Brief bloquant |
|---|---|---:|---:|---|
| `#F8FAFC` sur `#111318` | `.title`, `.stat-num`, `.typo-line` | `17,76:1` | `-103,73` | PASS (juste sous l'alerte halation `> 104`) |
| `#F8FAFC` sur `#1A1D24` | `.bar-name`, `.stack-title`, `.matrix-feature` | — | `-102,68` | PASS |
| `#94A3B8` sur `#111318` | `.eyebrow` `22px`, `.subtitle` `24px`, `.bar-note` `18px` | **`7,25:1`** | **`-51,09`** | **FAIL** (si bloquant `< 60`) |
| `#94A3B8` sur `#1A1D24` | `.date-pill` `18px`, `.wf-c-name` `20px`, `.stack-detail` `19px` | **`6,58:1`** | **`-50,03`** | **FAIL** (si bloquant `< 60`) |
| `#3B82F6` sur `#111318` | `.stat-unit` `32px`, `.chapter-pill` `20px` | **`5,05:1`** | **`-37,12`** | **FAIL** (si bloquant `< 45/60`) |
| `#3B82F6` sur `#1A1D24` | `.chapter-pill` `20px`, accents UI | — | **`-36,07`** | **FAIL** (si bloquant `< 45/60`) |
| `#EF4444` sur `#1A1D24` | `.cell-no` `26px` (`split_verdict_matrix`) | **`4,48:1`** | **`-36,14`** | **FAIL** (si bloquant `< 45`) |
| `#FFFFFF` sur `#000000` | Référence halation pure | `21,00:1` | `-107,88` | WARNING halation (`|Lc| > 105`) |

> **Correction du Brief :** contrairement à ce que dit le Cloud Brief, `#94A3B8` sur `#111318` n'a jamais été un faux positif WCAG `< 3.0` (`7,25:1`). C'est **APCA** qui le pénalise à `|Lc| = 51,09`.

#### 2.4 Répartition exacte CDP vs Rust & seuils v1 anti-régression

| Couche | Coût | Garde-fous | Calibration anti-régression |
|---|---:|---|---|
| **Rust statique** (`editing_studio/motion_craft_audit.rs`, avant spawn Edge) | `< 1 ms` | Déterminisme script `custom_html` : `requestAnimationFrame`, `setInterval`, `setTimeout`, `Date.now`, `performance.now`, `repeat: -1`, `Math.random()` nu ; warning `.fromTo(` tardif sans `immediateRender: false` & `ease: "linear"|"none"` sur entrée/sortie | N'analyse que `custom_html.script` (pas les 8 composants intégrés). Transmet aussi tous les `designTokens` + `overriddenElementIds` dans `job.json` (`motion_craft.rs:1497-1510`). |
| **JS/CDP pré-encodage** (`resources/motion-runtimes/dom-pre-render-audit.mjs`, extrait de `studio-motion-craft-render.mjs`) | `< 25 ms` (HTML/SVG) · `~220 ms` (WebGL) | 1) **APCA `0.0.98G-4g`** · 2) **Zones sûres 5 % + `bottomSafeZonePx`** + `scrollWidth <= clientWidth + 2` · 3) **Plancher typo effectif** · 4) **Densité & CPS** · 5) **Budget chromatique & Anti-Slop** (`maxNestedBoxes`, néon quand `!allowNeonGlow`, `<= 2` teintes saturées) · 6) **Ratio espace négatif DOM** · 7) **Living Hold / Dead Zone** (grille `0,5 s` sur scènes `>= 3 s`, warning `> 1,5 s` figé) · 8) **Sonde aller-retour déterministe** DOM (`< 10 ms`) + pixel WebGL conditionnelle · 9) **Flash CSS/GSAP > 3 Hz** (échantillonné à 15 fps sur luminance de scène) · 10) **Éditabilité granulaire** | **APCA** : `|Lc| < 30` bloquant partout ; texte principal `< 48px` (`kind="text"` hors `eyebrow`/muted/accent) : `< 45` bloquant, `45–59` warning ; `>= 48px` / `badge` / `textMuted` / `accent*` : `< 30` bloquant, `30–44` warning ; `|Lc| > 105` warning halation. Ignorer/avertir si texte sur `<img>`/`<video>` sans aplat. **Marges 5 % & typo** : exempter `#mc-speaker` (`left/right: 56px`) et fonds `fullBleed` ; appliquer `< 24px` bloquant (`< 16px` badge) / `24–35px` warning sur `custom_html` uniquement afin de préserver les `13–28px` de `motion-craft-stage.html`. **Overrides humains** : exempter uniquement les `overriddenElementIds` (corrige la fuite C4 de `motion_craft.rs:1508`), et globalement seulement si `from_studio_ui == true`. |
| **Rust Timeline / Storyboard** (`retention_audit.rs` + `storyboard/check.rs`) | `< 2 ms` | Anti-monotonie `S_max <= 2` | Déjà actif au Storyboard (`storyboard/check.rs:219-249`, `FORMAT_REPETITION` hors `contemplative_ambient_quote`). Ajouter l'équivalent timeline dans `retention_audit.rs` sur `>= 3` clips `LiveScene` consécutifs partageant `(component, presetId)`. |
| **Différé v2** (`ffmpeg signalstats`) | Lourd | Flash WCAG 2.3.1 plein flux pixel sur B-roll / clips IA externes | Hors chemin critique `craft-render` ; à lancer dans un contrôle export/audit asynchrone. |

> **Action de nettoyage obligatoire sur `native_motion_scene.rs` :** ajouter un commentaire de statut clair (helper OSR isolé non branché sur `craft-render`) ou le supprimer dans un lot d'hygiène dédié pour empêcher de futurs agents de s'y tromper.

---

### Q3 — Routage `agent_registry` zéro-régression (Lot M1)

**Rectification factuelle `[lu]` :** `catalog_scripts.rs` ne reconstruit **pas** le registre à chaque requête. `agent_registry/mod.rs:195-225` utilise un **`OnceLock<Vec<CommandDescriptor>>`** initialisé une seule fois par processus (~1 ms au démarrage CLI, `0` I/O ensuite en RPC Desktop). *(Effet secondaire mineur à documenter : en mode Desktop live, un skill custom créé à chaud n'apparaît dans `agent search` qu'au redémarrage, ce qui n'impacte pas les 42 skills intégrés).*

**Conception zéro-régression exacte :**
1. **Champs internes non sérialisés (`agent_registry/mod.rs:146`) :** ajouter sur `CommandDescriptor` :
   ```rust
   #[serde(skip)]
   pub use_when_text: String,
   #[serde(skip)]
   pub not_when_text: String,
   ```
   - `0` octet ajouté à `agent index`.
   - Parité stricte préservée avec `schemas/agent-command-index.v1.schema.json` (`agent_registry/tests.rs:288-317`).
   - **Zéro impact** sur les scores `Surface::Cli | Live | Script` (tous les tests `search_handles_french_accents_aliases_and_ranking`, `retouching_a_title_offers_edits_rather_than_audits`, `search_discovers_x6_*` restent strictement inchangés).
2. **Alimentation (`catalog_scripts.rs:365-400`) :** pour `Surface::Skill`, remplir `use_when_text = format!("{} {}", skill.use_when_fr, skill.intent_fr)` et `not_when_text = skill.not_when_fr.clone()`.
3. **Scoring contrastif dans `search.rs::score_descriptor` (`l.175-256`) :** uniquement pour `Surface::Skill` :
   - `+25` pts par token (`len >= 3`, hors `STOP_WORDS`) présent dans `normalize_text(&cmd.use_when_text)`.
   - **Pénalité contrastive anti-faux-positif (`saturating_sub(35)`) :** appliquée **uniquement** si le token (`len >= 4`, hors `STOP_WORDS`) est présent dans `not_when_norm` **ET absent** de `title_norm` et `use_when_norm`. *(Sans cette garde contrastive, une requête `"titre animé"` pénaliserait à tort un skill disant « Utiliser pour un titre plein cadre ; ne pas utiliser pour un titre sur B-roll »).*
4. **Boost de phase active dans `resolve.rs::skill_references()` (`l.211-222`) :** `resolution.step` est déjà chargé ligne `96` sans I/O supplémentaire. Appliquer `+25 %` aux skills de la section alignée sur `step.phase` et `+40 %` aux IDs prioritaires alignés sur `active_planner/skill_resolver.rs:109-129`, puis garder `.take(2)`. Le plafond `MAX_RESPONSE_BYTES = 4_096` (`resolve.rs:15`) reste garanti par `fit()`.

---

### Q4 — Télémétrie d'utilité des skills (Lot M1)

**Verdict : `agent_runtime/store.rs` (`24 073` o / `23,51 KiB`) + nouveau sous-module `backend/desktop/src/agent_runtime/skill_telemetry.rs` (~6 KiB). Ne JAMAIS toucher à `storage/mod.rs` (`144 093` o / `140,72 KiB`).**

- **Pourquoi `agent_runtime/store.rs` plutôt que `active_planner/store.rs` (`30 974` o / `30,25 KiB`) :**
  - `agent_runtime/store.rs` porte déjà la télémétrie transverse `agent_action_history` avec `busy_timeout(2s)` et purge glissante à 5 000 lignes (`l.71-110,468-473`), sans dépendre d'un contexte `(account_id, channel_id)` ni de `WorkspaceHubStore`.
  - Ajouter seulement le `CREATE TABLE IF NOT EXISTS skill_usage_telemetry` (+15 lignes) dans `from_database` et placer la logique dans `agent_runtime/skill_telemetry.rs` maintient `agent_runtime/store.rs` sous `~24,5 KiB`.
- **Contre-mesure au piège C6 (lectures directes `.md`) :**
  - Tracer 3 signaux distincts : `resolve_surfacings` (dans `cli_resolve`/`rpc_resolve`, en gardant `compose()` pur pour les tests), `cli_shows` (`editing-studio skills show`/`render-prompt`), et `verified_step_passes` / `verified_step_failures` (sur `active-planner complete`, attribués aux `EffectiveStepSkill.global_hints` de l'étape).
  - **Lissage bayésien anti-biais « Top usage » :** bonus borné à `[0 %, +15 %]` activé uniquement à partir de `>= 5` validations mesurées (`(passes + 2) / (total + 4)`), pour ne jamais pénaliser un skill récent (`motion_craft_grammar`).
  - Dans `SkillsHubScreen.svelte`, afficher explicitement *« 0 sollicitation CLI/Resolve tracée (hors lectures directes `.md`) »* plutôt qu'un trompeur « jamais utilisé ».

---

### Q5 — Tickets `skill_proposal` (Lot M4)

**Verdict : nouvelle table dédiée `capability_skill_proposals` dans `backend/desktop/src/capability_lab/skill_proposals.rs` (~14 KiB) + onglet dédié `SkillsProposalsTab.svelte` (~8 KiB) dans `SkillsHubScreen.svelte`. Ne PAS recycler `capability_software_gaps`.**

- **Justification backend `[lu]` :** `capability_software_gaps` (`capability_lab/mod.rs:12`, `GAP_LAYERS = rust|webgl|cli|ui|audio|assets|workflow`) alimente `openGapCount`/`criticalGapCount` et l'export Markdown développeur (`HomeCapabilityLabPanel.svelte:109-125,220-235`). Un `skill_proposal` est une évolution éditoriale/métier au cycle de vie distinct (`proposal_kind: new_technique | upgrade_skill | merge_overlap | new_recipe`, `target_level: global | channel | preset`, `target_section`, `target_skill_id`, `source_kind: production_90_10 | creators_radar | vision_mission | tech_watch`, `reference_timecode`, `evidence_path`, `rationale`, `proposed_patch_json`, `status: pending | approved_applied | rejected`). Suivre le modèle propre de `capability_lab/tech_watch.rs` (`16 244` o / `15,86 KiB`) permet une application atomique en 1 clic humain vers `SkillCatalogsState` (+ `sync_agent_standard_skills`) ou `NicheForgeStore` sans polluer le backlog GPU.
- **Justification UI v2 (Gate 2 `< 45 KiB`) :**
  - `SkillsHubScreen.svelte` pèse **`12 200` o (`11,91 KiB`, `332` lignes)** — marge `33,09 KiB`. Ajouter un 5e onglet `Propositions` délégant à `SkillsProposalsTab.svelte` (~8 KiB) garde `SkillsHubScreen.svelte` à `~12,7 KiB`.
  - `HomeCapabilityLabPanel.svelte` pèse **`14 024` o (`13,70 KiB`, `282` lignes)** — marge `31,30 KiB`. Y ajouter uniquement une pastille de renvoi *« Propositions Skills (N) → Hub Skills »* (`~14,1 KiB`) afin de préserver la clarté de ses onglets `Benchmarks & Manques` (où vont les 7 tickets R&D GPU) et `Veille Tech`.

---

### Q6 — Budget de taille `local_chat/runner.rs` & `active-planner next` (`<= 6 000 B`)

**Verdict : OUI, tous les plafonds sont respectés avec large marge — prouvé par le code.**

1. **`local_chat/runner.rs` :** taille actuelle **`52 235` o (`51,01 KiB`, `1 473` lignes)** — marge de **`148,99 KiB`** sous Gate 2 (`200 KiB`) et `48,99 KiB` sous le seuil de suivi (`100 KiB`). Le préambule `mode_rule` studio (`runner.rs:455-461`) mesure actuellement exactement **`938` octets** (`924` caractères) `[calculé]`. Ajouter la clause `(5)` 90/10 + `skill_proposal` ajoute **~290 octets** (~70 tokens), portant `runner.rs` à `~51,3 KiB`.
2. **`active-planner next <= 6 000 B` :**
   - `active_planner/mission.rs:14-125` n'embarque **jamais** le contenu Markdown des routeurs `tc-domain-*` ; il n'inclut que `global_skill_hints: Vec<GlobalSkillHintDigest>` construit par `active_planner/skill_resolver.rs:39-63,101-130` (plafonné à `4` entrées, champs tronqués à `80/140/120/120/120` caractères).
   - La boucle déterministe `fit_budget(&mut packet)` (`mission.rs:265-330`) garantit mathématiquement `serialized_len(&packet) <= MISSION_BUDGET_BYTES` (`6 000` o, `active_planner/mod.rs:54`) en dépilant d'abord les `global_skill_hints` secondaires (`len > 1`, `l.277-280`), puis `niche_skill`, `previous_step_summary`, `avoid_rules`, etc. Les 5 tests de budget (`active_planner/tests.rs:259,315`, `project_skills_tests.rs:479`, `review_policy.rs:474`, `benchmark_e2e_tests.rs:484,489`) restent **100 % invariants**.
3. **Plafond routeur `< 2 600 B` (`skills_export.rs:468`) :** `.agents/skills/tc-domain-live-scene-and-motion/SKILL.md` pèse actuellement `1 246` o sur disque (5 skills actifs) et ~`1 760` o en test propre avec les 8 skills de `ROUTERS[1]` (`skills_export.rs:47-56`). Ajouter `motion_craft_grammar` (+1 ligne ≈ `205` o) porte le routeur complet à **`~1 965` o `< 2 600` o** (`~635` o de marge, 9 skills `<= 10`).

---

### Q7 — Tableau Décisionnel Final & Ordre d'Exécution Recommandé

#### Tableau décisionnel (Accepté / Ajusté / Différé / Rejeté)

| Proposition Cloud Brief | Verdict Local | Justification & preuve code |
|---|---|---|
| Exclusion `colab-mcp`/`uvx` et `kaggle.com` | **Accepté** | Aligné avec les règles Windows / YPP du dépôt. |
| 1 skill maître `motion_craft_grammar` (`<= 4 800` o) dans `tc-domain-live-scene-and-motion` | **Ajusté** | Borner `use_when_fr`/`not_when_fr` pour éviter toute collision avec `visual_production_director` et `.agents/skills/motion-design`. Mettre à jour `agent_registry/tests.rs:365` (`41 → 42`) et `skills_export.rs:437-490` (`41 → 42`, `47 → 48`). |
| Indexation `use_when_fr`/`intent_fr`/`not_when_fr` + boost `step.phase` | **Ajusté** | Via champs `#[serde(skip)]` dans `CommandDescriptor` (zéro impact schéma v1 / CLI / Live / Script) + **pénalité contrastive** sur `not_when` (sinon faux négatifs sur termes partagés). |
| Télémétrie d'utilité (+15 % max) + santé catalogue `SkillsHubScreen` | **Ajusté (Lot 4)** | Stocker dans `agent_runtime/skill_telemetry.rs` (pas `storage/mod.rs`), 3 signaux + lissage bayésien (`>= 5` validations), mention explicite « hors lectures directes `.md` ». |
| 15 archétypes sans grossir `motion_craft.rs` | **Ajusté (`6+2+7`)** | Corriger le comptage (`7` manquants, pas `5`). `MotionCraftComponentId` figé à 9 variants ; créer `motion_craft_presets.rs` compilant `mcp.*` vers `CustomHtml` typé ; cartes `< 350` o ; purger les **20** `"hyperframes"` dans `visual-formats-catalog.v1.json`. |
| APCA dans `native_motion_scene.rs` / `studio-motion-craft-render.mjs` | **Ajusté (bloquant)** | `native_motion_scene.rs` est **orphelin** : tout coder dans `dom-pre-render-audit.mjs` + `motion_craft_audit.rs` statique Rust. Recalibrer les seuils APCA sur `DesignTokens::default()` (`#94A3B8 = -51,09`, `#3B82F6 = -37,12`). |
| Zones sûres 5 % & plancher typo `< 32 px` bloquant | **Ajusté** | Exempter `#mc-speaker` (`left/right: 56px`) et les 8 composants natifs (`13–28 px`) ; appliquer `< 24 px` bloquant / `24–35 px` warning sur `custom_html`. |
| Garde-fou #9 *Subband Entropy / Feature Congestion* | **Rejeté en v1** | Trop lent (~300–900 ms/frame) et trop de faux positifs sur UI/B-roll. Remplacé par ratio d'espace négatif géométrique DOM (`< 3 ms`, `< 25 %` bloquant sur `custom_html` hors `fullBleed`/`ui_zoom_spotlight`). |
| Sonde pixel aller-retour `seek(t1)→seek(t2)→seek(t1)` (`< 150 ms`) | **Ajusté** | Double PNG 1080p coûte `180–500 ms`. Sonde DOM/Styles systématique (`< 10 ms`) + sonde pixel WebGL/Canvas conditionnelle (`~180–300 ms`). |
| Anti-monotonie `S_max <= 2` | **Ajusté** | Déjà présent au Storyboard (`storyboard/check.rs:219-249`) ; ajouter le pendant timeline `LiveScene` dans `retention_audit.rs`. |
| Sécurité flash WCAG 2.3.1 (`> 3 Hz`) | **Ajusté / Scindé** | v1 : stroboscope CSS/GSAP dans `dom-pre-render-audit.mjs` (15 fps luminance). v2 : `ffmpeg signalstats` plein flux sur B-roll/IA externes. |
| `allowHumanOverrideWarnings: true` | **Ajusté (sécurité)** | Corriger la fuite `motion_craft.rs:1508` : transmettre `overriddenElementIds` dans `job.json` pour n'exempter que les éléments réellement retouchés par l'humain (ou `from_studio_ui == true`). |
| Règle 90/10 dans `local_chat/runner.rs` | **Accepté** | `+~290` o (`runner.rs` à `~51,3 KiB` << `200 KiB`). |
| Tickets `skill_proposal` dans `Capability Lab` / `Skills Hub` | **Ajusté** | Nouvelle table `capability_skill_proposals` (`capability_lab/skill_proposals.rs`) + onglet 1-clic `SkillsProposalsTab.svelte` dans `SkillsHubScreen.svelte` + pastille lien dans `HomeCapabilityLabPanel.svelte`. |
| 7 capacités GPU R&D dans `Capability Lab` | **Accepté** | P0–P2 en `capability_software_gaps`, P3 (3D Gaussian Splatting) dans `capability_tech_watch`. |

#### Découpage d'exécution recommandé (ordre inversé `M1-A → M3-v1 → M2 → M4+M1-B`)

| Ordre | Lot | Priorité | Périmètre exact | Pourquoi cet ordre |
|---|---|---|---|---|
| **1** | **Lot `M1-A`** | **P0** | Skill maître `motion_craft_grammar.{json,md}` (`<= 4 800` o) + frontière orthogonale avec `visual_production_director` / `motion-design` + `#[serde(skip)]` `use_when_text`/`not_when_text` dans `catalog_scripts.rs`/`search.rs` + boost `step.phase` dans `resolve.rs` + injection `skill_resolver.rs` + tests `41→42`/`47→48`. | Gain immédiat pour tous les agents, risque minimal, zéro migration SQLite. |
| **2** | **Lot `M3-v1`** | **P0** | `editing_studio/motion_craft_audit.rs` (pré-filtre statique + transmission `designTokens` & `overriddenElementIds` dans `job.json`) + `resources/motion-runtimes/dom-pre-render-audit.mjs` (APCA calibré, zones sûres avec exemptions, typo, CPS, anti-slop, ratio espace négatif DOM, *Living Hold*, sonde aller-retour DOM + WebGL conditionnelle, flash CSS 15 fps) + anti-monotonie timeline dans `retention_audit.rs` + note de statut sur l'orphelin `native_motion_scene.rs`. *(FFmpeg `signalstats` plein flux B-roll/IA différé en `M3-v2`).* | Doit tourner **avant** M2 pour que les 7 nouveaux presets `mcp.*` soient automatiquement audités et certifiés dès leur écriture. |
| **3** | **Lot `M2`** | **P1** | `editing_studio/motion_craft_presets.rs` + `resources/motion-runtimes/presets/` (7 presets `mcp.*` compilant vers `CustomHtml` typé, `MotionCraftComponentId` figé à 9) + cartes `< 350` o dans `catalog_live_scenes.rs` + purge des **20** `"hyperframes"` dans `visual-formats-catalog.v1.json`. | Zéro bloat dans `motion_craft.rs`, validation immédiate par le filet `M3-v1`. |
| **4** | **Lot `M4 + M1-B`** | **P2** | Clause 90/10 dans `local_chat/runner.rs` (`+~290` o) + table `capability_skill_proposals` (`capability_lab/skill_proposals.rs`) + `SkillsProposalsTab.svelte` + pastille dans `HomeCapabilityLabPanel.svelte` + `agent_runtime/skill_telemetry.rs` (3 signaux, bonus bayésien `+15 %`, détecteur Jaccard intra-routeur) + versement des 7 tickets R&D GPU (`software_gaps` P0–P2, `tech_watch` P3). | Boucle d'amélioration continue complète une fois les fondations (grammaire, garde-fous, recettes) solides. |
