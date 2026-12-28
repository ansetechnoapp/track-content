# Rapport de finalisation — Storyboard Évolution (Lots 0 → 4)

- **Date :** 2026-12-28
- **Périmètre :** relecture critique, corrections, câblage chirurgical et validation du bundle `tc_v1.212.0_storyboard_master_plan_and_lots_0_to_4.zip` (sans commit Git).
- **Statut global :** **Prêt pour audit ligne par ligne** (aucune erreur de compilation, 0 warning Clippy `-D warnings`, 0 erreur `svelte-check`, `pnpm build` OK, 100 % des suites de tests exécutables PASS ; deux commandes Cargo `--tests`/`--bins` bloquées uniquement par le verrou Windows `os error 5` sur `target/debug/track-content-desktop.exe` tenu ouvert par le processus Desktop actif PID `31044`).

---

## 1. Anomalies détectées lors de la relecture & corrections appliquées

1. **Svelte 5 — masquage de la rune `$state` (`VisualsStoryboardView.svelte`)**
   - *Cause racine :* `const state = $derived(storyboard.state);` masquait la rune `$state` et déclenchait 3 erreurs TypeScript/Svelte (`Block-scoped variable '$state' used before its declaration`, `Untyped function calls may not accept type arguments`, `Cannot use 'state' as a store`).
   - *Correction :* renommage en `const boardState = $derived(storyboard.state);` et mise à jour des 7 références dans le template.
2. **Svelte 5 — placement `{@const}` (`VisualsStoryboardView.svelte`)**
   - *Cause racine :* `{@const currentAct = ...}` placé directement dans un `<section>` HTML (non autorisé par Svelte 5).
   - *Correction :* remplacé par `const currentAct = $derived(acts.find((a) => a.actId === storyboard.activeActId) ?? null);`.
3. **Svelte 5 — directive `svelte-ignore` (`FrameReviewAnchorOverlay.svelte`)**
   - *Cause racine :* deux codes séparés par un espace au lieu d'une virgule, laissant un warning `a11y_click_events_have_key_events`.
   - *Correction :* `<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->`.
4. **Rust / `tc-studio` — erreurs de compilation dans `editing_studio/storyboard/tests.rs`**
   - *Cause racine :* utilisation de `Composition::new("comp-1", "Test")` (inexistant), champ `missing: false` inexistant sur `CompositionAsset`, et `..Default::default()` sur `ImageClip` (qui n'implémente pas `Default`).
   - *Correction :* passage à `Composition::blank("proj-sb", "Test")`, champs `waveform_path: None, source_path: None` sur `CompositionAsset`, et champs explicites `design_frame_id: None, scene_id: None, auto_timing: false` sur `ImageClip`.
5. **Rust / `tc-agent-cli` — import manquant `crate::ui_bridge::studio_storyboard`**
   - *Cause racine :* le crate `tc-agent-cli` déclare ses adaptateurs `ui_bridge` via `#[path = ...]` dans `crates/tc-agent-cli/src/ui_bridge.rs` et n'exposait pas `studio_storyboard`.
   - *Correction :* ajout de `#[path = "../../../src/ui_bridge/studio_storyboard.rs"] pub mod studio_storyboard;` (zéro duplication).
6. **Rust / `active_planner/review_policy.rs` — court-circuit de l'étape 09 (`visual_shot_list`)**
   - *Cause racine :* `apply_review_policy_to_steps` exécutait `if step.decision_kind.is_none() { continue; }` avant le `match step.step_key`. Comme `visual_shot_list` démarre avec `decision_kind = None`, activer `pause_after_storyboard` n'aurait jamais activé la porte humaine.
   - *Correction :* traitement explicite de `"visual_shot_list"` **avant** le `continue` (met à jour `requires_human_gate`, la vérification `human_decision_resolved`, et `decision_kind = Some("review_segment")` si `true` / `None` si `false`). Test aller-retour `false -> true -> false` ajouté dans `review_policy_option1_vs_option2_preserves_qrm1_anti_slop_checks`.
7. **Rust / `ui_bridge/studio_storyboard.rs` — handlers RPC manquants par rapport à `LOT-2-SPEC.md`**
   - *Cause racine :* `studio.storyboard.approve_act`, `studio.storyboard.approve_all` et `studio.storyboard.present` n'étaient pas dispatchés dans `studio_storyboard.rs`.
   - *Correction :* ajout des trois routes dans `studio_storyboard::dispatch`, et push d'événement temps réel `studio.storyboard.updated` sur toutes les mutations dans `ui_bridge/handlers/studio_dispatch.rs`.
8. **SQLite / `storage/schema_migrations.rs` — contrainte `CHECK` bloquant `status = 'dismissed'`**
   - *Cause racine :* révélée par le nouveau test Lot 0 `lot0_reopen_and_dismiss_comment_lifecycle_unblocks_board_approval` — la table `studio_design_comments` avait `CHECK(status IN ('pending','in_progress','to_verify','resolved','blocked','open'))` sans `'dismissed'`.
   - *Contrainte critique :* `backend/desktop/src/storage/mod.rs` (protégé) fixe `CURRENT_SCHEMA_VERSION = 18` et refuse toute base de `user_version > 18`.
   - *Correction :* ajout de `'dismissed'` dans la définition `v6` pour les bases neuves et ajout d'une migration idempotente `migrate_design_comments_allow_dismissed` appelée dans `initialize_schema` **sans incrémenter `PRAGMA user_version`** (reste à 18) et sans modifier `storage/mod.rs`.
9. **Test Lot 0 (`design.rs`) — handle SQLite ouvert sur Windows lors du nettoyage**
   - *Correction :* ajout de `drop(store);` avant `fs::remove_dir_all(root).unwrap();`.
10. **Typage `CandidateInput` vs `ScriptVisualCandidate` (`agent_cli/editing_studio/script_visuals.rs`)**
    - *Cause racine :* lors de l'ajout initial de `is_working_card: false`, un remplacement par motif a touché 5 littéraux de test `CandidateInput` et manqué le littéral `ScriptVisualCandidate` ligne 2097.
    - *Correction :* retrait sur les 5 littéraux `CandidateInput` et ajout sur `ScriptVisualCandidate`.

---

## 2. Câblages chirurgicaux réalisés (Lots 0 → 4)

### Lot 0 — Boucle de revue Frame & Design
- `backend/desktop/src/editing_studio/design.rs` : retrait de `#[cfg(test)]` sur `accept_correction` et `request_rework` ; ajout de `reopen_comment` (note → `open`, correction → `pending` + `bump_board_revision` + événement `design.comment.reopened`) et `dismiss_comment` (`dismissed` + `bump_board_revision` si correction + événement `design.comment.dismissed`) ; ajout du test `lot0_reopen_and_dismiss_comment_lifecycle_unblocks_board_approval`.
- `backend/desktop/src/ui_bridge/studio_frame_review.rs` : ajout de `handle_design_accept_correction`, `handle_design_request_rework`, `handle_design_reopen_comment`, `handle_design_dismiss_comment` ; `handle_design_resolve_comment` route `resolved == false` vers `reopen_comment`.
- `backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs` : câblage des 4 nouvelles RPC `studio.design.*`.
- `backend/desktop/schemas/ui-rpc-methods.v1.json` : déclaration des 4 nouvelles RPC `studio.design.*` et des 19 RPC `studio.storyboard.*`.
- `frontend/desktop-ui/src/components/studio/frame-review/StudioFrameReviewView.svelte` : intégration de `<FrameReviewAnchorOverlay />` (sur `design_board` et `video_captures`), intégration de `<FrameReviewCommentsSection />`, suppression des handlers locaux `setPoint`/`startRegion`/`finishRegion` et de l'ancien CSS `.comments-layout`, boutons **Valider la planche** avec `disabled={!board.can_approve}` et `board.block_reason` affiché en bandeau et `title`, vignettes passées en `object-fit: contain; background: var(--bg-canvas);` (taille réduite de `44 862` o à **`40 903` o**).

### Lots 1 → 4 — Storyboard Natif Agent-First, `ReviewPolicy`, Verrou `is_working_card`, Parité SSOT
- `backend/desktop/src/editing_studio/mod.rs` : `pub mod storyboard;`.
- `backend/desktop/src/ui_bridge/mod.rs` : `pub mod studio_storyboard;`.
- `backend/desktop/crates/tc-agent-cli/src/ui_bridge.rs` : `#[path = "../../../src/ui_bridge/studio_storyboard.rs"] pub mod studio_storyboard;`.
- `backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs` : dispatch `studio.storyboard.*` avec push `studio.storyboard.updated` sur les 12 méthodes de mutation.
- `backend/desktop/src/agent_cli/editing_studio.rs` & `backend/desktop/src/agent_cli/mod.rs` : module `storyboard`, liste `COMMANDS` (12 sous-commandes), routage `editing-studio storyboard ...`.
- `backend/desktop/src/agent_cli/schemas.rs` : embarquement des 4 schémas `storyboard-comment.v1.schema.json`, `storyboard-plan-upsert.v1.schema.json`, `storyboard-sheet-request.v1.schema.json`, `storyboard-verdict.v1.schema.json`.
- `backend/desktop/src/agent_registry/mod.rs` : module `catalog_cli_storyboard` et intégration de `cli_storyboard_commands()` dans `registry()`.
- `backend/desktop/src/ui_bridge/parity_contract_tests.rs` : ajout des 20 nouveaux fichiers storyboard/frame-review à `modularized_ui_bridge_and_ui_v2_submodules_remain_present` et vérification que `studio-storyboard.css` ne contient ni `#` ni `rgba(`.
- `backend/desktop/src/workspace_leases/guard.rs` : ajout de `studio.storyboard.{state,check,diff_since_visit,animatic_plan,drift,render_sheet}` dans `READ_METHODS`.
- `backend/desktop/src/niche_forge/store_skills.rs` : ajout de `pub pause_after_storyboard: bool` (défaut `false`) sur `ReviewPolicy`.
- `backend/desktop/src/active_planner/review_policy.rs` : porte conditionnelle de `visual_shot_list` pilotée par `pause_after_storyboard`.
- `backend/desktop/src/niche_forge/compiler.rs` : porte conditionnelle `effective_gate` pour `visual_shot_list` et ajout des commandes `editing-studio storyboard` par défaut.
- `backend/desktop/src/editing_studio/script_visuals*.rs`, `auto_beats.rs`, `studio_visuals.rs`, `agent_cli/editing_studio/script_visuals.rs` :
  - ajout de `#[serde(default)] pub is_working_card: bool` sur `ScriptVisualCandidate` ;
  - blocage `WORKING_CARD_BLOCKED` dans les 2 gardes de `script_visuals_transfer.rs` et dans `script_visuals_check.rs` ;
  - exclusion de `is_working_card` dans `auto_approval_candidate_eligible` ;
  - garde anti-auto-approbation dans `agent_cli/editing_studio/script_visuals.rs::edit` refusant `review_state = Approved` sans `user_authorization` non vide.
- `frontend/desktop-ui/src/components/studio/visuals/StudioVisualsView.svelte` : onglet **`Script & Passages`** remplacé par **`Storyboard`** (compatibilité conservée pour `script_passages`), montage de `<VisualsStoryboardView showPolicySwitch={false} />`, et interrupteur `[ ⚡ Auto continu | ✋ Pause après storyboard ]` affiché en permanence dans l'en-tête.

---

## 3. Garde-fous vérifiés

| Garde-fou | Résultat |
| :--- | :--- |
| Fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs`, `scripts/bridge-watch.ps1`) | **0 modification** (`git diff --name-only` vide) |
| `#[allow(dead_code)]` dans les fichiers créés / storyboard / `schema_migrations.rs` | **0 occurrence** |
| `std::process::Command::new` / `Command::new` dans les fichiers créés / storyboard / `schema_migrations.rs` | **0 occurrence** |
| Couleurs hexadécimales (`#xxx`) dans `studio-storyboard.css`, `FrameReviewAnchorOverlay.svelte`, `FrameReviewCommentsSection.svelte` | **0 occurrence** |
| Seuil Rust `<= 204 800 o` | **0 dépassement** (`Invoke-MaintenanceGate.ps1` : `Rust >200KB: 0`) |
| Seuil UI v2 `<= 46 080 o` | **0 dépassement** (`Invoke-MaintenanceGate.ps1` : `UI v2 >45KB: 0`) |

---

## 4. Liste exacte des fichiers modifiés/créés & tailles en octets

| Taille (o) | Fichier |
| ---: | :--- |
| 1 781 | `backend/desktop/schemas/active-planner-review-policy-request.v1.schema.json` |
| 2 701 | `backend/desktop/schemas/storyboard-comment.v1.schema.json` |
| 6 086 | `backend/desktop/schemas/storyboard-plan-upsert.v1.schema.json` |
| 973 | `backend/desktop/schemas/storyboard-sheet-request.v1.schema.json` |
| 1 116 | `backend/desktop/schemas/storyboard-verdict.v1.schema.json` |
| 57 459 | `backend/desktop/schemas/ui-rpc-methods.v1.json` |
| 5 940 | `backend/desktop/crates/tc-agent-cli/src/ui_bridge.rs` |
| 17 029 | `backend/desktop/src/active_planner/review_policy.rs` |
| 69 293 | `backend/desktop/src/agent_cli/editing_studio.rs` |
| 25 471 | `backend/desktop/src/agent_cli/editing_studio/auto_beats.rs` |
| 115 753 | `backend/desktop/src/agent_cli/editing_studio/script_visuals.rs` |
| 13 099 | `backend/desktop/src/agent_cli/editing_studio/storyboard.rs` |
| 77 537 | `backend/desktop/src/agent_cli/mod.rs` |
| 49 946 | `backend/desktop/src/agent_cli/schemas.rs` |
| 10 711 | `backend/desktop/src/agent_registry/catalog_cli_storyboard.rs` |
| 16 872 | `backend/desktop/src/agent_registry/mod.rs` |
| 128 760 | `backend/desktop/src/editing_studio/design.rs` |
| 15 670 | `backend/desktop/src/editing_studio/mod.rs` |
| 49 376 | `backend/desktop/src/editing_studio/script_visuals.rs` |
| 51 008 | `backend/desktop/src/editing_studio/script_visuals_check.rs` |
| 52 255 | `backend/desktop/src/editing_studio/script_visuals_edit.rs` |
| 94 508 | `backend/desktop/src/editing_studio/script_visuals_store.rs` |
| 87 855 | `backend/desktop/src/editing_studio/script_visuals_transfer.rs` |
| 11 825 | `backend/desktop/src/editing_studio/storyboard/check.rs` |
| 32 369 | `backend/desktop/src/editing_studio/storyboard/mod.rs` |
| 19 269 | `backend/desktop/src/editing_studio/storyboard/sheet.rs` |
| 36 058 | `backend/desktop/src/editing_studio/storyboard/store.rs` |
| 13 234 | `backend/desktop/src/editing_studio/storyboard/tests.rs` |
| 24 427 | `backend/desktop/src/niche_forge/compiler.rs` |
| 39 224 | `backend/desktop/src/niche_forge/store_skills.rs` |
| 63 225 | `backend/desktop/src/storage/schema_migrations.rs` |
| 27 073 | `backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs` |
| 57 173 | `backend/desktop/src/ui_bridge/mod.rs` |
| 36 259 | `backend/desktop/src/ui_bridge/parity_contract_tests.rs` |
| 16 368 | `backend/desktop/src/ui_bridge/studio_frame_review.rs` |
| 22 614 | `backend/desktop/src/ui_bridge/studio_storyboard.rs` |
| 26 711 | `backend/desktop/src/ui_bridge/studio_visuals.rs` |
| 8 525 | `backend/desktop/src/workspace_leases/guard.rs` |
| 5 025 | `frontend/desktop-ui/src/components/motion/MotionTemplateStoryboardCard.svelte` |
| 6 462 | `frontend/desktop-ui/src/components/studio/frame-review/FrameReviewAnchorOverlay.svelte` |
| 8 837 | `frontend/desktop-ui/src/components/studio/frame-review/FrameReviewCommentsSection.svelte` |
| 40 903 | `frontend/desktop-ui/src/components/studio/frame-review/StudioFrameReviewView.svelte` |
| 30 729 | `frontend/desktop-ui/src/components/studio/visuals/StudioVisualsView.svelte` |
| 5 225 | `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardAnimatic.svelte` |
| 9 318 | `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardPlanDetail.svelte` |
| 17 272 | `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte` |
| 16 635 | `frontend/desktop-ui/src/lib/frameReviewStore.svelte.ts` |
| 2 329 | `frontend/desktop-ui/src/lib/frameReviewTypes.ts` |
| 13 851 | `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts` |
| 4 784 | `frontend/desktop-ui/src/lib/storyboardTypes.ts` |
| 3 959 | `frontend/desktop-ui/src/lib/visualsTypes.ts` |
| 11 051 | `frontend/desktop-ui/src/styles/studio-storyboard.css` |

---

## 5. Résultats exacts des builds, tests et portes

| Commande | Résultat | Détails |
| :--- | :--- | :--- |
| `cd frontend/desktop-ui && pnpm check` | **PASS** | `svelte-check found 0 errors and 3 warnings in 3 files` (3 warnings préexistants hors périmètre : `GovernanceDecisionInbox.svelte`, `FrameDesignCanvasStage.svelte`, `CreatorsRadarManageDrawer.svelte` ; **0 erreur / 0 warning** dans tous les fichiers créés ou modifiés). |
| `cd frontend/desktop-ui && pnpm build` | **PASS** | `✓ built in 39.57s`, `136 fichiers dans dist/assets/`, `96510 octets dans motion-runtimes/tc-scene-engine.js`. |
| `cd backend/desktop && cargo clippy --workspace --bins --tests -- -D warnings` | **PASS** | `Finished dev profile [unoptimized + debuginfo] target(s) in 1m 41s` (0 erreur, 0 warning, 100 % CPU / 8 cœurs). |
| `cargo test -p tc-core -p tc-studio -p tc-agent-cli --lib --tests` | **1er run : 1 échec (corrigé)** | `tc-agent-cli` : **305 passed; 0 failed** · `tc-core` : **133 passed; 0 failed; 1 ignored** · `tc-studio` : **1300 passed; 1 failed** (contrainte `CHECK` sans `'dismissed'`, corrigée dans `schema_migrations.rs`). |
| `cargo test -p tc-studio --lib -- editing_studio::design::tests editing_studio::storyboard::tests active_planner::review_policy::tests` | **PASS** | **8 passed; 0 failed** (2,67 s) après migration idempotente `dismissed` et `drop(store);`. |
| `cargo test -p track-content-desktop --bin track-content-desktop -- parity_contract_tests storage::tests` | **PASS** | **4 passed; 0 failed** (0,07 s). |
| `cargo test -p track-content-desktop --bin track-content-desktop` | **PASS** | **457 passed; 0 failed; 2 ignored** (35,85 s). |
| `cargo test --workspace --bins --tests` et `cargo test -p track-content-desktop --test no_unprotected_commands` | **BLOQUÉ (verrou exécutable)** | `failed to remove file backend\desktop\target\debug\track-content-desktop.exe (os error 5)` car l'application Desktop est en cours d'exécution (PID `31044`, non arrêtée). À relancer une fois l'application fermée. |
| `pwsh -NoProfile -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests -SkipUiBuild` | **PASS (4/4 exécutées, 2/2 skippées)** | `[PASS] 1. Workspace Hygiene` (3,2 s) · `[PASS] 2. Modularity Budget (Rust >200KB: 0 \| Rust 100-200KB: 17 \| UI v2 >45KB: 0)` (0,3 s) · `[PASS] 3. Cargo Check` (0,0 s) · `[PASS] 4. Cargo Clippy (-D warnings)` (129,2 s) · `[SKIP] 5. Cargo Test` & `[SKIP] 6. UI v2` (en raison du PID `31044` ; vérifiés séparément ci-dessus). |

---

## 6. `git status --short` (hors `frontend/desktop-ui/dist/`)

```text
 M backend/desktop/crates/tc-agent-cli/src/ui_bridge.rs
 M backend/desktop/docs/maintenance-gate-report.md
 M backend/desktop/schemas/active-planner-review-policy-request.v1.schema.json
 M backend/desktop/schemas/ui-rpc-methods.v1.json
 M backend/desktop/src/active_planner/review_policy.rs
 M backend/desktop/src/agent_cli/editing_studio.rs
 M backend/desktop/src/agent_cli/editing_studio/auto_beats.rs
 M backend/desktop/src/agent_cli/editing_studio/script_visuals.rs
 M backend/desktop/src/agent_cli/mod.rs
 M backend/desktop/src/agent_cli/schemas.rs
 M backend/desktop/src/agent_registry/mod.rs
 M backend/desktop/src/editing_studio/design.rs
 M backend/desktop/src/editing_studio/mod.rs
 M backend/desktop/src/editing_studio/script_visuals.rs
 M backend/desktop/src/editing_studio/script_visuals_check.rs
 M backend/desktop/src/editing_studio/script_visuals_edit.rs
 M backend/desktop/src/editing_studio/script_visuals_store.rs
 M backend/desktop/src/editing_studio/script_visuals_transfer.rs
 M backend/desktop/src/niche_forge/compiler.rs
 M backend/desktop/src/niche_forge/store_skills.rs
 M backend/desktop/src/storage/schema_migrations.rs
 M backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs
 M backend/desktop/src/ui_bridge/mod.rs
 M backend/desktop/src/ui_bridge/parity_contract_tests.rs
 M backend/desktop/src/ui_bridge/studio_frame_review.rs
 M backend/desktop/src/ui_bridge/studio_visuals.rs
 M backend/desktop/src/workspace_leases/guard.rs
 M frontend/desktop-ui/src/components/motion/MotionTemplateStoryboardCard.svelte
 M frontend/desktop-ui/src/components/studio/frame-review/StudioFrameReviewView.svelte
 M frontend/desktop-ui/src/components/studio/visuals/StudioVisualsView.svelte
 M frontend/desktop-ui/src/lib/frameReviewStore.svelte.ts
 M frontend/desktop-ui/src/lib/frameReviewTypes.ts
 M frontend/desktop-ui/src/lib/visualsTypes.ts
?? backend/desktop/docs/architecture-review/STORYBOARD-WORKFLOW-LOCAL-OPINION.md
?? backend/desktop/docs/storyboard-evolution/
?? backend/desktop/schemas/storyboard-comment.v1.schema.json
?? backend/desktop/schemas/storyboard-plan-upsert.v1.schema.json
?? backend/desktop/schemas/storyboard-sheet-request.v1.schema.json
?? backend/desktop/schemas/storyboard-verdict.v1.schema.json
?? backend/desktop/src/agent_cli/editing_studio/storyboard.rs
?? backend/desktop/src/agent_registry/catalog_cli_storyboard.rs
?? backend/desktop/src/editing_studio/storyboard/
?? backend/desktop/src/ui_bridge/studio_storyboard.rs
?? frontend/desktop-ui/src/components/studio/frame-review/FrameReviewAnchorOverlay.svelte
?? frontend/desktop-ui/src/components/studio/frame-review/FrameReviewCommentsSection.svelte
?? frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardAnimatic.svelte
?? frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardPlanDetail.svelte
?? frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte
?? frontend/desktop-ui/src/lib/storyboardStore.svelte.ts
?? frontend/desktop-ui/src/lib/storyboardTypes.ts
?? frontend/desktop-ui/src/styles/studio-storyboard.css
```

*Note : `frontend/desktop-ui/dist/` compte 169 entrées régénérées par `pnpm build` (non listées individuellement ci-dessus).*

---

## 7. Revalidation Post-Audit Cloud (10 correctifs)

- **Date :** 2026-12-28
- **Commit Git :** aucun (conformément à la consigne).
- **Statut du processus Desktop :** `track-content-desktop.exe` (PID **`31044`**, chemin `backend\desktop\target\debug\track-content-desktop.exe`) était **toujours en cours d'exécution** lors de cette passe malgré la mention « Track Content Desktop étant fermé ». Il n'a pas été arrêté sans confirmation explicite.

### 7.1 Correctifs appliqués (10/10)

| # | Priorité | Fichier(s) | Correction réalisée |
| :-: | :--- | :--- | :--- |
| 1 | CRITIQUE | `ui_bridge/studio_storyboard.rs`, `editing_studio/storyboard/mod.rs` | `build_board_state` génère/récupère via cache SHA-256 `ensure_plan_composite_preview(&cache_dir, plan, 480, 270)` pour tout plan vidéo ou dépourvu de `preview_image_path` ; `derive_plans_from_document` propage `spec.is_working_card \|\| candidate.is_some_and(\|c\| c.is_working_card)`. |
| 2 | CRITIQUE | `VisualsStoryboardAnimatic.svelte`, `VisualsStoryboardView.svelte` | Animatique : `event.stopPropagation()` sur `Space`/`Escape`, ajout de `c` (pause + focus commentaire), `v` (valider le plan actif) et `ArrowLeft`/`ArrowRight` (plan précédent/suivant). Storyboard : ajout de `Enter` (`film → premier acte`, `act → premier plan sélectionné ou premier plan de l'acte`). |
| 3 | CRITIQUE | `StudioFrameReviewView.svelte` | Onglet `video_captures` isolé : `comments={[]}` et `interactive={false}` sur `<FrameReviewAnchorOverlay />`, `<FrameReviewCommentsSection />` affiché uniquement sur `design_board` (métadonnées de capture affichées sur `video_captures`), `.capture-grid img` passé en `object-fit: contain; background: var(--bg-canvas);`. |
| 4 | CRITIQUE | `ui_bridge/studio_storyboard.rs`, `storyboardStore.svelte.ts`, `VisualsStoryboardView.svelte` | `sb.record_visit_snapshot` appelé sur `studio.storyboard.add_comment` ; vignettes `beforePreviewPath` / `afterPreviewPath` affichées côte à côte en mode `diffMode` ; ajout de `markVisited()` + bouton **« Marquer comme vu »** (`studio.storyboard.mark_visit` + rafraîchissement). |
| 5 | CRITIQUE | `schemas/script-visual-edit.v1.schema.json`, `schemas/script-visual-agent-import.v1.schema.json`, `agent_cli/editing_studio/script_visuals.rs` | Ajout de `composition_id` et `user_authorization` dans `script-visual-edit.v1.schema.json`, ajout de `is_working_card` (booléen) dans `script-visual-agent-import.v1.schema.json` et `CandidateInput`, propagation `input.is_working_card` dans `import_candidate`. |
| 6 | HAUT | `ui_bridge/studio_storyboard.rs`, `ui_bridge/handlers/studio_dispatch.rs` | `write_pause_after_storyboard` exécute `planner.set_review_policy` en premier et propage toute erreur réelle (`account_locked`, etc.) avant d'écrire la clé fallback ; push `active_planner.updated` ajouté sur `studio.storyboard.set_pause_policy`. |
| 7 | HAUT | `workspace_leases/guard.rs` | `map_ui_rpc_to_write_scope` mappe `"studio.storyboard.upsert_plans"` vers `Some((LeaseScopeKind::Visuals, project_id))`, en laissant `set_pause_policy` et les actions de revue humaine libres. |
| 8 | HAUT | `editing_studio/design.rs`, `storage/schema_migrations.rs` | `reopen_comment` réinitialise `corrected_revision_id = NULL` lorsque `kind != 'note'` ; `dismiss_comment` libère tout bail actif (`status = 'released'` sur `studio_design_claims`). `migrate_design_comments_allow_dismissed` exécute `DROP TABLE IF EXISTS studio_design_comments_dismissed_fix;` en début de batch et `ROLLBACK;` sur erreur avant `PRAGMA foreign_keys = ON;`. |
| 9 | HAUT | `VisualsStoryboardView.svelte`, `studio-storyboard.css` | Attribut `data-ratio={boardState?.aspectRatio ?? '16:9'}` ajouté sur `.sb-wall-grid` (déjà présent sur `.sb-stage-frame`) ; règles `[data-ratio="9:16"]` (`aspect-ratio: 9 / 16`) et `[data-ratio="1:1"]` (`aspect-ratio: 1 / 1`) + `.sb-diff-thumb` ajoutées avec **0 `#` et 0 `rgba(`**. |
| 10 | MOYEN | `agent_cli/editing_studio/storyboard.rs`, `agent_cli/editing_studio.rs`, `agent_registry/catalog_cli_storyboard.rs` | Ajout de `editing-studio storyboard audit-mark <project-id> [--composition-id <id>] [--act <act-id>] [--note <text>]` (enregistre exclusivement `actor_kind = "agent"` / `verdict = "agent_audited"`), référencé dans `COMMANDS` et `catalog_cli_storyboard.rs` (13 entrées). |

### 7.2 Tests unitaires ajoutés (4/4 couverts et PASS)
- **Fix 1 (`tc-studio`) :** `editing_studio::storyboard::tests::propagates_candidate_working_card_and_caches_video_composite_preview` — **PASS**.
- **Fix 5 (`tc-agent-cli`) :** `agent_cli::schemas::tests::script_visual_edit_and_import_schemas_cover_working_card_and_authorization` — **PASS**.
- **Fix 8 (`tc-studio`) :** `editing_studio::design::tests::lot0_reopen_and_dismiss_comment_lifecycle_unblocks_board_approval` (étendu pour vérifier `claim_status == "released"` et `corrected_revision_id.is_none()` après réouverture) — **PASS**.
- **Fix 10 (`tc-agent-cli`) :** `agent_cli::editing_studio::storyboard::tests::audit_mark_records_agent_audited_only_and_never_human_approved` — **PASS**.

### 7.3 Tailles exactes des fichiers touchés (post-audit) & garde-fous

| Taille (o) | Fichier |
| ---: | :--- |
| 7 503 | `backend/desktop/schemas/script-visual-edit.v1.schema.json` |
| 9 426 | `backend/desktop/schemas/script-visual-agent-import.v1.schema.json` |
| 23 444 | `backend/desktop/src/ui_bridge/studio_storyboard.rs` |
| 27 370 | `backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs` |
| 32 417 | `backend/desktop/src/editing_studio/storyboard/mod.rs` |
| 15 880 | `backend/desktop/src/editing_studio/storyboard/tests.rs` |
| 131 375 | `backend/desktop/src/editing_studio/design.rs` |
| 63 393 | `backend/desktop/src/storage/schema_migrations.rs` |
| 8 571 | `backend/desktop/src/workspace_leases/guard.rs` |
| 69 407 | `backend/desktop/src/agent_cli/editing_studio.rs` |
| 116 005 | `backend/desktop/src/agent_cli/editing_studio/script_visuals.rs` |
| 17 541 | `backend/desktop/src/agent_cli/editing_studio/storyboard.rs` |
| 52 308 | `backend/desktop/src/agent_cli/schemas.rs` |
| 11 577 | `backend/desktop/src/agent_registry/catalog_cli_storyboard.rs` |
| 14 484 | `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts` |
| 6 288 | `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardAnimatic.svelte` |
| 18 496 | `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte` |
| 42 279 | `frontend/desktop-ui/src/components/studio/frame-review/StudioFrameReviewView.svelte` |
| 11 846 | `frontend/desktop-ui/src/styles/studio-storyboard.css` |

- Fichiers protégés : **0 modification**.
- `#[allow(dead_code)]` / `Command::new` dans les 19 fichiers touchés : **0 occurrence**.
- `#` / `rgba(` dans `studio-storyboard.css` : **0 occurrence**.
- Seuils `Invoke-MaintenanceGate.ps1` : `Rust >200KB: 0 | UI v2 >45KB: 0`.

### 7.4 Résultats finaux des vérifications (6/6 Gate PASS & smoke tests CLI)

| Commande | Résultat | Détails |
| :--- | :--- | :--- |
| `pwsh -NoProfile -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1` | **6/6 PASS (FAIL: 0, WARN: 0)** | Exécuté à 100 % CPU (8 cœurs), sans `-SkipTests` ni `-SkipUiBuild` (11 min 42 s). |
| ↳ Porte 1 — Workspace Hygiene | **PASS** | `No residual artifacts or non-ASCII .ps1 issues.` (3,2 s). |
| ↳ Porte 2 — Modularity Budget | **PASS** | `Rust >200KB: 0 \| Rust 100-200KB: 17 \| UI v2 >45KB: 0` (0,4 s). |
| ↳ Porte 3 — Cargo Check | **PASS** | `0 compile errors (--workspace --bins --tests)` (0,0 s, prouvé par Clippy). |
| ↳ Porte 4 — Cargo Clippy (`-D warnings`) | **PASS** | `0 Clippy warnings/errors (--workspace --bins --tests)` (3,0 s). |
| ↳ Porte 5 — Cargo Test (`--workspace --bins --tests`) | **PASS** | `tc-agent-cli`: **307 passed; 0 failed** (16,21 s) · `tc-core`: **133 passed; 0 failed; 1 ignored** (30,09 s) · `tc-studio`: **1302 passed; 0 failed** (240,77 s) · `track-content-desktop`: **457 passed; 0 failed; 2 ignored** (47,24 s) · `track-content-desktop-agent-update`: **457 passed; 0 failed; 2 ignored** (44,12 s) · `no_unprotected_commands`: **7 passed; 0 failed** (23,73 s) — durée totale porte 5 : 580,0 s. |
| ↳ Porte 6 — UI v2 (`pnpm check & pnpm build`) | **PASS** | `0 svelte-check errors, dist built (entry: 87,2 KB (limit 205 KB), largest: 180,9 KB, total: 2923,5 KB, 136 assets)` (110,9 s). |
| `cd backend/desktop && cargo build --bin track-content-desktop` | **PASS** | `Finished dev profile [unoptimized + debuginfo] target(s) in 4m 42s`. |
| Smoke CLI 1 — `agent search "storyboard" --limit 5` | **PASS** | `protocol: "track-content-agent-search-response.v1"`, `schema_version: 1`, `total_matches: 13`, `returned: 5` (toutes `ui_v2_wired: true`, `executable_now: true`). |
| Smoke CLI 2 — `editing-studio storyboard policy smoke-test` | **PASS** | `{"ok":true,"pauseAfterStoryboard":false,"projectId":"smoke-test"}` |
