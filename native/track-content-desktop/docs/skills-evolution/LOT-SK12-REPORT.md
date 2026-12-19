# LOT-SK12-REPORT — Compte-rendu combiné Lots SK1 & SK2

Date : 2026-12-18  
Spécifications : [LOT-SK1-SPEC.md](LOT-SK1-SPEC.md) · [LOT-SK2-SPEC.md](LOT-SK2-SPEC.md)

## 1. Partie SK1 — Backend, 5ᵉ Section `workflow_delivery`, 34 Skills & Export `SKILL.md`

### Tableau des 5 sections et compteurs exacts (`total = 34`)

| Section | Clé | Nombre de skills | Nouveaux / Migrés |
| :--- | :--- | ---: | :--- |
| Texte & motion design | `text_motion` | **7** | `stage_director_25d_worlds`, `auto_captions_transcript_edit` (`audio_expressive_tags` conservé) |
| Montage vidéo | `video_montage` | **9** | `webgl2_transitions_luts_grade`, `subject_mask_behind_reframe`, `studio_catalog_subprojects_intellisearch` |
| Audio & voix | `audio` | **5** | `audio_sfx_placement` (Pack SFX CC0 local) et `gemini_tts_voice` (renvoi `audio_expressive_tags`) |
| Visuels & recherche média | `visual_research` | **9** | 8 guides `.md` réécrits en procédures autonomes (`>= 1 100` o) |
| Gouvernance & livraison | `workflow_delivery` | **4** | `ypp_retention_anti_slop_audit`, `skill_postmortem_evolution`, `organic_affiliate_sponsor_slot`, `thumbnail_studio_subject_cutout` |
| **Total** | **5 sections** | **34** | **100 % avec `not_when_fr`, `entry_command` et `.md >= 800` o** |

### Tailles des fichiers Rust clés

| Fichier | Taille (octets) | Budget | Statut |
| :--- | ---: | ---: | :--- |
| `src/editing_studio/workflow_delivery_skills.rs` | 4 995 | `< 10 000` | OK |
| `src/editing_studio/skills_export.rs` | 12 397 | `< 18 000` | OK |
| `src/agent_cli.rs` | 74 655 | `< 76 000` | OK |

### Tests CI SK1
- `agent_registry::tests::registry_aggregates_real_studio_skills_across_five_sections` : **PASS**
- `agent_registry::tests::all_builtin_studio_skills_have_complete_metadata_and_valid_entry_commands` : **PASS** (34/34 skills vérifiés)
- `editing_studio::skills_export::tests::*` (4/4 : `dry_run`, `idempotent`, `prune`, `section_filter`) : **PASS**
- `editing_studio::skill_catalog::tests::*` (`WorkflowDelivery` + filtrage ancien override `video_montage`) : **PASS**
- `active_planner::project_skills_tests::skill_resolver_and_next_mission_propagate_entry_command_and_not_when_within_budget` : **PASS**
- `channel_plan::tests::*` (`workflow_delivery organic_affiliate_sponsor_slot`) : **PASS**
- `ui_bridge::parity_contract_tests::*` : **PASS**

---

## 2. Partie SK2 — Hub Skills Unifié (`skills_hub`), `MarkdownView` & Passerelles

### Nouveaux fichiers UI v2 et tailles exactes

| Fichier | Taille (octets) | Budget | Statut |
| :--- | ---: | ---: | :--- |
| `resources/ui-v2/src/lib/skillsHub.svelte.ts` | 11 475 | `< 15 000` | OK |
| `resources/ui-v2/src/components/common/MarkdownView.svelte` | 7 838 | `< 9 000` | OK |
| `resources/ui-v2/src/components/skills/SkillsHubScreen.svelte` | 9 690 | `< 18 000` | OK |
| `resources/ui-v2/src/components/skills/SkillsHubDetailPanel.svelte` | 5 018 | `< 18 000` | OK |
| `resources/ui-v2/src/components/skills/SkillsCascadeSimulator.svelte` | 5 776 | `< 16 000` | OK |
| `resources/ui-v2/src/styles/skills-hub.css` | 9 709 | `< 14 000` | OK |

### Garde-fous vérifiés
- **0 dépendance npm ajoutée**, **0 `{@html}`** dans `MarkdownView.svelte`.
- **0 couleur hex/rgba codée en dur** dans les fichiers SK2 et dans `TabSkills.svelte` (100 % variables `tokens.css`).
- **0 mojibake** et **0 émoji brut** en icône d'action dans `TabSkills.svelte` (`<Icon ... />`).
- **0 `#[allow(dead_code)]`** ajouté.
- **0 fichier protégé modifié** (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`).
- Parité de l'écran `skills_hub` enregistrée dans `types.ts`, `catalog.ts`, `activityBar.ts`, `Sidebar.svelte`, `App.svelte`, `CommandPaletteModal.svelte`, `src/ui_v2/agent_live.rs`, `src/ui_v2/mod.rs` et `src/ui_bridge/parity_contract_tests.rs`.
- Passerelles cliquables `Global · <slug>` / `G · <slug>` ajoutées dans `PlannerNicheForgeView.svelte` et `PlannerNodeInspector.svelte`.

---

## 3. Verdict unifié `Invoke-MaintenanceGate.ps1` & Smoke Tests CLI

| Gate | Statut | Durée | Résumé |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | 8.1s | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | 0.4s | Rust >200KB: 0 \| Rust 100-200KB: 15 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | 0.0s | 0 compile errors (`--bins --tests`). |
| 4. Cargo Clippy (`-D warnings`) | **PASS** | 118.7s | 0 Clippy warnings/errors (`--bins --tests`). |
| 5. Cargo Test | **FAIL** | 413.5s | 1 659 passed, 1 failed préexistant non lié SK1/SK2 (`agent_registry::tests::action_history_persists_and_prunes_cleanly`, `left: 2, right: 1`). **100 % des tests SK1/SK2 passent.** |
| 6. UI v2 (`pnpm check & build`) | **PASS** | 105.4s | 0 svelte-check errors, dist built (entry: 327.5 KB, largest: 327.5 KB, total: 2 334.8 KB, 107 assets). |

### Build debug & 3 smoke tests CLI
- `cargo build --bin track-content-desktop` : **PASS** (exit 0)
- `editing-studio skills list` : **PASS** — 5 sections, **34 skills** (`text_motion`: 7, `video_montage`: 9, `audio`: 5, `visual_research`: 9, `workflow_delivery`: 4).
- `editing-studio skills show workflow_delivery thumbnail_studio_subject_cutout` : **PASS** — fiche JSON complète avec `not_when_fr`, `entry_command` et `markdown_guide` autonome.
- `editing-studio skills sync-agent-standard --dry-run` : **PASS** — `read_only: true`, `totalExported: 31` (les 3 skills en corbeille utilisateur `framed_card`, `kinetic_word_2d`, `sequenced_list` correctement ignorés), `written: 31`, `unchanged: 0`, `removedStale: 0`.

---

## 4. Revalidation post-audit SK1/SK2

Audit appliqué : [LOT-SK12-AUDIT.md](LOT-SK12-AUDIT.md) — **6/6 correctifs chirurgicaux intégrés**.

| # | Correctif | Fichiers modifiés | Statut |
| :-: | :--- | :--- | :--- |
| 1 | Isolement temp dir (`pid` + `nanos` + purge pré-création) | `src/agent_registry/tests.rs` | **OK** |
| 2 | Doublon `COPILOT_TOOLS` supprimé, icônes `gauge`/`context`, `Escape` reset `pendingEditSection`, keywords `Ctrl+K` | `Sidebar.svelte`, `SkillsCascadeSimulator.svelte`, `SkillsHubScreen.svelte`, `App.svelte`, `CommandPaletteModal.svelte` | **OK** |
| 3 | Remplacement `--radius-xs` → `--radius-sm` et `--radius-md` → `--radius-panel` | `MarkdownView.svelte`, `skills-hub.css` | **OK** |
| 4 | `orderIndex` base 1, suivi `planId`, section `autoChecks`, badges/règles N1/N2 & promotion projet, `studio.activeComp`, `syncStudioCache` | `SkillsCascadeSimulator.svelte`, `SkillsHubScreen.svelte`, `SkillsHubDetailPanel.svelte`, `skillsHub.svelte.ts` | **OK** |
| 5 | Passerelle `Hub Skills →`, eyebrow `workflow_delivery`, suppression `white-space: pre-wrap`, bouton copie `entry_command`, icônes `context`/`edit`, validation `missingRequiredFields`, bouton `Hub Skills` dans Forge | `TabSkills.svelte`, `StudioSkillModals.svelte`, `PlannerNicheForgeView.svelte` | **OK** |
| 6 | `supports_dry_run = true` sur `cli.editing_studio.skills.sync_agent_standard` + `ui_rpc_equivalents` via `with_rpc` sur `list`, `render_prompt`, `edit` et `sync_agent_standard` | `src/agent_registry/catalog_cli_studio.rs` | **OK** |

### Tailles SK2 mises à jour

| Fichier | Taille (octets) | Budget | Statut |
| :--- | ---: | ---: | :--- |
| `skillsHub.svelte.ts` | 11 834 | `< 15 000` | OK |
| `MarkdownView.svelte` | 7 839 | `< 9 000` | OK |
| `SkillsHubScreen.svelte` | 11 220 | `< 18 000` | OK |
| `SkillsHubDetailPanel.svelte` | 5 016 | `< 18 000` | OK |
| `SkillsCascadeSimulator.svelte` | 6 862 | `< 16 000` | OK |
| `skills-hub.css` | 9 712 | `< 14 000` | OK |

### Contrôles statiques & Verdict `Invoke-MaintenanceGate.ps1`
- Contrôles statiques : `radius_phantom=0`, `bad_icons=0`, `sidebar_skills_hub=1`, `0` fichier protégé modifié, `0` `#[allow(dead_code)]`, `0` `{@html}`.
- **`Invoke-MaintenanceGate.ps1` : `6/6 PASS (FAIL: 0, WARN: 0)`** (rapport `maintenance-gate-report.md` + miroir Drive réécrits le 2026-12-18 23:09)
  - `1. Workspace Hygiene` : **PASS** (7.9s)
  - `2. Modularity Budget` : **PASS** (0.3s) — Rust >200KB: 0 | UI v2 >45KB: 0
  - `3. Cargo Check` : **PASS** (0.0s) — 0 erreur
  - `4. Cargo Clippy (-D warnings)` : **PASS** (108.0s) — 0 warning
  - `5. Cargo Test` : **PASS** (863.4s) — **1 660 passed; 0 failed; 3 ignored**
  - `6. UI v2 (pnpm check & build)` : **PASS** (97.0s) — 0 svelte-check error, 106 assets, 2 338.3 KB
- Build debug `cargo build --bin track-content-desktop` : **PASS** (1m 03s)
- Smoke test `editing-studio skills sync-agent-standard --dry-run` : **PASS** (`read_only: true`, `totalExported: 31`, `written: 31`, `unchanged: 0`, `removedStale: 0`).
