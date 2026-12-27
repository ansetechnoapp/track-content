# LOT-R3-SPEC — Cockpit UI v2 3 Modes (`Plan Chaîne | Forge & Skills | Plan Projet`), Skill Effectif (`G/C/P/H`), Actions Plan Vivant & Boucle Décision ◆ → Skill Projet

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-13  
**Plan parent :** `native/track-content-desktop/docs/unified-plan-skills-architecture/MASTER-PLAN.md`  
**Prérequis validés :** Lot R1 (`LOT-R1-REPORT.md` + `LOT-R1-AUDIT.md`) & Lot R2 (`LOT-R2-REPORT.md` + `LOT-R2-AUDIT.md`) — 100 % backend CLI/RPC/SSOT prêt et validé.  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R3-REPORT.md`

---

## 0. Inventaire Exact des Fichiers & Garde-fous Stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs` *(203 436 o)*
- `native/track-content-desktop/src/active_planner/tests.rs` *(30 874 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(44 995 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(31 917 o)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(44 176 o)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité & Qualité UI v2 obligatoires
- **0 fichier UI v2 source (`resources/ui-v2/src/`) > 45 Ko** (`46 080` octets).
- **0 fichier Rust > 200 Ko** (`204 800` octets).
- Budgets cibles par fichier R3 :
  - `resources/ui-v2/src/lib/channelPlan.svelte.ts` **< 14 000 octets**
  - `resources/ui-v2/src/components/planner/PlannerChannelPlanView.svelte` **< 18 000 octets**
  - `resources/ui-v2/src/styles/planner-channel-plan.css` **< 10 000 octets**
  - `resources/ui-v2/src/lib/activePlanner.svelte.ts` **< 26 000 octets** *(actuellement 17 955 o)*
  - `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` **< 14 000 octets** *(actuellement 8 669 o)*
  - `resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` **< 14 000 octets** *(actuellement 12 272 o)*
  - `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` **< 22 000 octets** *(actuellement 14 158 o)*
  - `resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte` **< 13 000 octets** *(actuellement 11 278 o)*
  - `resources/ui-v2/src/components/planner/PlannerStepCard.svelte` **< 13 000 octets** *(actuellement 11 174 o)*
  - `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte` **< 9 500 octets** *(actuellement 7 730 o)*
  - `resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` **< 20 000 octets** *(actuellement 17 469 o)*
- **Règles statiques testées en CI (`benchmark_e2e_tests.rs`) :**
  1. **Zéro `<form`** dans `SidebarActivePlanTracker.svelte`, `lib/channelPlan.svelte.ts`, `lib/activePlanner.svelte.ts` et tout `components/planner/*`.
  2. **Zéro couleur hexadécimale codée en dur (`#...`)** dans `styles/planner-*.css` et `components/planner/*` — **100 % variables CSS `tokens.css`** (compatibilité native **Sombre ET Clair**).
  3. **Zéro `#[allow(dead_code)]` ajouté**, **0 erreur `svelte-check`**, **`dist/index.html` et assets reconstruits via `pnpm build`**, **0 warning Clippy (`-D warnings`)**.
- **Icônes autorisées :** utiliser uniquement des noms d'icônes déjà vérifiés dans `Icon.svelte` (`sparkles`, `refresh`, `node`, `copy`, `link`, `loader`, `plus`, `layers`, `template`, `close`, `play`, `zoomOut`, `zoomIn`, `fit`, `text`, `mic`, `media`, `eye`, `export`, `chevronDown`, `chevronRight`) + glyphes Unicode déjà utilisés (`✓`, `◉`, `◆`, `○`, `✕`, `↑`, `↓`, `↺`). Ne jamais inventer un nom d'icône absent de `Icon.svelte`.

### Nouveaux fichiers à créer (3 fichiers UI v2)
1. `native/track-content-desktop/resources/ui-v2/src/lib/channelPlan.svelte.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerChannelPlanView.svelte`
3. `native/track-content-desktop/resources/ui-v2/src/styles/planner-channel-plan.css`

### Fichiers existants à modifier (14 fichiers — modifications chirurgicales)
1. `native/track-content-desktop/src/ui_bridge/channel_plan.rs` *(Étape 0 : tolérance `params = null` / `request = null` + 1 test unitaire)*
2. `native/track-content-desktop/src/agent_cli/channel_plan.rs` *(Étape 0 : émettre `"app.refresh_requested"` au lieu de `"projects.updated"` sur `launch` CLI)*
3. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` *(router `'channel_plan.updated'` → `channelPlan.applyPush(payload)`)*
4. `native/track-content-desktop/resources/ui-v2/src/lib/activePlanner.svelte.ts` *(mode 3 segments `'channel' | 'forge' | 'plan'`, `extendsGlobalSkills`, `projectSkills`, `effectiveSkill`, actions 1-clic `reopenStep` / `promoteStepToTemplate` / `promoteProjectSkillToNiche` / `openProjectPlan`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` *(sélecteur 3 modes `[ Plan Chaîne | Forge & Skills | Plan Projet ]`, compteurs HUD adaptés par mode, montage `<PlannerChannelPlanView />`)*
6. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` *(badge `ADN auto-synchronisé` remplaçant le bouton manuel, badges `extendsGlobalSkills` sur chaque Niche Skill)*
7. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte` *(compteur `skill(s) projet` sur le Noyau de niche)*
8. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerStepCard.svelte` *(micro-badges `+P` / `◆P` et `↺` lorsque des Skills Projet ou reprises ciblent l'étape)*
9. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` *(vue Noyau : liste `Skills Niveau Projet` + bouton 1-clic *Promouvoir vers la Chaîne* ; vue Étape : `EffectiveStepSkill` avec provenance `G/C/P/H`, journal des révisions `refined/reopened`, actions 1-clic *Rouvrir pour améliorer* et *Promouvoir dans le Gabarit Chaîne*)*
10. `native/track-content-desktop/resources/ui-v2/src/components/SidebarActivePlanTracker.svelte` *(micro-badge `+{n}P` si Skills Projet actifs + glyphe `↺` si étape reprise)*
11. `native/track-content-desktop/resources/ui-v2/src/lib/autopilot.svelte.ts` & `resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` *(option `saveAsProjectSkill` + `projectSkillScope: 'phase'` sur les cartes `choice` & `review_segment`)*
12. `native/track-content-desktop/resources/ui-v2/src/styles/planner-canvas.css` *(styles tokenisés pour micro-badges `+P`/`◆P`/`↺`, provenance `G/C/P/H`, bloc réouverture inline)*
13. `native/track-content-desktop/src/active_planner/benchmark_e2e_tests.rs` *(ajouter `lib/channelPlan.svelte.ts`, `components/planner/PlannerChannelPlanView.svelte`, `styles/planner-channel-plan.css` dans `planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets`)*
14. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer les 3 nouveaux fichiers UI v2 R3 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

---

## Étape 0 — Deux Micro-Durcissements R2 (Rust, ~15 lignes au total)

1. **`src/ui_bridge/channel_plan.rs::handle` :**
   - Avant `extract_channel_id`, tolérer un `Value::Null` (ex. appel RPC `channel_plan.summary` avec `params: null` ou `channel_plan.launch` avec `request: null`) :
     ```rust
     let raw_body = request_payload(method, params);
     let normalized_body = if raw_body.is_null() { json!({}) } else { raw_body };
     let (body_channel, body) = extract_channel_id(&normalized_body).map_err(rpc_error)?;
     ```
   - Ajouter une assertion dans `src/ui_bridge/channel_plan.rs::tests` vérifiant que `request_payload("channel_plan.launch", &json!({ "itemId": "cpi_1", "request": null }))` puis normalisation en `{}` passe `extract_channel_id` avec `(None, {})`.
2. **`src/agent_cli/channel_plan.rs::dispatch` (`launch`) :**
   - Remplacer :
     ```rust
     crate::ui_bridge::cli_notify::notify_event("projects.updated", json!({ "created": report.project_id }));
     ```
     par :
     ```rust
     crate::ui_bridge::cli_notify::notify_event(
         "app.refresh_requested",
         json!({ "reason": "channel_plan.launch", "projectId": report.project_id }),
     );
     ```
   - Raison : dans `shellPushHandlers.ts`, `'projects.updated'` remplace `target.data` par un `BootstrapData` complet, tandis que `'app.refresh_requested'` déclenche proprement `void target.bootstrap()`.

---

## Étape 1 — Store Plan Éditorial de Chaîne (`resources/ui-v2/src/lib/channelPlan.svelte.ts` < 14 Ko) & Push WebSocket

### 1.1 Types TS strictement alignés sur `src/channel_plan/mod.rs` (`camelCase`)
Exporter :
- `ChannelPlanItemStatus`: `'idea' | 'proposed' | 'approved' | 'scheduled' | 'in_production' | 'ready_to_publish' | 'published' | 'dropped'`
- `TopicSkillSeed`: `{ title: string; objective: string; rulesAdd: string[]; parametersOverride: Record<string, unknown>; allowedCommandsAdd: string[]; autoChecksOverride: AutoCheckSpec[] }`
- `ChannelPillarRecord`: `{ pillarId: string; accountId: string; channelId: string; slug: string; title: string; description: string; targetSharePct: number; defaultFormat: string; priority: number; archived: boolean; itemCount: number; createdAtMs: number; updatedAtMs: number }`
- `ChannelPlanItemRecord`: tous les champs de `src/channel_plan/mod.rs::ChannelPlanItemRecord` (`itemId`, `pillarId`, `title`, `angle`, `hookSeed`, `targetAudiencePromise`, `thumbnailConcept`, `targetDurationSec`, `sourceVideoIds`, `sourceGapIds`, `projectSkillSeed`, `priority`, `status`, `plannedPublishDate`, `linkedProjectId`, `linkedDecisionId`, `createdBy`, `notes`, `createdAtMs`, `updatedAtMs`).
- `ChannelPlanStatusCounts`, `ChannelPlanSummary`, `ChannelPlanGapBrief`, `ChannelPlanBoard`, `LaunchItemReport`.

### 1.2 Classe `ChannelPlanStore` (`export const channelPlan = new ChannelPlanStore()`)
- État Svelte 5 `$state` :
  - `board = $state<ChannelPlanBoard | null>(null)`
  - `filterPillarId = $state<string>('all')`
  - `filterBucket = $state<'all' | 'review' | 'ready' | 'active' | 'publish' | 'published'>('all')`
  - `loading = $state(false)`
  - `busyItemId = $state<string | null>(null)`
  - `error = $state('')`
  - Compteur anti-course `private loadSequence = 0`, `private activeChannelId = ''`, `private pushTimer: ReturnType<typeof setTimeout> | null = null`.
- Getters dérivés :
  - `summary`, `pillars`, `items`, `openGaps`
  - `filteredItems` : filtre par `filterPillarId` (`'all'` ou `item.pillarId === filterPillarId`) ET par `filterBucket` :
    - `'review'` → `idea | proposed`
    - `'ready'` → `approved | scheduled`
    - `'active'` → `in_production`
    - `'publish'` → `ready_to_publish`
    - `'published'` → `published`
    - `'all'` → tout sauf `'dropped'` (ou inclut `dropped` à la fin si aucun filtre).
  - `readyCount` (`approved + scheduled`), `inProductionCount` (`in_production`), `reviewCount` (`idea + proposed`).
- Actions RPC :
  1. `loadBoard(options?: { quiet?: boolean; channelId?: string }): Promise<void>`
     - Appelle `bridge.call<ChannelPlanBoard>('channel_plan.board', { channelId })`.
     - Reset immédiat des données si `channelId !== this.activeChannelId`.
     - Garde anti-course `if (sequence !== this.loadSequence || channelId !== workspaceHub.activeChannel?.channelId) return;`.
  2. `setItemStatus(itemId: string, status: ChannelPlanItemStatus, note?: string): Promise<void>`
     - Appelle `bridge.call('channel_plan.items.set_status', { channelId, itemId, status, ...(note ? { note } : {}) })`, recharge le board, toast `success`.
  3. `moveItemPriority(itemId: string, direction: 'up' | 'down'): Promise<void>`
     - Calcule l'ordre des `itemIds` dans la liste courante des items de même statut (ou dans `filteredItems`), échange `index` avec `index - 1` (`up`) ou `index + 1` (`down`), appelle `bridge.call('channel_plan.items.reorder', { channelId, itemIds })`, recharge le board.
  4. `deleteItem(itemId: string): Promise<void>`
     - Appelle `bridge.call('channel_plan.items.delete', { channelId, itemId })`, recharge le board, toast `info`.
  5. `launchItem(itemId: string, options?: { force?: boolean; projectId?: string }): Promise<LaunchItemReport | null>`
     - Appelle `bridge.call<LaunchItemReport>('channel_plan.launch', { channelId, itemId, ...(options?.force ? { force: true } : {}), ...(options?.projectId ? { projectId: options.projectId } : {}) })`.
     - Recharge le board en mode quiet, puis retourne `report` (le composant ou store bascule ensuite sur `activePlanner.openLaunchedProject(report.projectId)`).
     - En cas d'erreur, `app.notify('error', ...)` et retourne `null`.
  6. `applyPush(payload: unknown): void`
     - Vérifie `payload.channelId === workspaceHub.activeChannel?.channelId`, debounce `80 ms`, appelle `void this.loadBoard({ quiet: true })` si `!this.loading && !this.busyItemId`.

### 1.3 Câblage push dans `resources/ui-v2/src/lib/state/shellPushHandlers.ts`
- Importer `{ channelPlan } from '../channelPlan.svelte';`.
- Juste après `if (event === 'niche_forge.updated')`, ajouter :
  ```ts
  if (event === 'channel_plan.updated') {
    channelPlan.applyPush(payload);
    return;
  }
  ```

---

## Étape 2 — Enrichissement du Store `activePlanner.svelte.ts` (< 26 Ko)

Dans `resources/ui-v2/src/lib/activePlanner.svelte.ts` :
1. **Types R1 à ajouter :**
   - Ajouter `extendsGlobalSkills?: string[];` sur `NicheSkillRecord`.
   - Ajouter `ProjectSkillRecord`, `EffectiveRuleItem`, `GlobalSkillHintDigest`, `EffectiveStepSkill`, `PromoteSkillReport`, `PromoteStepReport` (tous en `camelCase` strict aligné sur `src/active_planner/mod.rs`).
2. **Mode 3 segments :**
   - `workspaceMode = $state<'channel' | 'forge' | 'plan'>('plan');`
   - Mettre à jour `setWorkspaceMode(mode: 'channel' | 'forge' | 'plan')` :
     - si `mode === 'forge'`, appeler `void this.loadForgeDetails().catch(() => undefined);`
     - si `mode === 'channel'`, appeler `void channelPlan.loadBoard({ quiet: true }).catch(() => undefined);`
3. **Chargement `projectSkills` & `selectedEffectiveSkill` :**
   - Nouveaux `$state` :
     - `projectSkills = $state<ProjectSkillRecord[]>([])`
     - `selectedEffectiveSkill = $state<EffectiveStepSkill | null>(null)`
     - `loadingEffectiveSkill = $state(false)`
     - `reopeningStepId = $state<string | null>(null)`
     - `promotingStepId = $state<string | null>(null)`
     - `promotingSkillId = $state<string | null>(null)`
     - `private effectiveSequence = 0`
   - Dans `loadForContext`, quand `targetProjectId` est non vide :
     - Charger en parallèle `active_planner.show` (si `status?.activePlan`) ET `active_planner.project_skills.list` (`{ projectId: targetProjectId, enabledOnly: false }`).
     - Si une étape est sélectionnée (`selectedStep`), rafraîchir aussi `this.loadEffectiveSkill(targetProjectId, selectedStep.stepKey)`.
   - Nouvelle méthode `loadEffectiveSkill(projectId: string, stepRef: string): Promise<void>` :
     - Appelle `bridge.call<EffectiveStepSkill>('active_planner.effective_skill', { projectId, stepKey: stepRef })` avec garde `effectiveSequence`.
   - Helper pur `projectSkillsForStep(step: ActivePlanStepRecord): ProjectSkillRecord[]` :
     - Filtre `this.projectSkills` où `skill.enabled` et (`scopeKind === 'project' || (scopeKind === 'phase' && scopeValue === step.phase) || (scopeKind === 'step' && scopeValue === step.stepKey)`).
   - Helper pur `hasRevisionsForStep(stepId: string): boolean` :
     - `this.receipts.some((r) => r.stepId === stepId && (r.outcome === 'reopened' || r.outcome === 'refined'))`.
4. **Actions 1-clic Plan Projet Vivant & Promotion :**
   - `reopenStep(stepKey: string, reason: string): Promise<boolean>` :
     - Appelle `bridge.call('active_planner.reopen_step', { projectId, stepKey, reason })`, recharge le contexte, toast `success` (`"Étape rouverte pour amélioration."`).
   - `promoteStepToTemplate(stepKey: string): Promise<boolean>` :
     - Appelle `bridge.call<PromoteStepReport>('active_planner.promote_step', { projectId, stepKey, useEffectiveChecks: true })`, recharge le contexte + `loadForgeDetails()`, toast `success` (`report.createdNewTemplateStep ? 'Étape ajoutée au Gabarit de la chaîne.' : 'Étape mise à jour dans le Gabarit de la chaîne.'`).
   - `promoteProjectSkillToNiche(skillIdOrSlug: string, phase?: string): Promise<boolean>` :
     - Appelle `bridge.call<PromoteSkillReport>('active_planner.project_skills.promote', { projectId, projectSkillId: skillIdOrSlug, ...(phase ? { phase } : {}) })`, recharge le contexte + `loadForgeDetails()`, toast `success`.
   - `openProjectPlan(projectId: string): Promise<void>` :
     - Si `projectId !== app.activeProject.projectId`, appelle `await bridge.call('projects.activate', { projectId })` et `await app.bootstrap()`.
     - Passe `this.workspaceMode = 'plan'`, `this.selectedNodeId = null`, et appelle `await this.loadForContext(projectId, { quiet: false })`.
5. **Nettoyage ADN :**
   - Supprimer `syncingDna` et `syncDnaFromStyle()` de `activePlanner.svelte.ts` (le bouton manuel disparaît de l'UI car R1 synchronise automatiquement `Style/Skills → ChannelDna`).

---

## Étape 3 — Vue `Plan Chaîne` (`PlannerChannelPlanView.svelte` < 18 Ko & `planner-channel-plan.css` < 10 Ko)

**Règles strictes :** **0 `<form>`**, **0 couleur hexadécimale codée en dur**, **100 % variables `tokens.css`** (Clair & Sombre), layout en îlots cohérent avec `planner-niche-forge.css`.

### 3.1 Structure visuelle de `PlannerChannelPlanView.svelte`
1. **Chargement automatique :** `$effect` qui recharge `channelPlan.loadBoard({ quiet: true })` dès que `workspaceHub.activeChannel?.channelId` change.
2. **Îlot 1 — Piliers / Séries de la chaîne :**
   - Bandeau horizontal de pilules cliquables :
     - Pilule `Tous ({summary.totalItems})`
     - Pour chaque pilier (`channelPlan.pillars`) : `{pillar.title}` + badge format (`deep_dive`, `case_study`…) + `{pillar.targetSharePct}%` (si > 0) + `{pillar.itemCount}`.
   - Si aucun pilier : note courte + bouton `Copier commande agent` (`track-content-desktop channel-plan pillars upsert <pillar.json>`).
3. **Îlot 2 — File des futurs sujets vidéo (Pipeline Éditorial) :**
   - En-tête avec filtres segmentés par seau de statut :
     `Tous` · `À valider ({reviewCount})` · `Prêts ({readyCount})` · `En prod ({inProductionCount})` · `À publier ({publishCount})` · `Publiés ({publishedCount})`.
   - Pour chaque sujet (`channelPlan.filteredItems`), carte compacte `<article class="pcp-card tone-{statusTone}">` :
     - **Ligne haute :** badge statut (`Idée`, `Proposé`, `Approuvé`, `Planifié`, `En production`, `Prêt à publier`, `Publié`, `Abandonné`), badge pilier (résolu par `pillarId`), durée cible (`{Math.round(targetDurationSec / 60)} min`), date prévue si présente (`plannedPublishDate`), priorité `P{priority}`.
     - **Corps :** titre (`item.title`), angle éditorial (`item.angle`), puce accroche (`Hook : {item.hookSeed}` si non vide), puce miniature (`Miniature : {item.thumbnailConcept}` si non vide).
     - **Badges d'alimentation :**
       - `{item.sourceVideoIds.length} outlier(s)` si `> 0`
       - `{item.projectSkillSeed.rulesAdd.length} règle(s) sujet` si `> 0`
       - `{item.sourceGapIds.length} gap(s)` si `> 0`
     - **Barre d'actions 1-clic** (désactivée si `locked` ou `busyItemId === item.itemId`) :
       - `idea` / `proposed` : bouton `Approuver` (`setItemStatus(id, 'approved')`) + bouton discret `Lancer (forcer)` (`launchItem(id, { force: true })`).
       - `approved` / `scheduled` : bouton primaire **`Lancer en Projet`** (`launchItem(id)` → sur succès appelle `activePlanner.openProjectPlan(report.projectId)`).
       - `in_production` : bouton primaire **`Ouvrir le Plan Projet`** (si `linkedProjectId`, appelle `activePlanner.openProjectPlan(item.linkedProjectId)`).
       - `ready_to_publish` : bouton **`Ouvrir le Plan Projet`** + bouton primaire **`Marquer publié`** (`setItemStatus(id, 'published')`).
       - Flèches `↑` / `↓` (boutons icônes) pour réordonner la priorité des sujets non en production (`moveItemPriority`).
       - Bouton discret `✕` (supprimer) uniquement si `status !== 'in_production'`.
   - État vide soigné : carte explicative + commande CLI à copier (`track-content-desktop channel-plan items upsert <item.json>`).
4. **Îlot 3 — Écarts de capacité ouverts de la chaîne (`channelPlan.openGaps`) :**
   - Affiche les `software_gaps` ouverts (`title`, `severity`, `layer`) afin que le créateur voie les limites techniques connues avant de lancer un sujet. Si vide : badge `ok` « Aucun écart logiciel bloquant ouvert ».

---

## Étape 4 — Cockpit 3 Modes, Forge Clarifiée, Toile & Inspecteur Vivant

### 4.1 `PlannerCanvasScreen.svelte` (< 14 Ko)
1. Remplacer la bascule 2 modes (`Plan Vidéo | Forge de Niche`) par le sélecteur **3 modes** :
   - `Plan Chaîne` (`activePlanner.setWorkspaceMode('channel')`)
   - `Forge & Skills` (`activePlanner.setWorkspaceMode('forge')`)
   - `Plan Projet` (`activePlanner.setWorkspaceMode('plan')`)
2. Adapter les pilules du HUD supérieur :
   - Mode `channel` : compteur `{channelPlan.summary?.totalItems ?? 0} sujet(s)`, `{channelPlan.readyCount} prêt(s)`, `{channelPlan.inProductionCount} en prod` + badge `warn` `{openGapsCount} gap(s)` si `> 0`.
   - Mode `forge` : identique + badge `ok` `ADN auto-sync` si `activePlanner.forgeStyle` existe.
   - Mode `plan` : progression étapes + badge `{activePlanner.projectSkills.length} skill(s) projet` (si `> 0`) + bouton `Style & Skills` + bascule `Toile | Liste`.
3. Dans `<div class="pc-body">` :
   - `{#if activePlanner.workspaceMode === 'channel'}` → `<PlannerChannelPlanView />`
   - `{:else if activePlanner.workspaceMode === 'forge'}` → `<PlannerNicheForgeView />`
   - `{:else if activePlanner.viewMode === 'canvas'}` → `<PlannerCanvasStage inspectorOpen={showInspector} />`
   - `{:else}` → vue Liste.
4. Ne jamais ouvrir `PlannerNodeInspector` en mode `'channel'` ni `'forge'` (`const showInspector = $derived(activePlanner.workspaceMode === 'plan' && activePlanner.selectedNodeId !== null);`).

### 4.2 `PlannerNicheForgeView.svelte` (< 14 Ko)
1. **Auto-sync ADN :** supprimer le bouton manuel `Synchroniser ADN` ; afficher à sa place un badge `pnf-badge ok` **« ADN auto-synchronisé »** quand `style` est présent.
2. **Héritage Global Studio sur chaque Niche Skill :** si `skill.extendsGlobalSkills && skill.extendsGlobalSkills.length > 0`, afficher des pastilles discrètes `Global · {slug}` dans la carte du skill.

### 4.3 `PlannerCanvasStage.svelte` (< 13 Ko) & `PlannerStepCard.svelte` (< 13 Ko)
1. **`PlannerCanvasStage.svelte` :** sur le Noyau (`.pc-core-sub`), afficher :
   `{activePlanner.creators.length} créateur(s) · {activePlanner.forgeSkills.length} chaîne · {activePlanner.projectSkills.length} projet`
2. **`PlannerStepCard.svelte` :**
   - Calculer `const stepProjectSkills = $derived(activePlanner.projectSkillsForStep(step));` et `const hasHumanOverlay = $derived(stepProjectSkills.some((s) => s.origin === 'human_decision'));` et `const hasRevisions = $derived(activePlanner.hasRevisionsForStep(step.stepId));`.
   - Dans `.pc-card-head` (à côté de `.pc-attempts`), afficher :
     - si `stepProjectSkills.length > 0` : `<span class="pc-mini-tag" class:human={hasHumanOverlay} title="...">{hasHumanOverlay ? '◆P' : '+P'}{stepProjectSkills.length}</span>`
     - si `hasRevisions` : `<span class="pc-mini-tag rev" title="Étape affinée ou rouverte">↺</span>`

### 4.4 `PlannerNodeInspector.svelte` (< 22 Ko) — Skill Effectif (`G/C/P/H`) & Actions Plan Vivant
1. **Vue Noyau (`isCore`) :**
   - Sous `Skills actifs` (renommé `Skills Niveau Chaîne`), afficher les pastilles `extendsGlobalSkills` de chaque Niche Skill si présentes.
   - Ajouter une nouvelle section **`Skills Niveau Projet ({activePlanner.projectSkills.length})`** :
     - Pour chaque `ProjectSkillRecord` : titre, badge portée (`projet` / `phase:{scopeValue}` / `étape:{scopeValue}`), badge origine (`Brief sujet` / `Agent` / `◆ Humain`), aperçu des règles (`rulesAdd` / `rulesReplace`).
     - Si `skill.promotedToNicheSkillId` est renseigné → badge `ok` `Promu ✓`.
     - Sinon → bouton 1-clic **`Promouvoir vers la Chaîne`** (si `skill.scopeKind === 'project'`, passe la phase de l'étape active ou `'assembly'` par défaut, ou utilise `activePlanner.promoteProjectSkillToNiche(skill.projectSkillId, fallbackPhase)`).
2. **Vue Étape (`selectedStep`) :**
   - `$effect` : dès que `selectedStep` change (et `plan?.projectId` existe), appeler `untrack(() => void activePlanner.loadEffectiveSkill(plan.projectId, selectedStep.stepKey))`.
   - **Section `Skill Effectif (Global → Chaîne → Projet)` :**
     - Si `effective` existe :
       - **Indices Outils Globaux (Niveau 0) :** si `effective.globalHints.length > 0`, liste compacte de badges `G · {hint.title}` avec infobulle `hint.summary`.
       - **Règles fusionnées avec étiquette de provenance (`effective.rules`) :**
         chaque ligne affiche une micro-puce colorée par tokens :
         - `human_decision` → `◆` (`--warning` / `--warning-soft`)
         - `project` → `P` (`--accent` / `--accent-soft`)
         - `niche` → `C` (`--text-muted` / `--bg-subtle`)
         suivie du texte exact `rule.text`.
       - **Commandes autorisées :** `effective.allowedCommands.join(' · ')`.
     - Repli propre sur `appliedSkill` pendant le chargement.
   - **Section `Actions Plan Vivant` (0 `<form>`, actions 1-clic) :**
     - Si `selectedStep.status` est `'done' | 'skipped' | 'blocked'` :
       - Bouton **`↺ Rouvrir pour améliorer`** qui déploie un bloc compact inline (sans `<form>` : `<input type="text">` pré-rempli `"Amélioration demandée depuis la Toile"` + bouton `Confirmer la reprise` appelant `activePlanner.reopenStep(selectedStep.stepKey, reopenReason)` + `Annuler`).
     - Sur toute étape :
       - Bouton **`Promouvoir dans le Gabarit Chaîne`** (`activePlanner.promoteStepToTemplate(selectedStep.stepKey)`), désactivé si `locked` ou en cours.
   - **Section `Journal des révisions & reçus` :**
     - Afficher les reçus de l'étape avec ton visuel distinct pour `passed` (`ok`), `failed`/`escalated` (`ko`), `refined` (« Affiné »), `reopened` (« ↺ Rouvert »).

### 4.5 `SidebarActivePlanTracker.svelte` (< 9,5 Ko) & `WorkPanelDecisionQueue.svelte` (< 20 Ko)
1. **`SidebarActivePlanTracker.svelte` :**
   - Si `activePlanner.projectSkills.length > 0`, afficher une micro-puce `+{activePlanner.projectSkills.length}P` à droite du titre.
   - Dans la liste dépliée des étapes, afficher un petit `↺` discret à droite de toute étape ayant `activePlanner.hasRevisionsForStep(step.stepId)`.
2. **`autopilot.svelte.ts` & `WorkPanelDecisionQueue.svelte` :**
   - Ajouter `saveAsProjectSkill?: boolean;` et `projectSkillScope?: 'phase' | 'project';` dans `DecisionResolvePayload` (`autopilot.svelte.ts`).
   - Dans `WorkPanelDecisionQueue.svelte`, ajouter `saveAsProjectSkill: boolean` dans `Draft` (défaut `false`) et, juste sous la case *« Mémoriser comme directive pour mes agents »* des cartes `choice` et `review_segment`, ajouter la case :
     *« Appliquer comme Skill Projet sur cette phase »* (envoie `saveAsProjectSkill: true, projectSkillScope: 'phase'` dans `resolvePayload`).

---

## Étape 5 — Garde-fous CI & Portes de Validation Séquentielles (`--jobs 2`)

### 5.1 Mise à jour des 2 tests de contrat Rust
1. Dans `src/active_planner/benchmark_e2e_tests.rs::planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets` :
   - Ajouter `"lib/channelPlan.svelte.ts"`, `"components/planner/PlannerChannelPlanView.svelte"` et `"styles/planner-channel-plan.css"` dans le tableau `components` (vérifie `< 46 080` o, 0 `<form`, 0 couleur hex codée en dur).
2. Dans `src/ui_bridge/parity_contract_tests.rs::modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
   - Ajouter les 3 chemins exacts des nouveaux fichiers UI v2 R3.

### 5.2 Portes de validation à exécuter dans l'ordre strict (toutes à code retour 0)
1. Vérifier les fichiers protégés (`git diff --stat` + SHA-256 inchangés sur les 10 fichiers protégés).
2. Vérifier les tailles exactes sur disque (`0` fichier UI v2 source `>= 46 080` o, `0` fichier Rust `>= 204 800` o, `0 #[allow(dead_code)]`, `0 <form` et `0` couleur hex dans `components/planner/*` & `styles/planner-*.css`).
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **PASS**, `dist/index.html` et assets reconstruits.
5. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning / 0 error**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_bridge::channel_plan --jobs 2`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop channel_plan --jobs 2`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` *(vérifie notamment le test statique UI v2 mis à jour dans `benchmark_e2e_tests`)*.
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`
10. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**.
11. Rédiger `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R3-REPORT.md` avec : intégrité des 10 fichiers protégés, tableau des fichiers créés/modifiés + octets exacts, résultats exacts des 10 portes, et confirmation `0 <form` / `0` couleur hex / `0 #[allow(dead_code)]`.
