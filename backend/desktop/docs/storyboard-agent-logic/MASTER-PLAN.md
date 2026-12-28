# Plan Directeur — Intégration du Storyboard au Cœur de la Logique Agent (Lots SB1 → SB4)

- **Date :** 2026-12-28
- **Base dépôt vérifiée :** `main` @ `c874eddc` (prêt pour commit de clôture SB1 → SB4)
- **Synthèse d'architecture :** fusion complète de `STORYBOARD-AGENT-LOGIC-CLOUD-BRIEF.md`, de l'avis critique local `STORYBOARD-AGENT-LOGIC-LOCAL-OPINION.md`, de l'implémentation Cloud/Locale et du contre-audit ligne par ligne (`STORYBOARD-AGENT-LOGIC-ALL-LOTS-REPORT.md` §1–§6).
- **Statut global :** **CLÔTURÉ · VALIDÉ À 100 % (Lots SB1 → SB4 · Gate 6/6 PASS · FAIL: 0 · WARN: 0)**

---

## 1. Décisions Finales Verrouillées & Implémentées (D0 → D7)

| # | Sujet | Décision implémentée & vérifiée | Statut |
| :-: | :--- | :--- | :--- |
| **D0** | **Socle Lots 0→4 (Lot SB1)** | Résolution unifiée `pick_effective_composition` / `resolve_effective_composition_id`, garde `--user-authorization` sur `policy`, invalidation SHA-256 d'`agent_audited` & `hesitant`, `detect_montage_drift` réparé en Auto continu, table SQLite `storyboard_sheet_renders` + planches PNG `hash8` à bandeau `64 px` multi-ratios (`16:9`/`9:16`/`1:1`), `audit-mark` conditionnel à une planche fraîche + 0 remarque bloquante ouverte, garde `approve_*` contre cartes de travail / licences manquantes, parité `catalog_cli_storyboard.rs` & `ui-rpc-methods.v1.json`. | **VALIDÉ** |
| **D1** | **Plan Compilé (`compiler.rs`)** | **Option B-bis (19 étapes conservées) :** `09 · visual_shot_list` = **Porte A** (Storyboard d'intention avant sourcing) · `10` = Sourcing · `11 · visual_coverage_check` = **Porte B** (Storyboard illustré + planche PNG + `audit-mark` + pause optionnelle avant `12 · timeline_rough_cut`). `max_static_span_sec` déplacé en `12`, fusion `merge_allowed_commands` protégée. | **VALIDÉ** |
| **D2** | **`AUTO_CHECK_KINDS` (`24 → 26`)** | `storyboard_intention_ready` (Porte A) & `storyboard_illustrated_audited` (Porte B) câblés dans `verifier.rs`, `verifier/storyboard_checks.rs`, `niche_forge/mod.rs` et les **6 schémas JSON** (`qrm1_schema_enum_parity` PASS). Parité complète `compute_voice_duration_us` & `count_open_blocking_comments` entre CLI, RPC et Verifier. | **VALIDÉ** |
| **D3** | **Garde Transfert (`transfer_guard.rs`)** | `enforce_storyboard_transfer_guards_at(store.database_path(), ...)` sans fail-open : bloque `PAUSE_AFTER_STORYBOARD_BLOCKED`, `STORYBOARD_COMMENT_OPEN` et `STORYBOARD_AUDIT_REQUIRED` (avec synchronisation bidirectionnelle `active_plans.review_policy_json` ↔ `settings`), tout en préservant les tests legacy sans storyboard. | **VALIDÉ** |
| **D4** | **Contournements `timeline` / `motion`** | Zéro blocage dur UI humaine ; warning CLI non bloquant `STORYBOARD_BYPASS_DETECTED` dans `timeline edit` & `motion craft-render` avant clôture de l'étape `11`, complété par `storyboard drift` aux étapes `12` et `15`. | **VALIDÉ** |
| **D5** | **Skills & Budget `<= 6 000 o`** | 3 skills enrichis (`visual_production_director`, `script_to_video_pipeline`, `ypp_retention_anti_slop_audit`, **40 skills globaux conservés**), injection prioritaire dans `skill_resolver.rs`, protection de `global_skill_hints[0]` dans `mission.rs::fit_budget`, synchronisation `.agents/skills/` effectuée. | **VALIDÉ** |
| **D6** | **Mode 3 positions, Animatique & Décisions** | `storyboard_pause_mode: off | hook_only | full_board` (sélecteur `⚡ Auto | ◎ Hook 30s | ✋ Pause` dans `StudioVisualsView`, `VisualsStoryboardView` et `PlannerReviewPolicyBar`). Pont `present → autopilot_decisions` (dédupliqué) → `openDecisionContext` (changement de projet sûr) → onglet Storyboard + acte + `VisualsStoryboardAnimatic` (`initialUs` stable). | **VALIDÉ** |
| **D7** | **Exemption `quiz`** | Automatique uniquement si `!comp.quiz_clips.is_empty()` et `plans.is_empty()`. | **VALIDÉ** |

---

## 2. Synthèse de Clôture (2026-12-28 12:11:41)

- **Porte de Maintenance (`Invoke-MaintenanceGate.ps1`) :** **6/6 PASS (`FAIL: 0, WARN: 0`, 930,7 s)**.
- **Cargo Clippy (`--workspace --bins --tests -- -D warnings`) :** **0 warning, 0 erreur**.
- **Cargo Test (`--workspace --bins --tests`) :** **2 677 passed, 0 failed** (incluant `storyboard_agent_logic_e2e_proof_all_seven_invariants`, `set_review_policy_hook_only_syncs_settings_and_blocks_transfer_guard` et `validate_and_audit_mark_blocks_on_open_blocking_comments`).
- **UI v2 (`pnpm check & build`) :** **0 erreur `svelte-check`**, `dist/` synchronisé (`entry: 87,3 KB / 205 KB`, 137 assets).
- **Binaire debug :** recompilé (`target/debug/track-content-desktop.exe`, 91,2 Mo).
- **Garde-fous invariants :** 0 octet modifié sur les 6 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `scripts/bridge-watch.ps1`), 0 `#[allow(dead_code)]`, 0 `std::process::Command::new`, 0 Rust `> 200 Ko`, 0 UI v2 `> 45 Ko`.
