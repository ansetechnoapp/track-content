# Avis local — Gouvernance des portes humaines (`active_planner` / `autopilot` / `Storyboard`)

- **Mode :** lecture seule stricte (`0` modification de code, `0` build, `0` commit)
- **Date :** `2026-12-31`
- **Cible vérifiée :** EP01 BenchLab (`projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38`, `Montage principal` `rev=347`, étape 16 `human_segment_review`)

---

## 1. EP01 BenchLab — ce qu'il fallait inspecter à l'étape 16 et pourquoi aucune carte `◆` n'a été créée

### Ce qui était attendu de l'utilisateur
- **Espace principal d'inspection :** **`Montage vidéo`** (`montage_video`, qui correspond au mapping actuel de `benchmark_audit` dans [`store_ops.rs:945`](../../src/active_planner/store_ops.rs#L945) et [`autopilot.svelte.ts:34`](../../../../frontend/desktop-ui/src/lib/autopilot.svelte.ts#L34)) avec le **Lecteur vidéo** calé sur `Montage principal` (`rev=347`, `558,86 s`), appuyé par les deux planches-contacts de contrôle déjà livrées :
  - `project/00000020/docs/ep01-benchlab-hook-contact-sheet.png` (`0–30 s`, vérification du masquage des 30 calques texte dupliqués)
  - `project/00000020/docs/ep01-benchlab-full-contact-sheet.png` (`0–558,86 s`, lisibilité `Légendes Auto`, rythme `<= 3,39 s`, enchaînement `clean_studio`)
- **Pas `Visuels -> Storyboard / Animatique` :** le `ScriptVisualDocument` pré-existant sur `a5d280a4-...` avait `draft_text: ""` (et `refresh_voice_reference` rejetait l'ID voix off `vo_2ca0436292854cd0a1b21f90250ec953` non-UUID), donc l'assemblage a été posé directement dans `Montage vidéo` (`media save` + `timeline insert-media` / `edit`), pas dans `Storyboard`.

### Pourquoi aucune carte `◆` n'a été créée
- **État réel constaté en base (lecture seule) :**
  - `plan.status = "active"`, `currentStepId = "step_9f054aa2601d44acb801e702887d61e6"`
  - Étape `16` (`human_segment_review`, `phase: "benchmark_audit"`) : **`status = "active"`**, `requiresHumanGate = true`, `decisionKind = "review_segment"`, **`linkedDecisionId = null`**.
  - *(À noter : l'étape `1 idea_angle_selection` avait bien `linkedDecisionId = "decision_df10b43bef3d4..."`.)*
- **Cause double (humaine/agent + logicielle) :**
  1. **Côté exécution agent :** dans `close_steps_11_to_15.py`, après clôture de l'étape `15`, j'ai constaté que l'étape `16` passait en `active` (`gate=True`) et je me suis arrêté strictement sans appeler `active-planner block ... --request-decision true`.
  2. **Côté moteur :** [`activate_following_step_in_conn`](../../src/active_planner/store_ops.rs#L135-L160) passe inconditionnellement toute étape suivante à `status = "active"` et `plan.status = "active"` même lorsque `requires_human_gate == true`. Rien dans `complete_step`, `skip_step` ou `init_plan` ne crée automatiquement une carte `HumanDecisionCard`.

---

## 2. Analyse d'impact exacte des correctifs `(a)`, `(b)`, `(c)`

### (a) Auto-création d'une carte `HumanDecisionCard` à l'entrée d'une étape `requires_human_gate == true`

| Fichier | Impact exact | Risque / vigilance |
| :--- | :--- | :--- |
| [`active_planner/store_ops.rs`](../../src/active_planner/store_ops.rs#L135-L160) | Modifier `activate_following_step_in_conn` (appelé par `complete_step:224`) **et** la logique quasi dupliquée dans `skip_step:775-797` pour factoriser une fonction unique d'activation. | **Risque `SQLITE_BUSY` critique :** `complete_step:219` et `skip_step:766` tiennent une transaction `TransactionBehavior::Immediate` sur `self.database.connection`, alors que `self.autopilot.request_decision` ([`autopilot/store_decisions.rs:169`](../../src/autopilot/store_decisions.rs#L169)) écrit via une **seconde connexion SQLite**. Il faut soit créer la carte **après `tx.commit()`**, soit exposer `request_decision_in_conn(&tx, ...)`. |
| [`active_planner/store_ops.rs`](../../src/active_planner/store_ops.rs#L384-L386) | Sur `block_step:451-455` : actuellement `request_decision` crée systématiquement une **nouvelle** carte (doublons garantis si un agent appelle `block_step` pour enrichir une carte auto-créée). Ajouter une mise à jour idempotente si `step.linked_decision_id` pointe vers une carte `pending`. | Pour `kind == "choice"` sans `options` (ex. `idea_angle_selection`, `thumbnail_variants_creation`), [`autopilot/store_decisions.rs:124-131`](../../src/autopilot/store_decisions.rs#L124-L131) impose 2 à 6 options. Les options de repli actuelles (`continue_with_adjustments` / `skip_step`) sont inadaptées à un choix d'angle ou de miniature : préférer `review_segment` ou marquer la carte `draft`/enrichissable jusqu'au `block_step`. |
| [`active_planner/plan_init.rs`](../../src/active_planner/plan_init.rs#L150-L176) | `init_plan` crée `steps[0]` en `active` puis appelle `insert_plan`. Si `steps[0].requires_human_gate == true` (c'est le cas de `idea_angle_selection`), créer la carte liée et poser `status = "waiting_human"` sur l'étape, le plan et le run autopilot. | Vérifier l'idempotence quand `init_plan` est rappelé avec `reset: false` (ne rien créer en double). |
| [`active_planner/store.rs`](../../src/active_planner/store.rs#L611-L664) | `sync_decisions_for_project` débloque déjà `waiting_human -> active` lorsque la carte est `resolved`/`dismissed` et conserve `linked_decision_id`. | OK sans changement, **sauf** à vérifier qu'une étape réouverte (`reopen_step`) ne réutilise pas une ancienne carte déjà `resolved`. |
| [`active_planner/tests.rs`](../../src/active_planner/tests.rs#L155-L162) | **Casse garantie :** `init_plan_auto_compiles_missing_niche_template_creates_19_steps_and_is_idempotent` asserte `detail.steps[0].status == "active"` alors que l'étape 1 est une porte humaine. | Mettre à jour l'assertion (`"waiting_human"` + `linked_decision_id.is_some()`). Vérifier aussi `block_step_with_request_decision_creates_autopilot_card_and_pauses_without_decision` ([`tests.rs:605-657`](../../src/active_planner/tests.rs#L605-L657)). |
| [`active_planner/benchmark_e2e_tests.rs`](../../src/active_planner/benchmark_e2e_tests.rs#L483-L520) | Le test `small_agent_e2e_niche_forge_to_verified_18_step_completion` résout déjà `packet.plan_status == "waiting_human"`, puis `sync_decisions_for_project` repasse l'étape en `active` avec `linked_decision_id` renseigné : **`human_resolutions == 5` reste exact**. | Les lignes `499-513` (`if step_view.requires_human_gate && step_view.linked_decision_id.is_none()`) deviennent du code mort : à simplifier ou couvrir par un test dédié d'enrichissement idempotent via `block_step`. |
| [`channel_plan/e2e_multi_episode_tests.rs`](../../src/channel_plan/e2e_multi_episode_tests.rs#L690-L718) | Ce test ne branche pas sur `packet.plan_status == "waiting_human"` : il fait `let step = packet.step.expect("active step");` puis résout `step.linked_decision_id`. | **Régression potentielle** si `next_mission_with_sync` omet `packet.step` quand `plan.status == "waiting_human"` au démarrage : vérifier ce contrat et/ou gérer `waiting_human` dans la boucle de test. |

### (b) Redirection directe par porte humaine & synchronisation `✓ Tout valider` dans Storyboard

| Fichier | Impact exact | Risque / vigilance |
| :--- | :--- | :--- |
| [`active_planner/store_ops.rs:940-965`](../../src/active_planner/store_ops.rs#L940-L965) & [`autopilot.svelte.ts:24-41`](../../../../frontend/desktop-ui/src/lib/autopilot.svelte.ts#L24-L41) | La fonction `default_studio_view_for_step` est **dupliquée** en Rust et en TypeScript. En plus, `phase: "visuals"` cible `script_visuals` générique, pas `storyboard:animatic` sauf si `expectedAssetKind` commence par `"storyboard:"` ([`autopilot.svelte.ts:352-378`](../../../../frontend/desktop-ui/src/lib/autopilot.svelte.ts#L352-L378)). | Enrichir le mapping par `step_key` (pas seulement `phase`) et centraliser le contrat côté Rust pour supprimer la duplication TS (`targetStudioView` + `expectedAssetKind` renseignés à la création de la carte). |
| [`ui_bridge/studio_storyboard.rs:589-610`](../../src/ui_bridge/studio_storyboard.rs#L589-L610) | `studio.storyboard.approve_all` (ainsi que `approve_act:562-588`) enregistre uniquement les verdicts dans `StoryboardStore` et ne **résout jamais** la carte `autopilot_decisions` liée (ni ne synchronise `active_planner`). | Résoudre **uniquement** la carte `pending` dont `stage == "visuals"`, `kind == "review_segment"` et `expected_asset_kind.starts_with("storyboard:")` (avec garde `act_id` cohérent pour `approve_act`), et appeler `sync_decisions_for_project` ensuite. Ne jamais clôturer une décision sans lien explicite. |

### (c) `GovernanceDecisionInbox.svelte` — zéro faux « Aucune décision » & portée multi-chaînes

| Fichier | Impact exact | Risque / vigilance |
| :--- | :--- | :--- |
| [`GovernanceDecisionInbox.svelte:258-295`](../../../../frontend/desktop-ui/src/components/governance/GovernanceDecisionInbox.svelte#L258-L295) | L'état vide `"Aucune décision humaine en attente"` ne teste que `autopilot.scopedPendingDecisions.length === 0`, alors que `nextHumanGate` ([`lignes 107-113`](../../../../frontend/desktop-ui/src/components/governance/GovernanceDecisionInbox.svelte#L107-L113)) détecte déjà une porte `status === 'active' || 'waiting_human'`. | Distinguer explicitement une **porte humaine active orpheline** (sans carte `◆`) avec un bandeau d'avertissement + CTA direct (« Ouvrir la vue d'inspection » / « Créer la carte de revue ») plutôt que d'afficher *« les agents disposent de toutes les validations »*. |
| [`autopilot.svelte.ts:144-160`](../../../../frontend/desktop-ui/src/lib/autopilot.svelte.ts#L144-L160) & [`autopilot/store_decisions.rs:514-518`](../../src/autopilot/store_decisions.rs#L514-L518) | `scopeMode` ne supporte que `'project' | 'channel'` car `list_decisions_in_context` filtre strictement `WHERE account_id=?1 AND channel_id=?2`. | Ajouter « Toutes les chaînes » impose un paramètre RPC backend optionnel (`allChannels: true` / `channel_id IS NULL`) scoped au `account_id`, plus un switch de chaîne automatique dans `openDecisionContext` si l'utilisateur clique une carte d'une autre chaîne. |

---

## 3. Meilleure architecture recommandée

1. **Source unique d'atomicité côté Rust :** extraire un helper `activate_step_with_gate_in_conn(&tx, ...)` qui accepte la transaction SQLite existante (ou commit puis appel idempotent garanti avec reprise en cas d'erreur), pour éviter tout `SQLITE_BUSY` entre les deux connexions `active_planner` et `autopilot`.
2. **Idempotence stricte par `linked_decision_id` :** une seule carte `pending` par étape ; `block_step` enrichit la carte existante au lieu d'en insérer une nouvelle.
3. **Mapping `step_key -> (targetScreen, targetStudioView, expectedAssetKind)` unique côté Rust :** le frontend ne devine plus la vue cible par `phase` (suppression de la copie dans `autopilot.svelte.ts`).
4. **Filet de sécurité UI en attendant / en défense en profondeur :** `GovernanceDecisionInbox.svelte` remonte toute porte `requiresHumanGate && status === 'active' && !linkedDecisionId` comme **porte active à valider**, et ne ment jamais avec « Aucune décision humaine en attente ».
5. **Décision sur la portée « Toutes les chaînes » :** utile dès que le mode multi-chaînes (`BenchLab` + `Cyber-Enquêtes`) tourne en parallèle, mais à traiter dans un lot séparé du correctif `(a)+(b)` pour limiter le risque de régression sur la sélection de chaîne active UI.
