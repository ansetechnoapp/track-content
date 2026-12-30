# Runbook d'Exécution & Câblage Final — Programme Grammaire Motion Design (`M1-A`, `M2`, `M3-v1`, `M4 + M1-B`)

Tous les nouveaux modules, ressources, audits, presets et stores des 4 lots sont déjà appliqués sur disque par Auto-Bridge v3 (`tc_v1.244.0` → `tc_v1.247.0`).
Ce runbook rassemble uniquement les **3 micro-câblages chirurgicaux** sur les fichiers lourds/existants + la **passe unique de validation, build, sync skills et seed R&D GPU**.

---

## 1. Micro-câblage chirurgical A — `backend/desktop/src/editing_studio/motion_craft.rs`

1. **Imports (haut du fichier) :**
   ```rust
   use super::motion_craft_audit::{
       build_renderer_audit_job_fields, validate_custom_html_static_blocking,
   };
   use super::motion_craft_presets::{compile_preset_if_requested, presets_catalog_json};
   ```
2. **`motion_craft_catalog_json()` :** ajouter `"presets": presets_catalog_json(),` à côté de `"components"`.
3. **`BuiltMotionCraftScene` :** ajouter les 4 champs suivants (alimentés dans `build_motion_craft_scene_with_mode`, `render_motion_craft_clip` et `update_motion_craft_clip_on_timeline`) :
   - `pub from_studio_ui: bool` (`req.from_studio_ui`)
   - `pub overridden_element_ids: Vec<String>` (`edited_element_ids(req.scene_overrides.as_ref())`)
   - `pub full_bleed: bool` (`normalized_params.get("fullBleed").and_then(Value::as_bool).unwrap_or(false)`)
   - `pub use_three: bool` (`req.component == MotionCraftComponentId::CustomHtml && normalized_params.get("useThree").and_then(Value::as_bool).unwrap_or(false)`)
4. **`build_sfx_cues(..., tokens: &DesignTokens)` — branche `MotionCraftComponentId::CustomHtml` :**
   - Passer `tokens: &DesignTokens` à `build_sfx_cues`.
   - En tête de la branche `CustomHtml`, avant la lecture de `params.html` :
     ```rust
     compile_preset_if_requested(&mut params, dur, tokens)?;
     if let Some(script_str) = params.get("script").and_then(Value::as_str) {
         validate_custom_html_static_blocking(script_str)?;
     }
     ```
5. **`run_scene_engine(...)` (fix fuite `C4`) :**
   - Construire `job` puis fusionner les champs retournés par :
     ```rust
     let audit_fields = build_renderer_audit_job_fields(
         &built.design_tokens,
         built.from_studio_ui,
         &built.overridden_element_ids,
         built.strict_editability,
         built.full_bleed,
         built.use_three,
     );
     if let (Some(dst), Some(src)) = (job.as_object_mut(), audit_fields.as_object()) {
         for (k, v) in src {
             dst.insert(k.clone(), v.clone());
         }
     }
     ```
   - Vérifier que `strictEditability` n'est plus neutralisé par `!built.has_human_overrides` et que `dom-pre-render-audit.mjs` reçoit `designTokens`, `overriddenElementIds`, `fromStudioUi`, `fullBleed` et `useThree`.

---

## 2. Micro-câblage chirurgical B — Clause 90/10 (`backend/desktop/src/local_chat/runner.rs`)

Dans `compose_turn_prompt_with_brief` (vers la ligne 459, branche `mode == "studio"`), ajouter une 5ᵉ règle courte :
> `(5) Règle 90/10 : consacre 90 % du budget à exécuter avec les outils/skills actifs et 10 % max à proposer des améliorations durables via benchmark skill-proposals create ou benchmark gaps create — ne modifie jamais un skill global sans validation humaine.`

---

## 3. Micro-câblage chirurgical C — Montage onglet `Propositions IA` + Contrats de parité

1. **`frontend/desktop-ui/src/lib/skillsHub.svelte.ts`** : étendre `activeTab` à `'global' | 'channel' | 'project' | 'cascade' | 'proposals'`.
2. **`frontend/desktop-ui/src/components/skills/SkillsHubScreen.svelte`** : importer `SkillsProposalsTab.svelte`, ajouter le 5ᵉ bouton d'onglet `Propositions IA` dans `<nav class="sh-tabs">` et afficher `<SkillsProposalsTab />` lorsque `skillsHub.activeTab === 'proposals'`.
3. **`backend/desktop/src/ui_bridge/parity_contract_tests.rs`** : vérifier et, si nécessaire, ajouter `motion_craft_audit.rs`, `motion_craft_presets.rs`, `dom-pre-render-audit.mjs`, `skill_proposals.rs`, `skill_telemetry.rs` et `SkillsProposalsTab.svelte` dans la liste des sous-modules attendus (sans dépasser les plafonds de taille).
4. **`backend/desktop/src/capability_lab/tests.rs`** : vérifier que tous les tests existants compilent avec le nouveau champ `pending_skill_proposal_count` sur `CapabilityLabSummary`.

---

## 4. Passe Unique de Validation, Build, Sync & Seed R&D GPU

Exécuter séquentiellement jusqu'au code retour `0` (sans relancer plusieurs fois les mêmes suites) :
1. `pnpm --dir frontend/desktop-ui check` (0 erreur) puis `pnpm --dir frontend/desktop-ui build`
2. `cargo clippy --manifest-path backend/desktop/Cargo.toml --bins --tests -- -D warnings` (0 warning)
3. `cargo test --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop` (0 failed — vérifier notamment `agent_full_coverage_contract`, `zero_isolated_tools_contract`, `motion_craft_audit`, `motion_craft_presets`, `catalog_live_scenes`, `skill_proposals`, `skill_telemetry`, `retention_audit`)
4. `Invoke-MaintenanceGate.ps1` (6/6 PASS, `FAIL: 0`, `WARN: 0`)
5. `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop`
6. Lancer le binaire compilé :
   - `editing-studio skills sync-agent-standard` (vérifier la création propre de `.agents/skills/tc-motion-craft-grammar/SKILL.md` et la purge des anciens doublons)
   - Vérifier `benchmark gaps list --status all` et ingérer les 7 entrées de `backend/desktop/docs/motion-grammar-and-skills/rd-gpu-backlog-7-gaps.v1.json` non encore présentes via `benchmark gaps create <tmp.json>`
   - Vérifier `benchmark skill-telemetry --limit 50` et `benchmark skill-proposals list --status all`
7. Écrire le rapport final vérifié dans `backend/desktop/docs/motion-grammar-and-skills/IMPLEMENTATION-REPORT.md`.
