# LOT-HG1-SPEC — Garantie Universelle des Portes Humaines dans Gouvernance & Décisions

- **Date :** 2026-12-31
- **Consensus Cloud + Agent Local :** basé sur `docs/architecture-review/HUMAN-GATE-GOVERNANCE-LOCAL-OPINION.md` et l'audit direct de `active_planner/store_ops.rs`, `plan_init.rs`, `store.rs`, `mission.rs`, `autopilot/store_decisions.rs`, `ui_bridge/studio_storyboard.rs`, `GovernanceDecisionInbox.svelte` et `autopilot.svelte.ts`.
- **Objectif produit (non négociable) :** quel que soit le projet ou l'agent qui l'exécute, dès qu'une étape `requires_human_gate == true` devient courante, une **carte de décision `◆`** existe **automatiquement** dans **Gouvernance & Décisions** avec un **bouton de redirection explicite** vers le bon espace d'inspection (**Montage vidéo**, **Storyboard / Animatique**, **Audio → Voix**, **Frame & Design**, **Lecteur vidéo**) et les actions **Valider / Demander une retouche**. Aucun agent ne peut plus « oublier » d'ouvrir une carte.
- **Protocole obligatoire :** Phase A 100 % Code-Only (0 build pendant l'édition) → Phase B passe unique de vérification (à 100 % CPU, **application Desktop fermée** avant la compilation du binaire).
- **Hors périmètre de HG-1 (reporté en HG-2) :** portée multi-chaînes « Toutes les chaînes » dans `autopilot.decisions.list`.

---

## 1. Architecture Verrouillée (4 Blocs Cohérents)

### Bloc 1 — Source Unique de Routage d'Inspection côté Rust (`src/active_planner/store_ops.rs`)

Remplacer `default_studio_view_for_step(phase, kind)` par un résolveur centré sur `step_key` (avec repli sur `phase`) :

```rust
pub(crate) struct HumanGateTarget {
    pub studio_view: Option<&'static str>,
    pub expected_asset_kind: Option<&'static str>,
    pub timecode_sec: Option<f64>,
}
```

Table de correspondance canonique :
- `step_key == "idea_angle_selection"` ou `phase == "ideation" | "script"` → `studio_view: Some("text_audio_workshop")`, `expected_asset_kind: None`, `timecode_sec: None`
- `phase == "audio"` → `studio_view: Some("audio_workshop")`, `expected_asset_kind: None`, `timecode_sec: None`
- `step_key` dans `["visual_shot_list", "visual_coverage_check"]` ou `step_key.contains("storyboard")` → `studio_view: Some("script_visuals")`, `expected_asset_kind: Some("storyboard:animatic:all")`, `timecode_sec: Some(0.0)`
- `phase == "visuals"` (autre étape visuelle) → `studio_view: Some("script_visuals")`, `expected_asset_kind: None`, `timecode_sec: None`
- `step_key == "human_segment_review"` ou `phase == "assembly" | "benchmark_audit"` → `studio_view: Some("montage_video")`, `expected_asset_kind: None`, `timecode_sec: Some(0.0)`
- `step_key == "thumbnail_variants_creation"` ou (`phase == "delivery"` et `kind == "choice"`) → `studio_view: Some("frame_review")`, `expected_asset_kind: None`, `timecode_sec: None`
- `step_key` dans `["final_export_gate", "final_export_and_archive"]` ou `phase == "delivery"` → `studio_view: Some("video_review")`, `expected_asset_kind: None`, `timecode_sec: None`

Conserver les tests unitaires existants en les étendant pour couvrir ces `step_key`.

---

### Bloc 2 — Auto-Ouverture Idempotente des Cartes `◆` & Zéro `SQLITE_BUSY`

#### 2.1 Mise à jour idempotente dans `src/autopilot/store_decisions.rs`
Ajouter une méthode publique :
```rust
pub fn update_pending_decision(
    &mut self,
    decision_id: &str,
    payload: &Value,
) -> AutopilotResult<HumanDecisionCard>
```
- Vérifie `ensure_unlocked()`, charge `decision_in_context(decision_id, &context)?` et exige `decision.status == "pending"`.
- Valide `kind`, `title`, `prompt`, `options` (2..=6 uniquement si `kind == "choice"`), `target_timecode_sec`.
- Met à jour en place `kind`, `title`, `prompt`, `options_json`, `target_screen`, `target_studio_view`, `target_timecode_sec`, `expected_asset_kind`, `blocking`, `requested_by_agent`, `audio_session_ids_json`, `updated_at_ms` sur la carte existante (sans changer `decision_id` ni `created_at_ms`).
- Si `blocking == true`, s'assure que `autopilot_runs.status = 'waiting_human'`.

#### 2.2 Helper unique `ensure_human_gate_decision_for_step` dans `src/active_planner/store_ops.rs`
**Règle critique anti-`SQLITE_BUSY` :** ne **jamais** appeler `self.autopilot.request_decision(...)` à l'intérieur d'une `TransactionBehavior::Immediate` ouverte sur `self.database.connection` (deux connexions SQLite distinctes). Toujours exécuter `ensure_human_gate_decision_for_step` **après `tx.commit()`**.

Comportement exact de `ensure_human_gate_decision_for_step(&mut self, plan: &mut ActivePlanRecord, step: &mut ActivePlanStepRecord, requested_by: &str) -> PlannerResult<Option<String>>` :
1. Si `!step.requires_human_gate` ou `matches!(step.status.as_str(), "done" | "skipped")`, retourne `Ok(None)`.
2. Si `step.linked_decision_id` est déjà `Some(existing_id)` :
   - Si cette décision est déjà `pending`, s'assurer simplement que `step.status == "waiting_human"` et `plan.status == "waiting_human"` (idempotent, retourne `Ok(Some(existing_id))`).
   - Si cette décision est déjà `resolved` ou `dismissed` (porte déjà validée par l'humain), ne rien recréer et retourner `Ok(None)`.
3. Sinon (`linked_decision_id` est `None`) :
   - **Zéro option factice :** pour l'ouverture automatique avant enrichissement par un agent, si `step.decision_kind == Some("choice")`, ouvrir la carte auto-créée avec `kind: "review_segment"` (ainsi l'humain dispose immédiatement de Valider / Demander une retouche sans fausses options `continue_with_adjustments` / `skip_step`). Dès que l'agent appelle `block_step` avec ses vraies options (`2..=6`), `update_pending_decision` bascule proprement la carte en `kind: "choice"`.
   - Construire le titre lisible : `format!("Validation requise : {}", clip(&step.title, 110))`.
   - Construire le prompt clair : reprendre `step.objective` (ou un message explicite précisant l'espace à inspecter).
   - Remplir `targetStudioView`, `expectedAssetKind` et `targetTimecodeSec` depuis `default_decision_target_for_step(&step.step_key, &step.phase, &kind)`.
   - Appeler `self.autopilot.request_decision(&plan.project_id, &body)`.
   - Dans une courte transaction `Immediate` sur `self.database.connection`, enregistrer `step.status = "waiting_human"`, `step.linked_decision_id = Some(decision.decision_id)`, `plan.status = "waiting_human"`, `plan.current_step_id = Some(step.step_id)`.
   - Synchroniser `self.autopilot.sync_stage_from_planner(&plan.project_id, &step.phase, Some("waiting_human"))`.
   - Retourner `Ok(Some(decision.decision_id))`.

#### 2.3 Points d'appel obligatoires (tous après `tx.commit()`)
1. **`complete_step` (`store_ops.rs`) :** après `tx.commit()`, si `next` est `Some(mut next_step)` et `next_step.requires_human_gate`, appeler `ensure_human_gate_decision_for_step(&mut plan, &mut next_step, &request.agent_id)?` ; renseigner `report.escalated = created.is_some()` et `report.decision_id = created` afin que `ui_bridge/active_planner.rs` pousse automatiquement `autopilot.updated` en WebSocket.
2. **`skip_step` (`store_ops.rs`) :** factoriser l'activation de l'étape suivante avec `activate_following_step_in_conn`, puis après `tx.commit()`, si l'étape suivante a `requires_human_gate == true`, appeler `ensure_human_gate_decision_for_step(...)` (et faire émettre `autopilot.updated` côté `ui_bridge/active_planner.rs` si `detail.plan.status == "waiting_human"`).
3. **`init_plan` (`plan_init.rs`) :** après `self.insert_plan(...)` (uniquement à la création / reset, jamais en doublon lors d'un appel idempotent `reset: false`), si `steps[0].requires_human_gate == true`, appeler `ensure_human_gate_decision_for_step(...)`.
4. **`block_step` (`store_ops.rs`) :** si `step.linked_decision_id` pointe déjà vers une carte `pending`, appeler `self.autopilot.update_pending_decision(existing_id, &body)` au lieu de `request_decision` (zéro doublon !). Sinon, appeler `request_decision` comme aujourd'hui.
5. **`reopen_step` (`plan_evolution.rs`) :** si une étape rouverte avait un `linked_decision_id` déjà fermé (`resolved` / `dismissed`), remettre `step.linked_decision_id = None` afin qu'elle ne réutilise pas une ancienne validation ; si elle devient courante avec `requires_human_gate == true`, ouvrir une nouvelle carte propre.
6. **Auto-réparation douce dans `sync_decisions_for_project` (`store.rs`) :** après la boucle de déblocage des cartes fermées, si le plan est `active`, que son étape courante a `status == "active" && requires_human_gate && linked_decision_id.is_none()`, appeler `ensure_human_gate_decision_for_step(...)` et retourner `Ok(true)` (ainsi **EP01 BenchLab `00000020` étape 16** reçoit automatiquement sa carte `◆` dès l'ouverture de l'application, sans aucune manipulation manuelle !).

---

### Bloc 3 — Synchronisation Sécurisée Storyboard (`✓ Tout valider`) → Décision `◆` (`src/ui_bridge/studio_storyboard.rs`)

Dans `studio.storyboard.approve_all` et `studio.storyboard.approve_act` :
- Après enregistrement des verdicts `human / approved` dans `StoryboardStore` :
  - Rechercher dans `AutopilotStore` (pour `project_id`, `status = "pending"`) la carte dont :
    - `stage == "visuals"`
    - `kind == "review_segment"`
    - `expected_asset_kind.starts_with("storyboard:")`
    - et pour `approve_act` : soit `act_id == "all"`, soit le 3e segment de `expected_asset_kind` (`storyboard:<mode>:<act_id>`) vaut `act_id` (ne **jamais** résoudre une carte d'un autre acte ni une carte non taguée `storyboard:`).
  - Si une telle carte correspond exactement, la résoudre via `autopilot.resolve_decision(&card.decision_id, &json!({ "outcome": "approved", "responseText": ... }))`, synchroniser `ActivePlannerStore::sync_decisions_if_unlocked(project_id)`, et pousser `autopilot.updated` + `active_planner.updated` dans `events`.

---

### Bloc 4 — Garde-fou UX & Libellés Explicites dans `GovernanceDecisionInbox.svelte`

1. **Zéro faux « Aucune décision humaine en attente » :**
   - Calculer `activeOrphanHumanGate` = étape dans `activePlanner.steps` avec `requiresHumanGate && (status === 'active' || status === 'waiting_human')` lorsqu'aucune carte `autopilot.scopedPendingDecisions` n'est présente.
   - Si `activeOrphanHumanGate` est non nul, ne **jamais** afficher la coche verte « Aucune décision humaine en attente — Les agents disposent de toutes les validations nécessaires ». Afficher à la place une carte d'alerte ambre explicite :
     - Titre : `Validation humaine requise : {activeOrphanHumanGate.title}`
     - Bouton primaire : **Ouvrir l'espace à vérifier** (ouvre directement la vue Studio correspondant à `activeOrphanHumanGate.stepKey` / `phase`, et pas seulement le Plan Projet)
     - Bouton secondaire : **Ouvrir la carte de validation** (appelle `active_planner.block` avec `requestDecision: true` puis rafraîchit `autopilot` + `activePlanner`).
2. **Bouton de redirection explicite sur chaque carte `◆` :**
   - Remplacer le libellé générique `'Ouvrir la vue cible'` par un libellé métier parlant dérivé de la cible :
     - `script_visuals` + `storyboard:*` → **`Ouvrir le Storyboard / Animatique`**
     - `montage_video` → **`Ouvrir dans Montage vidéo`** (+ `@ MM:SS` si timecode)
     - `audio_workshop` → **`Ouvrir Audio → Voix`**
     - `frame_review` → **`Ouvrir Frame & Design`**
     - `video_review` → **`Ouvrir Lecteur vidéo`**
     - `text_audio_workshop` → **`Ouvrir Texte & Script`**
3. **Rester 100 % conforme aux garde-fous UI v2 :**
   - 0 couleur hex/rgba ajoutée (`tokens.css` uniquement), 0 `<form>`, tous les fichiers UI `< 45 Ko`, 0 fichier protégé (`Cargo.toml`, `package.json`, `scripts/bridge-watch.ps1`, `state.svelte.ts`) modifié.

---

## 2. Mise à Jour des Tests Existants & Nouveaux Tests Obligatoires

1. **Tests existants à adapter proprement :**
   - `src/active_planner/tests.rs` (`init_plan_auto_compiles_missing_niche_template_creates_19_steps_and_is_idempotent`) : asserter `detail.steps[0].status == "waiting_human"`, `detail.plan.status == "waiting_human"`, `detail.steps[0].linked_decision_id.is_some()` (et idempotence sans doublon au second `init_plan`).
   - `src/active_planner/benchmark_e2e_tests.rs` : vérifier que la boucle autonome résout les cartes auto-ouvertes avec le même nombre de résolutions humaines (`human_resolutions == 5`) sans avoir besoin de créer manuellement les cartes via `block_step`.
   - `src/channel_plan/e2e_multi_episode_tests.rs` : vérifier que la boucle complète d'épisode passe jusqu'à `completed` / `ready_to_publish` avec les portes auto-ouvertes.
2. **Nouveaux tests unitaires obligatoires :**
   - `complete_step_onto_human_gate_auto_creates_linked_decision_and_sets_waiting_human`
   - `block_step_on_auto_created_gate_updates_existing_card_without_duplicate` (incluant passage de `review_segment` auto-créé vers `choice` avec 3 options réelles)
   - `show_plan_with_sync_self_heals_orphan_active_human_gate` (cas exact d'EP01 BenchLab étape 16)
   - `default_decision_target_for_step_maps_step_keys_to_exact_studio_views`
   - Test unitaire sur `studio_storyboard` confirmant que `approve_all` résout une carte `storyboard:*` et ignore toute carte non-storyboard.

---

## 3. Passe Unique de Vérification (Phase B — App Desktop Fermée)

1. `pnpm --dir frontend/desktop-ui check` · `pnpm --dir frontend/desktop-ui test` · `pnpm --dir frontend/desktop-ui run lint:ts` · `pnpm --dir frontend/desktop-ui build`
2. `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings`
3. Tests ciblés (`active_planner`, `autopilot`, `channel_plan`, `studio_storyboard`, `parity_contract_tests`) puis `Invoke-MaintenanceGate.ps1` (**6/6 PASS, FAIL: 0, WARN: 0**).
4. Recompilation du binaire `--release` débridé (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_INCREMENTAL=1`).
5. Rédaction de `backend/desktop/docs/governance-evolution/LOT-HG1-REPORT.md`.
