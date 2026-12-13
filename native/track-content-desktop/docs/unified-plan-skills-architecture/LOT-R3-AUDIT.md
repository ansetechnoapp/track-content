# LOT-R3-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-R3

Date : 2026-12-13  
Périmètre audité : **19 fichiers** (100 % des 3 nouveaux fichiers UI v2 + 10 fichiers UI v2 modifiés + 4 fichiers Rust + `LOT-R3-REPORT.md` + `maintenance-gate-report.md` + vérification directe des DTOs de `src/active_planner/mod.rs` et `skill_resolver.rs`)  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 critiques, 2 hauts) avant validation officielle du Lot R3 et lancement du Lot R4.**

---

## Garde-fous absolus pendant les corrections
- **10 fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `resources/ui-v2/pnpm-lock.yaml`, `src/storage.rs` (203 436 o), `src/active_planner/tests.rs` (30 874 o), `resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o), `resources/ui-v2/src/lib/state.svelte.ts` (31 917 o), `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` (44 176 o), `scripts/bridge-watch.ps1`.
- **Plafonds stricts :** 0 fichier UI v2 source >= `46 080` o (tous les plafonds R3 de `LOT-R3-SPEC.md` maintenus), 0 fichier Rust >= `204 800` o.
- **Règles statiques CI (`benchmark_e2e_tests.rs`) :** `0 <form>`, `0` couleur hexadécimale codée en dur (`#...`) dans `components/planner/*`, `SidebarActivePlanTracker.svelte` et `styles/planner-*.css`, `0 #[allow(dead_code)]`, `0 error` `svelte-check`, `0 warning` Clippy (`--bins --tests -- -D warnings`).
- **Points déjà validés (à conserver tels quels) :** Étape 0 Rust (`ui_bridge/channel_plan.rs` + `agent_cli/channel_plan.rs`), `shellPushHandlers.ts`, `WorkPanelDecisionQueue.svelte` + `autopilot.svelte.ts`, `PlannerNicheForgeView.svelte`, `PlannerCanvasStage.svelte`, `benchmark_e2e_tests.rs` et `parity_contract_tests.rs`.

---

## Correctif 1 (CRITIQUE — Désalignement exact des contrats JSON Rust ↔ TypeScript sur `projectSkills`, `EffectiveStepSkill` & `PromoteSkillReport`)

### Défauts vérifiés contre `src/active_planner/mod.rs` et `src/ui_bridge/active_planner.rs`
1. **`activePlanner.svelte.ts` (ligne 357) :** `active_planner.project_skills.list` retourne `{ "projectSkills": [...] }` (cf. `src/ui_bridge/active_planner.rs`), mais le store appelle `asList<ProjectSkillRecord>(projectSkillsRaw, 'skills')`. Résultat : **`this.projectSkills` est systématiquement vide (`[]`)** — aucun badge `+P`/`◆P`, aucune liste dans le Noyau, aucune puce `+{n}P` dans la Sidebar.
2. **Champs TS désalignés de `src/active_planner/mod.rs` (vérifiés ligne par ligne) :**
   - `ProjectSkillRecord` : Rust sérialise `accountId`, `baseNicheSkillSlug`, `originDecisionId` *(pas `sourceDecisionId`)* et `origin` dans `'topic_seed' | 'agent_discovered' | 'human_decision'` *(pas `'agent_learned'`)*.
   - `GlobalSkillHintDigest` : Rust sérialise `{ id, section, title, summary, useWhen }` *(pas `slug` !)*. Dans `PlannerNodeInspector.svelte`, `{#each effective.globalHints as hint (hint.slug)}` utilise `undefined` comme clé et **fait planter Svelte 5 (`each_key_duplicate`)** dès qu'un Niche Skill hérite de >= 2 skills globaux.
   - `EffectiveRuleItem` : Rust sérialise `{ text, source, sourceId: string }`.
   - `EffectiveStepSkill` : Rust sérialise `{ projectId, stepId, stepKey, phase, baseNicheSkillSlug, baseNicheSkillTitle, objective, globalHints, rules, parameters, allowedCommands, autoChecks, appliedProjectSkillIds, appliedProjectSkillSlugs }` *(pas `nicheSkillId`, `nicheSkillTitle`, `extendsGlobalSkills`)*.
   - `PromoteSkillReport` : Rust sérialise `{ projectSkill, nicheSkill, createdNewNicheSkill }` *(pas `projectSkillId` ni `createdNew` — `report.createdNew` vaut toujours `undefined`)*.
   - `PromoteStepReport` : Rust sérialise `{ step, template, createdNewTemplateStep }` *(pas `stepKey` ni `templateId`)*.
3. **`PlannerNodeInspector.svelte` (`promoteProjectSkillToNiche`) :** passe systématiquement `'assembly'` quand `scopeKind !== 'phase'`, ce qui écrase la phase réelle d'un Skill Projet de portée `'step'` (alors que Rust déduit automatiquement la phase de l'étape quand `phase` est omis).

### Corrections exactes
1. Dans `resources/ui-v2/src/lib/activePlanner.svelte.ts` :
   - Remplacer `asList<ProjectSkillRecord>(projectSkillsRaw, 'skills')` par `asList<ProjectSkillRecord>(projectSkillsRaw, 'projectSkills')` (et le type de réponse par `{ projectSkills?: ProjectSkillRecord[] } | ProjectSkillRecord[]`).
   - Aligner exactement les 5 interfaces TS sur `src/active_planner/mod.rs` :
     - `ProjectSkillRecord` : ajouter `accountId: string`, `baseNicheSkillSlug: string | null`, remplacer `sourceDecisionId` par `originDecisionId: string | null`, et `'agent_discovered'` dans l'union `origin`.
     - `EffectiveRuleItem` : `sourceId: string`.
     - `GlobalSkillHintDigest` : `{ id: string; section: string; title: string; summary: string; useWhen: string }`.
     - `EffectiveStepSkill` : `{ projectId: string; stepId: string; stepKey: string; phase: string; baseNicheSkillSlug: string | null; baseNicheSkillTitle: string | null; objective: string; globalHints: GlobalSkillHintDigest[]; rules: EffectiveRuleItem[]; parameters: unknown; allowedCommands: string[]; autoChecks: AutoCheckSpec[]; appliedProjectSkillIds: string[]; appliedProjectSkillSlugs: string[] }`.
     - `PromoteSkillReport` : `{ projectSkill: ProjectSkillRecord; nicheSkill: NicheSkillRecord; createdNewNicheSkill: boolean }` — et utiliser `report.createdNewNicheSkill` dans le toast de `promoteProjectSkillToNiche`.
     - `PromoteStepReport` : `{ step: ActivePlanStepRecord; template: NichePlanTemplate; createdNewTemplateStep: boolean }`.
2. Dans `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` :
   - Clé `globalHints` : `{#each effective.globalHints as hint (hint.id)}` avec `title={hint.useWhen ? `${hint.summary} — ${hint.useWhen}` : hint.summary}`.
   - Clé `effective.rules` : `{#each effective.rules as rule, index (`${rule.source}:${rule.sourceId}:${index}`)}` et provenance sécurisée :
     `const tag = rule.source === 'human_decision' ? '◆' : rule.source === 'niche' ? 'C' : 'P';`
     `const cls = rule.source === 'human_decision' ? 'h' : rule.source === 'niche' ? 'c' : 'p';`
   - Sur le bouton **`Promouvoir vers la Chaîne`** : ne passer `phase` que si `pSkill.scopeKind === 'project'` (`activePlanner.activeStep?.phase || 'assembly'`), et laisser `undefined` pour `'phase'` et `'step'` afin que Rust préserve la phase exacte.

---

## Correctif 2 (CRITIQUE — Superposition du HUD et de la carte vide sur `Plan Chaîne` + `refresh()` incomplet)

### Défauts constatés
1. **`PlannerCanvasScreen.svelte` :**
   - Ligne 185 : `{#if plan && !isForge}` affiche la barre `.pc-progress-rail` du Plan Projet en mode `Plan Chaîne`.
   - Ligne 228 : `{#if !plan && !isForge && activePlanner.viewMode === 'canvas'}` affiche la carte flottante `.pc-empty-card` (« Aucun plan actif sur ce projet ») **par-dessus `PlannerChannelPlanView`** dès qu'aucun plan projet n'est ouvert !
   - `refresh()` recharge `activePlanner` et `forge`, mais **n'actualise pas `channelPlan.loadBoard()`** quand on est en mode `Plan Chaîne`.
2. **`styles/planner-channel-plan.css` :**
   - `.pcp-root` est en flux statique (`padding: 18px 20px 28px; height: 100%;`) alors que `.pc-hud-top` est en `position: absolute; top: 12px; left: 12px; right: 12px;` (hauteur ~44 px). Résultat : **le HUD supérieur recouvre l'en-tête « Piliers & Séries de la chaîne » et le bouton Actualiser**.

### Corrections exactes
1. Dans `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` :
   - Remplacer `{#if plan && !isForge}` par `{#if plan && mode === 'plan'}`.
   - Remplacer `{#if !plan && !isForge && activePlanner.viewMode === 'canvas'}` par `{#if !plan && mode === 'plan' && activePlanner.viewMode === 'canvas'}`.
   - Dans `refresh()` : si `isChannel`, appeler `void channelPlan.loadBoard({ quiet: false });` en plus du rechargement contexte.
2. Dans `resources/ui-v2/src/styles/planner-channel-plan.css` :
   - Positionner `.pcp-root` exactement sous le HUD (comme `.pc-list` et `.pnf`) :
     ```css
     .pcp-root {
       position: absolute;
       inset: 62px 0 0;
       display: flex;
       flex-direction: column;
       gap: 14px;
       padding: 8px 16px 28px;
       overflow-y: auto;
     }
     ```

---

## Correctif 3 (CRITIQUE — Remplacement des variables CSS inexistantes par les vrais jetons de `tokens.css`)

### Défauts constatés
`tokens.css` définit `--accent-fg`, `--error`, `--error-soft`, `--radius-panel`, `--radius-card`, `--radius-capsule`, `--radius-sm`, `--radius-pill` — et **ne définit pas** `--text-on-accent`, `--danger`, `--danger-soft`, `--radius-lg`, `--radius-md`, `--text-md`, `--text-sm`, `--text-xs`.
Conséquences directes : bouton primaire `.pcp-btn.primary` illisible, bannière `.pcp-error` et survol `.pcp-icon-btn.danger` sans couleur, rayons et tailles de police invalides (Clair & Sombre).

### Corrections exactes
1. Dans `resources/ui-v2/src/styles/planner-channel-plan.css`, remplacer **toutes** les variables hors `tokens.css` :
   - `var(--text-on-accent)` → `var(--accent-fg)`
   - `var(--danger)` → `var(--error)`
   - `var(--danger-soft)` → `var(--error-soft)`
   - `var(--radius-lg)` → `var(--radius-panel)`
   - `var(--radius-md)` → `var(--radius-card)` (pour `.pcp-card`, `.pcp-empty*`, `.pcp-ok-line`) et `var(--radius-capsule)` (pour `.pcp-pillar-pill`, `.pcp-bucket-btn`)
   - `var(--text-md)` → `14px`
   - `var(--text-sm)` → `12.5px`
   - `var(--text-xs)` → `11px`
2. Dans `resources/ui-v2/src/styles/planner-canvas.css` (`.pc-reopen-input`) :
   - Remplacer `font-size: var(--text-xs);` par `font-size: 11px;`.

---

## Correctif 4 (HAUT — Garde PIN `workspaceHub.locked` & nullabilité `pillarId`)

### Défauts constatés
1. Dans `PlannerChannelPlanView.svelte`, aucun bouton de mutation (`Approuver`, `Lancer (forcer)`, `Lancer en Projet`, `Marquer publié`, `↑`, `↓`, `✕`) ne vérifie `workspaceHub.locked`.
2. Dans `PlannerNodeInspector.svelte`, aucun des 3 boutons de mutation Plan Vivant (`Promouvoir vers la Chaîne`, `↺ Rouvrir pour améliorer` / `Confirmer la reprise`, `Promouvoir dans le Gabarit Chaîne`) ne vérifie `workspaceHub.locked`.
3. Dans `channelPlan.svelte.ts`, `ChannelPlanItemRecord.pillarId` est typé `string` alors que `src/channel_plan/mod.rs` renvoie `Option<String>` (`string | null`).

### Corrections exactes
1. Dans `resources/ui-v2/src/lib/channelPlan.svelte.ts` : typer `pillarId: string | null;`.
2. Dans `resources/ui-v2/src/components/planner/PlannerChannelPlanView.svelte` :
   - Ajouter `const locked = $derived(workspaceHub.locked);`.
   - Passer `disabled={busy || locked}` sur tous les boutons de mutation (`Approuver`, `Lancer (forcer)`, `Lancer en Projet`, `Marquer publié`, `↑`, `↓`, `✕`).
   - Typer `function pillarTitle(pillarId: string | null): string` (`if (!pillarId) return 'Sans pilier';`).
   - Utiliser `app.copyText(cmd, 'Commande copiée dans le presse-papiers.')` dans `copyCli` (cohérent avec `PlannerCanvasScreen.svelte` et `PlannerNicheForgeView.svelte`).
3. Dans `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` :
   - Ajouter `const locked = $derived(workspaceHub.locked);`.
   - Désactiver avec `locked || ...` les boutons `Promouvoir vers la Chaîne`, `↺ Rouvrir pour améliorer`, `Confirmer la reprise` et `Promouvoir dans le Gabarit Chaîne`.

---

## Correctif 5 (HAUT — Styles manquants dans `SidebarActivePlanTracker.svelte` & collisions de layout dans `PlannerNodeInspector.svelte`)

### Défauts constatés
1. `SidebarActivePlanTracker.svelte` utilise `.sapt-pill` (`+{n}P`) et `.sapt-rev` (`↺`) sans aucune règle CSS dans `<style>`.
2. Dans `PlannerNodeInspector.svelte` :
   - `.pc-skill-row` impose une seule ligne horizontale (`display: flex; align-items: center; justify-content: space-between;`), ce qui écrase les cartes multi-lignes des Skills Chaîne avec badges `G · …` et des Skills Projet avec note + bouton Promouvoir.
   - `.pc-rule-list li::before { content: '•'; position: absolute; left: 2px; }` se superpose au badge `C`/`P`/`◆` sur `<li class="pc-eff-rule">`.

### Corrections exactes
1. Dans `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte` (`<style>`) :
   ```css
   .sapt-pill {
     margin-left: auto;
     flex: none;
     padding: 0 5px;
     border-radius: var(--radius-pill);
     background: var(--accent-soft);
     color: var(--accent);
     font-size: 8.5px;
     font-weight: 700;
     line-height: 14px;
   }
   .sapt-rev {
     flex: none;
     font-size: 9.5px;
     color: var(--warning);
   }
   ```
2. Dans `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` :
   - Wrapper le titre + chip de chaque Niche Skill dans `<div class="pc-skill-head">` (comme les Skills Projet) et passer `.pc-skill-row` en colonne :
     ```css
     .pc-skill-row {
       display: flex;
       flex-direction: column;
       align-items: stretch;
       gap: 4px;
       padding: 5px 7px;
       border-radius: var(--radius-sm);
       border: 1px solid var(--border-subtle);
       background: var(--bg-surface);
     }
     ```
   - Empêcher la puce `•` sur les règles effectives :
     ```css
     .pc-rule-list li:not(.pc-eff-rule) { padding-left: 10px; position: relative; }
     .pc-rule-list li:not(.pc-eff-rule)::before { content: '•'; position: absolute; left: 2px; color: var(--accent); }
     .pc-rule-list li.pc-eff-rule { padding-left: 0; }
     ```

---

## Revalidation Séquentielle Obligatoire (toutes à code retour 0, `--jobs 2`)

Exécuter **dans cet ordre strict** après les 5 correctifs, puis ajouter une section `## 5. Revalidation post-audit R3` dans `native/track-content-desktop/docs/unified-plan-skills-architecture/LOT-R3-REPORT.md` :

1. Vérifier les 10 fichiers protégés (`git diff --name-only` vide) + tailles exactes sur disque de tous les fichiers UI v2 touchés (`< 46 080` o et sous les plafonds de `LOT-R3-SPEC.md`).
2. Vérifier **0 variable CSS inexistante** (`rg "text-on-accent|danger-soft|--danger|--radius-lg|--radius-md|--text-md|--text-sm|--text-xs" native/track-content-desktop/resources/ui-v2/src/styles/planner-*.css` → 0 résultat).
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error**.
4. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **PASS** (`dist/` reconstruit).
5. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning / 0 error**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` *(valide `planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets`)*.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`
8. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**.
