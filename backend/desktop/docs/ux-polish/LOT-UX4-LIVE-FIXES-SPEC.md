# LOT-UX4-LIVE-FIXES-SPEC — Correctifs Chirurgicaux des 5 Bugs Visuels & de Synchronisation Détectés en Inspection Live

Date : 2026-12-15  
Contexte : 5 défauts réels observés sur les captures live de l'application (`--ui=v2`, commit `51e00e27`, 3 niches Tri-Pôles actives + EP01 ASML `15/18` `waiting_human`).  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/ux-polish/LOT-UX4-LIVE-FIXES-REPORT.md`

---

## 0. Fichiers Protégés & Garde-fous Absolus

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

### 0.2 Contraintes Qualité & Modularité
- **0 fichier Rust `> 204 800` o**, **0 fichier UI v2 `> 46 080` o**.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`**, **0 `<form>` sous `components/planner/`**, **0 nouvelle couleur hexadécimale codée en dur** (100 % jetons `tokens.css` Clair & Sombre).
- **`svelte-check` à `0 errors and 0 warnings`**, **`cargo clippy --bins --tests -- -D warnings` à `0 warning`**.
- **Ne pas modifier la base SQLite utilisateur ni les projets pilotes (`00000017`, `00000018`, `00000019`)** pendant la validation (tests isolés uniquement).

---

## 1. Bug #1 — Collision Timecode / Contrôles de Lecture dans la Barre de Transport de l'Aperçu

### Cause racine vérifiée
Dans `resources/ui-v2/src/styles/studio-layout.css` (`.stage-transport`) et `studio-preview.css` (`.stage-tc-group` avec `min-width: 0`), la largeur minimale cumulée des 3 groupes (`00:00.00` + `TC` + 7 boutons de transport + vitesse + mute + plein écran + agrandir) dépasse `420 px`. En disposition 3 colonnes (~340–400 px pour l'aperçu), `.stage-tc-group` se contracte sous sa largeur texte et `00:00.00` chevauche les boutons `|◀` / `◀` et `TC`.

### Correctif chirurgical (`PreviewTransportBar.svelte` + `studio-preview.css` + `studio-layout.css`)
1. Dans `resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte` :
   - Ajouter la classe `stage-btn-secondary` sur les 4 boutons secondaires de transport (`skipStart`, `stepBack`, `stepForward`, `stop`) et la classe `stage-loop-wrap` sur le bouton boucle (`stage-loop-btn`), tout en gardant **toujours visibles** : timecode cliquable (`stage-tc-btn`), Lecture/Pause, vitesse (`1x`), Muet, Plein écran et Agrandir.
2. Dans `resources/ui-v2/src/styles/studio-layout.css` & `studio-preview.css` :
   - Garantir `flex-shrink: 0;` sur `.transport-controls` et `.stage-tc-group` (ainsi que `white-space: nowrap;`) pour que les 3 groupes ne s'écrasent jamais les uns sur les autres.
   - Conserver `@container (max-width: 640px)` (masque `.stage-mon-pill`) et `@container (max-width: 540px)` (masque `.stage-vol-slider`, `.stage-vu-meter`, `.stage-tc-dur`).
   - Ajouter deux paliers `@container` progressifs dans `studio-preview.css` :
     - **`@container (max-width: 470px)` :** masquer `.stage-tc-mode-btn` (`TC`/`Img`) et `.stage-transport-sep`, réduire le padding de `.stage-transport` (`0 6px`, `gap: 4px`), réduire `.transport-controls` (`gap: 1px`) et compacter `.stage-transport .icon-btn` (`width: 22px; height: 22px; padding: 0;`).
     - **`@container (max-width: 390px)` :** masquer `.stage-btn-secondary` et `.stage-loop-btn` afin que les contrôles essentiels (`00:00.00` · `Play/Pause` `1x` · `Mute` `Plein écran` `Agrandir`) tiennent sans collision jusqu'à `260 px` de largeur.

---

## 2. Bug #2 — Doublon de Menus `Ajuster ▾` | `Ajuster ▾` dans l'En-tête d'Aperçu

### Cause racine vérifiée
Dans `PreviewHeaderBar.svelte`, le mode de cadrage `'fit'` a pour libellé `'Ajuster'`, et dans `previewTransformHelpers.ts`, `formatZoomLabel('fit')` retourne également `'Ajuster'`. En mode par défaut, deux boutons identiques `Ajuster ▾` | `Ajuster ▾` apparaissent côte à côte.

### Correctif chirurgical (`PreviewHeaderBar.svelte` + `PreviewGuidesMenu.svelte` + `previewTransformHelpers.ts`)
1. Dans `resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` :
   - Mettre à jour `FRAMING_CHOICES` pour des libellés de cadrage explicites et courts :
     - `{ mode: 'fit', label: 'Entier', menuLabel: 'Entier (tout afficher)' }` (ou `label: 'Entier'` sur le bouton et libellé descriptif dans le menu),
     - `{ mode: 'fill', label: 'Remplir' }`,
     - `{ mode: 'blur', label: 'Flou' }` *(menu : `'Flou d’arrière-plan'`)*.
     - `{ mode: 'solid_color', label: 'Fond uni' }` *(menu : `'Couleur unie'`)*.
   - Ajouter `aria-label="Cadrage du média dans le cadre"` sur le bouton combo de cadrage.
2. Dans `resources/ui-v2/src/components/studio/preview/previewTransformHelpers.ts` :
   - Changer `formatZoomLabel(zoom)` pour que `'fit'` retourne **`'Zoom auto'`** (au lieu de `'Ajuster'`), en conservant les pourcentages (`25 %`…`200 %`).
3. Dans `resources/ui-v2/src/components/studio/preview/PreviewGuidesMenu.svelte` :
   - Mettre à jour l'infobulle `title="Zoom de l’aperçu (Ctrl + Molette · 0 pour Zoom auto)"` et `aria-label="Zoom de l’aperçu"`.
   - Résultat attendu côte à côte dans la barre : **`16:9 ▾` | `Entier ▾` | `Zoom auto ▾`** — zéro ambiguïté et gain de largeur.
4. Vérifier si un test unitaire ou statique attendait l'ancienne chaîne `'Ajuster'` sur `formatZoomLabel` et l'aligner si présent.

---

## 3. Bug #3 — Chevauchement des 13 Bulles Créateurs au-dessus du Noyau sur la Toile Planificateur

### Cause racine vérifiée
Dans `resources/ui-v2/src/components/planner/plannerCanvasLayout.ts` :
- `creators.slice(0, 10)` tronque 3 créateurs sur 13 dans les niches calibrées en Tri-Pôles (Lot RT3).
- `arcSpan = Math.min(720, ...)` place 10 bulles de largeur `CREATOR_WIDTH = 168 px` sur seulement `720 px` horizontaux (`~72 px` par centre), créant un chevauchement massif d'environ `96 px` entre chaque bulle.

### Correctif chirurgical (`plannerCanvasLayout.ts`)
1. Dans `resources/ui-v2/src/components/planner/plannerCanvasLayout.ts` (`computeCanvasLayout`) :
   - Afficher jusqu'à **18 créateurs** (`creators.slice(0, 18)`), triés de façon stable par pôle Tri-Pôles (`local_leaders` → `us_vanguard` → `rising_challengers`) puis par titre afin que la constellation reflète visuellement les 3 pôles.
   - Disposer les créateurs sur **1 à 3 rangées équilibrées** (max **6 créateurs par rangée**, `rowCount = Math.ceil(visibleCreators.length / 6)`) avec :
     - espacement horizontal garanti **`STEP_X = CREATOR_WIDTH + 18` (`186 px`)** entre centres de deux bulles adjacentes sur une même rangée (aucune compression `Math.min(720, ...)`),
     - espacement vertical garanti **`ROW_STEP_Y = CREATOR_HEIGHT + 16` (`62 px`)** entre deux rangées,
     - légère courbure esthétique bornée (`lift = Math.sin(ratio * Math.PI) * 14` px max, identique par rangée → jamais de chevauchement inter-rangées),
     - centrage horizontal de chaque rangée autour de `coreCenterX`,
     - calcul dynamique de `coreY = lastRowBottom + 56` (où `lastRowBottom` est le `max(node.y + node.h)` des `creatorNodes`, ou `TOP_PADDING` s'il n'y a aucun créateur).
   - Veiller à ce que la largeur totale retournée (`width`) couvre également les bornes gauche/droite des `creatorNodes` (avec `PADDING_X` de marge) même quand un projet a peu de phases.
   - **Invariant mathématique garanti :** aucune paire de `creatorNodes` ne se chevauche (`0` intersection de boîtes avec marge `>= 12 px` horizontale et `>= 10 px` verticale).

---

## 4. Bug #4 — Bandeau des 7 Étapes Figé sur `(1) Idéation` dans *Boîte de Décisions Humaines*

### Cause racine vérifiée (double cause Rust + UI)
1. **Côté Rust :** `src/active_planner/store_ops.rs` crée/met à jour les décisions humaines dans `autopilot`, mais n'actualise jamais `autopilot_runs.current_stage`, qui reste bloqué sur sa valeur par défaut `'ideation'`.
2. **Côté UI v2 :** `WorkPanelDecisionQueue.svelte` lit exclusivement `autopilot.activeRun?.currentStage`, affichant `(1) Idéation` en bleu alors que le plan actif et la carte bloquante sont déjà en phase **Audit (`benchmark_audit`, 15/18)**.

### Correctif chirurgical (Rust + UI v2)
1. **Côté Rust (`src/autopilot/store.rs`) :**
   - Ajouter une méthode dédiée :
     ```rust
     pub fn sync_stage_from_planner(
         &self,
         project_id: &str,
         stage: &str,
         status: Option<&str>,
     ) -> AutopilotResult<()>
     ```
   - Valide que `AUTOPILOT_STAGES.contains(&stage)` (et que `status`, s'il est `Some`, est dans `["running", "waiting_human", "paused", "completed", "failed"]`).
   - Exécute `UPDATE autopilot_runs SET current_stage=?1, status=COALESCE(?2, status), updated_at_ms=?3 WHERE project_id=?4 AND account_id=?5 AND channel_id=?6` (no-op silencieux si aucun run n'existe encore).
2. **Côté Rust (`src/active_planner/store_ops.rs` + `plan_evolution.rs`) :**
   - Dans `complete_step` : si le plan passe à `next_step`, appeler `let _ = self.autopilot.sync_stage_from_planner(&plan.project_id, &next_step.phase, Some("running"));` ; si toutes les étapes sont terminées (`plan.status == "completed"`), appeler `let _ = self.autopilot.sync_stage_from_planner(&plan.project_id, "delivery", Some("completed"));`.
   - Dans `block_step` et sur l'auto-escalade de `complete_step` (`step.status = "waiting_human"`) : appeler `let _ = self.autopilot.sync_stage_from_planner(&plan.project_id, &step.phase, Some("waiting_human"));`.
   - Dans `reopen_step` (`plan_evolution.rs`) : appeler `let _ = self.autopilot.sync_stage_from_planner(&plan.project_id, &step.phase, Some("running"));`.
   - **Test unitaire Rust obligatoire (`src/active_planner/tests.rs` ou `project_skills_tests.rs`) :** vérifier qu'après avancement/blocage en phase `benchmark_audit`, `autopilot.active_run` reflète `current_stage == "benchmark_audit"` et `status == "waiting_human"`.
3. **Côté UI v2 (`resources/ui-v2/src/components/WorkPanelDecisionQueue.svelte`) :**
   - Dériver `effectiveStageId` pour réparer aussi instantanément les projets déjà avancés en base (comme EP01 ASML) :
     ```ts
     const effectiveStageId = $derived.by(() => {
       const projectId = app.activeProject.projectId;
       if (projectId && activePlanner.plan?.projectId === projectId) {
         if (activePlanner.activeStep?.phase) return activePlanner.activeStep.phase;
         if (activePlanner.plan.status === 'completed') return 'delivery';
       }
       const pending =
         autopilot.pendingDecisions.find((card) => card.blocking) ??
         autopilot.pendingDecisions[0];
       if (pending?.stage) return pending.stage;
       return autopilot.activeRun?.currentStage ?? '';
     });
     ```
   - Utiliser `effectiveStageId` dans `stageIndex()` et dans le badge `.current-stage` de `.run-status` (ainsi, sur EP01 ASML à `15/18`, les étapes 1→5 s'affichent cochées `✓` et `(6) Audit` est surlignée active).

---

## 5. Bug #5 — Faux Libellé *« Toutes les étapes sont traitées. »* dans la Sidebar (`15/18`)

### Cause racine vérifiée
Dans `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte`, dès que `summary.activePlan` est chargé (`15/18`) mais que `activePlanner.steps` (`detail.steps`) n'est pas encore hydraté (ou sans étape `active`/`waiting_human` trouvée), `activeStep` vaut `null` et le template rend inconditionnellement `'Toutes les étapes sont traitées.'`.

### Correctif chirurgical (`SidebarActivePlanTracker.svelte`)
1. Dans `resources/ui-v2/src/components/SidebarActivePlanTracker.svelte` :
   - Dériver `isPlanCompleted = $derived(Boolean(plan) && (plan.status === 'completed' || (activePlanner.totalCount > 0 && activePlanner.completedCount >= activePlanner.totalCount)))`.
   - Dériver `isWaitingHuman = $derived(Boolean(plan) && (activePlanner.waitingHumanCount > 0 || plan.status === 'waiting_human' || (activePlanner.summary?.pendingHumanCount ?? 0) > 0))`.
   - Mettre à jour `statusTone` pour utiliser `isWaitingHuman` puis `isPlanCompleted` (garantit la pastille ambre dès l'ouverture même avant hydratation complète de `detail`).
   - Remplacer la sous-ligne `.sapt-sub` par un `$derived` `subLabel` exact :
     - si `activeStep` → `activeStep.title`
     - sinon si `!plan` → `'Géré automatiquement par l’agent.'`
     - sinon si `isPlanCompleted` → `'Toutes les étapes sont traitées.'`
     - sinon si `isWaitingHuman` → `'Revue humaine requise ◆'`
     - sinon si `plan.status === 'paused' || plan.status === 'blocked'` → `'Plan en pause — action requise'`
     - sinon → `'Chargement de l’étape…'`
   - Borner la largeur de `.sapt-bar-fill` avec `Math.min(100, Math.max(0, activePlanner.progressPct))` (et utiliser une teinte ambre sur la barre quand `statusTone === 'waiting'`).

---

## 6. Portes de Validation Obligatoires (Séquentielles, `--jobs 2`)

Exécuter dans cet ordre exact (jamais de Cargo en parallèle) et consigner chaque sortie dans le rapport :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (`svelte-check found 0 errors and 0 warnings`)**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **code 0 (0 warning)**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 active_planner -- --test-threads=1` → **PASS** (inclut le nouveau test de synchronisation `autopilot.current_stage`)
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 autopilot -- --test-threads=1` → **PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1` → **PASS**
7. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**
8. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0** *(note : si `track-content-desktop.exe` est encore ouvert sur le poste utilisateur, demander ou signaler clairement de fermer la fenêtre avant le link final si Windows verrouille l'`.exe`)*.

---

## 7. Rapport Attendu

Écrire `native/track-content-desktop/docs/ux-polish/LOT-UX4-LIVE-FIXES-REPORT.md` contenant :
- Preuve de correction des 5 bugs (diff résumé par bug + taille exacte en octets de chaque fichier touché + confirmation `0` fichier protégé modifié).
- Résultats exacts des 8 portes de validation (incluant `0 errors and 0 warnings` de `svelte-check` et `0 warning` de Clippy).
- `git status --short` (ne pas faire de commit avant audit Cloud).
