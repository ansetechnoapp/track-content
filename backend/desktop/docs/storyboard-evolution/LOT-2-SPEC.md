# LOT-2-SPEC — Revue Contextuelle à Portée, Validation Humaine par Empreinte & Boucle Agent

- **Plan parent :** `backend/desktop/docs/storyboard-evolution/MASTER-PLAN.md`
- **Objectif :** Fermer la faille d'auto-validation des agents, stocker les remarques à portée (`film | act | selection | plan | region | words`) et les verdicts humains calculés par empreinte SHA-256 dans SQLite (sans toucher `storage/mod.rs`), et exposer le protocole complet CLI + RPC + SSOT.

## 1. Modèle & Stockage SQLite (`backend/desktop/src/editing_studio/storyboard/mod.rs` & `store.rs` — livrés)
- Tables auto-initialisées sur la base locale (`busy_timeout(2s)`, 0 octet dans `storage/mod.rs`) :
  - `storyboard_plans` : métadonnées enrichies par plan regroupant 1..N passages/beats (`plan_id`, `passage_ids_json`, `act_id`, `act_label`, `focus`, `on_screen_text`, `motion_note`, `transition_out`, `sound_cue`, `timing_cues_json`, `keyframes_json`, `video_overlay_json`, `hesitation_note`, `is_working_card`, `revision`).
  - `storyboard_comments` : remarques avec portée explicite (`scope_kind`: `film | act | selection | plan | region | words`, `target_ids_json`, `anchor_json`, `word_range_json`), `kind` (`note | correct | redo`), `status` (`open | pending | in_progress | to_verify | resolved | dismissed`), `claimed_by`, `lease_expires_at_ms`, `agent_explanation`, `before_fingerprint`, `after_fingerprint`.
  - `storyboard_verdicts` : verdicts horodatés (`actor_kind`: `human | agent`, `verdict`: `approved | needs_revision | hesitant`, `plan_fingerprint` SHA-256).
  - `storyboard_events` : flux d'événements horodatés pour l'attente agent (`events --after <seq> --wait-ms <ms>`).
  - `storyboard_snapshots` : empreintes et aperçus mémorisés par visite humaine (base du Diff Avant/Après du Lot 4).
- **Règle de validation calculée :**
  - Un plan est `human_approved` **uniquement** si son dernier verdict `actor_kind == "human"` vaut `"approved"` ET que `verdict.plan_fingerprint == compute_plan_fingerprint(plan)`.
  - Si un seul plan est modifié, son empreinte change : **seul ce plan** repasse « à revoir », les autres restent validés.
- **Verrou anti-auto-validation agent :**
  - La CLI `editing-studio storyboard` n'expose **aucune** commande permettant à un agent d'écrire `actor_kind = "human"`. Les agents ne peuvent marquer que `agent_audited` ou `hesitant` (drapeau « j'hésite »).
  - Dans `script_visuals_edit.rs` / `agent_cli/editing_studio/script_visuals.rs` (câblage local) : interdire à un agent non autorisé de poser `review_state = Approved` sans décision humaine ou `--user-authorization`.

## 2. Parité CLI / RPC / SSOT / Schémas (livrés dans le bundle)
- **RPC (`src/ui_bridge/studio_storyboard.rs`) :** `studio.storyboard.state`, `upsert_plans`, `check`, `present`, `add_comment`, `accept_correction`, `request_rework`, `reopen_comment`, `dismiss_comment`, `set_verdict`, `approve_act`, `approve_all`, `set_pause_policy`, `render_sheet`, `diff_since_visit`, `animatic_plan`, `drift`.
- **CLI (`src/agent_cli/editing_studio/storyboard.rs`) :** `editing-studio storyboard state|upsert-plans|check|present|events|claim-next|submit|require-approved|render-sheet|animatic|drift|policy`.
- **SSOT (`src/agent_registry/catalog_cli_storyboard.rs`) :** toutes les commandes enregistrées sous `Domain::Visuals` avec `ui_rpc_equivalents` 1:1 et schémas v1.
- **Garde-bail (`src/workspace_leases/guard.rs`) :** ajouter les méthodes de lecture storyboard (`state`, `check`, `diff_since_visit`, `animatic_plan`, `drift`, `render_sheet`) dans `READ_METHODS`.
