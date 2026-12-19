# Plan Directeur — Évolution Skills v2 : Couverture Moteurs Studio, Standard `SKILL.md` & Hub Skills Unifié (Lots SK1 → SK2)

Date de clôture : 2026-12-19  
Socle de départ : `git HEAD c6733482`  
Verdict final : **LOTS SK1 & SK2 OFFICIELLEMENT VALIDÉS ET CLÔTURÉS (6/6 correctifs post-audit vérifiés · Porte Qualité `Invoke-MaintenanceGate.ps1` = 6/6 PASS `FAIL: 0, WARN: 0` · 1 660 × 2 + 7 tests Rust PASS · 0 fichier protégé touché)**  
Prochaine étape : **Phase 3 — Validation Terrain (Épisode Pilote Réel)**

---

## 1. Bilan Final des Lots Validés

| Lot | Périmètre livré & vérifié | Documents de référence | Statut |
| :--- | :--- | :--- | :---: |
| **Lot SK1** | **Cœur Skills v2, 5ᵉ Section `workflow_delivery`, 34 Skills Globaux, Guides Autonomes, Pont `SKILL.md` (`agentskills.io`) & CI SSOT** : `SkillSection::WorkflowDelivery` rétrocompatible (`#[serde(default)]`), `audio_expressive_tags` conservé dans `text_motion`, 6 nouveaux Skills Globaux couvrant les moteurs récents (`stage_director_25d_worlds`, `auto_captions_transcript_edit`, `webgl2_transitions_luts_grade`, `subject_mask_behind_reframe`, `studio_catalog_subprojects_intellisearch`, `thumbnail_studio_subject_cutout`), 11 guides `.md` autonomes (`>= 800 o`), champs `not_when_fr` & `entry_command` sur 34/34 skills + `GlobalSkillHintDigest` (`<= 6 000 o`), moteur d'export `skills_export.rs` (CLI `editing-studio skills sync-agent-standard` + RPC `studio.skills.sync_agent_standard`, 4/4 tests isolés), `with_rpc` + `supports_dry_run = true` dans `catalog_cli_studio.rs`, et tests CI `skills <-> agent_registry`. | `LOT-SK1-SPEC.md` · `LOT-SK12-AUDIT.md` · `LOT-SK12-REPORT.md` | **VALIDÉ & CLÔTURÉ** |
| **Lot SK2** | **Hub Skills Unifié (`skills_hub`), Rendu Markdown Pur (`MarkdownView`), Simulateur Cascade 6 Ko & Correctifs `TabSkills` / `StudioSkillModals`** : store dédié `skillsHub.svelte.ts` (11 834 o, `syncStudioCache` 5 sections), `MarkdownView.svelte` (7 839 o, 0 dépendance npm, 0 `{@html}`), écran `SkillsHubScreen.svelte` (11 220 o) + `SkillsHubDetailPanel.svelte` (5 016 o) + `SkillsCascadeSimulator.svelte` (6 862 o, jauge `<= 6 000 o`, `orderIndex` base 1, `autoChecks` Rust, suivi `planId`), `skills-hub.css` (9 712 o, 100 % `tokens.css`), purge mojibake/rgba + passerelle `Hub Skills ->` dans `TabSkills.svelte`, modale complète 9 champs + validation 6 champs requis dans `StudioSkillModals.svelte`, badges `G · <slug>` cliquables dans `PlannerNicheForgeView.svelte` et `PlannerNodeInspector.svelte`, enregistrement canonique `skills_hub` (`Sidebar`, `App`, `CommandPaletteModal`, `catalog`, `activityBar`, `agent_live`, `ui_v2/mod.rs`, `parity_contract_tests`). | `LOT-SK2-SPEC.md` · `LOT-SK12-AUDIT.md` · `LOT-SK12-REPORT.md` | **VALIDÉ & CLÔTURÉ** |
| **Phase 3** | **Validation Terrain — Épisode Pilote Complet** *(Production réelle)* : synchronisation `.agents/skills/` puis exécution bout en bout d'un épisode pilote par petit agent sous Skills v2 + boucle `episode_postmortem_skill_upgrade`. | — | **PRÊT À LANCER** |

---

## 2. Preuves de Clôture Vérifiées (2026-12-18 23:09 / 2026-12-19 01:28)

- **Porte Qualité `Invoke-MaintenanceGate.ps1` (`docs/maintenance-gate-report.md` & miroir Drive) :** **`6/6 PASS (FAIL: 0, WARN: 0)`** (1 076,8 s)
  - `1. Workspace Hygiene` : **PASS** (7,9 s)
  - `2. Modularity Budget` : **PASS** (0,3 s) — Rust > 200 Ko : **0** | UI v2 > 45 Ko : **0**
  - `3. Cargo Check` : **PASS** (0,0 s) — 0 erreur (`--bins --tests`)
  - `4. Cargo Clippy (-D warnings)` : **PASS** (108,0 s) — 0 warning (`--bins --tests`)
  - `5. Cargo Test` : **PASS** (863,4 s) — **1 660 passed; 0 failed** (lib/bin) · **1 660 passed; 0 failed** · **7 passed; 0 failed** (`no_unprotected_commands`)
  - `6. UI v2 (pnpm check & build)` : **PASS** (97,0 s) — 0 erreur `svelte-check`, `dist/` reconstruit (106 assets, 2 338,3 Ko)
- **Garde-fous intacts :** 0 modification sur les 11 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`), 0 `#[allow(dead_code)]`, 0 `{@html}`, 0 couleur hex/rgba codée en dur, 0 token CSS fantôme, 0 icône inexistante, 1 seule entrée `skills_hub` dans `Sidebar.svelte`.
- **Binaire & Smoke Tests CLI :** `cargo build --bin track-content-desktop` OK (76 276,5 Ko) · `editing-studio skills list` (5 sections, 34 skills) · `editing-studio skills show workflow_delivery thumbnail_studio_subject_cutout` · `editing-studio skills sync-agent-standard --dry-run` PASS.
