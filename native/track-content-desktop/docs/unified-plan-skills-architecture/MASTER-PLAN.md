# Plan Directeur v2 — Architecture Unifiée Plans Vivants & Skills en Cascade (3 Niveaux × 2 Axes)

Date : 2026-12-13  
Statut global : **CLÔTURÉ — 4/4 Lots VALIDÉS (R1, R2, R3 & R4 · `Invoke-MaintenanceGate.ps1 -Jobs 2` 6/6 PASS `FAIL: 0, WARN: 0` · 1 477 + 1 477 + 7 tests PASS · 0 warning Clippy · 0 erreur `svelte-check` · 93 assets `dist/` reconstruits · 53 commandes CLI ↔ RPC SSOT)**  
Socle de départ : Lots N1–N4 & F1–F4 (`git HEAD 43499b07`, 1 442 tests PASS) → Clôture R1–R4 (+35 tests nets, 1 477 tests binaires + 7 tests d'intégration PASS).

---

## 1. Enseignements du Marché (2025–2026) & Positionnement Architectural

L'architecture livrée synthétise les standards éprouvés des leaders du marché sur 3 verticales et les adapte à un **Studio de montage vidéo Agent-First local** :

1. **Divulgation Progressive & Hiérarchie de Règles (Anthropic Agent Skills / AAIF & Cursor `.mdc`) :**
   - Ne jamais injecter tous les skills dans le contexte d'un agent : charger un **condensé de métadonnées** (Global), les **instructions ciblées de l'étape active** (Chaîne) et les **surcharges contextuelles** (Projet).
   - En cas de conflit, **le plus spécifique gagne toujours** de façon déterministe :
     `Décision Humaine ◆ > Étape > Phase > Projet > Chaîne (Niche) > Outil Global Studio`.
   - **Loi de fiabilité :** *une règle sans contrôle déterministe n'est qu'un conseil*. Chaque Skill de Track Content porte des **`autoChecks` exécutables en Rust** évalués sur la vraie `Composition` SQLite, le disque et `AutopilotStore`.
2. **Séparation Pipeline Éditorial vs Gabarit vs Plan d'Épisode (Storyflow / Notion Creator OS / StudioBinder) :**
   - Un **Plan Éditorial de Chaîne** gère les piliers/séries et la file des futurs sujets (avec promesse, angle et concept de miniature *avant* lancement).
   - Un **Gabarit de Fabrication de Chaîne** (`niche_plan_templates`) est le moule reproductible en 18+ étapes d'un épisode de cette niche.
   - Un **Plan Projet Vidéo** (`active_plans` + `active_plan_steps`) est l'instance vivante d'un montage spécifique.
3. **Montage Itératif & Boucles de Révision (Frame.io & Claude Code `/plan` + `/rewind`) :**
   - Après le script ou la voix, on **affine** les étapes de visuels et de montage à venir (`update-step`) ; après un audit ou un retour humain ◆, on **rouvre** une étape déjà cochée pour l'améliorer (`reopen-step`) sans jamais effacer l'historique des reçus ; on insère des sous-étapes sur mesure (`insert-step`).
4. **Human-in-the-Loop (HITL) vs Human-on-the-Loop (HOTL) :**
   - **HITL bloquant (◆)** uniquement aux 4 jalons créatifs à fort levier (angle, revue de segments, miniature, livraison finale).
   - **HOTL temps réel** sur les étapes techniques : l'agent avance vite sous contrôle Rust, l'humain supervise sur la Toile/Sidebar et peut intervenir ou rouvrir une étape à tout instant.
5. **Double Boucle d'Apprentissage Ascendante (`Projet → Chaîne`) :**
   - **Skills :** une règle ou un réglage découvert sur un projet (ou issu d'une décision humaine ◆) est promu dans `niche_skills` (`project-skills promote`).
   - **Plans :** une étape ajoutée ou affinée pendant un montage est promue dans `niche_plan_templates` (`promote-step`) pour améliorer automatiquement toutes les futures vidéos de la chaîne.

---

## 2. Modèle Canonique : 3 Niveaux × 2 Axes (Symétrie Totale, Zéro Doublon)

| Niveau (Portée SQLite) | Axe **PLAN** *(Quoi faire, dans quel ordre & comment l'améliorer)* | Axe **SKILL** *(Comment bien le faire : règles, paramètres, commandes, checks)* | Boucle d'évolution |
| :--- | :--- | :--- | :--- |
| **0. Logiciel** *(Global)* | **Recettes de secours** (`recipes/*.json`) : presets de démarrage dans `ProductionScreen` pour une chaîne vierge. | **25 Skills Outils Globaux** (`skill_catalog.rs`, 4 sections Studio) : mécanique pure des outils (coupe, B-roll, LUFS, archives, motion). | Stable, indépendant de toute niche. |
| **1. Chaîne / Niche** (`channel_id`) | **A. Plan Éditorial de Chaîne** (`channel_pillars` + `channel_plan_items`) : séries/piliers, file des futurs sujets vidéo, outliers sources, statuts `idea → published`.<br>**B. Gabarit de Fabrication** (`niche_plan_templates`) : squelette 18+ étapes types versionné. | **Skills Niveau Chaîne** (`niche_skills`) : signature permanente de la niche (hook, pacing, World, LUFS, miniature), héritant de 0 à 4 **Skills Outils Globaux** (`extendsGlobalSkills`). Auto-synchronisés avec `ChannelDna`. | S'enrichit via Forge multi-créateurs **et** via promotions depuis les projets réussis (`promote-step` / `promote-skill`). |
| **2. Projet Vidéo** (`project_id`) | **Plan Projet Vivant** (`active_plans` + `active_plan_steps` + `active_plan_receipts`) : instancié du Gabarit, contextualisé au sujet, **améliorable pendant tout le montage** via `insert-step`, `update-step`, `reopen-step`, `skip`, `promote-step`. | **Skills Niveau Projet** (`project_skills`) : surcouche ciblée (`project`, `phase` ou `step`) pour le brief du sujet, les overrides d'épisode et les consignes humaines ◆ capturées. Résolu en `EffectiveStepSkill <= 6 000 o`. | Vit et itère pendant la vidéo ; les meilleures trouvailles montent au Niveau 1. |

### Clôture des 5 dettes de l'existant (5/5 résolues)
1. **Identité unique (Résolu R1 & R3) :** `niche_style_profiles` projette automatiquement `workspace_channels.channel_dna` sur chaque `save_style`, `upsert_skill`, `delete_skill`, et l'UI affiche le badge `ADN auto-synchronisé`.
2. **Fin du verrou rigide `step_already_final` (Résolu R1 & R3) :** `update-step` affine les étapes à venir, `reopen-step` rouvre proprement une étape terminée en conservant tous ses reçus et en pilotant le retour `ready_to_publish ↔ in_production`.
3. **Unification des 2 catalogues de Skills (Résolu R1 & R3) :** `niche_skills.extends_global_skills` relie les 25 skills globaux Studio aux Niche Skills, `skill_resolver.rs` compile la cascade complète en un seul bloc plat borné `<= 6 000` octets, et l'Inspecteur affiche la provenance colorée `G / C / P / ◆`.
4. **Rôles nets `active_planner` vs `autopilot` (Résolu R1, R3 & R4) :** `active_planner` est l'unique moteur du Plan Projet vivant ; `autopilot` est la boîte `GOUVERNANCE · DÉCISIONS ◆` avec capture directe vers `project_skills` et accès 1-clic vers `Plan Projet`.
5. **Recettes `src/planner.rs` (Résolu R2 & R4) :** repositionnées en `PRESETS DE DÉMARRAGE · RECETTES DE SECOURS` dans `ProductionScreen` avec bandeau passerelle 1-clic vers `Plan Chaîne` et `Plan Projet`, et pont 1-clic `+ Plan Chaîne` depuis `CreatorsRadarView`.

---

## 3. Bilan Final des 4 Lots (R1 → R4 — 4/4 Validés & Clôturés)

| Lot | Nom | Périmètre & Preuves de Validation | Statut |
| :--- | :--- | :--- | :--- |
| **Lot R1** | **Socle Skills 3 Niveaux + Plan Projet Vivant + Auto-Sync ADN (Rust / CLI / RPC / SSOT)** | Pont lecture seule `skill_catalog::find_global_skill_hint`, `extends_global_skills` + migration douce SQLite sur `niche_skills`, auto-sync `Style/Skills → ChannelDna`, `NicheForgeStore::upsert_template_step`, table `project_skills` (`project_skills.rs`), résolveur déterministe (`skill_resolver.rs`) intégré à `mission.rs` (`<= 6 000 o`) et `complete_step`, module **Plan Projet Vivant** (`plan_evolution.rs` : `update_step`, `reopen_step`, `promote_step_to_template`), pont sans cycle `autopilot resolve → project_skill`, **8 CLI ↔ 8 RPC ↔ 8 SSOT** (10 → 18 commandes), **5 schémas JSON v1**, **15 tests hors-ligne** + 5/5 correctifs post-audit vérifiés. | **Validé (`LOT-R1-REPORT.md` + `LOT-R1-AUDIT.md`)** |
| **Lot R2** | **Plan Niveau Chaîne (`src/channel_plan/`) & Lancement Atomique `launch`** | Tables `channel_pillars` & `channel_plan_items`, CRUD complet + réordonnancement + pont `CreatorsRadar` (`from-video`) + synthèse `software_gaps`, transaction atomique `channel-plan launch <item_id>` (création/liaison projet + init `active_plan` contextualisé + injection `project_skill` `topic_seed`), retour auto fin de plan projet → `ready_to_publish` (et réouverture → `in_production`), **13 CLI ↔ 13 RPC ↔ 13 SSOT**, **4 schémas JSON v1**, **12 tests hors-ligne** + 5/5 correctifs post-audit vérifiés. | **Validé (`LOT-R2-REPORT.md` + `LOT-R2-AUDIT.md`)** |
| **Lot R3** | **Cockpit UI v2 3 Modes (`Plan Chaîne | Forge & Skills | Plan Projet`) + 2 micro-finitions R2** | Étape 0 (2 micro-durcissements R2 : `params = null` dans `ui_bridge/channel_plan.rs` + `"app.refresh_requested"` dans `agent_cli/channel_plan.rs`), store `channelPlan.svelte.ts`, vue `PlannerChannelPlanView.svelte` + `planner-channel-plan.css`, bascule 3 modes dans `PlannerCanvasScreen.svelte`, `PlannerNicheForgeView.svelte` clarifié (badges `extendsGlobalSkills`, badge `ADN auto-synchronisé`), `PlannerCanvasStage` / `PlannerStepCard` / `PlannerNodeInspector` enrichis (Skill Effectif `G/C/P/H`, journal révisions, actions 1-clic *Rouvrir* / *Promouvoir Étape* / *Promouvoir Skill*), `SidebarActivePlanTracker` et option `saveAsProjectSkill` dans `WorkPanelDecisionQueue`. 0 `<form>`, 0 couleur hex codée en dur, 100 % `tokens.css`, `< 45 Ko`, + 5/5 correctifs post-audit vérifiés. | **Validé (`LOT-R3-REPORT.md` + `LOT-R3-AUDIT.md`)** |
| **Lot R4** | **Dédoublonnage des anciens plans, E2E multi-épisodes & Porte Qualité 6/6** | Passerelle `channelPlan.createItemFromVideo` + bouton 1-clic `+ Plan Chaîne` dans `CreatorsRadarView`, repositionnement `ProductionScreen` en `PRESETS DE DÉMARRAGE · RECETTES DE SECOURS` + bandeau Cockpit unifié, clarification `GOUVERNANCE · DÉCISIONS ◆` + lien `Plan Projet` dans `WorkPanelDecisionQueue`, suite E2E hors-ligne multi-épisodes (`src/channel_plan/e2e_multi_episode_tests.rs`, 20 792 o : boucle complète Forge → Plan Chaîne 2 sujets → Launch #1 → `update_step`/`insert_step`/Décision ◆ → Petit Agent `<= 6 000 o` → `ready_to_publish` → `reopen_step` → Promotions Skill & Étape → Launch #2 héritant des 19 étapes & règle Chaîne sans fuite inter-projets + contrat SSOT 53 commandes CLI ↔ RPC), clôture **`Invoke-MaintenanceGate.ps1 -Jobs 2` (sans `-SkipTests`) 6/6 PASS (`FAIL: 0, WARN: 0` · 1 477 + 1 477 + 7 tests PASS · 0 warning Clippy · 0 erreur `svelte-check`)**. | **Validé & Clôturé (`LOT-R4-REPORT.md` — 2026-12-13)** |

---

## 4. Garde-fous Techniques Vérifiés en Clôture (Tous Lots R1–R4)

1. **10 fichiers protégés strictement intacts (0 octet modifié) :** `Cargo.toml` (3 346 o), `Cargo.lock`, `package.json` (466 o), `pnpm-lock.yaml`, `src/storage.rs` (203 436 o), `src/active_planner/tests.rs` (30 874 o), `studio.svelte.ts` (44 995 o), `state.svelte.ts` (31 917 o), `StudioPreviewStage.svelte` (44 176 o) et `scripts/bridge-watch.ps1`.
2. **100 % API-First / Agent-First :** parité 1:1 stricte sur les **53 commandes** du socle unifié (`12` `niche_forge` + `13` `channel_plan` + `18` `active_planner` + `10` `autopilot`), tous les schémas JSON v1 indexés et validés.
3. **Budget Petit Agent vérifié E2E :** tous les `MissionPacket` sérialisés restent **strictement `<= 6 000` octets** sur l'ensemble des 2 épisodes consécutifs.
4. **Budget de modularité & qualité statique :** **0 fichier Rust > 200 Ko** (`204 800` o), **0 fichier UI v2 > 45 Ko** (`46 080` o), **0 `#[allow(dead_code)]`**, **0 warning Clippy (`-D warnings`)**, **0 erreur `svelte-check`**, **0 `<form>`** et **0 couleur hexadécimale codée en dur** dans `components/planner/*`, `SidebarActivePlanTracker.svelte` et `styles/planner-*.css`.
