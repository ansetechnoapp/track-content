# LOT-C4-REPORT — Clôture Qualité, Preuve CI 100 % Couverture, Stabilisation Env & Recherche SSOT UI v2

> **Date :** 2026-12-09  
> **Statut :** **VALIDÉ — 6/6 PASS (`FAIL: 0, WARN: 0`)**  
> **Spécification :** `native/track-content-desktop/docs/agent-control-evolution/LOT-C4-SPEC.md`

---

## 1. Résumé des réalisations (Étapes 0 à 4)

### Étape 0 — Durcissement résiduel C3
- **Validation URL OSR stricte :**
  - `native/track-content-desktop/src/desktop_main.rs` : déclaration de `mod offscreen_renderer_contract;` (avec `#[allow(clippy::duplicate_mod)]` car également inclus dans `browser-runtime/src/protocol.rs`).
  - `native/track-content-desktop/src/ui_v2/agent_live_osr.rs` : `authorize` utilise désormais `crate::offscreen_renderer_contract::validate_offscreen_renderer_url_for_project(url, project_id)`, passe `claims.canonical_url` à `set_offscreen_renderer_authorization`, et retourne `route` (`studio_preview` / `canvas_render`) sans aucun `#[allow(dead_code)]`.
  - Test `agent_live_canvas_renderer_lease_acquire_authorize_release_and_conflict` renforcé (rejet `localhost`, mauvais `projectId`, préfixe ambigu `proj_10`, acceptation URL canonique).
- **Parsing `track_depths` (`camera-25d`) :**
  - `native/track-content-desktop/src/agent_cli/editing_studio/motion_studio.rs` : ajout de `parse_track_depths(req)` supportant `track_depths` / `trackDepths` et filtrant les valeurs non finies, avec test unitaire `parse_track_depths_handles_snake_camel_non_finite_and_absent`.

### Étape 1 — Preuve CI 100 % Couverture & Intégrité du Registre
- `native/track-content-desktop/src/agent_registry/tests.rs` :
  - `agent_full_coverage_contract` : vérifie `unwired_live == 0`, `wired_live == 33`, `by_surface.live == 33`, `by_surface.cli >= 195`, `by_surface.skill >= 25`, `total >= 305`, l'absence de `"non encore câblée"` / `"TODO"` dans `agent_live*.rs`, la présence des routes clés et des commandes CLI C2/C3 (`desktop.inspect`, `cli.settings.*`, `cli.projects.*`, 9 ops `editing-studio motion *`, 5 ops `editing-studio audio *`).
  - `agent_registry_integrity_and_zero_egui_leak` : vérifie 0 fuite `egui` / `wants_keyboard_input` dans le registre et `shortcuts.rs`, validité des `screens` et `studio_views`, et absence d'éléments vides.
- `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` : enregistrement de `agentControlHandler.ts` et `AgentRegistrySuggestionsBar.svelte` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.

### Étape 2 — Stabilisation des tests parallèles (`ProjectRootEnvGuard`)
- `native/track-content-desktop/src/project_root.rs` : ajout de `#[cfg(test)] pub(crate) mod test_env` exposant `ProjectRootEnvGuard` (`set`, `set_with_media_root`, `Drop`) et du test unitaire `project_root_env_guard_restores_previous_value_and_serializes`.
- `native/track-content-desktop/src/agent_cli/editing_studio/script_visuals.rs` : migration de `ProjectRootEnvironment` sur `crate::project_root::test_env::ProjectRootEnvGuard` et suppression de `PROJECT_ROOT_ENV_LOCK`.
- **Résultat exact du balayage `set_var|remove_var`** (`Get-ChildItem -Path native/track-content-desktop/src,native/track-content-desktop/tests -Filter *.rs -Recurse | Select-String -Pattern "set_var|remove_var"`) :
  - Seul `src/agent_cli/editing_studio/script_visuals.rs` (lignes 1943, 1955, 1957 avant migration) manipulait `TRACK_CONTENT_PROJECT_ROOT` ; aucun autre fichier dans `src/` ou `tests/` n'appelait `set_var` ou `remove_var`.

### Étape 3 — Recherche & Suggestions SSOT dans UI v2
- `native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` :
  - Suggestions contextuelles à l'ouverture via `rpc('agent.registry.suggest', { limit: 5 })` (protégées par `suggestSeq`).
  - Recherche temps réel dans le registre SSOT via `rpc('agent.registry.search', { query: raw, limit: 8 })` avec debounce 140 ms (nettoyé via `clearTimeout`) et `searchSeq`.
  - Badges `surface` (`CLI`/`Live`/`Script`/`Skill`), indicateur `Prêt`/`Bloqué`, ouverture directe `agent_scripts` / `studio_reveal`, ou copie presse-papiers avec notice `Copié : ...`.
- `native/track-content-desktop/resources/ui-v2/src/components/screens/scripts/AgentRegistrySuggestionsBar.svelte` :
  - Nouveau composant (< 8 Ko) monté dans `AgentScriptsScreen.svelte` sous `<AgentScriptsHeader {compact} />`, avec `loop_guard`, boutons **Actualiser** / **Replier**, et cartes d'action **Copier CLI** / **Sélectionner** (100 % `tokens.css`).

### Étape 4 — Synchronisation Documentaire
- Mises à jour de `native/track-content-desktop/docs/agent-first/coverage-matrix.md`, `native/track-content-desktop/docs/agent-first/INDEX.md` et `native/track-content-desktop/docs/maintenance-roadmap.md`.

---

## 2. Vérification des Garde-fous & Plafonds de Modularité

- **Fichiers protégés :** `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` et `state.svelte.ts` n'ont **pas** été modifiés durant ce lot.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **Tailles exactes mesurées :**
  - `agentControlHandler.ts` : **12 203 o** (< 12 288 o)
  - `CommandPaletteModal.svelte` : **17 854 o** (< 24 576 o)
  - `AgentRegistrySuggestionsBar.svelte` : **7 245 o** (< 8 192 o)
  - `src/ui_v2/agent_live.rs` : **29 425 o** (< 35 840 o)
  - `src/ui_bridge/inspect.rs` : **29 159 o** (< 30 720 o)
  - `src/agent_cli.rs` : **67 098 o** (< 69 632 o)
  - Fichiers UI v2 > 46 080 o : **0**

---

## 3. Portes de Validation Finale (Section 6)

| Porte | Commande | Résultat |
|---|---|---|
| 3. UI v2 Check | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS** (0 erreur) |
| 4. UI v2 Build | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS** (`dist/index.html` régénéré, 1618.3 KB) |
| 5. Cargo Check | `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` | **PASS** (0 erreur) |
| 6. Cargo Clippy | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` | **PASS** (0 warning) |
| 7. Cargo Test (bin) | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` | **PASS** (`1325 passed; 0 failed; 3 ignored`) |
| 8. Cargo Test (guard) | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` | **PASS** (`7 passed; 0 failed`) |
| 9. Smoke tests CLI | `agent index`, `agent search "couper silence" --limit 5`, `agent suggest --limit 5`, `desktop inspect --depth summary` | **PASS** (code 0 sur les 4 commandes) |
| 10. Maintenance Gate | `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2` | **6/6 PASS (`FAIL: 0, WARN: 0`)** |

---

## 4. Correctif post-revue : Mapping JSON réel SSOT UI v2 (2026-12-10)
- `CommandPaletteModal.svelte` : déballage de `hit.descriptor` (`id`, `title`, `summary`, `surface`, `command_template`, `example_invocation`, `studio_views`, `live_action`) avec `hit.executable_now` et `hit.unmet_preconditions` pour `agent.registry.search`, et mapping `command_id` / `reasons[0]` / `command_template` pour `agent.registry.suggest` avec résolution des scripts sur `scriptsStore.catalog`.
- `AgentRegistrySuggestionsBar.svelte` : clé unique `command_id`, motif `reasons[0]`, copie `command_template`, badge anti-boucle `loop_guard.repeated_command_id` / `loop_guard.consecutive_failures`, et résolution des scripts sur `scriptsStore.catalog`.
- `parity_contract_tests.rs` : suppression du doublon `agentControlHandler.ts`.
- **Re-vérification :** `pnpm check` (0 erreur), `pnpm build` (`dist/index.html` régénéré) et `cargo test --bin track-content-desktop parity_contract_tests --jobs 2` (**3 passed; 0 failed**) tous **PASS**.
