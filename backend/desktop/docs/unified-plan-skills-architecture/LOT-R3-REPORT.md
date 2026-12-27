# LOT-R3-REPORT — Cockpit UI v2 3 Modes, Skill Effectif (`G/C/P/H`), Actions Plan Vivant & Boucle Décision ◆ → Skill Projet

**Date :** 2026-12-13  
**Statut :** **VALIDÉ — 10 / 10 portes à code retour 0**

---

## 1. Intégrité des 10 fichiers protégés

Vérifié par `git diff --name-only` : **0 modification** sur les 10 fichiers protégés :
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/src/active_planner/tests.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

---

## 2. Fichiers créés et modifiés (tailles exactes sur disque)

### Nouveaux fichiers UI v2 (3)
| Fichier | Taille (octets) | Plafond |
|---|---:|---:|
| `resources/ui-v2/src/lib/channelPlan.svelte.ts` | 9 374 | < 14 000 |
| `resources/ui-v2/src/components/planner/PlannerChannelPlanView.svelte` | 12 872 | < 18 000 |
| `resources/ui-v2/src/styles/planner-channel-plan.css` | 4 807 | < 10 000 |

### Fichiers UI v2 modifiés (10)
| Fichier | Taille (octets) | Plafond |
|---|---:|---:|
| `resources/ui-v2/src/lib/state/shellPushHandlers.ts` | 6 991 | < 46 080 |
| `resources/ui-v2/src/lib/activePlanner.svelte.ts` | 24 448 | < 26 000 |
| `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` | 9 920 | < 14 000 |
| `resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` | 12 134 | < 14 000 |
| `resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte` | 11 324 | < 13 000 |
| `resources/ui-v2/src/components/planner/PlannerStepCard.svelte` | 11 834 | < 13 000 |
| `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` | 19 899 | < 22 000 |
| `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte` | 8 108 | < 9 500 |
| `resources/ui-v2/src/lib/autopilot.svelte.ts` | 9 678 | < 46 080 |
| `resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte` | 18 244 | < 20 000 |
| `resources/ui-v2/src/styles/planner-canvas.css` | 15 018 | < 46 080 |

### Fichiers Rust modifiés (4)
- `native/track-content-desktop/src/ui_bridge/channel_plan.rs` *(tolérance `params/request = null` + test unitaire)*
- `native/track-content-desktop/src/agent_cli/channel_plan.rs` *(émission `app.refresh_requested` sur `launch` CLI)*
- `native/track-content-desktop/src/active_planner/benchmark_e2e_tests.rs` *(ajout des 3 nouveaux fichiers UI v2 dans le test statique)*
- `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajout des 3 nouveaux fichiers UI v2 dans le contrat de parité)*

---

## 3. Règles statiques & Qualité

- **`0` balise `<form>`** dans `SidebarActivePlanTracker.svelte`, `lib/channelPlan.svelte.ts`, `lib/activePlanner.svelte.ts` et `components/planner/*`.
- **`0` couleur hexadécimale codée en dur** dans `styles/planner-*.css` et `components/planner/*` (100 % variables `tokens.css`).
- **`0` `#[allow(dead_code)]` ajouté**.
- **`0` fichier UI v2 >= 46 080 octets** et **`0` fichier Rust >= 204 800 octets**.

---

## 4. Résultats des 10 portes de validation (`--jobs 2`)

1. **Fichiers protégés :** PASS (`git diff --name-only` vide sur les 10 fichiers protégés).
2. **Tailles & règles statiques :** PASS (`0` fichier hors budget).
3. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check` :** PASS (`0 errors`).
4. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build` :** PASS (`dist/index.html` + 93 assets construits).
5. **`cargo clippy --bins --tests --jobs 2 -- -D warnings` :** PASS (`0 warning / 0 error`).
6. **`cargo test ... ui_bridge::channel_plan --jobs 2` :** PASS (`2 passed; 0 failed`).
7. **`cargo test ... channel_plan --jobs 2` :** PASS (`16 passed; 0 failed`).
8. **`cargo test ... active_planner --jobs 2` :** PASS (`36 passed; 0 failed`).
9. **`cargo test ... parity_contract_tests --jobs 2` :** PASS (`3 passed; 0 failed`).
10. **`Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` :** PASS (`FAIL: 0, WARN: 0`).

---

## 5. Revalidation post-audit R3

Date : 2026-12-13 — Application intégrale des 5 correctifs chirurgicaux de `LOT-R3-AUDIT.md`, puis 8 portes exécutées séquentiellement (`--jobs 2`).

### 5.1 Correctifs appliqués

1. **Correctif 1 — Contrats JSON Rust ↔ TypeScript** (`lib/activePlanner.svelte.ts`, `components/planner/PlannerNodeInspector.svelte`) :
   - `active_planner.project_skills.list` lit désormais la clé `projectSkills` (`asList<ProjectSkillRecord>(projectSkillsRaw, 'projectSkills')`).
   - `ProjectSkillRecord` aligné (`accountId`, `baseNicheSkillSlug`, `originDecisionId`, origine `agent_discovered`).
   - `EffectiveRuleItem.sourceId: string`, `GlobalSkillHintDigest { id, section, title, summary, useWhen }`.
   - `EffectiveStepSkill` aligné (`projectId`, `stepId`, `stepKey`, `phase`, `baseNicheSkillSlug`, `baseNicheSkillTitle`, `globalHints`, `rules`, `parameters`, `allowedCommands`, `autoChecks`, `appliedProjectSkillIds`, `appliedProjectSkillSlugs`).
   - `PromoteSkillReport { projectSkill, nicheSkill, createdNewNicheSkill }` et toast sur `report.createdNewNicheSkill` ; `PromoteStepReport { step, template, createdNewTemplateStep }`.
   - Clé `globalHints` sur `hint.id` (plus de `each_key_duplicate`), clé `rules` `${rule.source}:${rule.sourceId}:${index}`, provenance `niche → C`, sinon `P`, humain `◆`.
   - Promotion de skill : `phase` transmis uniquement si `scopeKind === 'project'`, `undefined` sinon.
2. **Correctif 2 — Superposition HUD / carte vide** (`PlannerCanvasScreen.svelte`, `styles/planner-channel-plan.css`) :
   - Rail de progression et carte vide limités à `mode === 'plan'`.
   - `refresh()` actualise aussi `channelPlan.loadBoard({ quiet: false })` en mode `Plan Chaîne`.
   - `.pcp-root` positionné sous le HUD (`position: absolute; inset: 62px 0 0;`).
3. **Correctif 3 — Jetons CSS réels** : `--text-on-accent → --accent-fg`, `--danger(-soft) → --error(-soft)`, `--radius-lg → --radius-panel`, `--radius-md → --radius-card` / `--radius-capsule`, `--text-md/sm/xs → 14px / 12.5px / 11px`, plus `.pc-reopen-input` en `11px`.
4. **Correctif 4 — Garde PIN & nullabilité** : `ChannelPlanItemRecord.pillarId: string | null`, `pillarTitle(pillarId: string | null)`, `copyCli` via `app.copyText`, `locked = $derived(workspaceHub.locked)` et `disabled={busy || locked}` sur tous les boutons de mutation de `PlannerChannelPlanView.svelte` et `PlannerNodeInspector.svelte`.
5. **Correctif 5 — Styles & collisions** : `.sapt-pill` / `.sapt-rev` ajoutés dans `SidebarActivePlanTracker.svelte` ; `.pc-skill-row` en colonne avec `.pc-skill-head` pour les Niche Skills ; puce `•` limitée à `li:not(.pc-eff-rule)`.

### 5.2 Portes de revalidation (code retour 0 sur chacune)

1. **Fichiers protégés :** PASS — `git diff --name-only` ne contient aucun des 10 fichiers protégés.
2. **Tailles réelles (octets, plafond 46 080) :** PASS — `SidebarActivePlanTracker.svelte` 8 437 · `PlannerNodeInspector.svelte` 20 389 · `PlannerCanvasScreen.svelte` 9 999 · `PlannerChannelPlanView.svelte` 12 909 · `activePlanner.svelte.ts` 24 645 · `channelPlan.svelte.ts` 9 378 · `planner-canvas.css` 15 008 · `planner-channel-plan.css` 4 736.
3. **Contrôle variables CSS hors `tokens.css` :** PASS — `rg "text-on-accent|danger-soft|--danger|--radius-lg|--radius-md|--text-md|--text-sm|--text-xs" styles/planner-*.css` → 0 résultat.
4. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check` :** PASS — `0 errors`, 75 warnings (préexistants).
5. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build` :** PASS — `dist/` reconstruit, 93 fichiers dans `dist/assets/`.
6. **`cargo clippy --bins --tests --jobs 2 -- -D warnings` :** PASS — 0 warning / 0 error.
7. **`cargo test ... active_planner --jobs 2` :** PASS — `36 passed; 0 failed` (inclut `planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets`).
8. **`cargo test ... parity_contract_tests --jobs 2` :** PASS — `3 passed; 0 failed`.
9. **`Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` :** PASS — `Overall Status : PASS (FAIL: 0, WARN: 0)`.

### 5.3 Garde-fous statiques

- `0` `#[allow(dead_code)]` ajouté, `0` balise `<form>`, `0` couleur hexadécimale codée en dur dans les fichiers UI v2 du périmètre.
- `0` fichier UI v2 >= 46 080 octets, `0` fichier Rust >= 204 800 octets (gate 2 du rapport de maintenance).

**Verdict : les 5 correctifs sont appliqués et les 8 portes passent à code retour 0.** La revue visuelle réelle des écrans (Clair & Sombre) reste à faire côté application lancée.
