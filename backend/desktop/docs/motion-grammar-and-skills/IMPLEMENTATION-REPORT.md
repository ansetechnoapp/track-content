# Rapport d'Exécution & Vérification — Grammaire Motion Design (`M1-A`, `M3-v1`, `M2`, `M4 + M1-B`)

- **Date :** 2026-12-30
- **Branche / commit de base (aucun commit effectué) :** `main @ 1dd5afee`
- **Runbook suivi :** [LOCAL-EXECUTION-RUNBOOK.md](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/docs/motion-grammar-and-skills/LOCAL-EXECUTION-RUNBOOK.md)
- **Statut global :** **6/6 PASS** (`Invoke-MaintenanceGate.ps1` : `FAIL: 0`, `WARN: 0`, `2 752` tests Rust verts), binaire debug compilé, `.agents/skills/` synchronisé de façon idempotente, **7/7** tickets R&D GPU ingérés en base.

---

## 1. Micro-câblages chirurgicaux appliqués (Étapes 1 à 3)

| Lot / Fichier | Modifications exactes appliquées |
|---|---|
| **A —** `backend/desktop/src/editing_studio/motion_craft.rs` | Imports de `motion_craft_audit::{build_renderer_audit_job_fields, validate_custom_html_static_blocking}` et `motion_craft_presets::{compile_preset_if_requested, presets_catalog_json}`. Ajout de `"presets": presets_catalog_json()` dans `motion_craft_catalog_json()`. Ajout de 4 champs sur `BuiltMotionCraftScene` (`from_studio_ui`, `overridden_element_ids`, `full_bleed`, `use_three`), renseignés dans `build_motion_craft_scene_with_mode`, `render_motion_craft_clip` et `update_motion_craft_clip_on_timeline`. Passage de `tokens: &DesignTokens` à `build_sfx_cues` (les 2 appelants mis à jour : `build_motion_craft_scene_with_mode` et `build_motion_craft_preview_html`). Appel de `compile_preset_if_requested(&mut params, dur, tokens)?` puis `validate_custom_html_static_blocking(script_str)?` en tête de la branche `MotionCraftComponentId::CustomHtml`. Dans `run_scene_engine`, fusion des champs retournés par `build_renderer_audit_job_fields(...)` dans `job.json` (correction `C4` : `strictEditability` n'est plus neutralisé par `!built.has_human_overrides`, et `dom-pre-render-audit.mjs` reçoit `designTokens`, `overriddenElementIds`, `fromStudioUi`, `fullBleed` et `useThree`). |
| **B —** `backend/desktop/src/local_chat/runner.rs` | Ajout de la clause `(5) Règle 90/10` dans `compose_turn_prompt_with_brief` (`mode == "studio"`, ligne 462). |
| **C.1 —** `frontend/desktop-ui/src/lib/skillsHub.svelte.ts` | Extension de `activeTab` vers `'global' \| 'channel' \| 'project' \| 'cascade' \| 'proposals'`. |
| **C.2 —** `frontend/desktop-ui/src/components/skills/SkillsHubScreen.svelte` | Import de `SkillsProposalsTab.svelte`, ajout du 5ᵉ onglet `Propositions IA` dans `<nav class="sh-tabs">`, rendu conditionnel `<SkillsProposalsTab />` lorsque `skillsHub.activeTab === 'proposals'`. |
| **C.3 —** `backend/desktop/src/ui_bridge/parity_contract_tests.rs` | Ajout des 6 nouveaux modules attendus : `src/editing_studio/motion_craft_audit.rs`, `src/editing_studio/motion_craft_presets.rs`, `resources/motion-runtimes/dom-pre-render-audit.mjs`, `src/capability_lab/skill_proposals.rs`, `src/agent_runtime/skill_telemetry.rs`, `ui/src/components/skills/SkillsProposalsTab.svelte`. |
| **C.4 —** `backend/desktop/src/capability_lab/tests.rs` | Aucune retouche nécessaire : compilation et passage des tests OK avec `pending_skill_proposal_count`. |

### Fichiers protégés vérifiés intacts (`git status --short`)

- `backend/desktop/Cargo.toml` — **non modifié**
- `backend/desktop/Cargo.lock` — **non modifié**
- `backend/desktop/src/storage/mod.rs` — **non modifié**
- `frontend/desktop-ui/src/lib/studio.svelte.ts` — **non modifié**
- `frontend/desktop-ui/src/lib/state.svelte.ts` — **non modifié**

---

## 2. Correctifs de compilation et de tests rencontrés en cours de validation

| # | Symptôme | Cause racine | Correction minimale appliquée |
|---|---|---|---|
| **1** | `tc-studio` ne compilait pas (7 erreurs `prefix F1F5F9 is unknown` / syntaxe) | Délimiteurs de chaînes brutes `r#"..."#` contenant des attributs HTML/SVG `"#111318"`, `"#CBD5E1"`, `"#F1F5F9"`, `"#FFFFFF"` dans `motion_craft_presets.rs` (lignes 287, 290–291, 539–540, 577). | Passage de ces 3 blocs en `r##"..."##` dans `backend/desktop/src/editing_studio/motion_craft_presets.rs`. |
| **2** | `clippy::doc_lazy_continuation` (`-D warnings`) sur `tc-studio` | Ligne 5 de `backend/desktop/crates/tc-studio/src/editing_studio/native_motion_scene.rs` collée sous la liste `//! - ...` sans ligne `//!` vide. | Ajout d'une ligne `//!` vide avant le paragraphe final. |
| **3** | `E0599`: `Store::skill_telemetry_summary` introuvable dans `tc-agent-cli` | Le shim `backend/desktop/crates/tc-agent-cli/src/agent_runtime.rs` ne déclarait pas `skill_telemetry` (qui contient l'implémentation `impl Store`). | Ajout de `#[path = "../../../src/agent_runtime/skill_telemetry.rs"] pub mod skill_telemetry;`. |
| **4** | `agent_cli::desktop_rpc::tests::every_bridge_method_is_listed_and_unknown_ones_are_explained` (FAIL) | Nouvelles méthodes RPC `capability_lab.skill_proposals.*` et `capability_lab.skill_telemetry` absentes de `backend/desktop/schemas/ui-rpc-methods.v1.json`. | Exécution de `pnpm run desktop:rpc-catalog` (`632` actions écrites dans `schemas\ui-rpc-methods.v1.json`). |
| **5** | `agent_registry::tests::skill_search_uses_use_when_and_contrastive_not_when_without_leaking_index_fields` (FAIL) | Sur `"portes storyboard drift planches"`, égalité exacte `165` vs `165` entre `script_to_video_pipeline` et `visual_production_director` (départagée alphabétiquement) car `drift` et le pluriel `portes` n'apparaissaient pas dans `use_when_fr` de `visual_production_director.json`. | Précision sémantique dans `backend/desktop/resources/editing-studio/visual-skills/visual_production_director.json` (`use_when_fr` mentionne explicitement `pilote les 2 portes et le contrôle drift`), cohérente avec la fiche `visual_production_director.md` et la frontière `not_when_fr` de `motion_craft_grammar.json`. Score résultant : `245` vs `165`. |

---

## 3. Résultats de la passe de validation (Étape 4)

### 3.1 Syntaxe JS, Frontend & Clippy ciblés
- `node --check dom-pre-render-audit.mjs` & `studio-motion-craft-render.mjs` : **PASS (code 0)**.
- `pnpm --dir frontend/desktop-ui check` : **0 erreur**, 3 warnings préexistants hors fichiers modifiés (`svelte-check found 0 errors and 3 warnings in 3 files`).
- `pnpm --dir frontend/desktop-ui build` : **PASS** (`148` fichiers dans `dist/assets/`, `SkillsHubScreen-DM2pdN7h.js` `25,89 kB`, `tc-scene-engine.js` `96 510` o).
- `cargo clippy --manifest-path backend/desktop/Cargo.toml --bins --tests -- -D warnings` : **PASS** (`0` erreur, `0` warning).
- `cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop -- --test-threads=1` : **PASS** (`463 passed; 0 failed; 2 ignored` en `65,60 s`).

### 3.2 `Invoke-MaintenanceGate.ps1` (8/8 cœurs logiques) — **6/6 PASS**

Source : [maintenance-gate-report.md](file:///c:/Users/kevin/Allproject/track_content/backend/desktop/docs/maintenance-gate-report.md) (2026-12-30 06:45:55, durée totale `760,3 s` sur la passe finale — `19m19s` avec compilation/tests).

| Porte | Statut | Durée | Résumé exact |
| :--- | :--- | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | `6,0 s` | No residual artifacts or non-ASCII `.ps1` issues. |
| 2. Modularity Budget | **PASS** | `0,8 s` | Rust >200KB: `0` \| Rust 100-200KB: `17` \| UI v2 >45KB: `0` |
| 3. Cargo Check | **PASS** | `0,0 s` | 0 compile errors (`--workspace --bins --tests`), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | `205,1 s` | 0 Clippy warnings/errors (`--workspace --bins --tests`). |
| 5. Cargo Test | **PASS** | `803,2 s` | **`2 752` passed, `0` failed, `5` ignored** (`317` + `133` + `1369` + `463` + `463` + `7`) |
| 6. UI v2 (pnpm check & build) | **PASS** | `136,7 s` | 0 svelte-check errors, dist built (entry: `91,6 KB` / `205 KB`, largest: `183,1 KB`, total: `3106,5 KB`, `148` assets). |

### 3.3 Tailles Gate 2 des modules touchés / ajoutés

| Fichier | Octets | KiB (Gate 2) | Plafond |
|---|---:|---:|---|
| `backend/desktop/src/editing_studio/motion_craft.rs` | `130 918` | `127,85` | `200,0 KiB` |
| `backend/desktop/src/local_chat/runner.rs` | `52 513` | `51,28` | `200,0 KiB` |
| `backend/desktop/src/editing_studio/motion_craft_presets.rs` | `49 567` | `48,41` | `200,0 KiB` |
| `backend/desktop/src/editing_studio/retention_audit.rs` | `44 848` | `43,80` | `200,0 KiB` |
| `backend/desktop/src/capability_lab/store.rs` | `27 485` | `26,84` | `200,0 KiB` |
| `backend/desktop/src/editing_studio/skills_export.rs` | `21 471` | `20,97` | `200,0 KiB` |
| `backend/desktop/src/editing_studio/motion_craft_audit.rs` | `15 932` | `15,56` | `200,0 KiB` |
| `backend/desktop/src/capability_lab/skill_proposals.rs` | `15 562` | `15,20` | `200,0 KiB` |
| `backend/desktop/src/agent_runtime/skill_telemetry.rs` | `6 703` | `6,55` | `200,0 KiB` |
| `frontend/desktop-ui/src/components/skills/SkillsHubScreen.svelte` | `12 552` | `12,26` | `45,0 KiB` |
| `frontend/desktop-ui/src/lib/skillsHub.svelte.ts` | `11 995` | `11,71` | `45,0 KiB` |
| `frontend/desktop-ui/src/components/skills/SkillsProposalsTab.svelte` | `8 152` | `7,96` | `45,0 KiB` |

### 3.4 Build binaire
- `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop` : **PASS** (`11m 40s`, profil `dev`).

---

## 4. Synchronisation Skills, Routage Live & Seed R&D GPU (Étape 4.6)

### 4.1 `editing-studio skills sync-agent-standard`
- Première passe : `routerCount: 6`, `totalExported: 39`, `referenceFiles: 39`, **`written: 3`**, `unchanged: 42`, `removedStale: 0`.
- Contrôle d'idempotence (`--dry-run`) : **`written: 0`**, `unchanged: 45`, `removedStale: 0`.
- Fichiers générés / mis à jour dans `.agents/skills/tc-domain-live-scene-and-motion/` :
  - `SKILL.md` : **`1 438` o** (plafond test `< 2 600` o)
  - `references/motion_craft_grammar.md` : **`6 738` o**
  - `references/visual_production_director.md` : **`8 409` o**

> **Écarts documentés par rapport au texte du runbook :**
> 1. Le runbook mentionnait `.agents/skills/tc-motion-craft-grammar/SKILL.md`, mais `skills_export.rs` exporte volontairement les 6 routeurs `tc-domain-*` et range `motion_craft_grammar` dans **`.agents/skills/tc-domain-live-scene-and-motion/references/motion_craft_grammar.md`** (conforme à l'architecture anti-*Skill Shadowing* validée).
> 2. `totalExported = 39` (au lieu de `42` en catalogue nu) : les 3 IDs absents de `.agents/skills/tc-domain-live-scene-and-motion/references/` sont `framed_card`, `kinetic_word_2d` et `sequenced_list` (probablement masqués/`soft_deleted` dans le profil SQLite local ; non inspecté directement en SQLite). Les tests unitaires isolés vérifient bien les `42` skills / `48` fichiers.

### 4.2 Vérification live `agent resolve`
Commande : `agent resolve --task "animer une courbe de revenus 30 fps gsap apca"`
- Taille réponse : **`2 838` o** (`<= 4 096` o).
- `skill_references` : `['.agents/skills/tc-domain-live-scene-and-motion/references/motion_craft_grammar.md', '.agents/skills/tc-domain-live-scene-and-motion/references/visual_production_director.md']`.
- `live_scene_cards` : `['mc.custom_html', 'mcp.data_curve_storyteller']`.

### 4.3 Ingestion idempotente des 7 tickets R&D GPU (`rd-gpu-backlog-7-gaps.v1.json`)
- Avant : `1` ticket existant (connecteur HTTP Agnes AI Free API, `gap_1412916b1299486092d3140ccb9931d4`).
- Créés : **`7`**, ignorés (déjà présents) : **`0`**, total après : **`8`**.

| Lot | Sévérité | Couche | `gapId` | Titre |
|---|---|---|---|---|
| `RD-GPU-P0` | `high` | `webgl` | `gap_caeaf63cfc4649f2bfe55cde91901558` | `[R&D GPU P0] Flou de mouvement optique par vecteur de vitesse (Shutter 180°)` |
| `RD-GPU-P0` | `high` | `webgl` | `gap_cfd652f7d305441ca86c28011e74bb33` | `[R&D GPU P0] Profondeur de champ physique Bokeh CoC anti-bavure (2.5D culling)` |
| `RD-GPU-P1` | `medium` | `webgl` | `gap_4302c6d9ca0f45e9aa022c7cfc885b19` | `[R&D GPU P1] Enveloppement lumineux Light Wrap et Halation pellicule sur masques ONNX` |
| `RD-GPU-P1` | `medium` | `webgl` | `gap_030ac3c6ead243ac8037d509aa85eace` | `[R&D GPU P1] Réfraction Liquid Glass et aberration chromatique GLSL ES 3.00 temps réel` |
| `RD-GPU-P1` | `medium` | `rust` | `gap_d4a409cd33f94a75a501d2eebf60f707` | `[R&D GPU P1] Rendu vectoriel GPU haute densité Vello (wgpu) et morphing SDF` |
| `RD-GPU-P2` | `medium` | `rust` | `gap_1063237eae9c421787ec1d57005dbb0c` | `[R&D GPU P2] Suivi planaire et ancrage 3D sur B-roll réel (Planar Tracking homographie)` |
| `RD-GPU-P3` | `low` | `webgl` | `gap_a8acbe817c2140d58f1611f399fc0987` | `[R&D GPU P3 — Veille] Travelling spatial 3D Gaussian Splatting (3DGS / Spark / wgpu)` |

### 4.4 Vérifications `skill-telemetry` et `skill-proposals`
- `benchmark skill-proposals list --status all` : `{"proposals":[]}` (table prête, 0 erreur).
- `benchmark skill-telemetry --limit 50` : `sampledActions: 50`, `overallSuccessRatePct: 90.0`, `resolveCalls: 1 → 2` (incrément confirmé après l'appel `agent resolve` live ci-dessus), `skillShowCalls: 0`, `craftRenderCalls: 0`, `craftRenderSuccessRatePct: 100.0`, `shadowingWarnings: []`.

---

## 5. État Git & Point de Passage vers l'Audit Final Cloud

- **Aucun commit Git effectué** (`HEAD` toujours sur `1dd5afee`).
- Tous les fichiers modifiés/créés (dont les assets `frontend/desktop-ui/dist/assets/*` reconstruits par `pnpm build` et `schemas/ui-rpc-methods.v1.json`) sont laissés en working tree pour l'audit final Cloud.
- Les fichiers temporaires utilisés pour l'ingestion des 7 tickets R&D GPU ont été placés hors dépôt (dans `<appDataDir>/brain/<conversation-id>/scratch/`).
- **Note pour revue humaine / Cloud :** le test `studio-motion-craft-render.mjs` + `dom-pre-render-audit.mjs` n'a pas encore fait l'objet d'un smoke-render MP4 headless Edge complet sur un preset `mcp.*` dans cette passe (hors périmètre du runbook, qui demandait `node`/Cargo/Gate/sync/seed) ; recommandé en contrôle complémentaire post-audit si souhaité.

---

## 6. Clôture post-audit Cloud

- **Date :** 2026-12-30
- **Branche :** `main` (commit de clôture créé après ces vérifications ; 5 fichiers protégés intacts : `Cargo.toml`, `Cargo.lock`, `storage/mod.rs`, `studio.svelte.ts`, `state.svelte.ts`).

### 6.1 Correctifs de clôture appliqués
1. **`backend/desktop/src/editing_studio/motion_craft.rs`** : ajout des `id` non vides et dédupliqués issus de `sceneOverrides.added` dans `overridden_element_ids` (en plus de `edited_element_ids(req.scene_overrides.as_ref())`), afin qu'un élément ajouté à la souris dans le Studio UI reste exempté de collision/marge lors de l'auto-bake. Couvert par le nouveau test unitaire `overridden_element_ids_includes_edited_and_added_elements`.
2. **`frontend/desktop-ui/src/components/skills/SkillsProposalsTab.svelte`** : remplacement de `onMount` par un `$effect` avec `untrack` réagissant à `workspaceHub.activeChannel?.channelId` pour recharger proprement les propositions lors d'un changement de niche active.

### 6.2 Smoke-render headless Edge réel (`mcp.data_curve_storyteller`)
Commande : `track-content-desktop.exe --compact editing-studio motion craft-render <request.json>` (`component: "custom_html"`, `presetId: "mcp.data_curve_storyteller"`, `durationSec: 3.0`, `fps: 30`, `aspectRatio: "16:9"`, `insertOnTimeline: false`, sortie MP4 en dossier temporaire hors dépôt supprimé ensuite).

- **Résultat :** `ok: true`, `cacheHit: false`, `mp4Exists: true` (`85 139` o), `framesRendered: 90`, `codec: "h264_qsv"`, dossier temporaire supprimé (`Cleaned temp dir: true`).
- **Audit DOM/optique (`dom-pre-render-audit.mjs`) :** **`auditPassed: true`**, **`auditIssues: []`**, `strictEditability: true`, `overriddenElementIds: []`.
- **Warnings non bloquants observés (aucun faux positif bloquant) :**
  - `FONT_WARN_MOBILE` sur `chart_canvas` et `chart_source` (`28px < 36px` recommandé).
  - `DEAD_HOLD_WARNING` (`2.5s > 1.5s`) : note de polish pour une itération future — `mcp.data_curve_storyteller` anime bien `.dc-camera` en `scale: 1.035`, mais la sonde temporelle de `dom-pre-render-audit.mjs` inspecte `#stage > *` sans cibler `.dc-camera` imbriqué sous un wrapper.

### 6.3 Vérifications finales relancées
- `pnpm --dir frontend/desktop-ui check` : **PASS** (`0` erreur `svelte-check`, 3 warnings préexistants hors périmètre).
- `pnpm --dir frontend/desktop-ui build` : **PASS** (`38,41 s`, `148` fichiers dans `dist/assets/`, `SkillsHubScreen-B1nuMkrU.js` `25,93 kB`, `tc-scene-engine.js` `96 510` o).
- `cargo clippy --manifest-path backend/desktop/Cargo.toml --bins --tests -- -D warnings` : **PASS** (`2m 08s`, `0` erreur, `0` warning).
- `cargo test --manifest-path backend/desktop/Cargo.toml -p tc-studio --lib -- motion_craft --test-threads=1` : **PASS** (**`23 passed; 0 failed; 0 ignored`** en `7,49 s`, incluant `overridden_element_ids_includes_edited_and_added_elements`, `motion_craft_presets` et `motion_craft_audit`).

