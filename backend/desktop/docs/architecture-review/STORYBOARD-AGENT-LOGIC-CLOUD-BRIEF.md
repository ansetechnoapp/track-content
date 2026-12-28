# Brief d'Architecture Cloud → Agent Local — Intégration du Storyboard au Cœur de la Logique Agent

- **Date :** 2026-12-28
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `c874eddc` (arbre propre, juste après la clôture des Lots 0 → 4 Storyboard : `9df70c6a` et `c874eddc`)
- **Mode demandé à l'agent local :** **LECTURE SEULE + RÉFLEXION CRITIQUE** (aucune modification de code source, aucun build Cargo/pnpm, aucun test exécuté, aucun commit Git — seul fichier à créer : `backend/desktop/docs/architecture-review/STORYBOARD-AGENT-LOGIC-LOCAL-OPINION.md`).

---

## 0. Contexte et objectif de cette consultation

La brique technique et visuelle du **Storyboard Natif Agent-First** vient d'être livrée et validée dans les **Lots 0 → 4** (`backend/desktop/docs/storyboard-evolution/MASTER-PLAN.md` et `STORYBOARD-LOTS-0-TO-4-REPORT.md`) :
- moteur SSOT sur `ScriptVisualDocument` (`backend/desktop/src/editing_studio/storyboard/`),
- 13 sous-commandes CLI (`backend/desktop/src/agent_cli/editing_studio/storyboard.rs`),
- catalogue SSOT `agent_registry` (`backend/desktop/src/agent_registry/catalog_cli_storyboard.rs`),
- 19 RPC UI v2 (`backend/desktop/src/ui_bridge/studio_storyboard.rs`),
- interface 3 distances Film · Acte · Plan + Animatique + Avant/Après + interrupteur `pauseAfterStoryboard` (`frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte`, `VisualsStoryboardAnimatic.svelte`).

**Cependant, un outil présent dans le logiciel n'est pas encore intégré dans la logique mentale et mécanique des agents.** L'utilisateur tient absolument à ce que le Storyboard occupe une **place centrale et incontournable** dans le processus de création d'une vidéo par un agent (notamment pour les petits modèles qui suivent strictement le plan compilé, les skills injectés et les `autoChecks` bloquants).

Avant de décider de l'architecture cible et d'écrire les spécifications d'implémentation, l'utilisateur demande **ton avis local indépendant, honnête et fondé sur le code réel**. Tu as plein mandat pour **contredire, nuancer ou corriger** toute hypothèse du Cloud avec preuves fichier/ligne à l'appui.

---

## 1. Constats vérifiés côté Cloud sur `main @ c874eddc`

Voici les 6 angles morts identifiés par inspection directe du dépôt :

| Couche de la logique agent | Fichiers inspectés | Constat factuel sur `c874eddc` |
| :--- | :--- | :--- |
| **1. Skills globaux & guides visuels** | `backend/desktop/resources/editing-studio/` (`visual-skills/script_to_video_pipeline.md`, `visual-skills/visual_production_director.md`, `workflow-skills/ypp_retention_anti_slop_audit.md`) | **0 occurrence de `storyboard` dans l'ensemble de `resources/editing-studio/`.** Les skills visuels ne mentionnent ni le storyboard, ni `upsert-plans`, ni `render-sheet`, ni `audit-mark`, ni `animatic`, ni `drift`. |
| **2. Routage Just-in-Time & export skills** | `backend/desktop/src/agent_registry/resolve.rs`, `backend/desktop/src/editing_studio/skills_export.rs` | **0 occurrence de `storyboard`.** Un agent qui résout une intention visuelle ou charge ses skills exportés n'est pas guidé vers le storyboard. |
| **3. Vérificateur bloquant du Planificateur** | `backend/desktop/src/active_planner/verifier.rs`, `verifier/quality.rs`, `review_policy.rs` | **0 `autoCheck` Storyboard.** Seul `pause_after_storyboard` (défaut `false`) est raccordé à l'étape `09 · visual_shot_list`. En mode par défaut, un agent peut franchir l'étape 09 **sans aucun plan storyboardé, sans planche-contact PNG ni `audit-mark`**. |
| **4. Gabarit de plan compilé (19 étapes)** | `backend/desktop/src/niche_forge/compiler.rs` | Le Storyboard n'apparaît pas comme un jalon explicite (ni séparation **Porte A intention avant sourcing** / **Porte B illustré avant montage** comme esquissé dans `docs/architecture-review/STORYBOARD-WORKFLOW-LOCAL-OPINION.md`). L'étape `09 · visual_shot_list` ne liste que 3 commandes (`check`, `render-sheet`, `require-approved`) et omet `upsert-plans`, `audit-mark`, `present`, `events`, `claim-next`, `submit`, `animatic`, `drift`. |
| **5. Contrôleur déterministe Storyboard** | `backend/desktop/src/editing_studio/storyboard/check.rs` | `evaluate_storyboard` retourne `passed: true` quand le storyboard est **vide** (`STORYBOARD_EMPTY` est un `warning`), et ne contrôle ni la fraîcheur d'un `audit-mark` (`agent_audited`) aligné sur la révision courante, ni la couverture du Hook 0–30 s, ni les remarques humaines ouvertes, ni l'état `hesitant`. |
| **6. Transfert vers la timeline & contournements** | `backend/desktop/src/editing_studio/script_visuals_transfer.rs` | `WORKING_CARD_BLOCKED` est bien bloqué à l'import/transfert, mais le transfert ne consulte pas l'état global du Storyboard (pas de vérification `pause_after_storyboard`, `audit-mark`, remarques ouvertes), et un agent peut encore poser des clips directement via `timeline edit` / `motion craft`. |

---

## 2. Les 7 Questions & Problèmes à Arbitrer (Avis Local Attendu)

Inspecte librement les fichiers réels cités (ainsi que `active_planner/mission.rs`, `active_planner/skill_resolver.rs`, `creators_radar/reference_pack.rs`, `autopilot/store_decisions.rs`, `editing_studio/storyboard/{mod,store,sheet,check}.rs`, `frontend/desktop-ui/src/components/planner/PlannerReviewPolicyBar.svelte` et les règles `memory/agents/` si présentes) et réponds franchement à ces 7 questions :

### Question 1 — Place du Storyboard dans le Plan Compilé (`niche_forge/compiler.rs` & `active_planner`)
- Entre ces deux architectures, laquelle est la meilleure à long terme dans notre code réel ?
  - **Option A (Enrichissement de l'étape 09 existante) :** garder 19 étapes inchangées, renommer/clarifier l'étape 09 autour du Storyboard et ajouter les `autoChecks` + commandes manquantes (risque : l'étape 09 arrive *avant* l'étape 10 `broll_and_archive_sourcing`, donc comment contrôler à la fois le storyboard d'intention avant sourcing et le storyboard illustré après sourcing ?).
  - **Option B (Deux portes explicites — Porte A + Porte B) :**
    - **Porte A (Storyboard d'intention)** juste après la voix + `auto-beats` et **avant** le sourcing / quota IA (valide actes, plans, intentions, foyers, matières, rythme à 0 coût) ;
    - **Porte B (Storyboard illustré & auto-audité)** après le sourcing (étape 10/11) et **avant** `transfer-all` / Hook 0–30 s / montage 30 fps (composites A-roll/B-roll, planches-contacts 4×3, `audit-mark`, 0 `is_working_card`, pause humaine optionnelle).
- Quel est l'impact exact sur les tests existants (`niche_forge`, `active_planner`, `channel_plan`, `review_policy`, UI `PlannerCanvas`) et sur les niches/projets déjà stockés en SQLite ?

### Question 2 — Nouveaux `autoChecks` Bloquants (`active_planner/verifier.rs` & `storyboard/check.rs`)
- Quels contrôles déterministes doivent devenir **réellement bloquants** même en mode `Auto continu` (`pause_after_storyboard == false`) ?
  - Exemples à évaluer :
    1. Interdire `passed: true` sur un storyboard vide (ou couverture voix < seuil).
    2. Exiger un rendu réel de planches-contacts PNG (`render-sheet`) + un `audit-mark` frais correspondant à la révision/empreinte courante du storyboard (empêcher un agent d'appeler `audit-mark` à l'aveugle sans avoir généré les planches).
    3. Bloquer `is_working_card > 0` et `missing_license > 0` avant transfert / sur le Hook 0–30 s.
    4. Bloquer si des commentaires humains Storyboard restent `pending` / `in_progress` ou si `hesitant_count > 0` non arbitré.
- Quels nouveaux `AUTO_CHECK_KINDS` précis recommandes-tu (noms, opérateurs, compatibilité avec les schémas JSON v1 et les tests `verifier.rs`) ? Et faut-il exempter automatiquement certains formats (ex. `quiz`, templates purs) ?

### Question 3 — Durcissement du Transfert & Prévention des Contournements (`script_visuals_transfer.rs`, `timeline`, `motion_craft`)
- Faut-il brancher un garde-fou Storyboard directement dans `script_visuals_transfer.rs` (en plus de `WORKING_CARD_BLOCKED`) — par exemple vérifier `pause_after_storyboard` / `require-approved` et l'absence de remarques ouvertes bloquantes ?
- Comment empêcher un agent distrait de contourner le Storyboard en montant directement via `timeline edit` ou `motion craft` **sans** casser les retouches manuelles humaines, les tests unitaires existants ni les projets sans storyboard (quiz, tests rapides) ?

### Question 4 — Stratégie Skills, Routage `resolve.rs` & Budget `<= 6 000 octets`
- Vaut-il mieux :
  - **Créer un nouveau skill global dédié** (ex. `storyboard_director` dans `resources/editing-studio/visual-skills/`) ET raccorder `visual_production_director.md` + `script_to_video_pipeline.md`, **OU**
  - **Intégrer le protocole Storyboard directement dans les skills existants** pour éviter l'inflation de skills ?
- Comment câbler le Storyboard dans :
  1. `active_planner/skill_resolver.rs` & `mission.rs` (pour que `active-planner next` reste strictement `<= 6 000 octets` tout en rendant le storyboard impossible à rater),
  2. `agent_registry/resolve.rs` (colis Just-in-Time `<= 4 Ko` sur les intentions visuelles/storyboard/animatique),
  3. `editing_studio/skills_export.rs` (sans réintroduire d'inflation permanente dans `.agents/skills/`).

### Question 5 — Protocole Exécutable du « Triple Auto-Audit Visuel » & Lien Lookbook / Drift
- Comment formuler un protocole **concret, court et exécutable même par un petit modèle** avant `audit-mark` :
  1. **Test Muet** sur les planches-contacts PNG 4×3 (`render-sheet`),
  2. **Courbe de rythme / anti-monotonie** (au-delà de 3 formats identiques consécutifs),
  3. **Calibrage sur le Lookbook des 3 vidéos de référence** de la niche (`creators_radar/reference_pack.rs`),
  4. **Suivi du `storyboard drift`** pendant/après le montage (quand doit-il être lancé par l'agent et que doit-il faire si une dérive involontaire apparaît vs une retouche humaine volontaire) ?
- Est-ce que `storyboard/sheet.rs` rend déjà des planches-contacts suffisamment lisibles pour un agent multimodal (résolution, texte, badges d'intention/durée, composites A-roll/B-roll), ou y a-t-il une amélioration ponctuelle nécessaire ?

### Question 6 — Politique de Pause Humaine, Animatique & Boîte de Décisions (`autopilot`)
- Les Lots 0→4 ont verrouillé `pause_after_storyboard: false` par défaut avec l'interrupteur permanent `[ ⚡ Auto continu | ✋ Pause après storyboard ]`.
- Avec le recul, faut-il :
  - garder ce booléen binaire (`false` par défaut), **OU**
  - introduire un mode intermédiaire (ex. `off | hook_only | full_board`, ou auto-pause uniquement si `hesitant_count > 0` / échec d'auto-audit) ?
- Quand `pause_after_storyboard` bloque l'agent, comment connecter proprement `storyboard present` + **Boîte de Décisions** (`autopilot/store_decisions.rs`) + **Animatique** (`VisualsStoryboardAnimatic.svelte`) afin que l'utilisateur clique une carte et tombe directement sur la lecture Animatique de l'acte concerné ?

### Question 7 — Plan Pragmatique, Risques de Régression & Anti-Priorités
- Propose un **découpage ordonné en lots courts (S/M/L)** avec les fichiers exacts à toucher, les risques de régression à surveiller (migrations SQLite sans toucher `storage/mod.rs`, seuils de taille Rust `<= 200 Ko` / UI v2 `<= 45 Ko`, tests existants de `niche_forge` et `active_planner`), et **2 choses à NE PAS faire** (risque d'over-engineering ou de friction inutile).
- Décris le **test de preuve réel** (sur un projet existant ou test E2E Rust) qui prouvera objectivement qu'un agent ne peut plus « oublier » le Storyboard.

---

## 3. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Écris ton rapport dans :
`backend/desktop/docs/architecture-review/STORYBOARD-AGENT-LOGIC-LOCAL-OPINION.md`

Contraintes de format :
- **Taille cible :** entre **8 Ko et 24 Ko** (dense, chirurgical, zéro remplissage).
- **Preuves factuelles obligatoires :** cite les chemins exacts, fonctions/structs/constantes et numéros de lignes vérifiés dans le dépôt ; distingue explicitement `[lu]` (vérifié dans le code) et `[déduit]`.
- **Structure attendue :**
  1. `## 0. Verdict global franc (Accord / Désaccord / Angles morts du Cloud)`
  2. `## 1. Arbitrage Plan Compilé : Étape 09 enrichie vs Porte A + Porte B`
  3. `## 2. AutoChecks bloquants & durcissement de storyboard/check.rs`
  4. `## 3. Transfert timeline & prévention des contournements`
  5. `## 4. Skills, routage resolve.rs, skills_export.rs & budget <= 6 000 o`
  6. `## 5. Triple Auto-Audit Visuel, planches-contacts, Lookbook & Drift`
  7. `## 6. Politique de pause humaine, Animatique & Boîte de Décisions`
  8. `## 7. Tableau décisionnel (choix à trancher par l'utilisateur) & Plan par lots + 2 Anti-priorités`
- **Interdictions strictes :** lecture seule absolue sur tout le code, 0 modification de fichier existant, 0 build/test Cargo/pnpm, 0 commit Git.
