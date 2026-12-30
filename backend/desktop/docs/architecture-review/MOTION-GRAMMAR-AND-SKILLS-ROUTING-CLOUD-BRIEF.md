# Cloud Brief — Grammaire Motion Design 30 fps, Routage Anti-Shadowing & Initiative Créative des Agents (90/10)

- **Date :** 2026-12-30
- **Socle vérifié :** `main @ 1dd5afee` (`snapshotSha256: 4ad83b0f588be84fe9f5407d322cb07b1fc728f0ab24679ce412281f719810e7`, Lots A–D clos, 2 741 tests Rust verts, 6/6 Gate PASS)
- **Statut :** Demande d'avis critique indépendant en **LECTURE SEULE STRICTE** à l'agent local avant verrouillage des lots d'implémentation.
- **Objectif :** Transformer simultanément les résultats du Deep Research *Grammaire & Archétypes Motion Design* et notre audit du routage des skills en une architecture **légère, anti-Skill Shadowing, vérifiable par code et non bridante** pour tous les agents (Claude, Codex, Antigravity, petits modèles rapides).

---

## 1. Synthèse des Décisions Déjà Tranchées (Hors Débat)

1. **Google Colab MCP & Kaggle.com exclus du binaire Desktop :**
   - `colab-mcp` / `uvx` reste hors binaire (règles dépôt Windows + `tab_suspender.rs` + lenteur T4 ; seul le contrat fichier Drive externe L3 reste en option future).
   - `kaggle.com` est écarté de toute production (CGU non commerciales incompatibles avec la monétisation YouTube AdSense/YPP).
2. **Séparation stricte « 1 Skill Maître + Recettes Paramétrables + Garde-fous Code + Tickets Moteur » :**
   - Interdiction de créer 15 ou 30 nouveaux skills motion individuels (effet empirique *Skill Shadowing* : −21 pts de réussite dont −14 pts de mauvaise sélection).
   - Plafond cible du catalogue global : **≤ 45–50 Skills Globaux** et **≤ 8–10 skills par routeur** dans `skills_export.rs` (6 routeurs permanents `tc-domain-*`).

---

## 2. Architecture Proposée en 4 Lots (à contre-auditer sur le code vivant)

### Lot M1 — 1 Skill Maître Universel (`motion_craft_grammar`) & Routage Anti-Shadowing (`agent_registry`)

**Problèmes vérifiés dans le code actuel (`1dd5afee`) :**
- `backend/desktop/src/agent_registry/catalog_scripts.rs` (lignes 360–406) n'indexe que `["skill", section_slug, skill.id, skill.category_fr]` dans `keywords` et `summary_fr` dans `summary`. Les champs `use_when_fr`, `intent_fr` et `not_when_fr` ne sont ni indexés ni utilisés pour pénaliser un faux positif.
- `backend/desktop/src/agent_registry/resolve.rs` charge `resolution.step` (ligne 96) mais `skill_references()` (ligne 211) n'exploite pas `step.phase` pour prioriser les skills de la phase active dans la limite stricte `MAX_RESPONSE_BYTES = 4_096`.
- Aucune télémétrie ne mesure l'utilité réelle des skills ni ne détecte le chevauchement de descriptions dans un même routeur (`skills_export.rs`).

**Proposition Lot M1 :**
1. **Ajouter 1 seul Skill Global maître (`motion_craft_grammar`, section `text_motion`, ≤ 4 800 octets)** dans `backend/desktop/resources/editing-studio/skills/motion_craft_grammar.{json,md}` + `text_motion_templates.rs` + routeur `tc-domain-live-scene-and-motion` (`skills_export.rs`), condensant les 6 blocs du Deep Research :
   - Contrat d'architecture (LiveScene 30 fps plein cadre vs clips natifs transparents sur B-roll, 1 ADN de marque par chaîne).
   - Table d'easings GSAP 3.14.2 (`power2.out`, `power3.out`, `power4.out`, `expo.out`, `back.out(1.2)`, `power2.inOut`, `expo.inOut`, `power2.in`) alignée sur la grille 30 fps (multiples de 33,3 ms), zéro `linear` sur entrées/sorties, zéro `elastic` / `back(>1.4)`.
   - Déterminisme & chorégraphie : unique `gsap.timeline({ paused: true })` dans `window.__timelines`, `immediateRender: false` sur tout `fromTo`/sortie tardive, zéro `rAF`/`Date.now()`/`Math.random()` nu/`repeat: -1`, staggers 67–133 ms (cumul ≤ 600 ms), *Living Hold* continu (+3–6 % scale ou parallaxe Z), mode *stepped* Vox quantifié à **15 fps** exacts (2:1 sur 30 fps).
   - Hiérarchie, APCA & multi-écrans : point focal unique, 35–45 % d'espace négatif, 1 accent actif max (2 en duel A/B), `maxNestedBoxes: 1`, `allowNeonGlow: false`, APCA |Lc| ≥ 75 corps / ≥ 60 UI / ≥ 45 titres, polices 1080p ≥ 48 px corps / ≥ 56 px callout / ≥ 36 px micro-source, `tabular-nums`, marges 5 % + bande basse 110 px, 12–14 CPS max, zéro bandeau sous-titre brûlé en 16:9.
   - Continuité scène N → N+1 (70–80 % cuts francs, match-cut directionnel, conservation d'ancre, zéro sortie vers le vide) & synchro AV (clic −15..0 ms, whoosh BPT onset −100..−167 ms / peak 0 ms, mix −18 à −12 dB, ≤ 2 hits/s, −14 LUFS / −1,5 dBTP).
   - Contrat d'éditabilité humaine (`data-tc-id`, `data-tc-label`, `data-tc-kind`, `data-tc-start`, `data-tc-duration`, wrapper caméra séparé sans `data-tc-id`, préservation `sceneOverrides`).
2. **Routage chirurgical anti-shadowing dans `catalog_scripts.rs` + `search.rs` + `resolve.rs` :**
   - Indexer `use_when_fr` et `intent_fr` dans les tokens de recherche des `Surface::Skill`, et ajouter une pénalité de score lorsqu'un token de la requête correspond à `not_when_fr`.
   - Dans `resolve.rs::skill_references()`, appliquer un boost de phase active (`resolution.step.phase`) et conserver le plafond strict `<= 2` fiches dans le budget `<= 4 096 B`.
3. **Score d'utilité contextuel borné (sans biais « Top usage ») :**
   - Journaliser dans SQLite (`agent_runtime/store.rs` ou table légère dédiée) les consultations de skills + corréler avec les validations `verifier.rs` sans retouche humaine.
   - Appliquer un **bonus plafonné à +15 % max** (simple bris d'égalité, jamais suffisant pour écraser un skill spécialisé exact).
   - Ajouter dans `SkillsHubScreen.svelte` une alerte discrète de santé catalogue : compteur vs plafond (`≤ 50`), skills jamais utilisés, et détecteur de chevauchement lexical (`Jaccard` / tokens communs > seuil) dans un même routeur.

---

### Lot M2 — Alignement des 15 Archétypes Motion sur les Recettes Paramétrables (Zéro Nouveau Skill)

**Constat dans le code vivant (`1dd5afee`) :**
- `motion_craft.rs` dispose déjà de **8 composants structurés + `custom_html`** (`KineticStatHero`, `ProportionalBarDuel`, `WorkflowPipelineFlow`, `UiZoomSpotlight`, `CleanTypoPunch`, `StackedUiCards`, `SplitVerdictMatrix`, `ChapterCardClean`, `CustomHtml`), indexés en **9 cartes courtes** dans `agent_registry/catalog_live_scenes.rs`.
- `visual-formats-catalog.v1.json` (36,4 Ko) couvre déjà une partie des formats (`press_clipping_highlight`, `document_redacted_board`, `parallax_25d_photo`, etc.).

**Proposition Lot M2 (sans alourdir `motion_craft.rs` qui fait déjà 129,4 Ko) :**
- Cartographier proprement les **15 archétypes du Deep Research** sur le duo existant `catalog_live_scenes.rs` + `visual-formats-catalog.v1.json` (en gardant `motion_craft.rs` sous le plafond Gate 2 de 200 Ko) :
  - **8 déjà couverts par composants natifs LiveScene :** `kpi_shock_counter` (`kinetic_stat_hero`), `split_scale_duel` (`proportional_bar_duel` / `split_verdict_matrix`), `live_system_workflow` (`workflow_pipeline_flow`), `ui_terminal_spotlight` (`ui_zoom_spotlight`), `stacked_tilted_cards` (`stacked_ui_cards`), `act_chapter_match_cut` (`chapter_card_clean` / `clean_typo_punch`).
  - **2 déjà couverts par moteurs natifs 2.5D :** `depth_behind_people` (`frame_studio` + ONNX), `redacted_dossier_board` (`frame_studio` / `stage_director`).
  - **5 à exposer en recettes structurées / cartes courtes paramétrables (soit presets `custom_html` réutilisables, soit nouveaux composants modulaires hors `motion_craft.rs`) :** `data_curve_storyteller` (courbe/barres SVG), `bento_ecosystem_focus` (grille Bento focus séquentiel), `editorial_map_route` (carte GeoJSON/SVG + trajet pointillé), `press_clipping_highlight` (coupure presse 2.5D surlignée), `scrolling_chronology_rail` (frise horizontale), `layered_blueprint_xray` (vue éclatée/loupe), `threejs_parametric_stage` (3D Three.js 0.180.0 déterministe avec surcouche DOM `[data-tc-id]`).
- Exposer chaque recette avec son `useWhen`, `notWhen`, paramètres minimaux, micro-cues SFX et `data-tc-id` attendus, interrogeable en **≤ 400 octets/carte** via `agent resolve` / `editing-studio motion craft-catalog`.

---

### Lot M3 — Durcissement des Garde-fous Automatiques Vérifiables par Code

**Constat dans le code vivant (`1dd5afee`) :**
- `crates/tc-studio/src/editing_studio/native_motion_scene.rs::audit_dom_snapshot_json` vérifie aujourd'hui uniquement : `offscreen_text` (bord 0..viewport sans zone sûre), `low_contrast` (WCAG `< 3.0`), `text_collision` (intersection brute) et `dead_zone` (`> 1.0s`).
- `resources/motion-runtimes/studio-motion-craft-render.mjs` exécute le rendu 30 fps et renvoie `exit code 2` si l'audit DOM échoue.
- `retention_audit.rs` vérifie déjà les plans statiques (`max_static_span_sec`), le Hook 0–30 s (`SLIDESHOW_HOOK`), les trous visuels (`>= 0.5s`) et `CAPTIONS_OCCLUDED`.

**Proposition Lot M3 (renforcement pragmatique des 12 garde-fous sans casser la vitesse de rendu) :**
1. **Contraste perceptuel APCA Lc (0.0.98G-4g)** en remplacement/complément du seuil naïf WCAG `3.0` dans `native_motion_scene.rs` / `studio-motion-craft-render.mjs` (bloque le faux positif mode sombre `#94A3B8` sur `#111318`, avertit sur l'halation `|Lc| > 104`).
2. **Zone sûre mobile & YouTube :** vérifier en 1080p les marges 5 % (`x ∈ [96, 1824], y ∈ [54, 970]`, bande basse `110 px`) et le plancher typographique effectif (`< 32 px` bloquant, `40–47 px` avertissement, `≥ 48 px` PASS) + `scrollWidth <= clientWidth`.
3. **Densité texte & CPS effectif (`TEXT_DENSITY_AND_CPS`)** + **Budget chromatique & Anti-Slop (`CHROMATIC_AND_SLOP_BUDGET` : `nestedBoxes <= 1`, `allowNeonGlow: false`, ≤ 1–2 accents saturés)** dans l'audit DOM.
4. **Sonde aller-retour déterministe (`EDITABILITY_AND_SEEK_DETERMINISM`)** dans `studio-motion-craft-render.mjs` : vérifier `seek(t1) → seek(t2) → seek(t1)` avec différence pixel nulle + détection statique de `requestAnimationFrame` / `Date.now()` / `setTimeout` / `Math.random()` nu / `fromTo` tardif sans `immediateRender: false`.
5. **Anti-monotonie & sécurité flash WCAG 2.3.1 :** vérifier `S_max <= 2` plans consécutifs du même format dans `retention_audit.rs` / `verifier.rs` et bloquer toute alternance de luminance `> 3 Hz`.
6. **Préservation stricte des retouches humaines :** conserver `allowHumanOverrideWarnings: true` après modification manuelle dans l'aperçu afin qu'un ajustement souris humain ne soit jamais bloqué à tort.

---

### Lot M4 — Initiative Créative Bornée (90/10), Tickets `skill_proposal` & Backlog R&D Natif (7 capacités)

**Constat dans le code vivant (`1dd5afee`) :**
- `local_chat/runner.rs` (lignes 456–462) impose déjà `agent resolve`, `active-planner next`, les 9 Tops 0 € et `software_gap`, mais ne formule pas la liberté créative bornée (90/10) ni le canal de proposition d'amélioration de skills.
- `capability_lab/mod.rs` + `store.rs` gèrent `ReferenceBlueprintRecord`, `CapabilityBenchmarkRecord`, `SoftwareGapRecord` et `TechWatchRecord`, mais n'ont pas encore de table/flux dédié `skill_proposal` distinct des bugs/manques moteur `software_gap`.

**Proposition Lot M4 :**
1. **Règle 90 / 10 dans le préambule `local_chat/runner.rs` :**
   - 90 % sur rails (skills + recettes + garde-fous).
   - 10 % d'initiative créative autorisée sur les moments forts (*Hook*, révélation, climax) via `mc.custom_html` (GSAP 3.14.2 / Three.js 0.180.0 + `[data-tc-id]`) soumis aux mêmes audits bloquants ; si validé par l'humain, promouvable en `project_skill` (`agent_discovered`) ou `skill_proposal`.
2. **Tickets `skill_proposal` dans `Capability Lab` / `Skills Hub` :**
   - Permettre à un agent (en production ou en veille `Creators Radar` / `Vision Missions` / `Tech Watch`) d'ouvrir un ticket `skill_proposal` (type : `new_technique | upgrade_skill | merge_overlap | new_recipe`, cible, justification, preuve visuelle/timecode, brouillon proposé) **sans jamais modifier silencieusement un skill global**.
   - Validation humaine en 1 clic dans UI v2 (qui applique ou refuse et trace l'historique).
3. **Versement des 7 capacités moteur GPU du Deep Research dans le backlog R&D (`Capability Lab` — `software_gaps`, hors implémentation immédiate) :**
   - **P0 :** Flou de mouvement par vecteur de vitesse (`TileMax`/`NeighborMax` dans `webgl2Compositor.ts`) · Profondeur de champ physique CoC / Bokeh anti-bavure sur masques ONNX.
   - **P1 :** Enveloppement lumineux (*Light Wrap*) + Halation optique · Réfraction *Liquid Glass* GLSL ES 3.00 · Rendu vectoriel GPU Rust Vello (`wgpu`) + Morphing SDF.
   - **P2 :** Suivi planaire 3×3 (*Planar Tracking*) sur B-roll réel.
   - **P3 (Veille) :** 3D Gaussian Splatting léger (ajoutable dans `tech_watch.rs`).

---

## 3. Les 7 Questions Critiques pour l'Agent Local (Contre-Audit Obligatoire)

Avant toute ligne de code, réponds franchement (preuves lignes/tailles à l'appui, avec le droit total de contredire le Cloud) sur ces 7 points :

1. **Architecture des 15 archétypes (Lot M2) :** `backend/desktop/src/editing_studio/motion_craft.rs` fait déjà **129,4 Ko** (plafond Gate 2 : 200 Ko). Faut-il ajouter de nouveaux variants dans `MotionCraftComponentId`, ou plutôt créer un registre de **recettes/presets paramétrables** (fichiers JSON/HTML modulaires ou nouveau module `motion_craft_presets.rs`) générant du `custom_html` typé + cartes dans `catalog_live_scenes.rs` sans grossir `motion_craft.rs` ?
2. **Coût réel & faisabilité des 12 garde-fous (Lot M3) :** Quels contrôles doivent tourner **dans `studio-motion-craft-render.mjs` (CDP)** vs **en Rust (`native_motion_scene.rs` / `retention_audit.rs` / `verifier.rs`)** ? En particulier :
   - La sonde aller-retour pixel `seek(t1) → seek(t2) → seek(t1)` ajoute-t-elle un surcoût négligeable (< 150 ms) ou significatif sur Edge headless ?
   - Le garde-fou #9 (*Subband Entropy / Feature Congestion*) est-il trop lourd/fragile en v1 par rapport à un simple ratio d'espace négatif DOM (couverture des boîtes englobantes) ?
3. **Routage `agent_registry` (Lot M1) :** `resolve.rs` est plafonné à `4 096 B` et `catalog_scripts.rs` reconstruit le registre dynamiquement. Quel est le moyen le plus propre et zéro-régression d'indexer `use_when_fr` / `not_when_fr` et de booster `step.phase` sans casser les tests existants d'`agent_registry/tests.rs` ni ralentir le CLI ?
4. **Télémétrie d'utilité des skills (Lot M1) :** Où stocker proprement les statistiques d'usage/succès des skills sans toucher à `storage/mod.rs` (qui fait déjà 144 Ko) ? Une table légère dans `agent_runtime/store.rs` (déjà à 24 Ko) ou dans `active_planner/store.rs` ?
5. **Tickets `skill_proposal` (Lot M4) :** Faut-il une nouvelle table `capability_skill_proposals` dans `capability_lab/store.rs` (27,2 Ko) ou réutiliser un champ/kind sur `capability_software_gaps` ? Quelle option est la plus claire en UI v2 (`HomeCapabilityLabPanel.svelte` vs `SkillsHubScreen.svelte`) tout en respectant Gate 2 (UI < 45 Ko) ?
6. **Budget de taille `local_chat/runner.rs` & `active-planner next` :** Ajouter la règle 90/10 dans `runner.rs` (actuellement 52,2 Ko) et `motion_craft_grammar` dans `tc-domain-live-scene-and-motion` garde-t-il `active-planner next` strictement `<= 6 000 B` sur tous les tests existants ?
7. **Découpage & priorisation recommandés :** Propose ton tableau décisionnel final (Accepté / Ajusté / Différé / Rejeté) et l'ordre exact d'exécution le plus rentable pour les lots M1 → M4 (y compris si certains garde-fous doivent passer en v2).

---

## 4. Format Attendu du Rapport Local

Écrire la contre-analyse complète dans :
`backend/desktop/docs/architecture-review/MOTION-GRAMMAR-AND-SKILLS-ROUTING-LOCAL-OPINION.md`

Inclure :
- Verdict global en tête (accords + désaccords prouvés par le code),
- Réponses chiffrées aux 7 questions (chemins + lignes + tailles Gate 2),
- Tableau décisionnel final + découpage de lots recommandé.
