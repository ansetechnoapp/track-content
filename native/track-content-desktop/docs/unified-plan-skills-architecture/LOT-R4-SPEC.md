# LOT-R4-SPEC — Dédoublonnage des Anciens Plans (`ProductionScreen` / `CreatorsRadar` / `Autopilot`), Test E2E Multi-Épisodes & Clôture Qualité 6/6 PASS

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-13  
**Plan parent :** `native/track-content-desktop/docs/unified-plan-skills-architecture/MASTER-PLAN.md`  
**Prérequis validés :** Lot R1 (`LOT-R1-REPORT.md` + `LOT-R1-AUDIT.md`), Lot R2 (`LOT-R2-REPORT.md` + `LOT-R2-AUDIT.md`), Lot R3 (`LOT-R3-REPORT.md` + `LOT-R3-AUDIT.md`) — 3/4 lots clôturés.  
**Statut :** Lot final de clôture du Plan Directeur v2 (*Architecture Unifiée Plans Vivants & Skills en Cascade — 3 Niveaux × 2 Axes*).  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R4-REPORT.md`

---

## 0. Inventaire Exact des Fichiers & Garde-fous Stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ)
- `native/track-content-desktop/Cargo.toml` *(3 346 o)*
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` *(466 o)*
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs` *(203 436 o)*
- `native/track-content-desktop/src/active_planner/tests.rs` *(30 874 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(44 995 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(31 917 o)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(44 176 o)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité & Qualité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` octets).
- **0 fichier UI v2 source (`resources/ui-v2/src/`) > 45 Ko** (`46 080` octets).
- Budgets cibles par fichier R4 :
  - `native/track-content-desktop/src/channel_plan/e2e_multi_episode_tests.rs` *(nouveau)* **< 24 000 octets**
  - `native/track-content-desktop/src/channel_plan/mod.rs` **< 13 000 octets** *(actuellement 12 133 o — ajout d'1 seul `#[cfg(test)] mod e2e_multi_episode_tests;`)*
  - `native/track-content-desktop/resources/ui-v2/src/lib/channelPlan.svelte.ts` **< 14 000 octets** *(actuellement 9 378 o)*
  - `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionScreen.svelte` **< 11 000 octets** *(actuellement 7 854 o)*
  - `native/track-content-desktop/resources/ui-v2/src/components/production/CreatorsRadarView.svelte` **< 24 500 octets** *(actuellement 22 200 o)*
  - `native/track-content-desktop/resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` **< 20 000 octets** *(actuellement 18 244 o)*
- **Règles statiques & thèmes :**
  - **0 `#[allow(dead_code)]` ajouté**, **0 warning Clippy (`--bins --tests -- -D warnings`)**, **0 erreur `svelte-check`**, **`dist/index.html` reconstruit via `pnpm build`**.
  - **100 % variables CSS `tokens.css`** dans tous les ajouts UI v2 (0 couleur hex codée en dur, compatibilité Sombre & Clair).
  - **0 `<form>`** dans `SidebarActivePlanTracker.svelte`, `lib/channelPlan.svelte.ts`, `lib/activePlanner.svelte.ts` et tout `components/planner/*`.
  - **Zéro rupture de rétrocompatibilité** sur `src/planner.rs`, `src/ui_bridge/production.rs` et les 3 tests de `production.rs::tests`.

### Nouveaux fichiers à créer (1 seul fichier)
1. `native/track-content-desktop/src/channel_plan/e2e_multi_episode_tests.rs`

### Fichiers existants à modifier (6 fichiers — modifications chirurgicales)
1. `native/track-content-desktop/resources/ui-v2/src/lib/channelPlan.svelte.ts` *(méthode `createItemFromVideo`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/production/CreatorsRadarView.svelte` *(bouton 1-clic `+ Plan Chaîne` sur chaque carte vidéo)*
3. `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionScreen.svelte` *(repositionnement explicite en « Presets de démarrage (Recettes) » + bandeau passerelle 1-clic vers `Plan Chaîne` et `Plan Projet`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` *(clarification de rôle `GOUVERNANCE · DÉCISIONS ◆` + bouton 1-clic `Ouvrir Plan Projet`)*
5. `native/track-content-desktop/src/channel_plan/mod.rs` *(déclarer `#[cfg(test)] mod e2e_multi_episode_tests;`)*
6. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer `"src/channel_plan/e2e_multi_episode_tests.rs"` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## Étape 1 — Dédoublonnage & Passerelles UI v2 (`CreatorsRadarView`, `ProductionScreen`, `WorkPanelDecisionQueue`)

### 1.1 `channelPlan.svelte.ts` — Pont `createItemFromVideo`
Ajouter sur `ChannelPlanStore` :
```ts
async createItemFromVideo(
  videoId: string,
  pillarId?: string,
): Promise<ChannelPlanItemRecord | null> {
  const channelId = workspaceHub.activeChannel?.channelId ?? '';
  if (!channelId || !videoId.trim()) return null;
  this.busyItemId = videoId;
  try {
    const item = await bridge.call<ChannelPlanItemRecord>('channel_plan.items.from_video', {
      channelId,
      videoId: videoId.trim(),
      ...(pillarId?.trim() ? { pillarId: pillarId.trim() } : {}),
    });
    await this.loadBoard({ quiet: true, channelId });
    app.notify('success', 'Sujet ajouté au Plan Chaîne depuis cette référence.');
    return item;
  } catch (error) {
    app.notify('error', error instanceof Error ? error.message : String(error));
    return null;
  } finally {
    this.busyItemId = null;
  }
}
```

### 1.2 `CreatorsRadarView.svelte` — Bouton 1-clic `+ Plan Chaîne` (< 24,5 Ko)
1. Importer `{ channelPlan } from '../../lib/channelPlan.svelte';`, `{ activePlanner } from '../../lib/activePlanner.svelte';` et `{ app } from '../../lib/state.svelte';`.
2. Ajouter la fonction :
   ```ts
   async function sendToChannelPlan(video: RadarVideo): Promise<void> {
     if (workspaceHub.locked || busyAction) return;
     await runAction(async () => {
       const created = await channelPlan.createItemFromVideo(video.videoId);
       if (created) {
         activePlanner.setWorkspaceMode('channel');
         app.openScreen('planner_canvas');
       }
     });
   }
   ```
3. Dans `.card-actions` de chaque carte vidéo, juste avant le bouton `Produire`, ajouter :
   ```svelte
   <button
     type="button"
     class="button"
     disabled={workspaceHub.locked || busyAction || channelPlan.busyItemId === video.videoId}
     onclick={() => void sendToChannelPlan(video)}
   >+ Plan Chaîne</button>
   ```
4. Conserver intact le bouton `Produire` existant (qui continue de charger la référence dans le preset de démarrage `ProductionScreen`).

### 1.3 `ProductionScreen.svelte` — Rôle clarifié « Presets de démarrage (Recettes) » + Passerelle Cockpit Unifié (< 11 Ko)
1. Importer `{ activePlanner } from '../../lib/activePlanner.svelte';`.
2. Ajouter deux helpers :
   ```ts
   function openUnifiedPlanner(mode: 'channel' | 'plan'): void {
     activePlanner.setWorkspaceMode(mode);
     app.openScreen('planner_canvas');
   }
   ```
3. Dans l'en-tête `.prod-header` de la section `workshop` :
   - Remplacer l'eyebrow `ATELIER NATIF · NOUVELLE PRODUCTION` par `PRESETS DE DÉMARRAGE · RECETTES DE SECOURS`.
   - Remplacer le sous-titre `.page-sub` par :
     `Presets rapides de démarrage si la niche n'a pas encore son Plan Chaîne ou son Gabarit compilé. Pour planifier une série et lancer un montage vivant suivi par l'agent, utilise le Cockpit Plan Chaîne / Plan Projet.`
4. Juste sous `.prod-header` (et avant `.prod-banner`), ajouter un bandeau compact 100 % `tokens.css` (`.prod-unified-bridge`) :
   - Texte court : **« Cockpit unifié (recommandé) »** — *« Planifie tes futurs sujets dans le Plan Chaîne et lance-les en 1 clic vers un Plan Projet vivant sur la Toile. »*
   - Deux boutons :
     - **`Ouvrir Plan Chaîne`** (`class="btn small primary"`, `onclick={() => openUnifiedPlanner('channel')}`)
     - **`Ouvrir Plan Projet`** (`class="btn small"`, `onclick={() => openUnifiedPlanner('plan')}`)
5. Conserver intégralement les 4 étapes (`STEPS`, `ProductionRecipeStep`, `ProductionBriefStep`, `ProductionPlanStep`, `ProductionReviewStep`) et `src/planner.rs` / `src/ui_bridge/production.rs` sans aucune suppression destructrice.

### 1.4 `WorkPanelDecisionQueue.svelte` — Rôle net `Gouvernance & Décisions ◆` + Lien Plan Projet (< 20 Ko)
1. Importer `{ activePlanner } from '../lib/activePlanner.svelte';`.
2. Ajouter un helper :
   ```ts
   function openProjectPlan(): void {
     activePlanner.setWorkspaceMode('plan');
     app.openScreen('planner_canvas');
   }
   ```
3. Dans `.queue-heading` :
   - Remplacer l'eyebrow `AUTOPILOTE · 7 ÉTAPES` par `GOUVERNANCE · DÉCISIONS ◆`.
   - Remplacer le titre `<h3>Parcours de production</h3>` par `<h3>Boîte de décisions humaines</h3>`.
   - Ajouter un bouton secondaire discret **`Plan Projet`** à côté de `.run-action` (dans un wrapper flex `.queue-actions`) appelant `openProjectPlan()` pour ouvrir immédiatement la Toile du Plan Projet vivant.
4. Conserver intégralement tous les contrôles existants (`toggleRun`, `stage-list`, les 4 cartes de décision `choice`, `review_segment`, `provide_asset`, `unlock_gate`, les cases `rememberDirective` et `saveAsProjectSkill`, et `history`).

---

## Étape 2 — Suite E2E Multi-Épisodes Hors-Ligne (`src/channel_plan/e2e_multi_episode_tests.rs` < 24 Ko)

Déclarer `#[cfg(test)] mod e2e_multi_episode_tests;` dans `src/channel_plan/mod.rs` et créer `native/track-content-desktop/src/channel_plan/e2e_multi_episode_tests.rs` (100 % hors-ligne, base SQLite temporaire isolée nettoyée par `std::fs::remove_dir_all`, **zéro appel Bun**, **zéro appel réseau**).

### Test 1 — `multi_episode_unified_loop_forge_to_episode2_inherits_promotions`
Doit exécuter et asserter **chaque maillon** de la boucle complète **3 Niveaux × 2 Axes** sur 2 épisodes consécutifs :

1. **Forge multi-créateurs + Auto-sync ADN + Héritage Global (Niveau 0 → Niveau 1) :**
   - Importer 3 chaînes YouTube dans la niche via `store.planner.forge.import_channels_batch(...)`, insérer 1 vidéo étalon (`radar_videos`) + 1 pattern (`radar_video_patterns`, catégorie `hook`, notes techniques concrètes) par chaîne (en utilisant `store.creators.add_video_by_url` + `store.creators.add_pattern` ou insertion SQL scopée).
   - Sélectionner 2 vrais IDs de Skills Outils Globaux existants depuis `crate::editing_studio::skill_catalog` *(ex. vérifier que `find_global_skill_hint(id).is_some()` pour les 2 IDs choisis)*.
   - Appeler `store.planner.forge.save_style(...)` avec `status: "ready"`, `pacingRules.maxStaticSpanSec: 3.0`, `audioSignature.targetLufs: -15.0`, `visualGrammar.defaultWorldId: "noir_investigation"` — **NE PAS appeler `sync_dna` manuellement** : vérifier immédiatement que `store.hub.bootstrap_summary()` reflète l'ADN auto-synchronisé (`target_lufs == -15.0` ou `default_world_id` / `style_notes` mis à jour par l'auto-sync R1 !).
   - Créer un Niche Skill `assembly-rules` (phase `assembly`) avec `extendsGlobalSkills` contenant les 2 IDs globaux réels + `rules: ["Rythme de niche <= 3s"]` + `autoChecks: [non_empty_artifact]`.
   - Compiler le gabarit auto : `let template_v1 = store.planner.forge.compile_template(None, None)?;` → asserter `template_v1.steps.len() == 18`.

2. **Plan Éditorial de Chaîne (2 sujets prêts) :**
   - Créer le pilier `enquetes` (`upsert_pillar`).
   - Créer le **Sujet #1** depuis la première vidéo étalon via `store.create_item_from_video(None, &video_id, Some("enquetes"))` → vérifier `source_video_ids == [video_id]` et `project_skill_seed.rules_add` non vide.
   - Enrichir le Sujet #1 via `upsert_item` (mise à jour partielle : `itemId`, `title`, `angle`, `hookSeed`, `thumbnailConcept`, `projectSkillSeed.rulesAdd` contenant `"Règle brief épisode 1"`) puis `set_item_status(..., "approved", None)`.
   - Créer le **Sujet #2** (`title: "Épisode 2 — Héritage auto"`, `pillarId: "enquetes"`, `angle: "Suite documentaire"`, `status: "approved"`).

3. **Launch Atomique Épisode #1 (`proj_ep1`) :**
   - Enregistrer `proj_ep1` dans `projects` & `project_registry` (fixture locale sans Bun) et lancer via `store.launch_item_with_creator(None, &ep1.item_id, None, ...)`.
   - Asserter :
     - `report1.item.status == "in_production"` et `report1.item.linked_project_id.as_deref() == Some("proj_ep1")`,
     - `report1.step_count == 18`,
     - `report1.contextualized_steps` contient `"project_brief_lock"` et `"hook_draft"`,
     - `report1.topic_seed_skill.is_some()` (slug `"topic-seed"`),
     - `store.planner.next_mission_with_sync(Some("proj_ep1"))` sérialisé pèse **`<= 6 000` octets** et contient `"Règle brief épisode 1"`.

4. **Plan Projet Vivant sur Épisode #1 (Affinage, Insertion, Décision ◆ → Skill Projet, Petit Agent ≤ 6 Ko, Clôture & Reprise `reopen-step`) :**
   - **Affinage (`update_step`)** de `hook_draft` (nouvel objectif contextualisé + note) → vérifier qu'un reçu `outcome == "refined"` est enregistré.
   - **Insertion (`insert_step`)** après `project_brief_lock` d'une étape sur mesure `fact_check_archives` (`phase: "script"`, `title: "Vérifier les archives primaires"`, `autoChecks: [non_empty_artifact]`) → le plan passe à **19 étapes**.
   - **Décision Humaine ◆ → Skill Projet (`human_decision`) :**
     - Bloquer une étape avec `requestDecision: true` (ou utiliser la 1ʳᵉ étape à jalon humain `requires_human_gate`), résoudre la décision via `store.planner.autopilot.resolve_decision(&decision_id, &json!({ "responseText": "Afficher la source d'archive en bas à droite", "saveAsProjectSkill": true, "projectSkillScope": "phase" }))`.
     - Asserter `resolution.project_skill_candidate.is_some()`, puis enregistrer ce candidat dans `project_skills` via `store.planner.upsert_project_skill_from_decision(&candidate)` (ou `upsert_project_skill` avec `origin: "human_decision"` et `originDecisionId`).
     - Appeler `store.planner.resolve_effective_skill("proj_ep1", "timeline_rough_cut")` (et sur l'étape de la phase ciblée par la décision) :
       - Asserter que `effective_assembly.global_hints.len() == 2` (couche Global Niveau 0),
       - Asserter que `effective_decision_step.rules` contient la règle issue de la décision avec `source == "human_decision"` **avant** les règles `niche` (hiérarchie `◆ > Projet > Chaîne > Global`).
   - **Boucle Petit Agent complète (`next_mission_with_sync` → `complete_step`) :**
     - Exécuter la boucle jusqu'à `plan_status == "completed"` (en résolvant les jalons humains ◆, en sauvegardant une vraie `Composition` SQLite propre sur les étapes visuelles/montage et `measuredLufs: -15.0` sur `audio_lufs_mix`), et asserter à **chaque tour** `serde_json::to_vec(&packet)?.len() <= 6_000`.
     - Asserter que l'item #1 dans `channel_plan_items` est passé automatiquement à **`ready_to_publish`** !
   - **Reprise (`reopen_step`) après complétion :**
     - Appeler `store.planner.reopen_step("proj_ep1", "final_export_and_archive", &json!({ "reason": "Corriger le générique de fin", "agentId": "e2e-agent" }))`.
     - Asserter que l'item #1 repasse automatiquement à **`in_production`**, que les anciens reçus `'passed'` sont conservés et qu'un reçu `'reopened'` est ajouté.
     - Re-clôturer `final_export_and_archive` → asserter que le plan redevient `completed` et que l'item #1 repasse à **`ready_to_publish`**.

5. **Double Boucle d'Apprentissage Ascendante (`Projet → Chaîne`) :**
   - **Promotion Skill (`promote_project_skill_to_niche`)** du Skill Projet issu de la décision humaine ◆ vers `niche_skills` → asserter que la règle `"Afficher la source d'archive en bas à droite"` figure désormais dans `niche_skills` et que `project_skill.promoted_to_niche_skill_id.is_some()`.
   - **Promotion Étape (`promote_step_to_template`)** de `fact_check_archives` (`afterStepKey: "project_brief_lock"`) vers `niche_plan_templates` → asserter `created_new_template_step == true` et `template.steps.len() == 19`.

6. **Launch Atomique Épisode #2 (`proj_ep2`) & Vérification de l'Héritage + Isolation :**
   - Enregistrer `proj_ep2` et lancer le Sujet #2 via `store.launch_item_with_creator(None, &ep2.item_id, None, ...)`.
   - Asserter :
     - `report2.step_count == 19` et le plan de `proj_ep2` contient automatiquement l'étape promue **`fact_check_archives`** !
     - `store.planner.resolve_effective_skill("proj_ep2", ...)` sur la phase du skill promu contient automatiquement la règle `"Afficher la source d'archive en bas à droite"` avec **`source == "niche"`** (héritée de la Chaîne) !
     - **Isolation stricte inter-projets :** `store.planner.list_project_skills("proj_ep2", None, false)` ne contient **aucun** `project_skill` de `proj_ep1` (pas de fuite de `"Règle brief épisode 1"`).
     - `next_mission_with_sync(Some("proj_ep2"))` sérialisé pèse **`<= 6 000` octets**.

### Test 2 — `unified_r1_r4_ssot_registry_parity_contract`
- Parcourir `crate::agent_registry::registry()` et asserter :
  - `cli.niche_forge.*` : exactement **12** commandes, toutes avec `ui_rpc_equivalents.len() == 1`,
  - `cli.channel_plan.*` : exactement **13** commandes, toutes avec `ui_rpc_equivalents.len() == 1`,
  - `cli.active_planner.*` : exactement **18** commandes, toutes avec `ui_rpc_equivalents.len() == 1`,
  - `cli.autopilot.*` : exactement **10** commandes, toutes avec `ui_rpc_equivalents.len() == 1`,
  - Total du socle unifié = **53 commandes** CLI ↔ RPC 1:1, et chaque `schema_id` résout via `crate::agent_cli::schemas::find`.

---

## Étape 3 — Portes de Validation Finale & Clôture 6/6 PASS (Séquentiel, `--jobs 2`)

Fermer d'abord toute instance de `track-content-desktop.exe`, puis exécuter **dans l'ordre strict** (toutes à code retour 0) et consigner chaque sortie exacte dans `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R4-REPORT.md` :

1. **Intégrité des 10 fichiers protégés :** `git diff --name-only` vide sur `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/active_planner/tests.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`.
2. **Tailles exactes sur disque & garde-fous statiques :** `0` fichier Rust `>= 204 800` o, `0` fichier UI v2 `>= 46 080` o, tous les fichiers R4 sous leur plafond cible, `0 #[allow(dead_code)]` ajouté, `0 <form>` et `0` couleur hex codée en dur dans `components/planner/*` & `styles/planner-*.css`.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **PASS** (`dist/index.html` + assets reconstruits).
5. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning / 0 error**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop channel_plan --jobs 2` → **PASS** *(inclut les 2 nouveaux tests de `e2e_multi_episode_tests` → ≥ 18 passed)*.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` → **36 passed; 0 failed**.
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **3 passed; 0 failed**.
9. **Porte Qualité Unifiée COMPLÈTE (SANS `-SkipTests` — BLOQUANT CLÔTURE) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2
   ```
   → **BLOQUANT : 6/6 PASS (`FAIL: 0, WARN: 0`)** incluant l'intégralité de la suite de tests Rust (`cargo test`), Clippy, Modularité, Hygiène et UI v2 `pnpm check` + `pnpm build`.
10. **Rapport final :** rédiger `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R4-REPORT.md` avec : intégrité des 10 fichiers protégés, tableau de tous les fichiers créés/modifiés + octets exacts, résultats exacts des 9 portes (dont le nombre total de tests de la Porte 9 et la durée), et mention transparente des limites éventuelles (ex. revue visuelle finale dans l'application lancée).
