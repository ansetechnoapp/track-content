# LOT-F4-SPEC — Finitions Visuelles F3 (Étape 0), Mode Visuel « Forge de Niche » dans la Toile, Benchmark Bout-en-Bout « Petit Agent » & Clôture Qualité (6/6 PASS)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-12  
**Plan parent :** `native/track-content-desktop/docs/niche-planner-evolution/MASTER-PLAN.md`  
**Prérequis validés :** Lot F1 (`src/niche_forge/`), Lot F2 (`src/active_planner/`), Lot F3 (`SidebarActivePlanTracker.svelte` & `components/planner/*`).  
**Statut :** Lot final de clôture du Plan Directeur *Forge de Niche & Planificateur Actif sur Toile Futuriste*.  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/niche-planner-evolution/LOT-F4-REPORT.md`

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
- Chaque nouveau fichier créé dans Lot F4 :
  - `PlannerNicheForgeView.svelte` **< 18 000 octets**
  - `planner-niche-forge.css` **< 10 000 octets**
  - `src/active_planner/benchmark_e2e_tests.rs` **< 22 000 octets**
- Fichiers modifiés sous leurs plafonds :
  - `activePlanner.svelte.ts` **< 18 000 octets**
  - `PlannerCanvasScreen.svelte` **< 14 000 octets**
  - `PlannerCanvasStage.svelte` **< 14 000 octets**
  - `PlannerNodeInspector.svelte` **< 15 000 octets**
  - `planner-canvas.css` **< 15 000 octets**
  - `src/active_planner/tests.rs` **intouché** *(30 874 o — les nouveaux tests E2E vivent dans `benchmark_e2e_tests.rs`)*
- **Zéro balise `<form` :** **0** occurrence de `<form` dans `SidebarActivePlanTracker.svelte` et `resources/ui-v2/src/components/planner/*`.
- **100 % variables CSS `tokens.css` :** **0** couleur hexadécimale codée en dur (`#[0-9a-fA-F]{3,8}`) dans `planner-canvas.css`, `planner-niche-forge.css` et `components/planner/*` (compatibilité native Thème Sombre & Thème Clair).
- **Zéro `#[allow(dead_code)]`**, **0 warning Clippy**, **0 erreur `pnpm check`**, **0 mojibake UTF-8**.

### Nouveaux fichiers à créer (3 fichiers)
1. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` *(mode visuel Forge de Niche : collage rapide d'URLs de chaînes YouTube sans `<form>`, constellation créateurs, carte Style Personnalisé + `Synchroniser ADN`, grille Niche Skills + carte Gabarit 18 étapes + `Recompiler le gabarit auto` — < 18 Ko)*
2. `native/track-content-desktop/resources/ui-v2/src/styles/planner-niche-forge.css` *(styles 100 % `tokens.css` Sombre & Clair pour `PlannerNicheForgeView.svelte` — < 10 Ko)*
3. `native/track-content-desktop/src/active_planner/benchmark_e2e_tests.rs` *(3 tests d'intégration bout-en-bout hors-ligne : pipeline complet Forge → Petit Agent 18 étapes sur vraie `Composition` SQLite, récupération d'escalade humaine, et garde CI zéro-formulaire/`tokens.css`/tailles — < 22 Ko)*

### Fichiers existants à modifier (8 fichiers — modifications chirurgicales)
1. `native/track-content-desktop/resources/ui-v2/src/lib/activePlanner.svelte.ts` *(Étape 0.3 + Étape 1.1 : `workspaceMode`, `studyPack`, `template`, `batchImportReport`, actions `loadForgeDetails`, `importChannelsBatch`, `compileTemplateAuto`, `syncDnaFromStyle`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` *(Étape 0.1 + Étape 1.2 : supprimer `.pc-foot`, placer le sélecteur `[ Plan Vidéo | Forge de Niche ]`, le raccourci `Style & Skills` et le badge avis humains dans `.pc-hud-top`, monter `<PlannerNicheForgeView />`)*
3. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte` *(Étape 0.1 & 0.2 : prop `inspectorOpen`, `hasInitialFit`, recentrage sur `selectedNodeId` quand `focusRequestSeq` s'incrémente avec `!followAgent`, `followAgent = false` sur `onMiniClick`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` *(Étape 0.3 : fusionner `autoChecks` à venir `○` avec `lastCheckResults` mesurés `✓`/`✕`)*
5. `native/track-content-desktop/resources/ui-v2/src/styles/planner-canvas.css` *(Étape 0.1 : supprimer `.pc-foot*`, décaler `.pc-minimap` quand `.pc-stage.inspector-open`, masquer la mini-carte sous `720px` si l'inspecteur est ouvert)*
6. `native/track-content-desktop/src/active_planner/mod.rs` *(déclarer `#[cfg(test)] mod benchmark_e2e_tests;`)*
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer tous les fichiers UI v2 F3/F4 et `benchmark_e2e_tests.rs` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
8. `native/track-content-desktop/src/ui_v2/mod.rs` *(ajouter `("planner_canvas", false, false)` au test d'occlusion CEF existant si présent — garantit mécaniquement que la Toile masque bien le navigateur CEF)*

---

## Étape 0 — Les 3 Finitions Visuelles/UX issues de l'Audit Lot F3

### 0.1 Zéro superposition HUD / Mini-carte / Inspecteur
1. Dans `PlannerCanvasScreen.svelte` et `planner-canvas.css` :
   - **Supprimer** `<footer class="pc-foot">...</footer>` et les règles CSS `.pc-foot` / `.pc-foot-link`.
   - Déplacer le bouton compact **`Style & Skills`** (`onclick={() => activePlanner.selectNode(NICHE_CORE_ID)}`) et la pilule **`N avis`** (si `activePlanner.waitingHumanCount > 0`) directement dans `.pc-hud-top` (à côté de `.pc-pill-progress`).
   - Passer `inspectorOpen={showInspector}` à `<PlannerCanvasStage inspectorOpen={showInspector} />`.
2. Dans `PlannerCanvasStage.svelte` et `planner-canvas.css` :
   - Ajouter la classe `class:inspector-open={inspectorOpen}` sur `.pc-stage`.
   - Dans `planner-canvas.css`, ajouter :
     - `.pc-stage.inspector-open .pc-minimap { right: 360px; transition: right 220ms var(--ease-smooth); }`
     - `@media (max-width: 820px) { .pc-stage.inspector-open .pc-minimap { display: none; } }`
     - Ajuster `.pc-inspector { bottom: 12px; }` (puisque `.pc-foot` n'existe plus) et `.pc-list { inset: 62px 12px 12px; }`.

### 0.2 Recentrage fiable depuis la Sidebar & la Mini-carte (`PlannerCanvasStage.svelte`)
1. Remplacer la garde fragile `if (panX === -88 && panY === -60)` par un état booléen dédié :
   - `let hasInitialFit = $state(false);`
   - Dans `$effect` de dimensionnement : `if (!hasInitialFit && viewWidth > 0 && viewHeight > 0) { hasInitialFit = true; fitAll(); }`
2. Corriger la logique de focus :
   - Extraire `focusNode(stepId: string | null)`:
     - Si `stepId === NICHE_CORE_ID` → centre sur `layout.coreNode`.
     - Sinon cherche `layout.stepNodes.find(entry => entry.step.stepId === stepId)` et centre dessus (`Math.max(zoom, 0.85)`).
   - Maintenir `let lastFocusSeq = 0;` :
     - Quand `activePlanner.focusRequestSeq !== lastFocusSeq` (déclenché par `focusStepOnCanvas(stepId)` ou `recenterOnAgent()`), mettre à jour `lastFocusSeq` et centrer :
       - si `activePlanner.followAgent` → sur `activePlanner.activeStep?.stepId ?? null` ;
       - sinon → sur `activePlanner.selectedNodeId`.
     - Quand `activePlanner.followAgent` est `true` et que `activePlanner.activeStep?.stepId` change (avancement temps réel de l'agent), centrer automatiquement sur le nouvel `activeStep`.
3. Dans `onMiniClick(event)` :
   - Ajouter `activePlanner.followAgent = false;` avant `centerOn(worldX, worldY)` afin que le clic mini-carte reste exactement où l'utilisateur a cliqué.

### 0.3 Inspecteur fermé au chargement initial & Affichage complet des `autoChecks` attendus
1. Dans `activePlanner.svelte.ts::loadForContext` :
   - **Supprimer** le bloc `if (!this.selectedNodeId) { this.selectedNodeId = this.activeStep?.stepId ?? null; }`.
   - À la place : si `this.selectedNodeId` est défini et différent de `NICHE_CORE_ID`, et n'existe plus dans `detail.steps`, le réinitialiser à `null`. Ainsi, ouvrir la Toile montre toute la toile dégagée sans tiroir latéral imposé ; le tiroir ne s'ouvre qu'au clic utilisateur (ou depuis la Sidebar).
2. Dans `PlannerNodeInspector.svelte` :
   - Remplacer `checks = $derived(selectedStep?.lastCheckResults ?? [])` par un dérivé `mergedChecks` combinant :
     - Chaque `spec` de `selectedStep.autoChecks` apparié au premier résultat correspondant (`result.kind === spec.kind && result.label === spec.label`, ou repli sur `result.kind === spec.kind`) :
       - si mesuré → `{ state: result.passed ? 'ok' : 'ko', label: result.label || spec.label, kind: spec.kind, measured: result.measured, message: result.message }` ;
       - si pas encore exécuté → `{ state: 'pending', label: spec.label || spec.kind, kind: spec.kind, measured: spec.value, message: 'Contrôle attendu à la clôture (' + spec.operator + ')' }`.
     - Puis tout résultat restant de `lastCheckResults` non consommé (ex. `human_decision_requested`).
   - Afficher l'icône `✓` (`ok`), `✕` (`ko`) ou `○` (`pending` discret) pour chaque ligne.

---

## Étape 1 — Mode Visuel « Forge de Niche » dans `planner_canvas`

### 1.1 Extensions du store `activePlanner.svelte.ts` (< 18 Ko)
Ajouter les types TypeScript compacts :
- `NicheStudyCreatorBundle`, `NicheStudyPack`, `NichePlanTemplate`, `BatchImportItem`, `BatchImportReport` (strictement alignés sur `src/niche_forge/mod.rs`).

Ajouter les états `$state` :
- `workspaceMode = $state<'plan' | 'forge'>('plan')`
- `studyPack = $state<NicheStudyPack | null>(null)`
- `template = $state<NichePlanTemplate | null>(null)`
- `batchImportReport = $state<BatchImportReport | null>(null)`
- `importingChannels = $state(false)`
- `compilingTemplate = $state(false)`
- `syncingDna = $state(false)`

Ajouter les méthodes :
- `loadForgeDetails(channelId?: string): Promise<void>` : appelle en parallèle `niche_forge.study_pack` (`{ channelId, maxVideosPerCreator: 6 }`) et `niche_forge.template.get` (`{ channelId }`), avec garde anti-course sur le canal actif. Appelée automatiquement quand `workspaceMode === 'forge'` (et au rafraîchissement).
- `importChannelsBatch(rawText: string, syncAfter: boolean): Promise<BatchImportReport | null>` :
  - Si `!rawText.trim()`, ne rien faire.
  - Appelle `bridge.call<BatchImportReport>('niche_forge.channels.import_batch', { channelId, rawText, syncAfter })`.
  - Enregistre `this.batchImportReport = report`, recharge `loadForContext` + `loadForgeDetails`, et notifie `app.notify('success', ...)` (ou `'warning'` si `failedCount > 0`).
- `compileTemplateAuto(): Promise<void>` :
  - Appelle `bridge.call('niche_forge.template.compile', { channelId })`, recharge `loadForContext` + `loadForgeDetails`, notifie `app.notify('success', 'Gabarit de plan (18 étapes) compilé pour la niche.')`.
- `syncDnaFromStyle(): Promise<void>` :
  - Appelle `bridge.call('niche_forge.sync_dna', { channelId })`, recharge `loadForContext` + `loadForgeDetails`, notifie `app.notify('success', 'ADN de la niche synchronisé avec le Style et les Skills actifs.')`.

### 1.2 Bascule HUD dans `PlannerCanvasScreen.svelte` (< 14 Ko)
Dans `.pc-hud-top` :
1. Pilule Niche active (`channelName`, point d'accent, `${activePlanner.creators.length} chaîne(s)`).
2. **Sélecteur principal de mode :** **`[ Plan Vidéo | Forge de Niche ]`** (`activePlanner.workspaceMode`).
3. Si `workspaceMode === 'plan'` :
   - Pilule Progression (`completedCount / totalCount · progressPct %` + statut)
   - Pilule `Style & Skills` (`onclick={() => activePlanner.selectNode(NICHE_CORE_ID)}`)
   - Badge ambre `${waitingHumanCount} avis` (affiché uniquement si `waitingHumanCount > 0`)
   - Sélecteur **`[ Toile | Liste ]`** (`activePlanner.viewMode`)
4. Si `workspaceMode === 'forge'` :
   - Pilule état Forge (`Prêt synthèse multi-créateurs` si `creatorCount >= 2` sinon `${creatorCount}/2 chaînes min.`)
   - Pilule `${activePlanner.forgeSkills.length} skill(s) · gabarit ${activePlanner.template ? 'v' + activePlanner.template.version : 'à compiler'}`
5. Bouton icône `Actualiser` (recharge plan + forge).

Dans `.pc-body` :
- Si `activePlanner.workspaceMode === 'forge'` → rendre `<PlannerNicheForgeView />` (plein espace scrollable propre sous le HUD).
- Sinon → conserver la Toile (`<PlannerCanvasStage inspectorOpen={showInspector} />`) / la Liste / l'état vide / `<PlannerNodeInspector />`.

### 1.3 Vue Visuelle `PlannerNicheForgeView.svelte` (< 18 Ko) + `planner-niche-forge.css` (< 10 Ko)
Conception visuelle futuriste épurée (**0 balise `<form>`**, **0 couleur hex codée en dur**, 100 % `tokens.css`) organisée en **4 îlots visuels fluides** :

1. **Îlot 1 — Zone Express « Groupe de Chaînes YouTube » (unique geste humain) :**
   - En-tête : titre *"Constituer le groupe de chaînes de la niche"* + badge statut (`Prêt pour synthèse multi-créateurs` en `--success` dès `>= 2` chaînes, sinon ambre `--warning`).
   - Un `<textarea>` propre (`rows="3"`, placeholder `"Collez 3 à 8 liens de chaînes YouTube ou @handles (un par ligne ou séparés par virgule)..."`), une case à cocher discrète `Synchroniser les vidéos après import`, et le bouton principal **`Importer le groupe`** (désactivé si texte vide, `importingChannels` ou `workspaceHub.locked`).
   - Si `activePlanner.batchImportReport` est présent : ruban compact de résultat (`+X ajoutée(s)`, `Y déjà suivie(s)`, `Z ignorée(s)/invalide(s)`) avec pilules détaillées.
2. **Îlot 2 — Constellation des Créateurs Étudiés :**
   - Grille visuelle des créateurs issus de `studyPack?.creators ?? creators` : avatar ou initiale, nom, `@handle`, compteurs `X vidéo(s) étalons` + `Y pattern(s)` et jusqu'à 2 titres de vidéos outliers récentes en aperçu discret.
   - Si `creators.length === 0` : carte vide claire invitant à coller des liens ci-dessus.
3. **Îlot 3 — Carte « Style Personnalisé Multi-Créateurs » :**
   - Si `activePlanner.forgeStyle` existe :
     - Titre, badge `v{version}` + statut (`ready` / `draft` / `needs_refresh`), identité éditoriale.
     - **Synthèse croisée :** pilules des créateurs sources avec leurs forces adoptées (`source.creatorTitle` → `adoptedStrengths`).
     - **6 repères chiffrés** en grille compacte (`Hook`, `Pacing / Max statique`, `LUFS`, `World`, `Arc`, `Miniature`) + règles `avoidRules`.
     - Bouton **`Synchroniser ADN`** (`syncDnaFromStyle()`, désactivé si `syncingDna` ou `workspaceHub.locked`).
   - Sinon : carte élégante *"Style synthétisé automatiquement par l'agent Architecte"* avec bouton 1-clic **`Copier study-pack`** (`track-content-desktop niche-forge study-pack`).
4. **Îlot 4 — Niche Skill Pack & Gabarit de Plan (18 étapes) :**
   - Liste visuelle des `NicheSkillRecord` groupés ou badgés par phase : titre, `slug`, priorité, statut actif/inactif, règles impératives (jusqu'à 4 affichées + `+N`), et compteur `X auto-checks`.
   - Carte **Gabarit de Plan Compilé** : `v{version}`, nombre d'étapes (`18` par défaut), résumé des étapes à validation humaine (`◆`), et bouton 1-clic **`Recompiler le gabarit auto`** (`compileTemplateAuto()`, désactivé si `compilingTemplate` ou `workspaceHub.locked`).

---

## Étape 2 — Suite Bout-en-Bout « Petit Agent » & Contrat Statique CI (`src/active_planner/benchmark_e2e_tests.rs`)

Créer `native/track-content-desktop/src/active_planner/benchmark_e2e_tests.rs` (déclaré dans `src/active_planner/mod.rs` sous `#[cfg(test)] mod benchmark_e2e_tests;`) contenant ces **3 tests obligatoires** (100 % hors-ligne, bases temporaires isolées dans `std::env::temp_dir()`) :

1. **`small_agent_e2e_niche_forge_to_verified_18_step_completion` :**
   - **Phase Forge :** importe 3 chaînes YouTube en un bloc `rawText` via `import_channels_batch`, insère des vidéos longues + patterns horodatés, vérifie `study_pack(None, 6).ready_for_multi_creator_synthesis == true`, sauvegarde un `NicheStyleProfile` multi-créateurs (`status = "ready"`, `maxStaticSpanSec = 3.0`, `targetLufs = -15.0`, `defaultWorldId = "noir_investigation"`), enregistre 4 `NicheSkillRecord` (`script`, `audio`, `visuals`, `assembly`), appelle `sync_dna`, et compile le gabarit auto de 18 étapes (`compile_template`).
   - **Phase Petit Agent :** appelle `init_plan("proj_small_agent_e2e", None)` puis exécute une boucle strictement autonome qui n'appelle **que** `next_mission_with_sync` → (action déterministe minimale + `complete_step`, ou `block_step(requestDecision: true)` + résolution humaine simulée sur les 4 étapes à gate humain).
   - **Assertions strictes :**
     - À chaque tour de boucle : `packet.budget_bytes <= 6_000` ET `serde_json::to_vec(&packet).unwrap().len() <= 6_000`.
     - Sur les étapes de montage/visuels (`visual_coverage_check`, `timeline_rough_cut`, `stage_25d_and_motion_pass`), une vraie `Composition` SQLite est persistée via `StudioStore::save_composition` avec clips espacés de `2,5 s`, zéro chevauchement et `StageWorldConfig { world_id: "noir_investigation", ... }`.
     - Sur `audio_lufs_mix`, `metrics.measuredLufs = -15.0` passe le contrôle `target_lufs_range` (`[-16.5, -13.5]`).
     - À la sortie de boucle : `detail.plan.status == "completed"`, `detail.plan.completed_steps == 18`, toutes les 18 étapes sont `done`, et les reçus persistés dans `active_plan_receipts` contiennent 18 succès.

2. **`small_agent_e2e_recovers_from_composition_failure_and_human_escalation` :**
   - Configure un gabarit avec une étape exigeant `max_static_span_sec <= 3.0` et `zero_clip_overlap`.
   - Le petit agent persiste une `Composition` défectueuse (1 seul clip statique de `6,0 s` + chevauchement) et appelle `complete_step` 3 fois → la 3e tentative renvoie `passed == false`, `escalated == true`, `decision_id.is_some()`, et bascule étape + plan en `waiting_human`.
   - L'humain résout la carte via `autopilot.resolve_decision` → `next_mission_with_sync` renvoie `synced == true`, `step.status == "active"`, `step.attempt_count == 0`.
   - Le petit agent corrige la `Composition` (3 clips non chevauchants de `2,0 s`) → `complete_step` passe (`passed == true`).

3. **`planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets` :**
   - Inspecte sur disque (`CARGO_MANIFEST_DIR`) :
     - `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte`
     - `resources/ui-v2/src/components/planner/{plannerCanvasLayout.ts,PlannerStepCard.svelte,PlannerNodeInspector.svelte,PlannerCanvasStage.svelte,PlannerCanvasScreen.svelte,PlannerNicheForgeView.svelte}`
     - `resources/ui-v2/src/styles/{planner-canvas.css,planner-niche-forge.css}`
     - `resources/ui-v2/src/lib/activePlanner.svelte.ts`
   - Vérifie mécaniquement :
     - **0** balise `<form` (insensible à la casse) dans tous ces fichiers ;
     - **0** couleur hex (`#[0-9a-fA-F]{3,8}`) dans `planner-canvas.css`, `planner-niche-forge.css` et les composants `planner/*` ;
     - chaque fichier UI v2 listé pèse strictement **< 46 080 octets** (`45 Ko`).

---

## Étape 3 — Contrats, Occlusion CEF & Clôture Porte Qualité Complète (6/6 PASS)

1. Mettre à jour `src/ui_bridge/parity_contract_tests.rs` pour lister les fichiers F3 & F4 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
   - `resources/ui-v2/src/lib/activePlanner.svelte.ts`
   - `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte`
   - `resources/ui-v2/src/components/planner/plannerCanvasLayout.ts`
   - `resources/ui-v2/src/components/planner/PlannerStepCard.svelte`
   - `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte`
   - `resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte`
   - `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte`
   - `resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte`
   - `resources/ui-v2/src/styles/planner-canvas.css`
   - `resources/ui-v2/src/styles/planner-niche-forge.css`
   - `src/active_planner/benchmark_e2e_tests.rs`
2. Dans `src/ui_v2/mod.rs` (test de visibilité CEF autour de la ligne 671), ajouter le cas `("planner_canvas", false, false)` pour verrouiller mécaniquement que le navigateur CEF reste masqué quand `planner_canvas` est actif.

### Portes de Validation Séquentielles Obligatoires (Clôture du Programme F1–F4)
Exécuter séquentiellement dans cet ordre (sans sauter aucune porte) :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **PASS** (`dist/index.html` + chunks reconstruits)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` → **≥ 20/20 PASS** (17 existants + 3 nouveaux tests `benchmark_e2e_tests`)
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2` → **PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2` → **PASS**
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2` → **PASS**
9. **Porte Qualité Complète SANS `-SkipTests` :**
   `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2` → **6/6 PASS (`FAIL: 0, WARN: 0`)**
10. Rédiger `native/track-content-desktop/docs/niche-planner-evolution/LOT-F4-REPORT.md` avec : liste de tous les fichiers créés/modifiés + tailles exactes en octets, résultats exacts des 9 portes (incluant la suite complète de tests Cargo de la Porte 9), preuve `0 <form>`, `0` hex en dur, `0 #[allow(dead_code)]`, et preuve que tous les fichiers protégés sont strictement intacts.
