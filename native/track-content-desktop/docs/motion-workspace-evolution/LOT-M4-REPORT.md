# Rapport d'implémentation — Lot M4 : Superpouvoirs Studio (Audio-Réactivité, Caméra 2.5D & Contrats Agent-First)

- **Date :** 2026-12-07
- **Spécification :** `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M4-SPEC.md`
- **Statut :** Implémenté et validé (toutes les validations bloquantes à code retour `0`, zéro nouvelle dépendance Cargo).

---

## 1. Fichiers créés & modifiés

### Nouveaux fichiers créés
1. `native/track-content-desktop/schemas/motion-scene-patch.v1.schema.json` — Schéma JSON officiel du contrat Agent-First `motion-scene-patch.v1`.
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionSuperpowersHelpers.ts` — Fonctions pures (`applyCamera25dTransform`, `CAMERA_25D_PRESETS`, `parseAndCheckMotionScenePatch`).
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionSuperpowersCard.svelte` — Panneau unifié Audio-Réactivité (`peak_profile`), Caméra 2.5D virtuelle & Parallaxe par piste, et Co-édition JSON Agent-First.

### Fichiers Rust modifiés
1. `native/track-content-desktop/src/editing_studio/mod.rs` — Exposition `pub mod peak_profile;`.
2. `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs` — 4 nouveaux RPC atomiques (`handle_composition_bake_audio_reactive`, `handle_composition_apply_camera_25d`, `handle_composition_export_motion_scene_json`, `handle_composition_apply_motion_scene_json`), fonctions pures (`apply_bake_audio_reactive`, `apply_camera_25d`, `build_motion_scene_json`, `apply_motion_scene_json`) et 5 nouveaux tests unitaires en mémoire pure (`20` tests au total).
3. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` — Routage des 4 nouvelles méthodes `studio.composition.*`.
4. `native/track-content-desktop/src/agent_cli/editing_studio/motion_studio.rs` — Enrichissement de `capabilities()` avec `motion_workspace_v2`.
5. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` — Ajout des 3 nouveaux fichiers M4 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.

### Fichiers UI v2 modifiés
1. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts` — Élargissement de `MotionInspectorTab` à `'design' | 'layers' | 'superpowers'`, états `liveCamera25d` et `trackDepthZ`, et 4 méthodes RPC.
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionRightInspector.svelte` — Ajout du 3e onglet `Studio+` rendant `<MotionSuperpowersCard />`.
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` — Prop `liveCamera25d` et application de `applyCamera25dTransform` dans `layerTransformStyle` et `overlayKeyframeStyle`.
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` — Passage de `liveCamera25d={motionWorkspace.liveCamera25d}` à `<StudioPreviewStage>`.
5. `native/track-content-desktop/resources/ui-v2/src/styles/studio-motion-workspace.css` — Styles compacts pour les sliders Z, presets caméra 2.5D et éditeur JSON.

---

## 2. Validations séquentielles (Section 3)

| Commande | Code retour | Résultat exact |
|---|---|---|
| `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | `0` | `0 errors` (`78 warnings` préexistants) |
| `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `0` | `dist/index.html` régénéré (`355 modules transformed`) |
| `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` | `0` | Compilation OK |
| `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | `0` | `0 warning` |
| `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` | `0` | `20 passed; 0 failed` |
| `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` | `0` | `3 passed; 0 failed` |
| `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop motion_studio --jobs 2` | `0` | `1 passed; 0 failed` |

---

## 3. Budgets de modularité (octets)

- **Fichiers UI v2 > 46 080 octets :** `0`
- **Fichiers `.rs` > 204 800 octets :** `0`
- `StudioPreviewStage.svelte` : **`43 394` octets** (≤ 44 Ko)
- `studio_motion_ops.rs` : **`120 636` octets** (< 200 Ko)


## 4. Revalidation post-audit M4

- **Date :** 2026-12-07
- **Correctifs appliqués :**
  1. **Correctif 1 (`studio_motion_ops.rs`) :** ajout du helper `read_composition_readonly` (`StudioStore::open` + `list_compositions`) pour `handle_composition_export_motion_scene_json` et la phase de lecture de `handle_composition_bake_audio_reactive` (aucun incrément de `revision` SQLite en lecture seule), utilisation de `required_str` et homogénéisation des codes d'erreur en minuscules (`"invalid_params"`, `"peak_profile_error"`, `"storage_error"`, `"not_found"`).
  2. **Correctif 2 (`studio_motion_ops.rs`) :** support des alias `snake_case` (`color_hex`, `x_percent`, `y_percent`, `placeholder_label`, `box_style`, `vector_rig`) dans `apply_update_graphic`, génération d'ID `gfx-{uuid}` quand `clip_id` est omis dans `apply_motion_scene_json` + validation `parse_color` et `validate_vector_rig`, `keyframe_id` par `uuid::Uuid::new_v4().to_string()`, garde `is_finite()` sur `amplitude`/`base_value` dans `apply_bake_audio_reactive`, et ajout du test `apply_motion_scene_json_updates_existing_graphic_in_snake_case_and_creates_without_clip_id` (total **21 tests**).
  3. **Correctif 3 (`studio-motion-workspace.css`) :** ajustement de `.motion-tab-btn` (`flex: 1 1 auto; padding: 4px 7px; font-size: 11px; white-space: nowrap;`) et ajout des classes `.motion-muted`, `.motion-input` et `.motion-primary-btn`.
  4. **Correctif 4 (`MotionSuperpowersCard.svelte`, `motion-scene-patch.v1.schema.json`) :** libellés audio lisibles via `audioClipLabel`, resynchronisation complète de `selectedAudioClipId`, notifications `app.notify('success' | 'error', ...)`, et extension de `interpolation.enum` à `["Linear", "Hold", "CubicBezier", "linear", "hold", "cubic_bezier"]`.
- **Validations séquentielles (Section 5) :**
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : code `0` (`0 errors`)
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : code `0` (`dist/index.html` régénéré)
  - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` : code `0`
  - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` : code `0` (`0 warning`)
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` : code `0` (`21 passed; 0 failed`)
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` : code `0` (`3 passed; 0 failed`)
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop motion_studio --jobs 2` : code `0` (`1 passed; 0 failed`)
  - **Budgets de taille :** `0` fichier UI v2 > `46 080` octets (`StudioPreviewStage.svelte` = `43 394` octets) ; `0` fichier `.rs` > `204 800` octets (`studio_motion_ops.rs` = `123 354` octets).
