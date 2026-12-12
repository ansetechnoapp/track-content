# LOT-F3-SPEC — Correctifs RPC F2 (Étape 0), Traceur Permanent Sidebar & Écran Dédié « Toile de Planification Futuriste » (UI v2, Zéro Formulaire)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-12  
**Plan parent :** `native/track-content-desktop/docs/niche-planner-evolution/MASTER-PLAN.md`  
**Prérequis validés :** Lot F1 (`src/niche_forge/`) et Lot F2 (`src/active_planner/`).  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/niche-planner-evolution/LOT-F3-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs` *(203 436 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(44 995 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(31 917 o)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(44 176 o)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité & Qualité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` o) ; **0 fichier UI v2 > 45 Ko** (`46 080` o).
- Chaque nouveau composant Svelte/TS créé dans Lot F3 **< 24 000 octets** (`SidebarActivePlanTracker.svelte` < 12 Ko, `activePlanner.svelte.ts` < 18 Ko, `plannerCanvasLayout.ts` < 10 Ko, `PlannerStepCard.svelte` < 14 Ko, `PlannerNodeInspector.svelte` < 14 Ko, `PlannerCanvasStage.svelte` < 20 Ko, `PlannerCanvasScreen.svelte` < 16 Ko, `planner-canvas.css` < 15 Ko).
- `Sidebar.svelte` doit rester **< 26 000 octets** ; `App.svelte` **< 15 000 octets**.
- **Zéro formulaire de gestion de tâches :** **aucune** balise `<form`, aucun bouton « + Ajouter une étape », aucun `<input>` d'édition de plan dans `SidebarActivePlanTracker.svelte` ni dans `components/planner/*`. Seul l'agent écrit/modifie le plan via Rust.
- **100 % variables CSS `tokens.css`** : compatibilité native **Thème Sombre ET Thème Clair** (aucune couleur de fond ou de texte sombre codée en dur).
- **Zéro `#[allow(dead_code)]`** ajouté, **0 warning Clippy**, **0 erreur `pnpm check`**, **0 mojibake UTF-8**.

### Nouveaux fichiers à créer (8 fichiers UI v2)
1. `native/track-content-desktop/resources/ui-v2/src/lib/activePlanner.svelte.ts` *(store Svelte 5 réactif pour le plan actif, la forge de niche en lecture et la réaction humaine 1-clic — < 18 Ko)*
2. `native/track-content-desktop/resources/ui-v2/src/components/SidebarActivePlanTracker.svelte` *(traceur compact temps réel du plan actif intégré dans `Sidebar.svelte`, lecture + navigation uniquement — < 12 Ko)*
3. `native/track-content-desktop/resources/ui-v2/src/components/planner/plannerCanvasLayout.ts` *(moteur géométrique pur calculant constellation de niche, 7 îlots de phases, cartes d'étapes et courbes Bézier SVG — < 10 Ko)*
4. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerStepCard.svelte` *(carte média futuriste d'une étape `✓ / ◉ / ◆ / ○` + réaction humaine 1-clic inline — < 14 Ko)*
5. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` *(tiroir inspecteur latéral en verre dépoli : détail checks, Niche Skill appliqué, reçus, saut direct vers le Studio — < 14 Ko)*
6. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte` *(surface spatiale pan/zoom 60 fps, grille de micro-points, flux Bézier animés, caméra `Follow Agent` débrayable et mini-carte — < 20 Ko)*
7. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` *(écran dédié plein cadre avec HUD flottant, bascule `Toile | Liste`, vue liste haute densité et état vide constellé — < 16 Ko)*
8. `native/track-content-desktop/resources/ui-v2/src/styles/planner-canvas.css` *(design system futuriste 100 % `tokens.css` Sombre & Clair + `@media (prefers-reduced-motion: reduce)` — < 15 Ko)*

### Fichiers existants à modifier (14 fichiers — modifications chirurgicales)
**Rust (6 fichiers — Étape 0 + routage écran `planner_canvas` + contrat) :**
1. `native/track-content-desktop/src/active_planner/store.rs` *(Étape 0.1 & 0.3)*
2. `native/track-content-desktop/src/active_planner/mission.rs` *(Étape 0.1 : `next_mission_with_sync`)*
3. `native/track-content-desktop/src/active_planner/tests.rs` *(Étape 0.4 : 2 nouveaux tests store)*
4. `native/track-content-desktop/src/ui_bridge/active_planner.rs` *(Étape 0.1 & 0.2 : émission conditionnelle `show`/`next` + `request_payload(method, params)` + test unitaire)*
5. `native/track-content-desktop/src/agent_cli/active_planner.rs` *(Étape 0.1 : notification conditionnelle `show`/`next`)*
6. `native/track-content-desktop/src/ui_v2/agent_live.rs` & `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(normalisation écran `planner_canvas` dans `agent_live.rs` + ajout dans `parity_contract_tests.rs`)*

**UI v2 (8 fichiers) :**
7. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter `'planner_canvas'` à `ScreenId`)*
8. `native/track-content-desktop/resources/ui-v2/src/lib/catalog.ts` *(ajouter `planner_canvas` dans `SCREEN_META`, `SCREEN_ORDER`, `MAIN_WORKSPACE_SCREENS`)*
9. `native/track-content-desktop/resources/ui-v2/src/lib/activityBar.ts` *(ajouter `case 'planner_canvas': return 'agents';` dans `drawerForScreen`)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` *(router `active_planner.updated` et `niche_forge.updated` vers `activePlanner`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` *(ajouter `'planner_canvas'` dans `SCREEN_ORDER`)*
12. `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` *(ajouter `Toile Planificateur` dans `AGENT_SCREENS` + monter `<SidebarActivePlanTracker />`)*
13. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(monter `<AsyncView loader={loadPlannerCanvasScreen} />` sur `app.screen === 'planner_canvas'`)*

---

## Étape 0 — 3 Correctifs Chirurgicaux Rust/RPC issus de l'Audit Lot F2

Ces 3 correctifs doivent être appliqués en premier afin que l'UI v2 du Lot F3 consomme un pont RPC 100 % sain et sans boucle WebSocket.

### 0.1 Émission WebSocket conditionnelle sur `show` / `next` & lecture tolérante sur compte verrouillé
1. Dans `src/active_planner/store.rs` :
   - Ajouter un helper interne `pub(crate) fn sync_decisions_if_unlocked(&mut self, project_id: &str) -> PlannerResult<bool>` :
     - Si `self.hub.bootstrap_summary().map_err(from_hub)?.locked` est `true`, retourner immédiatement `Ok(false)` (pas d'écriture sur compte verrouillé, mais la lecture du plan reste possible).
     - Sinon déléguer à `self.sync_decisions_for_project(project_id)`.
   - Ajouter `pub fn show_plan_with_sync(&mut self, project_id: &str) -> PlannerResult<(ActivePlanDetail, bool)>` qui appelle `let synced = self.sync_decisions_if_unlocked(project_id)?;` puis charge `plan`, `steps`, `receipts` et retourne `Ok((detail, synced))`.
   - Faire déléguer `pub fn show_plan(&mut self, project_id: &str) -> PlannerResult<ActivePlanDetail>` vers `self.show_plan_with_sync(project_id).map(|(detail, _)| detail)` (zéro casse de signature).
2. Dans `src/active_planner/mission.rs` :
   - Ajouter `pub fn next_mission_with_sync(&mut self, project_id: Option<&str>) -> PlannerResult<(MissionPacket, bool)>` utilisant `sync_decisions_if_unlocked` et retournant `(packet, synced)`.
   - Faire déléguer `pub fn next_mission` vers `self.next_mission_with_sync(project_id).map(|(packet, _)| packet)`.
3. Dans `src/ui_bridge/active_planner.rs` et `src/agent_cli/active_planner.rs` :
   - Sur `show` et `next`, appeler `show_plan_with_sync` / `next_mission_with_sync` et n'émettre `active_planner.updated` **que si `synced == true`**.

### 0.2 Conservation de `reason` et `stepKey` sur appels RPC plats (`src/ui_bridge/active_planner.rs`)
Remplacer `request_payload(params)` par `request_payload(method: &str, params: &Value) -> Value` :
- Si `params.get("request").or_else(|| params.get("payload"))` existe, le retourner tel quel.
- Sinon cloner `params` et retirer **uniquement** les clés d'enveloppe selon `method` :
  - `"active_planner.init"` : `["projectId", "project_id", "channelId", "channel_id", "accountId", "account_id"]`
  - `"active_planner.complete"` : `["projectId", "project_id", "stepId", "step_id", "stepKey", "step_key", "channelId", "channel_id", "accountId", "account_id"]`
  - `"active_planner.block"` : `["projectId", "project_id", "stepId", "step_id", "stepKey", "step_key", "channelId", "channel_id", "accountId", "account_id"]` *(conserve `reason` !)*
  - `"active_planner.insert_step"` : `["projectId", "project_id", "channelId", "channel_id", "accountId", "account_id"]` *(conserve `stepKey` / `step_key` !)*
  - Autres : `["projectId", "project_id", "channelId", "channel_id", "accountId", "account_id"]`.

### 0.3 `active_planner.status(Some(project_id))` tolère l'absence de plan (`src/active_planner/store.rs`)
Dans `ActivePlannerStore::status(&self, project_id: Option<&str>)` :
- Quand `project_id` est `Some(id)` :
  ```rust
  Some(id) => {
      let id = valid_project_id(id)?;
      match self.plan_for_project(id)? {
          Some(plan) => {
              self.ensure_plan_scope(&plan, &context)?;
              Some(plan)
          }
          None => None,
      }
  }
  ```
- Ainsi, sélectionner un projet vierge dans Track Content ne produit jamais d'erreur `plan_not_found` dans la Sidebar : il renvoie proprement `activePlan: null`.

### 0.4 3 nouveaux tests unitaires Étape 0
1. Dans `src/active_planner/tests.rs` :
   - `status_returns_none_active_plan_when_project_has_no_plan_yet` : appelle `status(Some("proj_inexistant"))` → `Ok(summary)` avec `summary.active_plan.is_none()`, mais `status(Some("proj_autre_niche"))` → `Err("project_scope_mismatch")`.
   - `show_plan_and_next_mission_remain_readable_when_account_locked_and_report_sync_changed` : vérifie que `show_plan_with_sync` retourne `synced == false` quand rien ne change, `synced == true` après résolution d'une décision humaine, et reste `Ok` (`synced == false`) quand le compte est verrouillé.
2. Dans `src/ui_bridge/active_planner.rs` (`#[cfg(test)] mod tests`) :
   - `flat_rpc_payload_preserves_reason_for_block_and_step_key_for_insert_step` : vérifie que `request_payload("active_planner.block", &json!({ "projectId": "p1", "stepKey": "s1", "reason": "Bloqué" }))` conserve `"reason": "Bloqué"` et que `request_payload("active_planner.insert_step", &json!({ "projectId": "p1", "stepKey": "fix_1", "phase": "script", "title": "Fix" }))` conserve `"stepKey": "fix_1"`.

---

## Étape 1 — Store Réactif Svelte 5 & Routage Écran `planner_canvas`

### 1.1 Store `resources/ui-v2/src/lib/activePlanner.svelte.ts` (< 18 Ko)
Types TypeScript alignés 1:1 sur `src/active_planner/mod.rs` et `src/niche_forge/mod.rs` (`camelCase`) :
- `ActivePlanRecord`, `ActivePlanStepRecord`, `PlanCheckResult`, `StepReceiptRecord`, `ActivePlanDetail`, `ActivePlannerSummary`
- `NicheForgeSummary`, `NicheStyleProfile`, `NicheSkillRecord`, `CreatorRecord` (importé ou minimaliste)

État réactif `$state` dans `class ActivePlannerStore` (exporté `export const activePlanner = new ActivePlannerStore();`) :
- `summary: ActivePlannerSummary | null = null`
- `detail: ActivePlanDetail | null = null`
- `forgeSummary: NicheForgeSummary | null = null`
- `forgeStyle: NicheStyleProfile | null = null`
- `forgeSkills: NicheSkillRecord[] = []`
- `creators: Array<{ creatorId: string; title: string; handle: string; avatarUrl: string }> = []`
- `selectedNodeId: string | null = null` *(soit un `stepId`, soit `'niche_core'` pour inspecter le noyau Style & Skills)*
- `viewMode: 'canvas' | 'list' = 'canvas'`
- `followAgent: boolean = true`
- `focusRequestSeq: number = 0` *(incrémenté pour demander au canevas de centrer `selectedNodeId` ou l'étape active)*
- `loading: boolean = false`, `busy: boolean = false`, `error: string = ''`

Getters `$derived` / propriétés calculées :
- `plan` (`this.detail?.plan ?? this.summary?.activePlan ?? null`)
- `steps` (`this.detail?.steps ?? []`)
- `receipts` (`this.detail?.receipts ?? []`)
- `activeStep` (`steps.find(s => s.stepId === plan?.currentStepId) ?? steps.find(s => s.status === 'active' || s.status === 'waiting_human') ?? null`)
- `selectedStep` (`steps.find(s => s.stepId === this.selectedNodeId) ?? null`)
- `completedCount` (`plan?.completedSteps ?? 0`), `totalCount` (`plan?.totalSteps ?? steps.length`)
- `progressPct` (`totalCount > 0 ? Math.round((completedCount / totalCount) * 100) : 0`)
- `waitingHumanCount` (`steps.filter(s => s.status === 'waiting_human').length`)

Méthodes clés :
- `loadForContext(projectId?: string, options?: { quiet?: boolean }): Promise<void>` :
  - Garde `loadSequence` anti-course et reset propre si `(channelId, projectId)` change.
  - Si `!channelId`, sort proprement.
  - Appelle en parallèle via `bridge.call` :
    1. `active_planner.status` (`{ projectId }`)
    2. `niche_forge.summary` (`{ channelId }`)
    3. `niche_forge.style.get` (`{ channelId }`)
    4. `niche_forge.skills.list` (`{ channelId, enabledOnly: false }`)
    5. `creators.list` (`{ channelId }`)
  - Si `status.activePlan` existe (et `projectId` ou `status.activePlan.projectId` présent), appelle `active_planner.show` (`{ projectId: targetProjectId }`) pour hydrater `detail` (`plan`, `steps`, `receipts`). Sinon `detail = null`.
  - Si `autopilot` n'a pas encore chargé le projet courant, déclenche `void autopilot.loadForProject(targetProjectId, { quiet: true }).catch(() => undefined)` afin que les cartes de décision humaine liées à `linkedDecisionId` soient immédiatement disponibles.
- `applyPlannerPush(payload: unknown): void` & `applyForgePush(payload: unknown): void` :
  - Vérifie que `payload.channelId === workspaceHub.activeChannel?.channelId`.
  - Déclenche `void this.loadForContext(app.activeProject.projectId || undefined, { quiet: true }).catch(() => undefined)` (protégé contre la réentrance via un timer debounce léger de 80 ms + garde `loading`/`busy`).
- `focusStepOnCanvas(stepId: string): void` :
  - Définit `this.selectedNodeId = stepId`, `this.followAgent = false`, `this.viewMode = 'canvas'`, `this.focusRequestSeq += 1`, et appelle `if (app.screen !== 'planner_canvas') app.openScreen('planner_canvas')`.
- `recenterOnAgent(): void` :
  - Définit `this.followAgent = true`, `this.focusRequestSeq += 1`.
- `openStepInStudio(step: ActivePlanStepRecord): void` :
  - Lit `previewMeta.studioView` (sinon mapping de phase par défaut : `ideation/script -> text_audio_workshop`, `audio -> audio_workshop`, `visuals -> script_visuals`, `assembly -> montage_video`, `benchmark_audit -> reference_comparison`, `delivery -> frame_review`).
  - Appelle `app.openStudioView(targetView)`.
  - Si `previewMeta.timecodeSec` est un nombre fini >= 0 et `studio.activeComp` est présent, appelle `studio.seek(Math.round(previewMeta.timecodeSec * 1_000_000))`.
- `resolveStepDecision(decisionId: string, payload: DecisionResolvePayload): Promise<void>` & `dismissStepDecision(decisionId: string): Promise<void>` :
  - Délègue à `autopilot.resolveDecision` / `autopilot.dismissDecision` puis appelle `await this.loadForContext(app.activeProject.projectId || undefined, { quiet: true })` pour refléter instantanément le passage de `◆ waiting_human` à `◉ active`.

### 1.2 Intégration dans le Shell & Agent Live
1. `types.ts` : ajouter `| 'planner_canvas'` à `ScreenId`.
2. `catalog.ts` :
   - `SCREEN_META`: `planner_canvas: { label: 'Planificateur actif', icon: 'node' }`,
   - `SCREEN_ORDER` & `MAIN_WORKSPACE_SCREENS`: insérer `'planner_canvas'` juste après `'home'`.
3. `activityBar.ts` : dans `drawerForScreen`, ajouter `case 'planner_canvas': return 'agents';`.
4. `CommandPaletteModal.svelte` : ajouter `'planner_canvas'` dans `SCREEN_ORDER`.
5. `shellPushHandlers.ts` :
   - Importer `activePlanner` depuis `'../activePlanner.svelte'`.
   - Router `event === 'active_planner.updated'` → `activePlanner.applyPlannerPush(payload)` et `event === 'niche_forge.updated'` → `activePlanner.applyForgePush(payload)`.
6. `App.svelte` :
   - Déclarer `const loadPlannerCanvasScreen = () => import('./components/planner/PlannerCanvasScreen.svelte');`.
   - Dans `<main class="central-stage">`, ajouter `{:else if app.screen === 'planner_canvas'} <AsyncView loader={loadPlannerCanvasScreen} />`.
7. `src/ui_v2/agent_live.rs` :
   - Dans `normalize_screen_name` / `canonical_screen_name` (lignes ~300–325), ajouter `"planner-canvas" | "planner_canvas" => Some("planner_canvas")` et `"planner_canvas" => "planner-canvas"`.

---

## Étape 2 — Traceur Permanent dans la Sidebar (`SidebarActivePlanTracker.svelte`)

### 2.1 Règles UX strictes du Traceur Sidebar
- **Emplacement :** monté dans `Sidebar.svelte` :
  - Dans le tiroir `'studio'` (juste sous la pilule projet actif `.sb-project-pill`, au-dessus des `Vues du Studio`) pour que l'utilisateur voie **en permanence où en est la création** même en plein montage.
  - Dans le tiroir `'agents'` (juste sous les `Ateliers agents`, avec une entrée `{ id: 'planner_canvas', label: 'Toile Planificateur', icon: 'node' }` ajoutée dans `AGENT_SCREENS`).
- **Auto-synchronisation :** `$effect` dans `SidebarActivePlanTracker.svelte` écoute `app.activeProject.projectId` et `workspaceHub.activeChannel?.channelId` et appelle `untrack(() => void activePlanner.loadForContext(projectId || undefined, { quiet: true }).catch(() => undefined))`.
- **Contenu (compact pour tenir dans `205 px` en mode Studio sans débordement horizontal) :**
  1. **Carte en-tête cliquable (toujours visible) :**
     - Indicateur vivant : point cyan pulsant (`active`), ambre (`waiting_human`), vert (`completed`), neutre (aucun plan).
     - Libellé concis : `Plan actif · 11/18` (ou `Plan prêt` si aucun plan), sous-ligne avec le titre de l'étape active (`step.title`).
     - Fine barre de progression cyan (`height: 3px`, largeur `${progressPct}%`).
     - Deux micro-boutons icônes : déplier/replier la liste des étapes (`chevronDown`/`chevronRight`) et ouvrir la Toile (`node` → `app.openScreen('planner_canvas')`).
  2. **Liste arborescente dépliable (max-height `220px`, scroll interne propre) :**
     - Regroupée par phase (`Idéation`, `Script`, `Audio`, `Visuels`, `Montage`, `Audit`, `Livraison`).
     - Chaque ligne affiche : icône d'état (`✓` vert, `◉` cyan pulsant, `◆` ambre, `✕` rouge, `○` discret), numéro court et titre tronqué proprement (`text-overflow: ellipsis`).
     - Clic sur une ligne → `activePlanner.focusStepOnCanvas(step.stepId)`.
  3. **Zéro formulaire / zéro mutation manuelle :** aucun bouton `+`, aucun `<input>`, aucun glisser-déposer de réordonnancement.

---

## Étape 3 — Écran Dédié « Toile de Planification Futuriste » (`components/planner/*`)

L'écran `planner_canvas` doit offrir un ressenti **Canva × Cockpit Spatial Futuriste** : épuré, lisible en 3 secondes, fluide à 60 fps, 100 % compatible Thème Sombre et Thème Clair via `tokens.css`, **strictement zéro formulaire de gestion de tâches**.

### 3.1 Moteur Géométrique Pur (`plannerCanvasLayout.ts` < 10 Ko)
Exposer des fonctions pures sans accès DOM :
- `PHASE_META`: les 7 phases dans l'ordre exact `['ideation', 'script', 'audio', 'visuals', 'assembly', 'benchmark_audit', 'delivery']` avec libellés français courts et icônes de `Icon.svelte` (`sparkles`, `text`, `mic`, `media`, `layers`, `eye`, `export`).
- `computeCanvasLayout(creators, steps, activeStepId)`:
  - **Niveau 1 — Constellation de la Niche (en haut, centrée horizontalement sur le graphe) :**
    - Nœuds créateurs (`creators.slice(0, 10)`, `w: 168, h: 46`) disposés en arc léger au-dessus du **Noyau Style & Skills** (`id: 'niche_core'`, `w: 310, h: 96`).
    - Courbes Bézier verticales douces reliant chaque créateur au noyau `'niche_core'`.
  - **Niveau 2 — Rivière des 7 Phases & Cartes d'Étapes (en dessous, en colonnes flottantes espacées de `64 px`) :**
    - Chaque phase présente dans `steps` forme un **îlot de phase** (`w: 276`, en-tête de phase + pile verticale des cartes d'étapes `w: 248, h: 128` ou `176` si `waiting_human` avec boutons inline, espacement `18 px`).
    - **Courbes Bézier d'exécution (`stepEdges`) :** relient chaque étape `orderIndex` à `orderIndex + 1` (courbe verticale dans la même phase, grande courbe S fluide entre la dernière étape d'une phase et la première de la suivante). Chaque arête porte un état `done | active | waiting | future`.
    - **Flux Skill énergétique (`skillFlowEdge`) :** courbe lumineuse cyan reliant le noyau `'niche_core'` directement à la carte active (quand une étape active existe).
  - Retourne `{ width, height, coreNode, creatorNodes, phaseGroups, stepNodes, edges, skillFlowEdge }`.

### 3.2 Cartes Médias d'Étapes (`PlannerStepCard.svelte` < 14 Ko)
Chaque carte d'étape rend visuellement son état réel sans aucun champ d'édition de tâche :
- **États visuels distinctifs :**
  - `done` / `skipped` : surface posée, badge `✓` vert (`--success`), aperçu compact (`artifactSummary` sur 2 lignes + badge checks `3/3` + vignette si `previewMeta.thumbnailPath`).
  - `active` : bordure lumineuse cyan (`--accent`), halo subtil animé (`box-shadow` dérivé de `--accent`), badge `◉ EN COURS`, pilule du **Niche Skill appliqué** (`step.skillSlug`), barre de progression des checks validés et dernière commande autorisée en monospace discret.
  - `waiting_human` : bordure ambre (`--warning`) avec pulse doux, badge `◆ TON AVIS`, et **zone de réaction 1-clic directe** reliée à la `HumanDecisionCard` correspondante dans `autopilot.pendingDecisions` :
    - Si `card.kind === 'choice'` : boutons directs pour chaque `option.label` (clic → `activePlanner.resolveStepDecision(card.decisionId, { selectedOptionId: option.id })`).
    - Si `card.kind === 'review_segment'` : bouton `Ouvrir dans Studio` + bouton `Valider` (clic → `resolveStepDecision(..., { responseText: 'Validé depuis la Toile' })`).
    - Si `card.kind === 'unlock_gate'` : bouton `Approuver / Débloquer`.
    - Si `card.kind === 'provide_asset'` : bouton `Choisir un fichier…` (`bridge.call('work_panel.pick_media_file')` → `resolveStepDecision(..., { providedPath })`).
    - *(Si aucune carte `autopilot` n'est liée, lien rapide `Ouvrir le Copilote` → `app.openWorkPanelTab('home')`.)*
  - `blocked` : bordure `--error`, badge `✕ BLOQUÉ`, extrait de `lastError`.
  - `pending` : translucide (`opacity: 0.72`), montre l'objectif et le Skill prévu.
- Accessibilité : chaque carte est sélectionnable au clic ou au clavier (`Enter` / `Space`) pour ouvrir l'inspecteur latéral.

### 3.3 Surface Spatiale 60 fps (`PlannerCanvasStage.svelte` < 20 Ko)
- **Transformation GPU unique :** un seul conteneur transformé par `transform: translate3d(${panX}px, ${panY}px, 0) scale(${zoom})` avec `transform-origin: 0 0`.
- **Fond spatial futuriste :** grille de micro-points synchronisée au pan/zoom (`background-position` + `background-size` proportionnel au zoom) utilisant exclusivement des variables CSS `tokens.css` (`--bg-canvas` + points via `color-mix(in srgb, var(--text-muted) 22%, transparent)`).
- **Navigation fluide :**
  - Cliquer-glisser sur le fond (ou bouton milieu, ou `Espace` + glisser) → pan fluide ; débraie automatiquement `activePlanner.followAgent = false`.
  - Molette sur le canevas (ou `Ctrl` + molette) → zoom fluide borné `0.35..=1.65` ancré sur le pointeur (avec `e.preventDefault()`).
  - Boutons HUD flottants en bas à gauche : `-`, pourcentage cliquable (`100 %`), `+`, `Tout cadrer` (`fit`), et pilule **`◎ Suivre l'agent`** (active en cyan quand `followAgent === true`).
- **Caméra `Follow Agent` :** `$effect` qui, dès que `activePlanner.followAgent` est vrai et que `activePlanner.activeStep?.stepId` ou `focusRequestSeq` change, recentre doucement le viewport sur le nœud actif (avec animation CSS `transition: transform 360ms var(--ease-smooth)` uniquement lors des recentrages programmatiques, désactivée pendant le drag pour 0 latence).
- **Mini-carte en bas à droite (`176 × 104 px`) :** petit SVG en verre dépoli montrant les points colorés de chaque étape (`done` vert, `active` cyan, `waiting_human` ambre, `pending` gris) et le rectangle viewport courant ; un clic sur la mini-carte recentre immédiatement la toile à cet endroit.
- **Calque SVG des flux (`edges` + `skillFlowEdge`) :** courbes Bézier cubiques lisses ; les flux actifs utilisent `stroke-dasharray` animé (désactivé sous `@media (prefers-reduced-motion: reduce)`).

### 3.4 Inspecteur Latéral Éphémère (`PlannerNodeInspector.svelte` < 14 Ko)
Tiroir flottant à droite (`width: 336px`, positionné en overlay verre dépoli à l'intérieur de `PlannerCanvasScreen`, fermeture par bouton `×` ou touche `Escape`) :
- **Si `selectedNodeId === 'niche_core'` :**
  - Affiche le titre du Style Personnalisé, le nombre de créateurs source, les 6 repères chiffrés (`Hook`, `Pacing / Max statique`, `LUFS`, `World`, `Arc`, `Miniature`) et la liste des Niche Skills actifs (avec nombre de règles et de checks chacun).
- **Si une étape est sélectionnée :**
  - Badges phase + statut + essais (`attemptCount / maxAttempts`), titre et objectif.
  - **Bouton principal `Ouvrir dans le Studio`** (`activePlanner.openStepInStudio(step)`).
  - **Carte Skill appliqué :** si `step.skillSlug` correspond à un skill dans `activePlanner.forgeSkills`, affiche son titre, ses règles impératives (liste à puces compacte) et ses commandes autorisées.
  - **Vérifications Rust (`autoChecks` & `lastCheckResults`) :** affiche chaque contrôle avec son statut (`✓` / `✕` / `○`), la valeur mesurée réelle (`measured`) et le message diagnostic.
  - **Artefacts & Reçus récents :** chemins d'artefacts (copiables en 1 clic) et derniers reçus (`activePlanner.receipts` filtrés sur `step.stepId`).
  - **Action humaine directe** si l'étape est `waiting_human`.

### 3.5 Écran Orchestrateur (`PlannerCanvasScreen.svelte` < 16 Ko)
- **HUD Flottant supérieur :**
  - Pilule Niche active (`dot` couleur de la chaîne + `channelName` + `${creators.length} chaîne(s)`).
  - Capsule Progression (`11 / 18 · 61 %` + badge statut du plan).
  - Sélecteur segmenté **`[ Toile | Liste ]`** (`activePlanner.viewMode`).
  - Bouton icône `Actualiser` (`activePlanner.loadForContext(...)`).
- **Vue `Liste` :** tableau/liste moderne par phase (7 sections compactes, zéro formulaire) permettant de parcourir toutes les étapes, leurs skills et leurs checks, et de cliquer sur n'importe quelle ligne pour ouvrir `PlannerNodeInspector` ou basculer sur la `Toile`.
- **État vide (aucun plan actif sur le projet) :**
  - La Toile reste vivante (affiche la Constellation de la Niche si des chaînes existent) avec une carte centrale futuriste : *"Plan géré automatiquement par l'agent"* + résumé du projet actif et bouton 1-clic **`Copier la commande d'init`** (`track-content-desktop active-planner init <projectId>`), sans jamais présenter de formulaire humain de création de plan.

---

## Étape 4 — Portes de Validation Séquentielles Obligatoires & Rapport

Exécuter séquentiellement dans cet ordre (sans sauter aucune porte) :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **PASS** (`dist/index.html` + chunks reconstruits)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` → **≥ 17/17 PASS** (14 existants + 3 nouveaux tests Étape 0)
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2` → **PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2` → **PASS**
8. Vérification statique Zéro-Formulaire & Thèmes :
   - Confirmer `0` occurrence de `<form` dans `SidebarActivePlanTracker.svelte` et `resources/ui-v2/src/components/planner/*`.
   - Confirmer `0` couleur hex codée en dur dans `planner-canvas.css` et `components/planner/*` (100 % `tokens.css`).
   - Confirmer `0` fichier UI v2 > 45 Ko (`46 080` o) et `0` fichier Rust > 200 Ko (`204 800` o).
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (FAIL: 0, WARN: 0)**
10. Rédiger `native/track-content-desktop/docs/niche-planner-evolution/LOT-F3-REPORT.md` avec : liste des fichiers créés/modifiés + tailles exactes en octets, résultats exacts de chaque porte de validation, preuve Zéro-Formulaire / `tokens.css`, preuve `0 #[allow(dead_code)]`, et preuve que tous les fichiers protégés (`Cargo.toml`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`) sont restés strictement intacts.
